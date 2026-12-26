// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! What the launch page saves: the game's path, the programs started with
//! the game, and every launch setting, as one JSON setting in the database.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::snapshots::Storage;

pub const KEY: &str = "toolbox-launch";

/// A program started some seconds after the game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DelayedProgram {
    pub name: String,
    pub path: String,
    pub delay_seconds: u32,
}

/// Every setting of the launch page, as the toolbox's panel has them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchSettings {
    /// The server scheme to start; empty keeps whatever config.ini says.
    pub scheme: String,
    /// Sign the game in with the saved miHoYo BBS account.
    pub use_hoyolab_account: bool,
    pub bettergi_enabled: bool,
    /// Empty starts BetterGI through `bettergi://start`.
    pub bettergi_path: String,
    pub autopickup_enabled: bool,
    pub autopickup_star1: bool,
    pub autopickup_star2: bool,
    pub autopickup_star3: bool,
    pub autopickup_star4: bool,
    pub autopickup_artifact: bool,
    pub autopickup_collectible: bool,
    /// 1, 2 or 3.
    pub autopickup_preset: i32,
    pub autopickup_blacklist1: String,
    pub autopickup_blacklist2: String,
    pub autopickup_blacklist3: String,
    pub skill_cd_enabled: bool,
    pub skill_cd_skill: bool,
    pub skill_cd_burst: bool,
    pub skill_cd_charge: bool,
    pub skill_cd_energy: bool,
    pub skill_cd_always_icon: bool,

    pub fullscreen: bool,
    pub borderless: bool,
    pub exclusive: bool,
    pub width_enabled: bool,
    pub screen_width: i32,
    pub height_enabled: bool,
    pub screen_height: i32,
    pub monitor_enabled: bool,
    pub monitor: i32,
    pub platform_enabled: bool,
    /// `PC` or `ANDROID`; anything else starts as `PC`.
    pub platform_type: String,
    pub using_touch_screen: bool,

    pub island_enabled: bool,
    pub fov_enabled: bool,
    pub target_fov: f32,
    pub disable_player_perspective: bool,
    pub disable_player_dive_mosaic: bool,
    pub disable_fog: bool,
    pub fps_enabled: bool,
    pub target_fps: i32,
    pub background_fps_enabled: bool,
    pub background_fps: i32,
    pub remove_open_team_progress: bool,
    pub enable_in_level_clock_page_speed_up: bool,
    pub hide_quest_banner: bool,
    pub disable_event_camera_move: bool,
    pub disable_show_damage_text: bool,
    pub gamepad_hot_switch_enabled: bool,
    pub redirect_combine_entry: bool,
    pub combine_menu_hotkey: i32,
    pub weak_map_check: bool,
    pub display_paimon: bool,
    pub debug_mode: bool,
    pub hide_player_info: bool,
    pub hide_grass: bool,
    pub fast_skip_talk: bool,
    pub redirect_catherine: bool,
    pub legacy_paimon_menu: bool,
    pub resin_original: bool,
    pub resin_primogem: bool,
    pub resin_fragile: bool,
    pub resin_transient: bool,
    pub resin_condensed: bool,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            scheme: String::new(),
            use_hoyolab_account: false,
            bettergi_enabled: false,
            bettergi_path: String::new(),
            autopickup_enabled: false,
            autopickup_star1: true,
            autopickup_star2: true,
            autopickup_star3: true,
            autopickup_star4: true,
            autopickup_artifact: true,
            autopickup_collectible: true,
            autopickup_preset: 1,
            autopickup_blacklist1: String::new(),
            autopickup_blacklist2: String::new(),
            autopickup_blacklist3: String::new(),
            skill_cd_enabled: false,
            skill_cd_skill: true,
            skill_cd_burst: true,
            skill_cd_charge: true,
            skill_cd_energy: true,
            skill_cd_always_icon: false,
            fullscreen: true,
            borderless: false,
            exclusive: false,
            width_enabled: true,
            screen_width: 1920,
            height_enabled: true,
            screen_height: 1080,
            monitor_enabled: true,
            monitor: 1,
            platform_enabled: false,
            platform_type: "PC".to_owned(),
            using_touch_screen: false,
            island_enabled: false,
            fov_enabled: true,
            target_fov: 45.0,
            disable_player_perspective: true,
            disable_player_dive_mosaic: false,
            disable_fog: false,
            fps_enabled: true,
            target_fps: 60,
            background_fps_enabled: false,
            background_fps: 3,
            remove_open_team_progress: false,
            enable_in_level_clock_page_speed_up: false,
            hide_quest_banner: false,
            disable_event_camera_move: false,
            disable_show_damage_text: false,
            gamepad_hot_switch_enabled: false,
            redirect_combine_entry: false,
            combine_menu_hotkey: 0,
            weak_map_check: false,
            display_paimon: false,
            debug_mode: false,
            hide_player_info: false,
            hide_grass: false,
            fast_skip_talk: false,
            redirect_catherine: false,
            legacy_paimon_menu: false,
            resin_original: true,
            resin_primogem: true,
            resin_fragile: true,
            resin_transient: true,
            resin_condensed: true,
        }
    }
}

impl LaunchSettings {
    /// The platform the game is told it runs on.
    pub fn platform(&self) -> &str {
        if self.platform_type.eq_ignore_ascii_case("ANDROID") {
            "ANDROID"
        } else {
            "PC"
        }
    }

    /// Whether the game has to be started through the FullTrust helper:
    /// something is to be loaded into it.
    pub fn injects(&self) -> bool {
        self.island_enabled || self.autopickup_enabled || self.skill_cd_enabled
    }

    /// Puts every setting within the range the game and the plugins take,
    /// so a value the page mangled cannot reach the command line.
    pub fn sanitize(&mut self) {
        self.scheme = self.scheme.trim().to_owned();
        self.autopickup_preset = self.autopickup_preset.clamp(1, 3);
        self.screen_width = self.screen_width.clamp(320, 16_384);
        self.screen_height = self.screen_height.clamp(200, 16_384);
        self.monitor = self.monitor.clamp(1, 64);
        self.target_fov = if self.target_fov.is_finite() {
            self.target_fov.clamp(1.0, 179.0)
        } else {
            Self::default().target_fov
        };
        self.target_fps = self.target_fps.clamp(1, 2000);
        self.background_fps = self.background_fps.clamp(1, 2000);
        self.combine_menu_hotkey = self.combine_menu_hotkey.clamp(0, 255);
    }
}

/// All the launch page saves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchConfig {
    /// The game's exe; empty until found or picked.
    pub game_path: PathBuf,
    pub advanced_start_enabled: bool,
    pub advanced_start_program: String,
    pub delayed_on_game_launch: bool,
    pub delayed_programs: Vec<DelayedProgram>,
    pub launch: LaunchSettings,
}

/// Why the settings could not be read or written.
#[derive(Debug)]
pub enum SettingsError {
    Storage(String),
    Corrupt,
}

impl LaunchConfig {
    /// The saved settings, or the defaults when none are saved.
    pub fn load(storage: &Storage) -> Result<Self, SettingsError> {
        let Some(json) = storage
            .read_setting(KEY)
            .map_err(|err| SettingsError::Storage(format!("{err:?}")))?
        else {
            return Ok(Self::default());
        };
        serde_json::from_str(&json).map_err(|_| SettingsError::Corrupt)
    }

    /// Saves the settings; a corrupt saved value is replaced.
    pub fn save(&self, storage: &Storage) -> Result<(), SettingsError> {
        let json = serde_json::to_string(self).map_err(|_| SettingsError::Corrupt)?;
        storage
            .set_setting(KEY, &json)
            .map_err(|err| SettingsError::Storage(format!("{err:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_toolbox_panel_defaults_and_survive_a_round_trip() {
        let settings = LaunchSettings::default();
        assert!(settings.fullscreen && !settings.island_enabled);
        assert_eq!((settings.target_fov, settings.target_fps), (45.0, 60));
        assert!(settings.resin_condensed && settings.autopickup_star4);
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<LaunchSettings>(&json).unwrap(),
            settings
        );
        // A setting missing from an older saved value is the default.
        let partial = r#"{"scheme":"cn-bilibili","targetFps":120}"#;
        let restored: LaunchSettings = serde_json::from_str(partial).unwrap();
        assert_eq!(restored.scheme, "cn-bilibili");
        assert_eq!(restored.target_fps, 120);
        assert_eq!(restored.target_fov, 45.0);
    }

    #[test]
    fn sanitize_keeps_values_the_game_accepts() {
        let mut settings = LaunchSettings {
            platform_type: "android".to_owned(),
            target_fov: f32::NAN,
            target_fps: 0,
            autopickup_preset: 9,
            scheme: " cn-official ".to_owned(),
            ..LaunchSettings::default()
        };
        settings.sanitize();
        assert_eq!(settings.platform(), "ANDROID");
        assert_eq!(settings.target_fov, 45.0);
        assert_eq!(settings.target_fps, 1);
        assert_eq!(settings.autopickup_preset, 3);
        assert_eq!(settings.scheme, "cn-official");
        assert!(!settings.injects());
        settings.island_enabled = true;
        assert!(settings.injects());
    }

    #[test]
    fn settings_are_saved_as_one_setting_and_corrupt_values_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(dir.path().into());
        assert_eq!(
            LaunchConfig::load(&storage).unwrap(),
            LaunchConfig::default()
        );
        let config = LaunchConfig {
            game_path: PathBuf::from(r"D:\Games\YuanShen.exe"),
            delayed_programs: vec![DelayedProgram {
                name: "Music".to_owned(),
                path: "music.exe".to_owned(),
                delay_seconds: 5,
            }],
            launch: LaunchSettings {
                scheme: "cn-bilibili".to_owned(),
                ..LaunchSettings::default()
            },
            ..LaunchConfig::default()
        };
        config.save(&storage).unwrap();
        assert_eq!(LaunchConfig::load(&storage).unwrap(), config);
        storage.set_setting(KEY, "{").unwrap();
        assert!(matches!(
            LaunchConfig::load(&storage),
            Err(SettingsError::Corrupt)
        ));
        config.save(&storage).unwrap();
        assert_eq!(LaunchConfig::load(&storage).unwrap(), config);
    }
}
