//! Where saved attachments go (Settings › General): Downloads, a folder the user chose, or
//! the system's Save dialog for each file. A place on this computer, so it is kept beside
//! the settings rather than in them (which the engine keeps for every device).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveTo {
    /// The folder chosen in Settings, else Downloads.
    pub folder: Option<PathBuf>,
    /// The Save dialog for each file, starting in the folder.
    pub ask: bool,
}

/// Where one attachment is to be saved.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// A new file in this folder ("Plan 2.pdf" when "Plan.pdf" is taken). `missing` is the
    /// chosen folder's name when it is gone (an unplugged drive) and Downloads stands in.
    Folder {
        dir: PathBuf,
        missing: Option<String>,
    },
    /// The Save dialog, starting in this folder.
    Ask(PathBuf),
}

impl SaveTo {
    /// Where the next attachment goes, with `downloads` as the fallback.
    pub fn place(&self, downloads: &Path) -> Place {
        let chosen = self.folder.as_deref().filter(|dir| dir.is_dir());
        let dir = chosen.unwrap_or(downloads).to_path_buf();
        if self.ask {
            return Place::Ask(dir);
        }
        let missing = match (&self.folder, chosen) {
            (Some(folder), None) => Some(folder_name(folder)),
            _ => None,
        };
        Place::Folder { dir, missing }
    }

    /// As a backup brought it, on this computer: a folder that isn't here (another
    /// computer's) gives way to Downloads, rather than standing as one gone missing.
    pub fn here(self) -> SaveTo {
        SaveTo {
            folder: self.folder.filter(|dir| dir.is_dir()),
            ..self
        }
    }

    /// The folder's name, as Save's tooltip and Settings show it.
    pub fn name(&self) -> String {
        self.folder
            .as_deref()
            .map_or_else(|| t!("app-downloads").to_string(), folder_name)
    }
}

/// A folder's own name ("Projects"), or its whole path when it has none (a drive's root).
pub fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into(),
    )
}

fn path() -> Option<PathBuf> {
    crate::folders::data_file("saving.json")
}

pub fn load() -> SaveTo {
    crate::window_frame::kept()
        .then(path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Blocking: call it off the main thread.
pub fn save(to: SaveTo) {
    let Some(path) = path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    let written = serde_json::to_vec(&to)
        .map_err(std::io::Error::other)
        .and_then(|json| crate::folders::write_whole(&path, &json));
    if written.is_err() {
        eprintln!("nimbra: could not save where attachments go");
    }
}

/// A kind of file's name, as the Files view's type menu says it.
pub fn kind_name(kind: nimbra_core::mail::FileKind) -> gpui::SharedString {
    use nimbra_core::mail::FileKind;
    match kind {
        FileKind::Image => t!("files-kind-image"),
        FileKind::Pdf => t!("files-kind-pdf"),
        FileKind::Document => t!("files-kind-document"),
        FileKind::Sheet => t!("files-kind-sheet"),
        FileKind::Slides => t!("files-kind-slides"),
        FileKind::Video => t!("files-kind-video"),
        FileKind::Audio => t!("files-kind-audio"),
        FileKind::Archive => t!("files-kind-archive"),
        FileKind::Invite => t!("files-kind-invite"),
        FileKind::Code => t!("files-kind-code"),
        FileKind::Other => t!("files-kind-other"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_from_another_computer_gives_way_to_downloads() {
        let here = std::env::temp_dir();
        let kept = SaveTo {
            folder: Some(here.clone()),
            ask: true,
        }
        .here();
        assert_eq!(kept.folder, Some(here));
        assert!(kept.ask);
        let gone = SaveTo {
            folder: Some("/nowhere/nimbra-backup-test".into()),
            ask: false,
        }
        .here();
        assert_eq!(gone, SaveTo::default());
    }

    #[test]
    fn a_missing_file_reads_as_downloads() {
        let none: SaveTo = serde_json::from_str("{}").unwrap();
        assert_eq!(none, SaveTo::default());
        assert_eq!(none.name(), "Downloads");
    }

    #[test]
    fn a_chosen_folder_that_is_gone_falls_back_to_downloads() {
        let downloads = std::env::temp_dir();
        let gone = downloads.join("nimbra-no-such-folder-for-saving");
        let to = SaveTo {
            folder: Some(gone.clone()),
            ask: false,
        };
        assert_eq!(
            to.place(&downloads),
            Place::Folder {
                dir: downloads.clone(),
                missing: Some("nimbra-no-such-folder-for-saving".into()),
            }
        );
        // Asking starts in Downloads then, and says nothing of it.
        let asking = SaveTo { ask: true, ..to };
        assert_eq!(asking.place(&downloads), Place::Ask(downloads.clone()));
        // A folder that is there is used.
        let here = SaveTo {
            folder: Some(downloads.clone()),
            ask: false,
        };
        assert_eq!(
            here.place(Path::new("/elsewhere")),
            Place::Folder {
                dir: downloads,
                missing: None
            }
        );
    }
}
