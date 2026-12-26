// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! Where the FullTrust helper, the UnlockerIsland DLL and the plugins live:
//! the app's data folder. They are not part of Moongazer (the Island DLL and
//! the plugins are other authors' work), so the page has the user bring them
//! in from a folder, and this only finds and copies them.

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

    /// Brings the files in from `folder`, which is a Snap.Hutao.Remastered
    /// content folder or a folder with one in it; how many files it copied.
    pub fn import_from(&self, folder: &Path) -> io::Result<usize> {
        let roots = [
            folder.to_path_buf(),
            folder.join("content_delivery"),
            folder.join("assets").join("content_delivery"),
        ];
        let mut copied = 0;
        for root in &roots {
            for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                let target = match name {
                    HELPER_EXE | AUTO_PICKUP_DLL | DISPLAY_CD_DLL => match name {
                        AUTO_PICKUP_DLL => self.dir.join("Autopickup").join(name),
                        DISPLAY_CD_DLL => self.dir.join("DisplayCD").join(name),
                        _ => self.dir.join(name),
                    },
                    other if other.starts_with(ISLAND_PREFIX) && other.ends_with(".dll") => {
                        self.dir.join(name)
                    }
                    _ => continue,
                };
                copy_replacing(&path, &target)?;
                copied += 1;
            }
        }
        Ok(copied)
    }
}

fn version_key(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.trim().parse().unwrap_or(0))
        .collect()
}

/// Copies `source` over `target` through a temporary file, so nothing ever
/// sees half a DLL.
fn copy_replacing(source: &Path, target: &Path) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = target.with_extension("tmp");
    fs::copy(source, &tmp)?;
    if target.exists() {
        fs::remove_file(target)?;
    }
    fs::rename(&tmp, target)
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
    fn the_files_are_found_by_name_and_the_island_dll_by_version() {
        let root = temp_root();
        let content = Content::new(&root);
        assert!(matches!(content.island(None), Err(IslandLookup::Missing)));
        assert!(content.import_from(&root).unwrap() == 0);

        let source = root.join("assets").join("content_delivery");
        std::fs::create_dir_all(&source).unwrap();
        for name in [
            HELPER_EXE,
            "Snap.Hutao.Remastered.UnlockerIsland_7.2.0.dll",
            "Snap.Hutao.Remastered.UnlockerIsland_7.10.0.dll",
            AUTO_PICKUP_DLL,
            DISPLAY_CD_DLL,
            " CitlaliToolbox.ico",
        ] {
            std::fs::write(source.join(name), b"made up").unwrap();
        }
        assert_eq!(content.import_from(&root).unwrap(), 5);
        let status = content.status();
        assert!(status.fulltrust && status.autopickup && status.display_cd);
        assert_eq!(status.island_versions, ["7.2.0", "7.10.0"]);
        assert_eq!(
            content.island(Some("7.2.0")).unwrap(),
            content
                .dir
                .join("Snap.Hutao.Remastered.UnlockerIsland_7.2.0.dll")
        );
        assert!(content.island(Some("7.3.0")).is_err());
        assert!(
            content
                .island(None)
                .unwrap()
                .ends_with("Snap.Hutao.Remastered.UnlockerIsland_7.10.0.dll")
        );
        assert!(
            content
                .autopickup()
                .unwrap()
                .ends_with("Autopickup\\Autopickup.dll")
        );
        // Bringing the same files again replaces them.
        assert_eq!(content.import_from(&root).unwrap(), 5);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
