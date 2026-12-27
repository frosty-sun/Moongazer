// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The BBS client's pure parts: the DS signature, the cookie and every
//! reply's parsing. Nothing here asks the server; whether the endpoints,
//! headers and salts are still the app's can only be tried by signing in.

use serde_json::{Value, json};

use super::hoyolab::*;
use super::*;

#[test]
fn md5_and_the_ds_check_match_known_vectors() {
    assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        ds_check("fakesalt", 1_700_000_000, "ab12cd", "", ""),
        "2d7f96ec1c699145ec6e675d962988ee"
    );
    assert_eq!(
        ds_check(
            "fakesalt",
            1_700_000_000,
            "ab12cd",
            "{\"dst_token_type\":2}",
            ""
        ),
        "cdcd465948db44deae54391d735ee0e5"
    );
    for value in [ds("fakesalt"), ds_body("fakesalt", "{}")] {
        let parts: Vec<&str> = value.split(',').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 32);
        assert!(parts[0].parse::<i64>().unwrap() > 1_700_000_000);
    }
}

#[test]
fn qr_login_uses_the_hoyo_container_headers() {
    let headers = qr_headers();
    let value = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(value("User-Agent"), Some("HYPContainer/1.1.4.133"));
    assert_eq!(value("x-rpc-app_id"), Some("ddxf5dufpuyo"));
    assert_eq!(value("x-rpc-client_type"), Some("3"));
    assert_eq!(value("x-rpc-device_id").map(str::len), Some(53));
}

#[test]
fn the_short_ds_signature_has_no_body_or_query_fields() {
    assert_eq!(
        md5_hex("salt=fakesalt&t=1700000000&r=ab12cd"),
        "dc48dfedfc559663f48949f026879363"
    );
    let value = ds("fakesalt");
    let parts: Vec<&str> = value.split(',').collect();
    assert_eq!(parts.len(), 3);
    let t = parts[0];
    let r = parts[1];
    assert_eq!(parts[2], md5_hex(&format!("salt=fakesalt&t={t}&r={r}")));
}

#[test]
fn random_parts_have_their_lengths_and_differ() {
    for len in [6, 32, 53] {
        let value = random_hex(len);
        assert_eq!(value.len(), len);
        assert!(
            value
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }
    assert_ne!(random_hex(6), random_hex(6));
    let id = uuid_shape(&random_hex(32));
    assert_eq!(id.len(), 36);
    assert_eq!(id.matches('-').count(), 4);
    assert_eq!(device_id_36(), device_id_36());
    assert_eq!(device_id_53().len(), 53);
    assert_eq!(lifecycle_id().len(), 36);
}

#[test]
fn a_body_is_escaped_as_the_app_signs_it() {
    assert_eq!(
        escaped(r#"{"k":"a<b>c&d=e'f"}"#),
        r#"{"k":"a\u003cb\u003ec\u0026d\u003de\u0027f"}"#
    );
}

#[test]
fn a_cookie_needs_the_stoken_the_account_id_and_the_mid() {
    let parts = parse_cookie("stuid=100000001; stoken=abc%3D; mid=fake-mid; ltoken_v2=x").unwrap();
    assert_eq!(
        (
            parts.stoken.as_str(),
            parts.aid.as_str(),
            parts.mid.as_str()
        ),
        ("abc%3D", "100000001", "fake-mid")
    );
    // The v2 names and either case work, and so do line breaks.
    let parts = parse_cookie("ltuid_v2=100000001\naccount_mid_v2=fake-mid\r\nS_Token=t").unwrap();
    assert_eq!(
        (parts.stoken.as_str(), parts.aid.as_str()),
        ("t", "100000001")
    );
    // The first value of a part wins.
    let parts = parse_cookie("stoken=first;stoken=second;stuid=1;mid=m").unwrap();
    assert_eq!(parts.stoken, "first");
    assert_eq!(parse_cookie("stuid=1; mid=m"), None);
    assert_eq!(parse_cookie(""), None);
    assert_eq!(parse_cookie("stuid=1; stoken=t; mid="), None);
}

fn role(region: &str, game_biz: &str, uid: &str) -> Value {
    json!({
        "game_biz": game_biz, "region": region, "game_uid": uid, "nickname": "Fake",
        "level": "42", "region_name": "Fake", "is_chosen": true,
    })
}

#[test]
fn roles_keep_genshin_on_the_mainland_servers_only() {
    let value = json!({ "retcode": 0, "data": { "list": [
        role("cn_gf01", "hk4e_cn", "100000001"),
        role("cn_qd01", "HK4E_CN", "100000002"),
        role("os_asia", "hk4e_cn", "100000003"),
        role("cn_gf01", "hk4e_global", "100000004"),
        role("cn_gf01", "hk4e_cn", ""),
    ] } });
    let roles = parse_roles(&value).unwrap();
    assert_eq!(roles.len(), 2);
    assert_eq!(roles[0].game_uid, "100000001");
    assert_eq!((roles[0].level, roles[0].is_chosen), (42, true));
    assert!(!roles[0].is_oversea());
    assert_eq!(
        parse_roles(&json!({ "retcode": 10001, "message": "x" })),
        Err(AuthError::LoginExpired)
    );
}

#[test]
fn the_qr_replies_are_told_apart() {
    let qr =
        parse_qr_created(&json!({ "retcode": 0, "data": { "url": "https://x", "ticket": "t" } }))
            .unwrap();
    assert_eq!((qr.url.as_str(), qr.ticket.as_str()), ("https://x", "t"));
    assert!(parse_qr_created(&json!({ "retcode": 0, "data": {} })).is_err());

    let status = |status: &str| {
        json!({ "retcode": 0, "data": { "status": status, "tokens": [{ "token_type": 1, "token": "st" }],
            "user_info": { "aid": "100000001", "mid": "fake-mid", "account_name": "Fake" } } })
    };
    assert!(matches!(
        parse_qr_status(&status("")).unwrap(),
        QrStatus::Waiting
    ));
    assert!(matches!(
        parse_qr_status(&status("Scanned")).unwrap(),
        QrStatus::Scanned
    ));
    assert!(matches!(
        parse_qr_status(&status("Expired")).unwrap(),
        QrStatus::Expired
    ));
    assert!(matches!(
        parse_qr_status(&json!({ "retcode": -3501 })).unwrap(),
        QrStatus::Expired
    ));
    let QrStatus::Confirmed {
        mid,
        aid,
        stoken,
        account_name,
    } = parse_qr_status(&status("Confirmed")).unwrap()
    else {
        panic!("expected a confirmation");
    };
    assert_eq!(
        (mid.as_str(), aid.as_str(), stoken.as_str()),
        ("fake-mid", "100000001", "st")
    );
    assert_eq!(account_name, "Fake");
    // Without the stoken the confirmation is incomplete.
    let mut missing = status("Confirmed");
    missing["data"]["tokens"] = json!([]);
    assert!(matches!(
        parse_qr_status(&missing),
        Err(AuthError::Request(_))
    ));
}

#[test]
fn the_sign_in_replies_are_read_with_their_errors() {
    let info = parse_sign_info(&json!({ "retcode": 0, "data": {
        "is_sign": true, "total_sign_day": "3", "today": "2026-12-26", "sign_cnt_missed": 1 } }))
    .unwrap();
    assert!(info.is_sign);
    assert_eq!(
        (
            info.total_sign_day,
            info.today.as_str(),
            info.sign_cnt_missed
        ),
        (3, "2026-12-26", 1)
    );

    let rewards = parse_rewards(&json!({ "retcode": 0, "data": { "awards": [
        { "name": "Mora", "cnt": 60000 }, { "cnt": 1 } ] } }))
    .unwrap();
    assert_eq!(rewards.len(), 1);
    assert_eq!(
        (rewards[0].name.as_str(), rewards[0].count),
        ("Mora", 60000)
    );

    assert_eq!(
        parse_sign_in(&json!({ "retcode": -5003, "message": "already" })).unwrap(),
        SignInOutcome::AlreadySigned
    );
    assert_eq!(
        parse_sign_in(&json!({ "retcode": 0, "data": { "risk_code": 0, "gt": "" } })).unwrap(),
        SignInOutcome::Signed
    );
    assert!(matches!(
        parse_sign_in(&json!({ "retcode": 0, "data": { "risk_code": 1 } })),
        Err(AuthError::RiskCheck)
    ));
    assert!(matches!(
        parse_sign_in(&json!({ "retcode": 0, "data": { "is_risk": true } })),
        Err(AuthError::RiskCheck)
    ));
    assert!(matches!(
        parse_sign_in(&json!({ "retcode": -100, "message": "expired" })),
        Err(AuthError::LoginExpired)
    ));
    assert_eq!(
        parse_sign_in(&json!({ "retcode": 1008, "message": "no" })),
        Err(AuthError::Remote {
            message: "no".to_owned(),
            retcode: 1008
        })
    );
}

#[test]
fn the_page_gets_errors_and_the_account_without_tokens() {
    let error = serde_json::to_value(AuthError::Remote {
        message: "no".to_owned(),
        retcode: 1008,
    })
    .unwrap();
    assert_eq!(
        error,
        json!({ "kind": "remote", "message": "no", "retcode": 1008 })
    );
    assert_eq!(
        serde_json::to_value(AuthError::NotLoggedIn).unwrap(),
        json!({ "kind": "notLoggedIn" })
    );

    let mut db = storage::Db::open_in_memory().unwrap();
    let account = HoyolabAccount {
        mid: "fake-mid".to_owned(),
        aid: "100000001".to_owned(),
        stoken: "fake-stoken".to_owned(),
        ltoken: "fake-ltoken".to_owned(),
        cookie_token: "fake-cookie-token".to_owned(),
        nickname: "Fake".to_owned(),
        roles: vec![],
        selected_uid: None,
        logged_in_at: 1000,
    };
    db.save_hoyolab_account(&account).unwrap();
    assert!(matches!(signed_in(&mut db), Err(AuthError::NoRole)));

    let role = HoyolabRole {
        game_uid: "100000001".to_owned(),
        region: "cn_gf01".to_owned(),
        nickname: "Fake".to_owned(),
        level: 1,
        region_name: "Fake".to_owned(),
        is_chosen: false,
        game_biz: "hk4e_cn".to_owned(),
    };
    let mut with_role = account.clone();
    with_role.roles = vec![role.clone()];
    db.save_hoyolab_account(&with_role).unwrap();
    let (found, selected) = signed_in(&mut db).unwrap();
    assert_eq!(found.mid, "fake-mid");
    assert_eq!(selected.game_uid, "100000001");

    let text = serde_json::to_string(&status(&mut db).unwrap()).unwrap();
    assert!(text.contains("\"roles\":[") && !text.contains("token"));

    let mut fresh = account.clone();
    fresh.roles = vec![role];
    fresh.nickname = String::new();
    save(&mut db, &mut fresh).unwrap();
    let saved = db.hoyolab_account("fake-mid").unwrap().unwrap();
    assert_eq!(saved.selected_uid.as_deref(), Some("100000001"));
    assert_eq!(saved.nickname, "Fake");
}
