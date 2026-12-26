// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The toolbox's miHoYo BBS sign-in: a QR code scanned with the BBS app, or
//! a cookie pasted in; then the account's Genshin roles and the daily
//! sign-in. The account's tokens are kept in the database and stay there: the
//! page gets the account without them, and what the server said about the
//! sign-ins.

pub(crate) mod hoyolab;

use serde::Serialize;
use storage::{Db, HoyolabAccount, HoyolabRole, SigninRecord};
use tauri::State;

use crate::snapshots::Storage;

/// The HTTP client the BBS is asked with.
pub struct ToolboxAuth {
    client: reqwest::Client,
}

impl ToolboxAuth {
    pub fn new() -> reqwest::Result<Self> {
        Ok(Self {
            client: hoyolab::client()?,
        })
    }
}

/// Why a toolbox request failed, as the page gets it.
#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    /// The database could not be opened or written.
    Storage(String),
    /// The request failed, or the reply was not what the API promises.
    Request(String),
    /// The server refused the request, and said why (in its own words).
    Remote { message: String, retcode: i64 },
    /// The sign-in has expired: sign in again.
    LoginExpired,
    /// The sign-in asked for a check only the BBS app can do.
    RiskCheck,
    /// No account is saved.
    NotLoggedIn,
    /// No role is selected, or the selected one is gone.
    NoRole,
    /// The pasted cookie lacks the stoken, the account id or the mid.
    InvalidCookie,
}

impl Serialize for AuthError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        let kind = match self {
            Self::Storage(_) => "storage",
            Self::Request(_) => "request",
            Self::Remote { .. } => "remote",
            Self::LoginExpired => "loginExpired",
            Self::RiskCheck => "riskCheck",
            Self::NotLoggedIn => "notLoggedIn",
            Self::NoRole => "noRole",
            Self::InvalidCookie => "invalidCookie",
        };
        map.serialize_entry("kind", kind)?;
        match self {
            Self::Storage(message) | Self::Request(message) => {
                map.serialize_entry("message", message)?;
            }
            Self::Remote { message, retcode } => {
                map.serialize_entry("message", message)?;
                map.serialize_entry("retcode", retcode)?;
            }
            _ => {}
        }
        map.end()
    }
}

impl From<anyhow::Error> for AuthError {
    fn from(err: anyhow::Error) -> Self {
        Self::Storage(format!("{err:#}"))
    }
}

/// The saved account as the page gets it: no tokens.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccount {
    pub mid: String,
    pub nickname: String,
    pub roles: Vec<hoyolab::Role>,
    pub selected_uid: Option<String>,
    /// Unix milliseconds.
    pub logged_in_at: i64,
}

impl From<&HoyolabAccount> for SavedAccount {
    fn from(account: &HoyolabAccount) -> Self {
        Self {
            mid: account.mid.clone(),
            nickname: account.nickname.clone(),
            roles: account.roles.iter().map(hoyolab::Role::from).collect(),
            selected_uid: account.selected_uid.clone(),
            logged_in_at: account.logged_in_at,
        }
    }
}

impl From<&HoyolabRole> for hoyolab::Role {
    fn from(role: &HoyolabRole) -> Self {
        Self {
            game_uid: role.game_uid.clone(),
            region: role.region.clone(),
            nickname: role.nickname.clone(),
            level: role.level,
            region_name: role.region_name.clone(),
            is_chosen: role.is_chosen,
            game_biz: role.game_biz.clone(),
        }
    }
}

/// What the server last said about a role's sign-ins.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSignin {
    pub game_uid: String,
    /// The day that was signed; empty when the role had not signed that day.
    pub day: String,
    pub total_days: i64,
    /// Unix milliseconds.
    pub checked_at: i64,
}

impl From<SigninRecord> for SavedSignin {
    fn from(record: SigninRecord) -> Self {
        Self {
            game_uid: record.game_uid,
            day: record.day,
            total_days: record.total_days,
            checked_at: record.checked_at,
        }
    }
}

/// The saved account and its sign-in records; `None` and empty without one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub account: Option<SavedAccount>,
    pub signins: Vec<SavedSignin>,
}

/// A QR code to scan with the BBS app; `ticket` is asked about by
/// [`toolbox_qr_poll`].
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrStart {
    pub url: String,
    pub ticket: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QrState {
    Waiting,
    Scanned,
    Expired,
    Confirmed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPoll {
    pub status: QrState,
    /// The account, once confirmed.
    pub account: Option<SavedAccount>,
}

/// The role's sign-in state: before and after signing in, and the month's
/// rewards. `outcome` is `None` when nobody signed in just now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SigninOverview {
    pub outcome: Option<hoyolab::SignInOutcome>,
    pub info: hoyolab::SignInfo,
    pub rewards: Vec<hoyolab::SignReward>,
}

/// Runs `f` on the database.
pub(crate) fn with_db<T>(
    storage: &Storage,
    f: impl FnOnce(&mut Db) -> Result<T, AuthError>,
) -> Result<T, AuthError> {
    let mut guard = storage.lock();
    let db = guard
        .as_mut()
        .map_err(|err| AuthError::Storage(err.clone()))?;
    f(db)
}

/// The saved account; one is kept, the newest if a database holds more.
fn account(db: &mut Db) -> Result<Option<HoyolabAccount>, AuthError> {
    Ok(db.hoyolab_accounts()?.pop())
}

/// The account, or why there is none to work on.
pub(crate) fn signed_in(db: &mut Db) -> Result<(HoyolabAccount, HoyolabRole), AuthError> {
    let account = account(db)?.ok_or(AuthError::NotLoggedIn)?;
    let selected = account.selected_uid.as_deref();
    let role = account
        .roles
        .iter()
        .find(|role| Some(role.game_uid.as_str()) == selected || selected.is_none())
        .cloned()
        .ok_or(AuthError::NoRole)?;
    Ok((account, role))
}

fn status(db: &mut Db) -> Result<AuthStatus, AuthError> {
    let Some(account) = account(db)? else {
        return Ok(AuthStatus {
            account: None,
            signins: Vec::new(),
        });
    };
    let signins = db
        .hoyolab_signins(&account.mid)?
        .into_iter()
        .map(SavedSignin::from)
        .collect();
    Ok(AuthStatus {
        account: Some(SavedAccount::from(&account)),
        signins,
    })
}

/// Saves a signed-in account. A selection made before, for a role the
/// account still has, is kept.
fn save(db: &mut Db, account: &mut HoyolabAccount) -> Result<(), AuthError> {
    let before = db.hoyolab_account(&account.mid)?;
    if let Some(before) = before {
        // The earlier sign-in's tokens are replaced wholesale; only the
        // selection carries over.
        if let Some(selected) = before.selected_uid
            && account.roles.iter().any(|role| role.game_uid == selected)
        {
            account.selected_uid = Some(selected);
        }
        if account.nickname.is_empty() {
            account.nickname = before.nickname;
        }
    }
    account.selected_uid = account.selected_uid.clone().or_else(|| {
        account
            .roles
            .iter()
            .find(|role| role.is_chosen)
            .or(account.roles.first())
            .map(|role| role.game_uid.clone())
    });
    db.save_hoyolab_account(account)?;
    Ok(())
}

/// Signs the account in: its ltoken and cookie token are exchanged from the
/// stoken, then its nickname and roles are read.
async fn complete_login(
    client: &reqwest::Client,
    hoyolab::CookieParts { stoken, aid, mid }: hoyolab::CookieParts,
    fallback_nickname: String,
) -> Result<HoyolabAccount, AuthError> {
    let ltoken = hoyolab::exchange_token(client, &mid, &stoken, 2).await?;
    // Not every account gets one right away; it is exchanged when needed.
    let cookie_token = hoyolab::exchange_token(client, &mid, &stoken, 4)
        .await
        .unwrap_or_default();
    let mut account = HoyolabAccount {
        mid,
        aid,
        stoken,
        ltoken,
        cookie_token,
        nickname: fallback_nickname,
        roles: Vec::new(),
        selected_uid: None,
        logged_in_at: chrono::Utc::now().timestamp_millis(),
    };
    // The nickname is for the page only; without one the BBS name shows.
    if let Ok(nickname) = hoyolab::fetch_nickname(client, &account).await
        && !nickname.is_empty()
    {
        account.nickname = nickname;
    }
    if account.nickname.is_empty() {
        account.nickname = format!("miHoYo BBS {}", account.mid);
    }
    account.roles = hoyolab::fetch_roles(client, &account)
        .await?
        .into_iter()
        .map(|role| HoyolabRole {
            game_uid: role.game_uid,
            region: role.region,
            nickname: role.nickname,
            level: role.level,
            region_name: role.region_name,
            is_chosen: role.is_chosen,
            game_biz: role.game_biz,
        })
        .collect();
    Ok(account)
}

/// The saved account and its sign-in records; nothing is asked of the server.
#[tauri::command]
pub async fn toolbox_auth_status(storage: State<'_, Storage>) -> Result<AuthStatus, AuthError> {
    with_db(&storage, status)
}

/// Asks the BBS for a QR code to scan with its app.
#[tauri::command]
pub async fn toolbox_qr_start(auth: State<'_, ToolboxAuth>) -> Result<QrStart, AuthError> {
    let qr = hoyolab::create_qr(&auth.client).await?;
    Ok(QrStart {
        url: qr.url,
        ticket: qr.ticket,
    })
}

/// Asks where the QR sign-in stands; once confirmed, the account is signed
/// in and saved.
#[tauri::command]
pub async fn toolbox_qr_poll(
    auth: State<'_, ToolboxAuth>,
    storage: State<'_, Storage>,
    ticket: String,
) -> Result<QrPoll, AuthError> {
    let pending = |status: QrState| -> Result<QrPoll, AuthError> {
        Ok(QrPoll {
            status,
            account: None,
        })
    };
    let (parts, account_name) = match hoyolab::query_qr(&auth.client, &ticket).await? {
        hoyolab::QrStatus::Waiting => return pending(QrState::Waiting),
        hoyolab::QrStatus::Scanned => return pending(QrState::Scanned),
        hoyolab::QrStatus::Expired => return pending(QrState::Expired),
        hoyolab::QrStatus::Confirmed {
            mid,
            aid,
            stoken,
            account_name,
        } => (hoyolab::CookieParts { mid, aid, stoken }, account_name),
    };
    let mut account = complete_login(&auth.client, parts, account_name).await?;
    let (roles, saved) = with_db(&storage, |db| {
        save(db, &mut account)?;
        Ok((account.roles.len(), SavedAccount::from(&account)))
    })?;
    tracing::info!(roles, "miHoYo BBS account signed in by QR code");
    Ok(QrPoll {
        status: QrState::Confirmed,
        account: Some(saved),
    })
}

/// Signs in with a pasted BBS cookie, which needs the stoken, the account
/// id and the mid.
#[tauri::command]
pub async fn toolbox_login_cookie(
    auth: State<'_, ToolboxAuth>,
    storage: State<'_, Storage>,
    cookie: String,
) -> Result<AuthStatus, AuthError> {
    let parts = hoyolab::parse_cookie(&cookie).ok_or(AuthError::InvalidCookie)?;
    let mut account = complete_login(&auth.client, parts, String::new()).await?;
    with_db(&storage, |db| save(db, &mut account))?;
    tracing::info!(
        roles = account.roles.len(),
        "miHoYo BBS account signed in by cookie"
    );
    with_db(&storage, status)
}

/// Forgets the saved account and its sign-in records.
#[tauri::command]
pub async fn toolbox_logout(storage: State<'_, Storage>) -> Result<(), AuthError> {
    with_db(&storage, |db| {
        for account in db.hoyolab_accounts()? {
            db.delete_hoyolab_account(&account.mid)?;
        }
        Ok(())
    })?;
    tracing::info!("miHoYo BBS account forgotten");
    Ok(())
}

/// Chooses the role the sign-in is for, among the account's.
#[tauri::command]
pub async fn toolbox_select_role(
    storage: State<'_, Storage>,
    game_uid: String,
) -> Result<AuthStatus, AuthError> {
    with_db(&storage, |db| {
        let account = account(db)?.ok_or(AuthError::NotLoggedIn)?;
        if !account.roles.iter().any(|role| role.game_uid == game_uid) {
            return Err(AuthError::NoRole);
        }
        db.set_hoyolab_selected_uid(&account.mid, Some(&game_uid))?;
        status(db)
    })
}

/// A cookie token the sign-in goes with: the saved one, or one exchanged
/// from the stoken when there is none (and then saved).
async fn cookie_token(
    client: &reqwest::Client,
    storage: &Storage,
    account: &HoyolabAccount,
) -> Result<String, AuthError> {
    if !account.cookie_token.is_empty() {
        return Ok(account.cookie_token.clone());
    }
    refresh_cookie_token(client, storage, account).await
}

async fn refresh_cookie_token(
    client: &reqwest::Client,
    storage: &Storage,
    account: &HoyolabAccount,
) -> Result<String, AuthError> {
    let token = hoyolab::exchange_token(client, &account.mid, &account.stoken, 4).await?;
    let mut updated = account.clone();
    updated.cookie_token = token.clone();
    with_db(storage, |db| {
        db.save_hoyolab_account(&updated)
            .map_err(|error| AuthError::Storage(error.to_string()))
    })?;
    Ok(token)
}

/// The role's sign-in state, signing in first when `sign`. A cookie token
/// the server refuses is exchanged anew once, and the request repeated.
async fn overview(
    client: &reqwest::Client,
    storage: &Storage,
    account: &HoyolabAccount,
    role: &HoyolabRole,
    sign: bool,
) -> Result<SigninOverview, AuthError> {
    let role = hoyolab::Role::from(role);
    let mut token = cookie_token(client, storage, account).await?;
    let mut refused = false;
    let overview = loop {
        // In a block of its own: `luna` borrows `token`, which a refused
        // token replaces below.
        let result = {
            let luna = hoyolab::Luna::new(client, &account.mid, &account.aid, &token);
            let outcome = if sign {
                Some(luna.sign(&role).await)
            } else {
                None
            };
            let result = match outcome {
                Some(Err(err)) => Err(err),
                Some(Ok(outcome)) => luna.info(&role).await.map(|info| (Some(outcome), info)),
                None => luna.info(&role).await.map(|info| (None, info)),
            };
            match result {
                Ok((outcome, info)) => {
                    // The rewards are for the page only; without them it
                    // still shows the state.
                    let rewards = luna.rewards().await.unwrap_or_default();
                    Ok(SigninOverview {
                        outcome,
                        info,
                        rewards,
                    })
                }
                Err(err) => Err(err),
            }
        };
        match result {
            Err(AuthError::LoginExpired) if !refused => {
                refused = true;
                token = refresh_cookie_token(client, storage, account).await?;
            }
            Err(err) => return Err(err),
            Ok(overview) => break overview,
        }
    };
    // What the server said is kept, so the page can show it without asking.
    let record = SigninRecord {
        game_uid: role.game_uid,
        day: if overview.info.is_sign {
            overview.info.today.clone()
        } else {
            String::new()
        },
        total_days: overview.info.total_sign_day,
        checked_at: chrono::Utc::now().timestamp_millis(),
    };
    with_db(storage, |db| {
        db.save_hoyolab_signin(&account.mid, &record)
            .map_err(|error| AuthError::Storage(error.to_string()))
    })?;
    Ok(overview)
}

/// Signs the selected role in for today, then reads the state.
#[tauri::command]
pub async fn toolbox_signin(
    auth: State<'_, ToolboxAuth>,
    storage: State<'_, Storage>,
) -> Result<SigninOverview, AuthError> {
    let (account, role) = with_db(&storage, signed_in)?;
    let overview = overview(&auth.client, &storage, &account, &role, true).await?;
    tracing::info!(signed = overview.info.is_sign, "miHoYo BBS sign-in done");
    Ok(overview)
}

/// Reads the selected role's sign-in state from the server.
#[tauri::command]
pub async fn toolbox_refresh_signin_info(
    auth: State<'_, ToolboxAuth>,
    storage: State<'_, Storage>,
) -> Result<SigninOverview, AuthError> {
    let (account, role) = with_db(&storage, signed_in)?;
    overview(&auth.client, &storage, &account, &role, false).await
}

#[cfg(test)]
mod tests;
