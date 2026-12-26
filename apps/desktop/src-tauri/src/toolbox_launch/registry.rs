// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The game's saved automatic login, under HKCU. Signing in with the BBS
//! account (`login_auth_ticket`) makes the game overwrite it, so it is kept
//! for the game's run and put back when the game exits.

use winreg::RegKey;
use winreg::RegValue;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

/// The key and value holding the login of the `oversea` or the China client.
fn target(oversea: bool) -> (&'static str, &'static str) {
    if oversea {
        (
            "Software\\miHoYo\\Genshin Impact",
            "MIHOYOSDK_ADL_PROD_OVERSEA_h1158948810",
        )
    } else {
        (
            "Software\\miHoYo\\\u{539F}\u{795E}",
            "MIHOYOSDK_ADL_PROD_CN_h3123967166",
        )
    }
}

/// The saved login, when there is one. Its bytes are never logged.
pub fn snapshot(oversea: bool) -> Option<RegValue<'static>> {
    let (subkey, value) = target(oversea);
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(subkey, KEY_READ)
        .ok()?;
    key.get_raw_value(value).ok()
}

/// Puts the saved login back; whether it could.
pub fn restore(oversea: bool, saved: &RegValue<'_>) -> bool {
    let (subkey, value) = target(oversea);
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(subkey, KEY_SET_VALUE)
    else {
        return false;
    };
    key.set_raw_value(value, saved).is_ok()
}
