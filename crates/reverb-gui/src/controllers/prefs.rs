//! Editor-only preferences (preset folder, favourites, GUI scale).
//! Stored beside the preset library, never in the DAW project or presets.
use super::atomic_file;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

pub(crate) const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.75..=2.0;
pub(crate) const MAX_IR_FOLDERS: usize = 16;
const MAX_PREFS_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Prefs {
    pub preset_dir: Option<PathBuf>,
    pub favorites: BTreeSet<String>,
    pub gui_scale: f32,
    pub ir_folders: Vec<PathBuf>,
    pub ir_favorites: BTreeSet<PathBuf>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            preset_dir: None,
            favorites: BTreeSet::new(),
            gui_scale: 1.0,
            ir_folders: Vec::new(),
            ir_favorites: BTreeSet::new(),
        }
    }
}

/// Per-user configuration folder, if the platform provides one.
pub(crate) fn default_config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("AmbiMorph"))
    } else {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".ambimorph"))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Field {
    PresetDir,
    Favorites,
    GuiScale,
    IrFolders,
    IrFavorites,
}

fn merge_set<T: Ord + Clone>(disk: &mut BTreeSet<T>, before: &BTreeSet<T>, after: &BTreeSet<T>) {
    for removed in before.difference(after) {
        disk.remove(removed);
    }
    disk.extend(after.difference(before).cloned());
}

fn merge_folders(
    disk: &mut Vec<PathBuf>,
    before: &[PathBuf],
    after: &[PathBuf],
) -> Result<(), String> {
    disk.retain(|path| !before.contains(path) || after.contains(path));
    for path in after {
        if !before.contains(path) && !disk.contains(path) {
            if disk.len() >= MAX_IR_FOLDERS {
                return Err("IR folder limit reached".into());
            }
            disk.push(path.clone());
        }
    }
    Ok(())
}

pub(crate) struct PrefsStore {
    dir: Option<PathBuf>,
    pub prefs: Prefs,
    saved: Prefs,
    pub error: String,
}

impl PrefsStore {
    pub fn load(dir: Option<PathBuf>) -> Self {
        let mut store = Self {
            dir,
            prefs: Prefs::default(),
            saved: Prefs::default(),
            error: String::new(),
        };
        if let Some(path) = store.file() {
            match read(&path) {
                Ok(Some(prefs)) => store.prefs = prefs,
                Ok(None) => {}
                Err(e) => store.error = e,
            }
        }
        store.prefs.gui_scale = sanitize_scale(store.prefs.gui_scale);
        store.saved = store.prefs.clone();
        store
    }
    fn file(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("editor.json"))
    }
    /// Library folder: explicit choice, else `<config>/Presets`.
    pub fn preset_dir(&self) -> Option<PathBuf> {
        self.prefs
            .preset_dir
            .clone()
            .or_else(|| self.dir.as_ref().map(|d| d.join("Presets")))
    }
    pub fn save(&mut self, field: Field) {
        let Some(path) = self.file() else {
            self.error = "No configuration folder is available".into();
            return;
        };
        match self.save_field(&path, field) {
            Ok(()) => self.error.clear(),
            Err(e) => self.error = format!("Editor preferences: {e}"),
        }
    }

    fn save_field(&mut self, path: &Path, field: Field) -> Result<(), String> {
        let parent = path
            .parent()
            .ok_or("No configuration folder is available")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        // Keep this separate file permanently: locking editor.json itself
        // would lock an obsolete inode after atomic replacement. File locks
        // coordinate independent plugin instances and DAW processes.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join("editor.lock"))
            .map_err(|e| e.to_string())?;
        lock.lock().map_err(|e| e.to_string())?;
        // Fail closed on unreadable or malformed existing preferences.
        let mut disk = read(path)?.unwrap_or_default();
        match field {
            Field::PresetDir => disk.preset_dir.clone_from(&self.prefs.preset_dir),
            Field::Favorites => {
                merge_set(
                    &mut disk.favorites,
                    &self.saved.favorites,
                    &self.prefs.favorites,
                );
            }
            Field::GuiScale => disk.gui_scale = sanitize_scale(self.prefs.gui_scale),
            Field::IrFolders => {
                merge_folders(
                    &mut disk.ir_folders,
                    &self.saved.ir_folders,
                    &self.prefs.ir_folders,
                )?;
            }
            Field::IrFavorites => {
                merge_set(
                    &mut disk.ir_favorites,
                    &self.saved.ir_favorites,
                    &self.prefs.ir_favorites,
                );
            }
        }
        let json = serde_json::to_vec_pretty(&disk).map_err(|e| e.to_string())?;
        if json.len() as u64 > MAX_PREFS_BYTES {
            return Err("Editor preferences file would be too large".into());
        }
        atomic_file::write(path, &json, true).map_err(|e| e.to_string())?;
        // Refresh only the saved field. Other open editors' settings must not
        // silently change this editor's active zoom, library path or IR index.
        match field {
            Field::PresetDir => self.saved.preset_dir.clone_from(&self.prefs.preset_dir),
            Field::Favorites => {
                self.prefs.favorites = disk.favorites;
                self.saved.favorites.clone_from(&self.prefs.favorites);
            }
            Field::GuiScale => {
                self.prefs.gui_scale = disk.gui_scale;
                self.saved.gui_scale = disk.gui_scale;
            }
            Field::IrFolders => {
                self.prefs.ir_folders = disk.ir_folders;
                self.saved.ir_folders.clone_from(&self.prefs.ir_folders);
            }
            Field::IrFavorites => {
                self.prefs.ir_favorites = disk.ir_favorites;
                self.saved.ir_favorites.clone_from(&self.prefs.ir_favorites);
            }
        }
        Ok(())
    }
}

pub(crate) fn sanitize_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(*SCALE_RANGE.start(), *SCALE_RANGE.end())
    } else {
        1.0
    }
}

fn read(path: &Path) -> Result<Option<Prefs>, String> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Editor preferences: {e}")),
        Ok(meta) if meta.len() > MAX_PREFS_BYTES => {
            return Err("Editor preferences file is too large; defaults used".into());
        }
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("Editor preferences: {e}"))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| format!("Editor preferences ignored: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controllers::atomic_file::tests::TestDir;

    #[test]
    fn round_trip_and_fallbacks() {
        let temporary = TestDir::new();
        let dir = temporary.0.clone();
        let mut store = PrefsStore::load(Some(dir.clone()));
        assert_eq!(store.prefs, Prefs::default());
        assert_eq!(store.preset_dir(), Some(dir.join("Presets")));
        store.prefs.gui_scale = 1.5;
        store.prefs.favorites.insert("Hall".into());
        store.save(Field::GuiScale);
        store.save(Field::Favorites);
        assert!(store.error.is_empty(), "{}", store.error);
        let loaded = PrefsStore::load(Some(dir.clone()));
        assert_eq!(loaded.prefs, store.prefs);
        std::fs::write(dir.join("editor.json"), "{not json").unwrap();
        let mut broken = PrefsStore::load(Some(dir.clone()));
        assert_eq!(broken.prefs, Prefs::default());
        assert!(!broken.error.is_empty());
        assert_eq!(sanitize_scale(f32::NAN), 1.0);
        assert_eq!(sanitize_scale(9.0), 2.0);
        broken.prefs.gui_scale = 1.25;
        broken.save(Field::GuiScale);
        assert!(!broken.error.is_empty());
        assert_eq!(fs::read(dir.join("editor.json")).unwrap(), b"{not json");
    }

    #[test]
    fn stale_editors_merge_only_the_changed_fields() {
        let dir = TestDir::new();
        let mut a = PrefsStore::load(Some(dir.0.clone()));
        let mut b = PrefsStore::load(Some(dir.0.clone()));
        a.prefs.favorites.insert("Hall".into());
        a.save(Field::Favorites);
        b.prefs.gui_scale = 1.5;
        b.save(Field::GuiScale);
        b.prefs.preset_dir = Some(dir.0.join("Custom"));
        b.save(Field::PresetDir);
        a.prefs.ir_favorites.insert(dir.0.join("a.wav"));
        a.save(Field::IrFavorites);
        assert!(a.error.is_empty() && b.error.is_empty());
        let current = PrefsStore::load(Some(dir.0.clone()));
        assert!(current.prefs.favorites.contains("Hall"));
        assert_eq!(current.prefs.gui_scale, 1.5);
        assert_eq!(current.prefs.preset_dir, Some(dir.0.join("Custom")));
        assert!(current.prefs.ir_favorites.contains(&dir.0.join("a.wav")));
        // An explicit reset must work even if the local editor already
        // displays the default value.
        a.save(Field::PresetDir);
        assert_eq!(PrefsStore::load(Some(dir.0.clone())).prefs.preset_dir, None);
    }

    #[test]
    fn collection_changes_preserve_independent_additions_and_removals() {
        let dir = TestDir::new();
        let mut a = PrefsStore::load(Some(dir.0.clone()));
        a.prefs.favorites.insert("Old".into());
        a.save(Field::Favorites);
        a.prefs.ir_folders.push(dir.0.join("old"));
        a.save(Field::IrFolders);
        a.prefs.ir_favorites.insert(dir.0.join("old.wav"));
        a.save(Field::IrFavorites);
        let mut b = PrefsStore::load(Some(dir.0.clone()));
        a.prefs.favorites.remove("Old");
        a.save(Field::Favorites);
        b.prefs.favorites.insert("New".into());
        b.save(Field::Favorites);
        a.prefs.ir_folders.clear();
        a.save(Field::IrFolders);
        b.prefs.ir_folders.push(dir.0.join("new"));
        b.save(Field::IrFolders);
        a.prefs.ir_favorites.clear();
        a.save(Field::IrFavorites);
        b.prefs.ir_favorites.insert(dir.0.join("new.wav"));
        b.save(Field::IrFavorites);
        assert!(a.error.is_empty() && b.error.is_empty());
        let current = PrefsStore::load(Some(dir.0.clone()));
        assert_eq!(current.prefs.favorites, BTreeSet::from(["New".into()]));
        assert_eq!(current.prefs.ir_folders, vec![dir.0.join("new")]);
        assert_eq!(
            current.prefs.ir_favorites,
            BTreeSet::from([dir.0.join("new.wav")])
        );
    }

    #[test]
    fn simultaneous_editors_do_not_lose_favorites() {
        let dir = TestDir::new();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for name in ["Hall", "Room"] {
                let path = dir.0.clone();
                let barrier = &barrier;
                scope.spawn(move || {
                    let mut store = PrefsStore::load(Some(path));
                    store.prefs.favorites.insert(name.into());
                    barrier.wait();
                    store.save(Field::Favorites);
                    assert!(store.error.is_empty(), "{}", store.error);
                });
            }
        });
        let current = PrefsStore::load(Some(dir.0.clone()));
        assert_eq!(
            current.prefs.favorites,
            BTreeSet::from(["Hall".into(), "Room".into()])
        );
    }

    #[test]
    fn concurrent_folder_additions_cannot_exceed_limit() {
        let dir = TestDir::new();
        let mut a = PrefsStore::load(Some(dir.0.clone()));
        let mut b = PrefsStore::load(Some(dir.0.clone()));
        a.prefs.ir_folders = (0..MAX_IR_FOLDERS)
            .map(|i| dir.0.join(i.to_string()))
            .collect();
        a.save(Field::IrFolders);
        assert!(a.error.is_empty());
        b.prefs.ir_folders.push(dir.0.join("overflow"));
        b.save(Field::IrFolders);
        assert!(!b.error.is_empty());
        assert_eq!(
            PrefsStore::load(Some(dir.0.clone())).prefs.ir_folders,
            a.prefs.ir_folders
        );
    }
}
