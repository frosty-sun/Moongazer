// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! miHoYo BBS (the mainland HoYoLAB): the QR sign-in, the account's roles
//! and Genshin's daily sign-in. Mainland only; the overseas HoYoLAB has its
//! own endpoints, which are not ported.
//!
//! Every request carries a `DS` header: an MD5 of the app's salt, the time
//! and a random part (and, on the passport API, the body and the query). The
//! salts, client types and user agents are the BBS mobile app's.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};
use reqwest::{Client, Method, StatusCode};
use serde::Serialize;
use serde_json::{Value, json};
use storage::HoyolabAccount;
#[cfg(windows)]
use storage::HoyolabRole;

use super::AuthError;

/// Replies are small JSON documents; a longer one is not the API's.
const MAX_REPLY_BYTES: usize = 1 << 20;

const APP_VERSION: &str = "2.119.0";
const UA_CN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) miHoYoBBS/2.119.0";
const UA_MOBILE: &str = "Mozilla/5.0 (Linux; Android 15) Mobile miHoYoBBS/2.119.0";
const UA_PASSPORT: &str = "Mozilla/5.0 (Linux; Android 12) Mobile miHoYoBBS/2.119.0";
const UA_HOYO: &str = "HYPContainer/1.1.4.133";

const SALT_K2: &str = "24cf11fb14a84f0683e7cadf7c788ba2";
const SALT_LK2: &str = "8fb73233f73e200aa1f818b5705d4442";
const SALT_PASSPORT: &str = "JwYDpKvLj6MrMqqYU6jTKF17KNO2PXoS";

const PASSPORT_APP_ID: &str = "bll8iq97cem8";
const PASSPORT_SDK_VERSION: &str = "2.44.0";
const QR_APP_ID: &str = "ddxf5dufpuyo";

const CREATE_QR: &str = "https://passport-api.mihoyo.com/account/ma-cn-passport/app/createQRLogin";
const QUERY_QR: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-passport/app/queryQRLoginStatus";
const EXCHANGE_TOKEN: &str = "https://passport-api.mihoyo.com/account/ma-cn-session/app/exchange";
const USER_FULL_INFO: &str = "https://bbs-api.miyoushe.com/user/api/getUserFullInfo";
const GAME_ROLES: &str = "https://api-takumi.miyoushe.com/binding/api/getUserGameRolesByStoken";
/// The verifier's ticket the mainland game takes instead of a login.
#[cfg(windows)]
const AUTH_TICKET: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-verifier/app/createAuthTicketByGameBiz";
const LUNA_INFO: &str = "https://api-takumi.mihoyo.com/event/luna/info";
const LUNA_HOME: &str = "https://api-takumi.mihoyo.com/event/luna/home";
const LUNA_SIGN: &str = "https://api-takumi.mihoyo.com/event/luna/sign";
/// Genshin's sign-in activity on the BBS.
const LUNA_ACTIVITY_ID: &str = "e202311201442471";

/// The parts of a pasted cookie the sign-in needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CookieParts {
    pub stoken: String,
    pub aid: String,
    pub mid: String,
}

/// A QR code to scan with the BBS app, and the ticket its status is asked by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrLogin {
    pub url: String,
    pub ticket: String,
}

/// Where a QR sign-in stands. `Confirmed` carries the credentials.
pub enum QrStatus {
    Waiting,
    Scanned,
    Expired,
    Confirmed {
        mid: String,
        aid: String,
        stoken: String,
        account_name: String,
    },
}

/// One of the account's Genshin roles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub game_uid: String,
    pub region: String,
    pub nickname: String,
    pub level: i64,
    pub region_name: String,
    /// The BBS app lists this one first.
    pub is_chosen: bool,
    pub game_biz: String,
}

#[cfg(test)]
impl Role {
    pub fn is_oversea(&self) -> bool {
        self.region.starts_with("os_")
    }
}

/// What the server says about a role's sign-ins this month.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInfo {
    pub is_sign: bool,
    pub total_sign_day: i64,
    /// The server's date, as it writes it.
    pub today: String,
    pub sign_cnt_missed: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignReward {
    pub name: String,
    pub count: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignInOutcome {
    Signed,
    AlreadySigned,
}

/// The HTTP client the BBS is asked with. No user agent of its own: each
/// request names the app it imitates.
pub fn client() -> reqwest::Result<Client> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder().timeout(Duration::from_secs(25)).build()
}

/// A reply of the API: a JSON object whose `retcode` is 0, and its `data`.
/// The retcode that says the sign-in is gone is its own error; any other is
/// the server's message.
pub(super) fn data_of(value: &Value) -> Result<&Value, AuthError> {
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode == 0 {
        return Ok(value.get("data").unwrap_or(&Value::Null));
    }
    if matches!(retcode, -100 | 10001) {
        return Err(AuthError::LoginExpired);
    }
    Err(AuthError::Remote {
        message: text_of(value.get("message")).unwrap_or_default(),
        retcode,
    })
}

async fn request(
    client: &Client,
    method: Method,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&str>,
) -> Result<Value, AuthError> {
    // The URL's query names the role, so it stays out of the error.
    let mut request = client.request(method, url);
    for (name, value) in headers {
        request = request.header(*name, value.as_str());
    }
    let request = match body {
        Some(body) => request
            .header("Content-Type", "application/json")
            .body(body.to_owned()),
        None => request,
    };
    let mut response = request.send().await.map_err(request_error)?;
    if response.status() != StatusCode::OK {
        return Err(AuthError::Request(format!("status {}", response.status())));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if bytes.len() + chunk.len() > MAX_REPLY_BYTES {
            return Err(AuthError::Request("more than 1 MB".to_owned()));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|err| AuthError::Request(format!("not JSON: {err}")))
}

pub(super) fn request_error(err: reqwest::Error) -> AuthError {
    AuthError::Request(err.without_url().to_string())
}

pub(super) fn text_of(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::Bool(flag)) => Some(flag.to_string()),
        _ => None,
    }
}

/// A field as text; empty when it is missing.
pub(super) fn text(value: Option<&Value>) -> String {
    text_of(value).unwrap_or_default()
}

/// A field as a number, as a number or as text; 0 otherwise.
pub(super) fn integer(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

pub(super) fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Counts the random parts handed out, so two in one nanosecond differ.
static RANDOMS: AtomicU64 = AtomicU64::new(0);

/// Hex digits from the time, this process and a counter, hashed. The DS
/// needs its random part to differ between requests, nothing more.
pub(super) fn random_hex(len: usize) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|passed| passed.as_nanos())
        .unwrap_or_default();
    let count = RANDOMS.fetch_add(1, Ordering::Relaxed);
    let hash = md5_hex(&format!("{nanos}-{}-{count}", std::process::id()));
    if len <= hash.len() {
        return hash[..len].to_owned();
    }
    let mut out = hash;
    while out.len() < len {
        out.push_str(&md5_hex(&out));
    }
    out[..len].to_owned()
}

/// `hash` as the 8-4-4-4-12 shape of a UUID.
pub(super) fn uuid_shape(hash: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        &hash[..8],
        &hash[8..12],
        &hash[12..16],
        &hash[16..20],
        &hash[20..32]
    )
}

/// The device the BBS app is asked as; one per run.
pub(super) fn device_id_36() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| uuid_shape(&random_hex(32)))
}

pub(super) fn device_id_53() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| random_hex(53))
}

pub(super) fn lifecycle_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| uuid_shape(&random_hex(32)))
}

pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The MD5 the DS header ends with.
pub(super) fn ds_check(salt: &str, t: i64, r: &str, body: &str, query: &str) -> String {
    md5_hex(&format!("salt={salt}&t={t}&r={r}&b={body}&q={query}"))
}

/// The DS of a request without a body to sign.
pub(super) fn ds(salt: &str) -> String {
    let t = now();
    let r = random_hex(6);
    // BBS GET requests use the short signature without body or query fields.
    let check = md5_hex(&format!("salt={salt}&t={t}&r={r}"));
    format!("{t},{r},{check}")
}

/// The DS of a signed body, as the passport API wants it.
pub(super) fn ds_body(salt: &str, body: &str) -> String {
    let t = now();
    let r = random_hex(6);
    let check = ds_check(salt, t, &r, body, "");
    format!("{t},{r},{check}")
}

/// `body` as the BBS app's encoder writes it, which is what is signed and
/// sent: `<`, `>`, `&`, `=` and `'` as their `\u` escapes.
pub(super) fn escaped(body: &str) -> String {
    body.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('=', "\\u003d")
        .replace('\'', "\\u0027")
}

/// The cookie a pasted one is parsed into; `None` without the stoken, the
/// account id or the mid. Keys match regardless of case; the first value wins.
pub fn parse_cookie(input: &str) -> Option<CookieParts> {
    let mut parts = CookieParts {
        stoken: String::new(),
        aid: String::new(),
        mid: String::new(),
    };
    let mut any = false;
    for part in input.split([';', '\r', '\n']) {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
        let slot = match key.as_str() {
            "stoken" | "s_token" => &mut parts.stoken,
            "stuid" | "ltuid_v2" | "account_id_v2" | "ltuid" | "account_id" => &mut parts.aid,
            "mid" | "ltmid_v2" | "account_mid_v2" => &mut parts.mid,
            _ => continue,
        };
        if slot.is_empty() && !value.is_empty() {
            slot.push_str(value);
            any = true;
        }
    }
    (any && !parts.stoken.is_empty() && !parts.aid.is_empty() && !parts.mid.is_empty())
        .then_some(parts)
}

pub(super) fn stoken_cookie(mid: &str, aid: &str, stoken: &str) -> String {
    format!("mid={mid};stoken={stoken};stuid={aid}")
}

pub(super) fn cookie_token_cookie(mid: &str, aid: &str, cookie_token: &str) -> String {
    format!("account_id_v2={aid};account_mid_v2={mid};cookie_token_v2={cookie_token}")
}

pub(super) fn passport_headers(signature: Option<String>) -> Vec<(&'static str, String)> {
    let mut headers = vec![
        ("User-Agent", UA_PASSPORT.to_owned()),
        ("Accept", "application/json".to_owned()),
        ("x-rpc-app_id", PASSPORT_APP_ID.to_owned()),
        ("x-rpc-app_version", APP_VERSION.to_owned()),
        ("x-rpc-client_type", "2".to_owned()),
        ("x-rpc-device_id", device_id_36().to_owned()),
        ("x-rpc-game_biz", "bbs_cn".to_owned()),
        ("x-rpc-sdk_version", PASSPORT_SDK_VERSION.to_owned()),
        ("x-rpc-account_version", PASSPORT_SDK_VERSION.to_owned()),
        ("x-rpc-sys_version", "12".to_owned()),
        ("x-rpc-lifecycle_id", lifecycle_id().to_owned()),
    ];
    if let Some(signature) = signature {
        headers.push(("DS", signature));
    }
    headers
}

/// The BBS web API's headers, with the `cookie` of a signed-in account.
pub(super) fn bbs_headers(
    ua: &'static str,
    client_type: &str,
    cookie: String,
) -> Vec<(&'static str, String)> {
    let headers = vec![
        ("User-Agent", ua.to_owned()),
        ("Accept", "application/json".to_owned()),
        ("x-rpc-app_version", APP_VERSION.to_owned()),
        ("x-rpc-client_type", client_type.to_owned()),
        ("x-rpc-device_id", device_id_36().to_owned()),
        ("Cookie", cookie),
    ];
    headers
}

/// Asks for a QR code to scan with the BBS app.
pub async fn create_qr(client: &Client) -> Result<QrLogin, AuthError> {
    let headers = qr_headers();
    let value = request(client, Method::POST, CREATE_QR, &headers, Some("{}")).await?;
    parse_qr_created(&value)
}

pub(super) fn parse_qr_created(value: &Value) -> Result<QrLogin, AuthError> {
    let data = data_of(value)?;
    let qr = QrLogin {
        url: text(data.get("url")),
        ticket: text(data.get("ticket")),
    };
    if qr.url.is_empty() || qr.ticket.is_empty() {
        return Err(AuthError::Request("no QR code in the reply".to_owned()));
    }
    Ok(qr)
}

/// Asks where the QR sign-in of `ticket` stands.
pub async fn query_qr(client: &Client, ticket: &str) -> Result<QrStatus, AuthError> {
    let headers = qr_headers();
    let body = json!({ "ticket": ticket }).to_string();
    let value = request(client, Method::POST, QUERY_QR, &headers, Some(&body)).await?;
    parse_qr_status(&value)
}

/// The QR sign-in endpoints belong to the HoYo container app, not the
/// passport API's mobile-app headers. They take a 53-character device id.
pub(super) fn qr_headers() -> Vec<(&'static str, String)> {
    vec![
        ("User-Agent", UA_HOYO.to_owned()),
        ("Accept", "application/json".to_owned()),
        ("x-rpc-app_id", QR_APP_ID.to_owned()),
        ("x-rpc-client_type", "3".to_owned()),
        ("x-rpc-device_id", device_id_53().to_owned()),
    ]
}

pub(super) fn parse_qr_status(value: &Value) -> Result<QrStatus, AuthError> {
    // The ticket's time ran out before the code was scanned.
    if value.get("retcode").and_then(Value::as_i64) == Some(-3501) {
        return Ok(QrStatus::Expired);
    }
    let data = data_of(value)?;
    match text(data.get("status")).as_str() {
        "Confirmed" => {
            let tokens = data
                .get("tokens")
                .and_then(Value::as_array)
                .ok_or_else(|| AuthError::Request("no tokens in the reply".to_owned()))?;
            let stoken = tokens
                .iter()
                .find(|token| integer(token.get("token_type")) == 1)
                .map(|token| text(token.get("token")))
                .unwrap_or_default();
            let user = data.get("user_info");
            let (mid, aid) = (
                text(user.and_then(|u| u.get("mid"))),
                text(user.and_then(|u| u.get("aid"))),
            );
            if stoken.is_empty() || mid.is_empty() || aid.is_empty() {
                return Err(AuthError::Request("an incomplete confirmation".to_owned()));
            }
            Ok(QrStatus::Confirmed {
                mid,
                aid,
                stoken,
                account_name: text(user.and_then(|u| u.get("account_name"))),
            })
        }
        "Scanned" => Ok(QrStatus::Scanned),
        "Expired" => Ok(QrStatus::Expired),
        _ => Ok(QrStatus::Waiting),
    }
}

/// Exchanges the account's stoken for a token of another type: an ltoken
/// (`2`) or a cookie token (`4`).
pub async fn exchange_token(
    client: &Client,
    mid: &str,
    stoken: &str,
    destination: u32,
) -> Result<String, AuthError> {
    let body = escaped(
        &json!({
            "dst_token_type": destination,
            "src_token": { "token_type": 1, "token": stoken },
            "mid": mid,
        })
        .to_string(),
    );
    let headers = passport_headers(Some(ds_body(SALT_PASSPORT, &body)));
    let value = request(client, Method::POST, EXCHANGE_TOKEN, &headers, Some(&body)).await?;
    let data = data_of(&value)?;
    let token = text(data.pointer("/token/token"));
    if token.is_empty() {
        return Err(AuthError::Request("no token in the reply".to_owned()));
    }
    Ok(token)
}

/// The account's nickname on the BBS.
pub async fn fetch_nickname(
    client: &Client,
    account: &HoyolabAccount,
) -> Result<String, AuthError> {
    let cookie = stoken_cookie(&account.mid, &account.aid, &account.stoken);
    let mut headers = bbs_headers(UA_MOBILE, "2", cookie);
    headers.push(("DS", ds(SALT_K2)));
    headers.push(("Referer", "https://bbs.mihoyo.com/".to_owned()));
    let url = format!("{USER_FULL_INFO}?uid={}", account.aid);
    let value = request(client, Method::GET, &url, &headers, None).await?;
    let data = data_of(&value)?;
    let nickname = text(data.pointer("/user_info/nickname"));
    if nickname.is_empty() {
        return Err(AuthError::Request("no nickname in the reply".to_owned()));
    }
    Ok(nickname)
}

/// The Genshin roles the account has, on the mainland servers the BBS serves.
pub async fn fetch_roles(
    client: &Client,
    account: &HoyolabAccount,
) -> Result<Vec<Role>, AuthError> {
    let cookie = stoken_cookie(&account.mid, &account.aid, &account.stoken);
    let mut headers = bbs_headers(UA_CN, "2", cookie);
    headers.push(("DS", ds(SALT_K2)));
    headers.push(("Referer", "https://app.mihoyo.com".to_owned()));
    let value = request(client, Method::GET, GAME_ROLES, &headers, None).await?;
    parse_roles(&value)
}

/// A `login_auth_ticket` for the role, which signs the mainland game in
/// without the login screen. The ticket is good for one start and is not kept.
#[cfg(windows)]
pub async fn create_auth_ticket(
    client: &Client,
    account: &HoyolabAccount,
    role: &HoyolabRole,
) -> Result<String, AuthError> {
    if role.region.starts_with("os_") {
        return Err(AuthError::Request(
            "the overseas game takes no ticket from this account".to_owned(),
        ));
    }
    let uid: i64 = role
        .game_uid
        .parse()
        .map_err(|_| AuthError::Request("the role's id is not a number".to_owned()))?;
    let body = json!({
        "game_biz": "hk4e_cn",
        "mid": account.mid,
        "stoken": account.stoken,
        "uid": uid,
    })
    .to_string();
    let headers = vec![
        ("User-Agent", UA_HOYO.to_owned()),
        ("Accept", "application/json".to_owned()),
        ("x-rpc-app_id", QR_APP_ID.to_owned()),
        ("x-rpc-client_type", "3".to_owned()),
        (
            "Cookie",
            format!(
                "ltmid_v2={};ltoken_v2={};ltuid_v2={}",
                account.mid, account.ltoken, account.aid
            ),
        ),
    ];
    let value = request(client, Method::POST, AUTH_TICKET, &headers, Some(&body)).await?;
    let ticket = text(data_of(&value)?.get("ticket"));
    if ticket.is_empty() {
        return Err(AuthError::Request("no ticket in the reply".to_owned()));
    }
    Ok(ticket)
}

pub(super) fn supported_region(region: &str) -> bool {
    matches!(region, "cn_gf01" | "cn_qd01")
}

pub(super) fn parse_roles(value: &Value) -> Result<Vec<Role>, AuthError> {
    let data = data_of(value)?;
    let mut roles = Vec::new();
    for item in data
        .get("list")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !text(item.get("game_biz")).eq_ignore_ascii_case("hk4e_cn") {
            continue;
        }
        let region = text(item.get("region"));
        let game_uid = text(item.get("game_uid"));
        if !supported_region(&region) || game_uid.is_empty() {
            continue;
        }
        roles.push(Role {
            game_uid,
            region,
            nickname: text(item.get("nickname")),
            level: integer(item.get("level")),
            region_name: text(item.get("region_name")),
            is_chosen: item
                .get("is_chosen")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            game_biz: text(item.get("game_biz")),
        });
    }
    Ok(roles)
}

/// Genshin's daily sign-in, asked with a cookie token.
pub struct Luna<'a> {
    client: &'a Client,
    mid: &'a str,
    aid: &'a str,
    cookie_token: &'a str,
}

impl<'a> Luna<'a> {
    pub fn new(client: &'a Client, mid: &'a str, aid: &'a str, cookie_token: &'a str) -> Self {
        Self {
            client,
            mid,
            aid,
            cookie_token,
        }
    }

    fn headers(&self, signed: bool) -> Vec<(&'static str, String)> {
        let cookie = cookie_token_cookie(self.mid, self.aid, self.cookie_token);
        let mut headers = bbs_headers(UA_CN, "5", cookie);
        headers.push(("x-rpc-signgame", "hk4e".to_owned()));
        if signed {
            headers.push(("DS", ds(SALT_LK2)));
        }
        headers
    }

    /// The role's sign-in state this month.
    pub async fn info(&self, role: &Role) -> Result<SignInfo, AuthError> {
        let url = format!(
            "{LUNA_INFO}?lang=zh-cn&act_id={LUNA_ACTIVITY_ID}&uid={}&region={}",
            role.game_uid, role.region
        );
        let value = request(self.client, Method::GET, &url, &self.headers(true), None).await?;
        parse_sign_info(&value)
    }

    /// The month's rewards, one per day.
    pub async fn rewards(&self) -> Result<Vec<SignReward>, AuthError> {
        let url = format!("{LUNA_HOME}?lang=zh-cn&act_id={LUNA_ACTIVITY_ID}");
        let value = request(self.client, Method::GET, &url, &self.headers(false), None).await?;
        parse_rewards(&value)
    }

    /// Signs the role in for today.
    pub async fn sign(&self, role: &Role) -> Result<SignInOutcome, AuthError> {
        let body = json!({
            "act_id": LUNA_ACTIVITY_ID,
            "region": role.region,
            "uid": role.game_uid,
        })
        .to_string();
        let value = request(
            self.client,
            Method::POST,
            LUNA_SIGN,
            &self.headers(true),
            Some(&body),
        )
        .await?;
        parse_sign_in(&value)
    }
}

pub(super) fn parse_sign_info(value: &Value) -> Result<SignInfo, AuthError> {
    let data = data_of(value)?;
    Ok(SignInfo {
        is_sign: data
            .get("is_sign")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        total_sign_day: integer(data.get("total_sign_day")),
        today: text(data.get("today")),
        sign_cnt_missed: integer(data.get("sign_cnt_missed")),
    })
}

pub(super) fn parse_rewards(value: &Value) -> Result<Vec<SignReward>, AuthError> {
    let data = data_of(value)?;
    let mut rewards = Vec::new();
    for award in data
        .get("awards")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = text(award.get("name"));
        if name.is_empty() {
            continue;
        }
        rewards.push(SignReward {
            name,
            count: integer(award.get("cnt")),
        });
    }
    Ok(rewards)
}

pub(super) fn parse_sign_in(value: &Value) -> Result<SignInOutcome, AuthError> {
    // Already signed today: not an error.
    if value.get("retcode").and_then(Value::as_i64) == Some(-5003) {
        return Ok(SignInOutcome::AlreadySigned);
    }
    let data = data_of(value)?;
    // The server wants a check only the BBS app can do.
    let risk = data
        .get("is_risk")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || integer(data.get("risk_code")) != 0
        || !text(data.get("gt")).is_empty();
    if risk {
        return Err(AuthError::RiskCheck);
    }
    Ok(SignInOutcome::Signed)
}
