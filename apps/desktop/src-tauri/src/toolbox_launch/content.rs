// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The FullTrust helper, CitlaliIsland and DisplayCD ship inside the executable.
//! On start they are written to the app's data folder, where the helper and
//! the plugins expect them; the launcher only uses those installed copies.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub const HELPER_EXE: &str = "Snap.Hutao.Remastered.FullTrust.exe";
pub const ISLAND_VERSION: &str = "0.1.2";
pub const ISLAND_DLL: &str = "CitlaliIsland_0.1.2.dll";
pub const DISPLAY_CD_DLL: &str = "DisplayCD.dll";
/// CitlaliIsland and DisplayCD expect their config beside their DLL.
const REPOSITORY: &str = "Repository\\Snap.ContentDelivery";

/// Files built into the executable, relative to [`Content::dir`].
const BUNDLED_FILES: &[(&str, &[u8])] = &[
    (
        HELPER_EXE,
        include_bytes!("../../resources/toolbox/Snap.Hutao.Remastered.FullTrust.exe"),
    ),
    (
        ISLAND_DLL,
        include_bytes!("../../resources/toolbox/CitlaliIsland_0.1.2.dll"),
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
    pub dir: PathBuf,
    pub fulltrust: bool,
    /// Kept in the status shape for older clients; CitlaliIsland now contains
    /// the autopickup module in the same DLL.
    pub autopickup: bool,
    pub display_cd: bool,
    pub island_version: Option<String>,
}

/// The content folder.
#[derive(Clone)]
pub struct Content {
    dir: PathBuf,
}

impl Content {
    pub fn new(toolbox_dir: &Path) -> Self {
        Self {
            dir: toolbox_dir.join(REPOSITORY),
        }
    }

    pub fn status(&self) -> ContentStatus {
        let island = self.island();
        ContentStatus {
            dir: self.dir.clone(),
            fulltrust: self.fulltrust().is_some(),
            // The two features now live in the same single CitlaliIsland DLL.
            autopickup: island.is_some(),
            display_cd: self.display_cd().is_some(),
            island_version: island.map(|_| ISLAND_VERSION.to_owned()),
        }
    }

    fn at(&self, name: &str) -> Option<PathBuf> {
        let path = self.dir.join(name);
        path.is_file().then_some(path)
    }

    pub fn fulltrust(&self) -> Option<PathBuf> {
        self.at(HELPER_EXE)
    }

    /// CitlaliIsland carries both the game enhancements and the autopickup
    /// module. It follows the installed game and does not reject a version.
    pub fn island(&self) -> Option<PathBuf> {
        self.at(ISLAND_DLL)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn the_bundled_citlali_island_and_display_plugin_are_installed_and_found() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("moongazer-toolbox-content-{nanos}"));
        fs::create_dir_all(&root).unwrap();
        let content = Content::new(&root);
        assert!(content.island().is_none());
        content.install_bundled().unwrap();
        let status = content.status();
        assert!(status.fulltrust && status.autopickup && status.display_cd);
        assert_eq!(status.island_version.as_deref(), Some(ISLAND_VERSION));
        assert!(
            content
                .island()
                .unwrap()
                .ends_with("CitlaliIsland_0.1.2.dll")
        );
        assert!(
            content
                .display_cd()
                .unwrap()
                .ends_with("DisplayCD\\DisplayCD.dll")
        );
        // A second run keeps working and restores a file removed by hand.
        content.install_bundled().unwrap();
        fs::remove_file(content.island().unwrap()).unwrap();
        content.install_bundled().unwrap();
        assert!(content.island().is_some());
        fs::remove_dir_all(&root).unwrap();
    }
}
