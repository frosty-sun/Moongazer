// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The FullTrust helper, the UnlockerIsland DLL and the plugins ship inside
//! the executable. On start they are written to the app's data folder, where
//! the helper and the plugins expect them; the launch code only uses those
//! installed copies. Updates replace stale copies without asking the user.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub const HELPER_EXE: &str = "Snap.Hutao.Remastered.FullTrust.exe";
const ISLAND_PREFIX: &str = "Snap.Hutao.Remastered.UnlockerIsland_";
pub const AUTO_PICKUP_DLL: &str = "Autopickup.dll";
pub const DISPLAY_CD_DLL: &str = "DisplayCD.dll";
/// The folder Snap.Hutao.Remastered keeps its content in, which the plugins
/// expect their configs to sit next to them in.
const REPOSITORY: &str = "Repository\\Snap.ContentDelivery";

/// Files built into the executable, relative to [`Content::dir`].
const BUNDLED_FILES: &[(&str, &[u8])] = &[
    (
        HELPER_EXE,
        include_bytes!("../../resources/toolbox/Snap.Hutao.Remastered.FullTrust.exe"),
    ),
    (
        "Snap.Hutao.Remastered.UnlockerIsland_7.3.0.dll",
        include_bytes!("../../resources/toolbox/Snap.Hutao.Remastered.UnlockerIsland_7.3.0.dll"),
    ),
    (
        "Autopickup\\Autopickup.dll",
        include_bytes!("../../resources/toolbox/Autopickup.dll"),
    ),
    (
        "DisplayCD\\DisplayCD.dll",
        include_bytes!("../../resources/toolbox/DisplayCD.dll"),
    ),
];

/// What the page gets about the files: where they go, and what is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentStatus {
    /// The folder the files are looked for in.
    pub dir: PathBuf,
    pub fulltrust: bool,
    /// The Island DLL versions present, oldest first.
    pub island_versions: Vec<String>,
    pub autopickup: bool,
    pub display_cd: bool,
}

/// The content folder.
#[derive(Clone)]
pub struct Content {
    dir: PathBuf,
}

/// Why no Island DLL fits the installed game.
#[derive(Debug)]
pub enum IslandLookup {
    /// No Island DLL was brought in.
    Missing,
    /// The installed game's version has no DLL; the ones there are listed.
    Unsupported {
        installed: String,
        available: Vec<String>,
    },
}

impl Content {
    /// `toolbox_dir` is the toolbox's folder in the app's data directory.
    pub fn new(toolbox_dir: &Path) -> Self {
        Self {
            dir: toolbox_dir.join(REPOSITORY),
        }
    }

    pub fn status(&self) -> ContentStatus {
        ContentStatus {
            dir: self.dir.clone(),
            fulltrust: self.fulltrust().is_some(),
            island_versions: self.island_versions(),
            autopickup: self.autopickup().is_some(),
            display_cd: self.display_cd().is_some(),
        }
    }

    fn at(&self, name: &str) -> Option<PathBuf> {
        let path = self.dir.join(name);
        path.is_file().then_some(path)
    }

    pub fn fulltrust(&self) -> Option<PathBuf> {
        self.at(HELPER_EXE)
    }

    /// The Island DLL versions brought in, oldest first.
    pub fn island_versions(&self) -> Vec<String> {
        let mut versions: Vec<(Vec<u32>, String)> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                let version = name
                    .strip_prefix(ISLAND_PREFIX)?
                    .strip_suffix(".dll")?
                    .to_owned();
                Some((version_key(&version), version))
            })
            .filter(|(key, _)| !key.is_empty())
            .collect();
        versions.sort();
        versions.into_iter().map(|(_, version)| version).collect()
    }

    /// The Island DLL for the game's `installed` version: the matching one,
    /// or the newest when the installed version is unknown.
    pub fn island(&self, installed: Option<&str>) -> Result<PathBuf, IslandLookup> {
        let available = self.island_versions();
        let Some(installed) = installed else {
            return available
                .last()
                .map(|version| self.dir.join(format!("{ISLAND_PREFIX}{version}.dll")))
                .ok_or(IslandLookup::Missing);
        };
        let exact = self.dir.join(format!("{ISLAND_PREFIX}{installed}.dll"));
        if exact.is_file() {
            return Ok(exact);
        }
        if available.is_empty() {
            return Err(IslandLookup::Missing);
        }
        Err(IslandLookup::Unsupported {
            installed: installed.to_owned(),
            available,
        })
    }

    pub fn autopickup(&self) -> Option<PathBuf> {
        self.at(&format!("Autopickup\\{AUTO_PICKUP_DLL}"))
    }

    pub fn display_cd(&self) -> Option<PathBuf> {
        self.at(&format!("DisplayCD\\{DISPLAY_CD_DLL}"))
    }

    /// Installs the bundled files and refreshes any outdated copy.
    pub fn install_bundled(&self) -> io::Result<()> {
        for (relative, bytes) in BUNDLED_FILES {
            let target = self.dir.join(relative);
            if fs::read(&target).is_ok_and(|existing| existing == *bytes) {
                continue;
            }
            let parent = target
                .parent()
                .ok_or_else(|| io::Error::other("bundled file has no parent folder"))?;
            fs::create_dir_all(parent)?;
            let temporary = target.with_extension("tmp");
            fs::write(&temporary, bytes)?;
            if target.exists() {
                fs::remove_file(&target)?;
            }
            fs::rename(&temporary, &target)?;
        }
        Ok(())
    }
}

fn version_key(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.trim().parse().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_root() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("moongazer-toolbox-content-{nanos}"));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn the_bundled_files_are_installed_and_found() {
        let root = temp_root();
        let content = Content::new(&root);
        assert!(matches!(content.island(None), Err(IslandLookup::Missing)));
        content.install_bundled().unwrap();
        let status = content.status();
        assert!(status.fulltrust && status.autopickup && status.display_cd);
        assert_eq!(status.island_versions, ["7.3.0"]);
        assert_eq!(
            content.island(Some("7.3.0")).unwrap(),
            content
                .dir
                .join("Snap.Hutao.Remastered.UnlockerIsland_7.3.0.dll")
        );
        assert!(content.island(Some("7.2.0")).is_err());
        assert!(
            content
                .island(None)
                .unwrap()
                .ends_with("Snap.Hutao.Remastered.UnlockerIsland_7.3.0.dll")
        );
        assert!(
            content
                .autopickup()
                .unwrap()
                .ends_with("Autopickup\\Autopickup.dll")
        );
        // A second run keeps working and restores a file removed by hand.
        content.install_bundled().unwrap();
        std::fs::remove_file(content.autopickup().unwrap()).unwrap();
        content.install_bundled().unwrap();
        assert!(content.autopickup().is_some());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
