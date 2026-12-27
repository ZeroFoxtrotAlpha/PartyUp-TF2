//! Linux: the game's own Proton folder.
//! No UI here.
//!
//! Steam keeps one for every game, next to the library the game is in. The EA app, the game's saves
//! and PartyUp's own files are in there, at the places they have on Windows.

use crate::core::TITANFALL_APPID;
use crate::{steam, sys};
use std::path::{Path, PathBuf};

pub struct Prefix {
    root: PathBuf,
}

impl Prefix {
    /// None on Windows. The folder is only there once the game was started.
    pub fn of(game: &Path) -> Option<Prefix> {
        let root = game.parent()?.parent()?.join("compatdata").join(TITANFALL_APPID);
        sys::PROTON.then(|| Prefix { root })
    }

    fn drive(&self) -> PathBuf {
        self.root.join("pfx").join("drive_c")
    }

    /// AppData\Local, the way the game sees it.
    pub fn local_data(&self) -> PathBuf {
        self.drive().join("users/steamuser/AppData/Local")
    }

    /// AppData\Roaming, where PartyUp keeps its settings.
    pub fn roaming_data(&self) -> PathBuf {
        self.drive().join("users/steamuser/AppData/Roaming")
    }

    pub fn documents(&self) -> PathBuf {
        self.drive().join("users/steamuser/Documents")
    }

    /// Leaves a note for PartyUp in the game, which has no registry to look the manager up in: where it is.
    pub fn tell_game(&self) {
        let (Ok(me), true) = (sys::own_file(), self.local_data().is_dir()) else { return };
        let note = serde_json::json!({ "program": sys::game_path(&me), "link": steam::library_link() }).to_string();
        let file = self.local_data().join("PartyUp").join("manager-cache").join("manager.json");
        if std::fs::read_to_string(&file).ok().as_deref() != Some(&note) {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, note);
        }
    }
}
