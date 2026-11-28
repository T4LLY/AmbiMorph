//! Editor-only preferences (preset folder, favourites, GUI scale).
//! Stored beside the preset library, never in the DAW project or presets.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.75..=2.0;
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

pub(crate) struct PrefsStore {
    dir: Option<PathBuf>,
    pub prefs: Prefs,
    pub error: String,
}

impl PrefsStore {
    pub fn load(dir: Option<PathBuf>) -> Self {
        let mut store = Self {
            dir,
            prefs: Prefs::default(),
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
        store
    }
    fn file(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("editor.json"))
    }
    pub fn config_dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }
    /// Library folder: explicit choice, else `<config>/Presets`.
    pub fn preset_dir(&self) -> Option<PathBuf> {
        self.prefs
            .preset_dir
            .clone()
            .or_else(|| self.dir.as_ref().map(|d| d.join("Presets")))
    }
    pub fn save(&mut self) {
        let Some(path) = self.file() else {
            self.error = "No configuration folder is available".into();
            return;
        };
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .map_err(|e| e.to_string())
            .and_then(|()| serde_json::to_string_pretty(&self.prefs).map_err(|e| e.to_string()))
            .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
        self.error = result
            .err()
            .map(|e| format!("Editor preferences: {e}"))
            .unwrap_or_default();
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

    #[test]
    fn round_trip_and_fallbacks() {
        let dir = std::env::temp_dir().join(format!("ambimorph-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = PrefsStore::load(Some(dir.clone()));
        assert_eq!(store.prefs, Prefs::default());
        assert_eq!(store.preset_dir(), Some(dir.join("Presets")));
        store.prefs.gui_scale = 1.5;
        store.prefs.favorites.insert("Hall".into());
        store.save();
        assert!(store.error.is_empty(), "{}", store.error);
        let loaded = PrefsStore::load(Some(dir.clone()));
        assert_eq!(loaded.prefs, store.prefs);
        std::fs::write(dir.join("editor.json"), "{not json").unwrap();
        let broken = PrefsStore::load(Some(dir.clone()));
        assert_eq!(broken.prefs, Prefs::default());
        assert!(!broken.error.is_empty());
        assert_eq!(sanitize_scale(f32::NAN), 1.0);
        assert_eq!(sanitize_scale(9.0), 2.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
