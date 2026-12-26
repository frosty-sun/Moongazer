// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The game's folder: the server schemes, `config.ini`, the installed
//! version, the Unity command line, and the config files the plugins read.
//! Pure file work; nothing here starts anything.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

use super::settings::LaunchSettings;

pub const CONFIG_FILE: &str = "config.ini";
pub const CHINESE_EXE: &str = "YuanShen.exe";
pub const OVERSEAS_EXE: &str = "GenshinImpact.exe";
const SCRIPT_VERSION_REL: &str = "Persistent\\ScriptVersion";

/// The versions the plugin configs name; the plugins themselves read only
/// the `Value` lines.
pub const AUTOPICKUP_VERSION: &str = "1.0.0";
pub const DISPLAY_CD_VERSION: &str = "1.1.8";
const PLUGIN_GAME_VERSION: &str = "7.3";

/// A server scheme: the channel the game is started on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub id: &'static str,
    pub label: &'static str,
    pub is_oversea: bool,
    pub channel: i32,
    pub sub_channel: i32,
    pub launcher_id: &'static str,
    pub game_id: &'static str,
}

impl Scheme {
    /// Whether this is the Bilibili channel, which needs the channel SDK.
    pub fn is_bilibili(&self) -> bool {
        !self.is_oversea && self.channel == 14
    }
}

/// The schemes the toolbox offers.
pub const SCHEMES: &[Scheme] = &[
    Scheme {
        id: "cn-official",
        label: "China / official",
        is_oversea: false,
        channel: 1,
        sub_channel: 1,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-default",
        label: "China / official (default channel)",
        is_oversea: false,
        channel: 1,
        sub_channel: 0,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-no-taptap",
        label: "China / official (no TapTap)",
        is_oversea: false,
        channel: 1,
        sub_channel: 2,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-bilibili",
        label: "China / Bilibili",
        is_oversea: false,
        channel: 14,
        sub_channel: 0,
        launcher_id: "umfgRO5gh5",
        game_id: "T2S0Gz4Dr2",
    },
    Scheme {
        id: "os-default",
        label: "Overseas / official (default channel)",
        is_oversea: true,
        channel: 1,
        sub_channel: 0,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-official",
        label: "Overseas / official",
        is_oversea: true,
        channel: 1,
        sub_channel: 1,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-epic",
        label: "Overseas / Epic",
        is_oversea: true,
        channel: 1,
        sub_channel: 3,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-google",
        label: "Overseas / Google",
        is_oversea: true,
        channel: 1,
        sub_channel: 6,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
];

pub fn scheme_by_id(id: &str) -> Option<&'static Scheme> {
    SCHEMES.iter().find(|scheme| scheme.id == id)
}

/// The exe of `scheme`'s client in `game_dir`.
pub fn exe_for_dir(game_dir: &Path, oversea: bool) -> PathBuf {
    game_dir.join(if oversea { OVERSEAS_EXE } else { CHINESE_EXE })
}

/// The exe of `scheme`'s client next to `game_exe`, when both clients are
/// installed there.
pub fn exe_for_scheme(game_exe: &Path, scheme: &Scheme) -> Option<PathBuf> {
    let candidate = exe_for_dir(game_exe.parent()?, scheme.is_oversea);
    candidate.is_file().then_some(candidate)
}

/// The game's `config.ini` keys, lowercased, of every section.
pub fn read_ini(path: &Path) -> Result<HashMap<String, String>, io::Error> {
    let text = fs::read_to_string(path)?;
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['[', '#', ';']) {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    Ok(map)
}

/// Writes the scheme's `channel` and `sub_channel` into the game's
/// `config.ini`, keeping every other line as it is.
pub fn apply_scheme_config(game_dir: &Path, scheme: &Scheme) -> anyhow::Result<()> {
    let path = game_dir.join(CONFIG_FILE);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + 16);
    for line in text.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let replaced = trimmed.split_once('=').and_then(|(key, value)| {
            let wanted = if key.trim().eq_ignore_ascii_case("channel") {
                Some(scheme.channel.to_string())
            } else if key.trim().eq_ignore_ascii_case("sub_channel") {
                Some(scheme.sub_channel.to_string())
            } else {
                None
            }?;
            (value.trim() != wanted).then(|| format!("{}{}={}", &line[..indent], key, wanted))
        });
        out.push_str(replaced.as_deref().unwrap_or(line));
        out.push_str(newline);
    }
    fs::write(&path, out).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

fn normalize_version(text: &str) -> String {
    let mut parts: Vec<u32> = text
        .trim()
        .split('.')
        .map(|part| part.trim().parse().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3])
}

/// What the game's folder says about the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameInfo {
    pub exe_path: PathBuf,
    pub game_dir: PathBuf,
    pub is_oversea: bool,
    pub channel: i32,
    pub sub_channel: i32,
    pub config_version: Option<String>,
    pub script_version: Option<String>,
    /// `None` when the two versions disagree: a game mid-update.
    pub installed_version: Option<String>,
}

impl GameInfo {
    pub fn read(exe_path: &Path) -> anyhow::Result<Self> {
        if !exe_path.is_file() {
            bail!("the game's exe is not at {}", exe_path.display());
        }
        let game_dir = exe_path
            .parent()
            .context("the game's path has no folder")?
            .to_path_buf();
        let name = exe_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_uppercase();
        let is_oversea = match name.as_str() {
            "YUANSHEN.EXE" => false,
            "GENSHINIMPACT.EXE" => true,
            _ => bail!("not a Genshin exe: {name}"),
        };
        let ini = read_ini(&game_dir.join(CONFIG_FILE)).unwrap_or_default();
        let channel = ini
            .get("channel")
            .and_then(|value| value.parse().ok())
            .unwrap_or(1);
        let sub_channel = ini
            .get("sub_channel")
            .and_then(|value| value.parse().ok())
            .unwrap_or(1);
        let config_version = ini
            .get("game_version")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let data = if is_oversea {
            "GenshinImpact_Data"
        } else {
            "YuanShen_Data"
        };
        let script_version = fs::read_to_string(game_dir.join(data).join(SCRIPT_VERSION_REL))
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|value| !value.is_empty());
        let installed_version = match (&config_version, &script_version) {
            (Some(a), Some(b)) if normalize_version(a) != normalize_version(b) => None,
            (Some(a), _) => Some(a.clone()),
            (_, Some(b)) => Some(b.clone()),
            _ => None,
        };
        Ok(Self {
            exe_path: exe_path.to_path_buf(),
            game_dir,
            is_oversea,
            channel,
            sub_channel,
            config_version,
            script_version,
            installed_version,
        })
    }

    /// `channel` and `sub_channel` as the page shows them.
    pub fn channel_label(&self) -> String {
        format!(
            "channel {} / sub_channel {}",
            self.channel, self.sub_channel
        )
    }
}

/// Finds the game through Unity's `output_log.txt`, which names the folder
/// the game last ran from.
pub fn auto_locate_game() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let local_low = PathBuf::from(appdata)
        .parent()?
        .join("LocalLow")
        .join("miHoYo");
    let mut candidates = [
        local_low.join("Genshin Impact").join("output_log.txt"),
        local_low.join("\u{539F}\u{795E}").join("output_log.txt"),
    ];
    candidates.iter_mut().find_map(|log| {
        let content = fs::read_to_string(log).ok()?;
        data_path_in_log(&content)
    })
}

/// The game folder Unity's log names: a path from a drive root to a
/// `<client>_Data` folder, on one line.
fn data_path_in_log(log: &str) -> Option<PathBuf> {
    let bytes = log.as_bytes();
    for (name, exe) in [(OVERSEAS_EXE, "GenshinImpact"), (CHINESE_EXE, "YuanShen")] {
        let mut from = 0;
        while let Some(at) = find_ignore_case(bytes, from, &format!("{exe}_Data")) {
            let line_start = bytes[..at]
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |position| position + 1);
            if let Some(root) = drive_root(bytes, line_start, at) {
                let folder = String::from_utf8_lossy(&bytes[root..at])
                    .trim()
                    .replace('/', "\\");
                let path = PathBuf::from(format!("{folder}\\{exe}"));
                if path.is_file() {
                    return Some(path);
                }
            }
            from = at + 1;
        }
    }
    None
}

fn find_ignore_case(haystack: &[u8], from: usize, needle: &str) -> Option<usize> {
    let needle = needle.as_bytes();
    if needle.is_empty() || from >= haystack.len() {
        return None;
    }
    (from..=haystack.len().saturating_sub(needle.len()))
        .find(|&at| haystack[at..at + needle.len()].eq_ignore_ascii_case(needle))
}

/// The first `X:\` or `X:/` in `bytes[from..to]`.
fn drive_root(bytes: &[u8], from: usize, to: usize) -> Option<usize> {
    (from..to.saturating_sub(2)).find(|&i| {
        bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && matches!(bytes[i + 2], b'\\' | b'/')
    })
}

/// The Unity command line, in the order the official launcher passes it.
pub fn build_command_line(settings: &LaunchSettings, auth_ticket: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if settings.borderless {
        parts.push("-popupwindow".to_owned());
    }
    if settings.exclusive {
        parts.extend(["-window-mode".to_owned(), "exclusive".to_owned()]);
    }
    parts.push("-screen-fullscreen".to_owned());
    parts.push(if settings.fullscreen { "1" } else { "0" }.to_owned());
    if settings.width_enabled {
        parts.extend([
            "-screen-width".to_owned(),
            settings.screen_width.to_string(),
        ]);
    }
    if settings.height_enabled {
        parts.extend([
            "-screen-height".to_owned(),
            settings.screen_height.to_string(),
        ]);
    }
    if settings.monitor_enabled {
        parts.extend(["-monitor".to_owned(), settings.monitor.to_string()]);
    }
    if settings.platform_enabled {
        parts.extend(["-platform_type".to_owned(), settings.platform().to_owned()]);
    }
    if let Some(ticket) = auth_ticket.filter(|ticket| !ticket.is_empty()) {
        parts.push(format!("login_auth_ticket={ticket}"));
    }
    parts.join(" ")
}

/// Keeps the config the launcher wrote before the first switch, so the user
/// can put it back.
pub fn backup_config(data_dir: &Path, info: &GameInfo) {
    let source = info.game_dir.join(CONFIG_FILE);
    if !source.is_file() {
        return;
    }
    let cache = data_dir.join("ServerCache");
    let _ = fs::create_dir_all(&cache);
    let name = if info.is_oversea {
        "config_oversea.ini"
    } else {
        "config_cn.ini"
    };
    let _ = fs::copy(source, cache.join(name));
}

/// One line of the page's blacklist text: no line breaks, trimmed.
fn clean_line(text: &str) -> String {
    text.chars()
        .map(|ch| if matches!(ch, '\r' | '\n') { ' ' } else { ch })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

/// Writes a text file through a temporary file, so a plugin rereading it
/// never sees half of it.
pub fn write_text_atomic(path: &Path, content: &str) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let tmp = path.with_extension("ini.tmp");
    let _ = fs::remove_file(&tmp);
    fs::write(&tmp, content).with_context(|| format!("writing {}", tmp.display()))?;
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error).with_context(|| format!("replacing {}", path.display()));
    }
    Ok(())
}

/// The Autopickup plugin's config (it reads `config.ini` and
/// `Autopickup.ini` alike) from the page's settings.
pub fn write_autopickup_config(dir: &Path, settings: &LaunchSettings) -> anyhow::Result<()> {
    let preset = settings.autopickup_preset.clamp(1, 3);
    let content = format!(
        "[General]\n\
         Name = Autopickup\n\
         Description = \u{81EA}\u{52A8}\u{62FE}\u{53D6}\u{540D}\u{5355}\u{4E2D}\u{7684}\u{7269}\u{54C1}\n\
         Developer = \u{82B1}\u{751F}\n\
         File = Autopickup.dll\n\
         Version = {version}\n\
         GameVersion = {game_version}\n\
         \n\
         [Option_1]\n\
         Name = \u{603B}\u{5F00}\u{5173}\n\
         Type = Bool\n\
         Value = {master}\n\
         \n\
         [Option_2]\n\
         Name = 1\u{661F}\u{6389}\u{843D}\u{7269}\n\
         Type = Bool\n\
         Value = {star1}\n\
         \n\
         [Option_3]\n\
         Name = 2\u{661F}\u{6389}\u{843D}\u{7269}\n\
         Type = Bool\n\
         Value = {star2}\n\
         \n\
         [Option_4]\n\
         Name = 3\u{661F}\u{6389}\u{843D}\u{7269}\n\
         Type = Bool\n\
         Value = {star3}\n\
         \n\
         [Option_5]\n\
         Name = 4\u{661F}\u{6389}\u{843D}\u{7269}\n\
         Type = Bool\n\
         Value = {star4}\n\
         \n\
         [Option_6]\n\
         Name = \u{5723}\u{9057}\u{7269}\n\
         Type = Bool\n\
         Value = {artifact}\n\
         \n\
         [Option_7]\n\
         Name = \u{9ED1}\u{540D}\u{5355}\u{9884}\u{8BBE}(1/2/3)\n\
         Type = Int\n\
         Value = {preset}\n\
         \n\
         [Option_8]\n\
         Name = \u{91C7}\u{96C6}\u{7269}\u{54C1}\n\
         Type = Bool\n\
         Value = {collectible}\n\
         \n\
         PresetNames1 = {preset1}\n\
         PresetNames2 = {preset2}\n\
         PresetNames3 = {preset3}\n",
        version = AUTOPICKUP_VERSION,
        game_version = PLUGIN_GAME_VERSION,
        master = flag(settings.autopickup_enabled),
        star1 = flag(settings.autopickup_star1),
        star2 = flag(settings.autopickup_star2),
        star3 = flag(settings.autopickup_star3),
        star4 = flag(settings.autopickup_star4),
        artifact = flag(settings.autopickup_artifact),
        collectible = flag(settings.autopickup_collectible),
        preset = preset,
        preset1 = clean_line(&settings.autopickup_blacklist1),
        preset2 = clean_line(&settings.autopickup_blacklist2),
        preset3 = clean_line(&settings.autopickup_blacklist3),
    );
    write_text_atomic(&dir.join(CONFIG_FILE), &content)?;
    write_text_atomic(&dir.join("Autopickup.ini"), &content)?;
    Ok(())
}

/// The "show the party's skill cooldowns" plugin's config.
pub fn write_display_cd_config(dir: &Path, settings: &LaunchSettings) -> anyhow::Result<()> {
    let content = format!(
        "[General]\n\
         Name = \u{663E}\u{793A}\u{5168}\u{961F}\u{6280}\u{80FD}CD\n\
         Description = \u{53EF}\u{663E}\u{793A}\u{524D}\u{540E}\u{53F0}\u{89D2}\u{8272}\u{6280}\u{80FD}\u{7684}\u{5269}\u{4F59}\u{51B7}\u{5374}\u{65F6}\u{95F4}\u{548C}\u{5145}\u{80FD}\u{8FDB}\u{5EA6}\n\
         Developer = \u{98CE}\u{95F4}\u{5343}\u{96EA}\n\
         File = DisplayCD.dll\n\
         Version = {version}\n\
         GameVersion = {game_version}\n\
         \n\
         [ShowElementalSkillCD]\n\
         Name = \u{663E}\u{793A}\u{5143}\u{7D20}\u{6218}\u{6280}CD\n\
         Type = bool\n\
         Value = {skill}\n\
         \n\
         [ShowElementalBurstCD]\n\
         Name = \u{663E}\u{793A}\u{5143}\u{7D20}\u{7206}\u{53D1}CD\n\
         Type = bool\n\
         Value = {burst}\n\
         \n\
         [ShowChargeIndicators]\n\
         Name = \u{663E}\u{793A}\u{6218}\u{6280}\u{5145}\u{80FD}\u{6B21}\u{6570}\n\
         Type = bool\n\
         Value = {charge}\n\
         \n\
         [ShowElementalBurstEnergy]\n\
         Name = \u{663E}\u{793A}\u{5143}\u{7D20}\u{7206}\u{53D1}\u{5145}\u{80FD}\n\
         Type = bool\n\
         Value = {energy}\n\
         \n\
         [AlwaysShowElementalBurstIcon]\n\
         Name = \u{59CB}\u{7EC8}\u{663E}\u{793A}\u{5143}\u{7D20}\u{7206}\u{53D1}\u{56FE}\u{6807}\n\
         Type = bool\n\
         Value = {always_icon}\n",
        version = DISPLAY_CD_VERSION,
        game_version = PLUGIN_GAME_VERSION,
        skill = flag(settings.skill_cd_skill),
        burst = flag(settings.skill_cd_burst),
        charge = flag(settings.skill_cd_charge),
        energy = flag(settings.skill_cd_energy),
        always_icon = flag(settings.skill_cd_always_icon),
    );
    let path = dir.join(CONFIG_FILE);
    fs::write(&path, content).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("moongazer-toolbox-{tag}-{nanos}"));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn reads_the_game_folder_and_builds_the_command_line() {
        let root = temp_root("game");
        let exe = root.join(CHINESE_EXE);
        let script_dir = root.join("YuanShen_Data").join("Persistent");
        std::fs::create_dir_all(&script_dir).unwrap();
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(
            root.join(CONFIG_FILE),
            "[general]\nchannel=1\nsub_channel=1\ngame_version=7.3.0\n",
        )
        .unwrap();
        std::fs::write(script_dir.join("ScriptVersion"), "7.3.0").unwrap();

        let info = GameInfo::read(&exe).unwrap();
        assert!(!info.is_oversea);
        assert_eq!((info.channel, info.sub_channel), (1, 1));
        assert_eq!(info.installed_version.as_deref(), Some("7.3.0"));
        assert!(GameInfo::read(&root.join("other.exe")).is_err());

        let args = build_command_line(&LaunchSettings::default(), None);
        assert_eq!(
            args,
            "-screen-fullscreen 1 -screen-width 1920 -screen-height 1080 -monitor 1"
        );

        let mut custom = LaunchSettings::default();
        custom.borderless = true;
        custom.exclusive = true;
        custom.platform_enabled = true;
        custom.platform_type = "ANDROID".to_owned();
        let args = build_command_line(&custom, Some("ticket123"));
        assert!(args.starts_with("-popupwindow -window-mode exclusive -screen-fullscreen 1"));
        assert!(args.ends_with("-platform_type ANDROID login_auth_ticket=ticket123"));

        let bilibili = scheme_by_id("cn-bilibili").unwrap();
        assert!(bilibili.is_bilibili());
        apply_scheme_config(&root, bilibili).unwrap();
        let text = std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
        assert!(text.contains("channel=14"));
        assert!(text.contains("sub_channel=0"));
        assert!(text.contains("game_version=7.3.0"));

        std::fs::write(script_dir.join("ScriptVersion"), "7.4.0").unwrap();
        assert_eq!(GameInfo::read(&exe).unwrap().installed_version, None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_unity_log_names_the_game_folder() {
        let root = temp_root("log");
        let exe = root.join(CHINESE_EXE);
        std::fs::write(&exe, b"").unwrap();
        let folder = root.to_string_lossy().replace('\\', "/");
        let log = format!(
            "Mono path[0] = '{folder}/YuanShen_Data/MonoBleedingEdge'\nLoaded from D:\\other\\GenshinImpact_Data\n"
        );
        assert_eq!(data_path_in_log(&log).as_deref(), Some(exe.as_path()));
        assert!(data_path_in_log("no drive here/YuanShen_Data").is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn writes_the_plugin_configs_from_the_settings() {
        let root = temp_root("plugins");
        let mut settings = LaunchSettings::default();
        settings.autopickup_enabled = true;
        settings.autopickup_star1 = false;
        settings.autopickup_preset = 2;
        settings.autopickup_blacklist2 = "item a\nitem b".to_owned();
        write_autopickup_config(&root, &settings).unwrap();
        let text = std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
        assert!(text.contains("[Option_1]\nType = Bool\nValue = 1"));
        assert!(text.contains("[Option_2]\nType = Bool\nValue = 0"));
        assert!(text.contains("[Option_7]\nType = Int\nValue = 2"));
        assert!(text.contains("PresetNames2 = item a item b"));
        assert_eq!(
            std::fs::read_to_string(root.join("Autopickup.ini")).unwrap(),
            text
        );

        settings.skill_cd_enabled = true;
        settings.skill_cd_burst = false;
        write_display_cd_config(&root, &settings).unwrap();
        let text = std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap();
        assert!(text.contains("File = DisplayCD.dll"));
        assert!(text.contains("[ShowElementalSkillCD]\nType = bool\nValue = 1"));
        assert!(text.contains("[ShowElementalBurstCD]\nType = bool\nValue = 0"));
        assert!(!root.join("config.ini.tmp").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn config_ini_keeps_its_line_endings_and_spacing() {
        let root = temp_root("ini");
        std::fs::write(root.join(CONFIG_FILE), "channel = 1\r\nsub_channel=1\r\n").unwrap();
        apply_scheme_config(&root, scheme_by_id("cn-no-taptap").unwrap()).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap(),
            "channel = 1\r\nsub_channel=2\r\n"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
