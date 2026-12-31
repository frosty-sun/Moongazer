// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! CitlaliIsland's control block and JSON configuration.
//!
//! The named shared memory only carries status, the config revision and the
//! path of `island-config.json`. The host replaces that file atomically and
//! bumps the revision; the injected plugin reloads its values while running.

use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{Ordering, fence};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::toolbox_launch::settings::LaunchSettings;
use crate::win::process::{SharedMapping, foreground_pid};

const SHM_NAME: &str = "4F3E8543-40F7-4808-82DC-21E48A6037A7";
const SHM_SIZE: usize = 4096;
const CONFIG_PATH_CHARS: usize = 260;
const OFFSET_SLOTS: usize = 45;
pub const CONFIG_FILE: &str = "island-config.json";

/// The first fields of the mapping, used by the page for status.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
struct IslandView {
    size: u32,
    state: u32,
    last_error: u32,
    uid: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct FixedU16([u16; CONFIG_PATH_CHARS]);

impl Default for FixedU16 {
    fn default() -> Self {
        Self([0; CONFIG_PATH_CHARS])
    }
}

/// `contract::SharedHeader` in CitlaliIsland's `src/contract/SharedConfig.h`.
/// Its size and field offsets are checked by that DLL's `static_assert`s.
#[derive(Clone, Copy)]
#[repr(C)]
struct SharedHeader {
    bytes: u32,
    state: u32,
    last_error: u32,
    uid: u32,
    is_oversea: i32,
    provide_offsets: i32,
    config_revision: u32,
    reserved: u32,
    config_path: FixedU16,
    offsets: [u32; OFFSET_SLOTS],
}

impl Default for SharedHeader {
    fn default() -> Self {
        Self {
            bytes: size_of::<Self>() as u32,
            state: 0,
            last_error: 0,
            uid: 0,
            is_oversea: 0,
            provide_offsets: 0,
            config_revision: 0,
            reserved: 0,
            config_path: FixedU16::default(),
            offsets: [0; OFFSET_SLOTS],
        }
    }
}

const _: () = assert!(size_of::<SharedHeader>() == 732);
const _: () = assert!(size_of::<IslandView>() == 16);

fn write_config_path(destination: &mut FixedU16, path: &Path) {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .take(CONFIG_PATH_CHARS - 1)
        .collect();
    destination.0.fill(0);
    destination.0[..wide.len()].copy_from_slice(&wide);
}

/// Value names understood by CitlaliIsland 0.1.2's `ConfigFile.cpp`. The
/// fields keep the toolbox's existing names; only this protocol uses the
/// plugin's keys. Its `enable_custom_uid_text` and `artifact_lock_hotkey`
/// features are not shown in Moongazer yet and stay at their defaults.
pub fn config_values(settings: &LaunchSettings, game_pid: u32) -> Value {
    let foreground = if game_pid > 0 { foreground_pid() } else { 0 };
    let background = settings.fps_enabled
        && settings.background_fps_enabled
        && (1..=2000).contains(&settings.background_fps)
        && foreground != 0
        && foreground != game_pid;
    let mut values = serde_json::Map::new();
    let mut put = |key: &str, value: Value| {
        values.insert(key.to_owned(), value);
    };
    put("enable_enhancements", settings.island_enabled.into());
    put("fov_enabled", settings.fov_enabled.into());
    put("target_fov", settings.target_fov.into());
    put(
        "disable_player_perspective",
        settings.disable_player_perspective.into(),
    );
    put(
        "disable_player_dive_mosaic",
        settings.disable_player_dive_mosaic.into(),
    );
    put("disable_fog", settings.disable_fog.into());
    put("hide_grass", settings.hide_grass.into());
    put(
        "disable_show_damage_text",
        settings.disable_show_damage_text.into(),
    );
    put(
        "disable_event_camera_move",
        settings.disable_event_camera_move.into(),
    );
    put("fps_enabled", settings.fps_enabled.into());
    put(
        "target_fps",
        (if background {
            settings.background_fps
        } else {
            settings.target_fps
        })
        .into(),
    );
    put(
        "background_fps_enabled",
        settings.background_fps_enabled.into(),
    );
    put("background_fps", settings.background_fps.into());
    put(
        "remove_open_team_progress",
        settings.remove_open_team_progress.into(),
    );
    put("hide_quest_banner", settings.hide_quest_banner.into());
    put("display_paimon", settings.display_paimon.into());
    put("hide_player_info", settings.hide_player_info.into());
    put("fast_skip_talk", settings.fast_skip_talk.into());
    put(
        "enable_in_level_clock_page_speed_up",
        settings.enable_in_level_clock_page_speed_up.into(),
    );
    put(
        "gamepad_hot_switch_enabled",
        settings.gamepad_hot_switch_enabled.into(),
    );
    put(
        "redirect_combine_entry",
        settings.redirect_combine_entry.into(),
    );
    put("combine_menu_hotkey", settings.combine_menu_hotkey.into());
    put("artifact_lock_hotkey", 0.into());
    put("redirect_catherine", settings.redirect_catherine.into());
    put("weak_map_check", settings.weak_map_check.into());
    put("legacy_paimon_menu", settings.legacy_paimon_menu.into());
    put("debug_mode", settings.debug_mode.into());
    put("resin_original", settings.resin_original.into());
    put("resin_primogem", settings.resin_primogem.into());
    put("resin_fragile", settings.resin_fragile.into());
    put("resin_transient", settings.resin_transient.into());
    put("resin_condensed", settings.resin_condensed.into());
    put("using_touch_screen", settings.using_touch_screen.into());
    put("enable_custom_uid_text", false.into());
    put("custom_uid_text", "".into());
    put("autopickup_enabled", settings.autopickup_enabled.into());
    put("autopickup_star1", settings.autopickup_star1.into());
    put("autopickup_star2", settings.autopickup_star2.into());
    put("autopickup_star3", settings.autopickup_star3.into());
    put("autopickup_star4", settings.autopickup_star4.into());
    put("autopickup_artifact", settings.autopickup_artifact.into());
    put(
        "autopickup_collectible",
        settings.autopickup_collectible.into(),
    );
    put(
        "autopickup_preset",
        settings.autopickup_preset.clamp(1, 3).into(),
    );
    put(
        "autopickup_blacklist1",
        settings.autopickup_blacklist1.as_str().into(),
    );
    put(
        "autopickup_blacklist2",
        settings.autopickup_blacklist2.as_str().into(),
    );
    put(
        "autopickup_blacklist3",
        settings.autopickup_blacklist3.as_str().into(),
    );
    Value::Object(values)
}

/// The shared control block and the JSON file it points at, kept until the
/// game exits. `sync` only writes when the values differ.
pub struct IslandShared {
    mapping: SharedMapping,
    config_path: PathBuf,
    written: Option<String>,
}

// The mapping is a process-wide handle used only by IslandShared's owner.
unsafe impl Send for IslandShared {}

impl IslandShared {
    pub fn create(config_path: &Path, initial_values: &Value, is_oversea: bool) -> Result<Self> {
        let mapping = SharedMapping::create(SHM_NAME, SHM_SIZE)
            .context("creating CitlaliIsland's shared memory")?;
        let mut shared = Self {
            mapping,
            config_path: config_path.to_path_buf(),
            written: None,
        };
        let mut header = SharedHeader::default();
        header.is_oversea = i32::from(is_oversea);
        write_config_path(&mut header.config_path, config_path);
        // SAFETY: the mapping is 4096 writable bytes and SharedHeader is 732.
        unsafe { shared.mapping.as_mut::<SharedHeader>().write(header) };
        shared.sync(initial_values)?;
        Ok(shared)
    }

    /// Replaces the config atomically and bumps the revision, or does nothing
    /// when the values are unchanged. Called while the game is running too.
    pub fn sync(&mut self, values: &Value) -> Result<()> {
        let text = serde_json::to_string_pretty(&serde_json::json!({ "values": values }))?;
        if self.written.as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
        let temporary = self.config_path.with_extension("json.tmp");
        fs::write(&temporary, &text).with_context(|| format!("writing {}", temporary.display()))?;
        if self.config_path.exists() {
            fs::remove_file(&self.config_path)
                .with_context(|| format!("replacing {}", self.config_path.display()))?;
        }
        fs::rename(&temporary, &self.config_path)
            .with_context(|| format!("installing {}", self.config_path.display()))?;
        fence(Ordering::Release);
        // SAFETY: the mapping is owned by this object and at least SharedHeader.
        unsafe {
            let header = &mut *self.mapping.as_mut::<SharedHeader>();
            header.config_revision = header.config_revision.wrapping_add(1).max(1);
        }
        self.written = Some(text);
        Ok(())
    }

    /// The plugin's load state; 0 and 3 mean it did not initialize.
    pub fn state(&self) -> u32 {
        // SAFETY: the mapping remains valid and SharedHeader begins with the view.
        unsafe { (*self.mapping.as_ref::<IslandView>()).state }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_control_block_matches_the_plugins_layout() {
        assert_eq!(size_of::<SharedHeader>(), 732);
        let path = std::env::temp_dir().join("moongazer-island-config-test.json");
        let values = config_values(&LaunchSettings::default(), 0);
        let shared = IslandShared::create(&path, &values, true).unwrap();
        let header = unsafe { *shared.mapping.as_ref::<SharedHeader>() };
        assert_eq!(header.bytes, 732);
        assert_eq!(header.is_oversea, 1);
        assert_eq!(header.provide_offsets, 0);
        assert_eq!(header.config_revision, 1);
        let end = header
            .config_path
            .0
            .iter()
            .position(|unit| *unit == 0)
            .unwrap();
        assert_eq!(
            String::from_utf16(&header.config_path.0[..end]).unwrap(),
            path.to_string_lossy()
        );
        let text = fs::read_to_string(&path).unwrap();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed["values"]["autopickup_enabled"], false);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn values_follow_the_toolbox_settings_and_background_rate() {
        let settings = LaunchSettings {
            island_enabled: true,
            target_fov: 60.0,
            target_fps: 120,
            background_fps_enabled: true,
            background_fps: 15,
            disable_fog: true,
            autopickup_enabled: true,
            autopickup_preset: 2,
            autopickup_blacklist2: "item a item b".to_owned(),
            ..LaunchSettings::default()
        };
        let values = config_values(&settings, 0);
        assert_eq!(values["enable_enhancements"], true);
        assert_eq!(values["target_fov"], 60.0);
        assert_eq!(values["target_fps"], 120);
        assert_eq!(values["disable_fog"], true);
        assert_eq!(values["autopickup_enabled"], true);
        assert_eq!(values["autopickup_preset"], 2);
        assert_eq!(values["autopickup_blacklist2"], "item a item b");
    }
}
