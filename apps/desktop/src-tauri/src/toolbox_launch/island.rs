// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The settings the Island enhancements read while the game runs: one
//! structure in a named shared memory, rewritten as the page changes them.

use std::io;

use crate::toolbox_launch::settings::LaunchSettings;
use crate::win::process::{SharedMapping, foreground_pid};

const SHM_NAME: &str = "4F3E8543-40F7-4808-82DC-21E48A6037A7";
const SHM_SIZE: usize = 1024;

/// What the DLL reports back. `uid` is the account it sees; it is never read.
#[expect(dead_code, reason = "the DLL's layout; only `state` is read")]
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
struct IslandView {
    size: u32,
    state: u32,
    last_error: u32,
    uid: u32,
}

/// The layout UnlockerIsland reads, as Snap.Hutao.Remastered writes it.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct IslandEnvironment {
    view: IslandView,
    is_oversea: i32,
    provide_offsets: i32,
    enable_set_field_of_view: i32,
    field_of_view: f32,
    disable_player_perspective: i32,
    disable_fog: i32,
    enable_set_target_frame_rate: i32,
    target_frame_rate: i32,
    remove_open_team_progress: i32,
    hide_quest_banner: i32,
    disable_event_camera_move: i32,
    disable_show_damage_text: i32,
    using_touch_screen: i32,
    redirect_combine_entry: i32,
    resin_000106_allowed: i32,
    resin_000201_allowed: i32,
    resin_107009_allowed: i32,
    resin_107012_allowed: i32,
    resin_220007_allowed: i32,
    display_paimon: i32,
    debug_mode: i32,
    hide_player_info: i32,
    hide_grass: i32,
    gamepad_hot_switch_enabled: i32,
    enable_in_level_clock_page_speed_up: i32,
    combine_hotkey: i32,
    weak_map_check: i32,
    disable_player_dive_mosaic: i32,
    fast_skip_talk: i32,
    redirect_catherine: i32,
    legacy_paimon_menu: i32,
}

const _: () = assert!(size_of::<IslandEnvironment>() == 140);

fn on(value: bool) -> i32 {
    i32::from(value)
}

impl IslandEnvironment {
    pub fn new(settings: &LaunchSettings, is_oversea: bool) -> Self {
        let mut env = Self {
            is_oversea: on(is_oversea),
            using_touch_screen: on(settings.using_touch_screen),
            ..Self::default()
        };
        env.update(settings, 0);
        env
    }

    /// The current settings; `game_pid` of 0 skips the background frame rate,
    /// as there is no game to compare the window in front with.
    pub fn update(&mut self, settings: &LaunchSettings, game_pid: u32) {
        self.enable_set_field_of_view = on(settings.fov_enabled);
        self.field_of_view = settings.target_fov;
        self.disable_player_perspective = on(settings.disable_player_perspective);
        self.disable_player_dive_mosaic = on(settings.disable_player_dive_mosaic);
        self.disable_fog = on(settings.disable_fog);
        // The background frame rate applies while another window is in
        // front, and only with a rate the game takes.
        let foreground = if game_pid > 0 { foreground_pid() } else { 0 };
        let background = settings.fps_enabled
            && settings.background_fps_enabled
            && (1..=2000).contains(&settings.background_fps)
            && foreground != 0
            && foreground != game_pid;
        self.enable_set_target_frame_rate = on(settings.fps_enabled);
        self.target_frame_rate = if background {
            settings.background_fps
        } else {
            settings.target_fps
        };
        self.remove_open_team_progress = on(settings.remove_open_team_progress);
        self.hide_quest_banner = on(settings.hide_quest_banner);
        self.disable_event_camera_move = on(settings.disable_event_camera_move);
        self.disable_show_damage_text = on(settings.disable_show_damage_text);
        self.redirect_combine_entry = on(settings.redirect_combine_entry);
        self.gamepad_hot_switch_enabled = on(settings.gamepad_hot_switch_enabled);
        self.enable_in_level_clock_page_speed_up = on(settings.enable_in_level_clock_page_speed_up);
        self.combine_hotkey = settings.combine_menu_hotkey;
        self.weak_map_check = on(settings.weak_map_check);
        self.display_paimon = on(settings.display_paimon);
        self.debug_mode = on(settings.debug_mode);
        self.hide_player_info = on(settings.hide_player_info);
        self.hide_grass = on(settings.hide_grass);
        self.fast_skip_talk = on(settings.fast_skip_talk);
        self.redirect_catherine = on(settings.redirect_catherine);
        self.legacy_paimon_menu = on(settings.legacy_paimon_menu);
        self.resin_000106_allowed = on(settings.resin_original);
        self.resin_000201_allowed = on(settings.resin_primogem);
        self.resin_107009_allowed = on(settings.resin_fragile);
        self.resin_107012_allowed = on(settings.resin_transient);
        self.resin_220007_allowed = on(settings.resin_condensed);
    }
}

/// The shared memory holding an [`IslandEnvironment`], kept mapped until the
/// game exits.
pub struct IslandShared {
    mapping: SharedMapping,
}

impl IslandShared {
    pub fn create(settings: &LaunchSettings, is_oversea: bool) -> io::Result<Self> {
        let env = IslandEnvironment::new(settings, is_oversea);
        let mapping = SharedMapping::create(SHM_NAME, SHM_SIZE)?;
        mapping.write(&env);
        Ok(Self { mapping })
    }

    /// Writes `env`, updated to the settings as they are now, and tells the
    /// DLL's state.
    pub fn update(
        &self,
        env: &mut IslandEnvironment,
        settings: &LaunchSettings,
        game_pid: u32,
    ) -> u32 {
        env.update(settings, game_pid);
        self.mapping.write(env);
        self.state()
    }

    /// The DLL's state: 0 and 3 mean it did not initialize.
    fn state(&self) -> u32 {
        self.mapping.read::<IslandView>().state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_has_the_dll_layout_and_the_settings_values() {
        let mut settings = LaunchSettings::default();
        settings.island_enabled = true;
        settings.target_fov = 60.0;
        settings.target_fps = 120;
        settings.background_fps_enabled = true;
        settings.background_fps = 15;
        let env = IslandEnvironment::new(&settings, false);
        assert_eq!(env.is_oversea, 0);
        assert_eq!(env.enable_set_field_of_view, 1);
        assert_eq!(env.field_of_view, 60.0);
        assert_eq!(env.enable_set_target_frame_rate, 1);
        // Without a game pid the background rate is never chosen.
        assert_eq!(env.target_frame_rate, 120);
        assert_eq!(env.resin_000106_allowed, 1);
        settings.resin_condensed = false;
        let env = IslandEnvironment::new(&settings, true);
        assert_eq!((env.is_oversea, env.resin_220007_allowed), (1, 0));
    }
}
