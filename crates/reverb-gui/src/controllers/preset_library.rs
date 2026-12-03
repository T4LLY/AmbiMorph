//! File-based preset library. Files use the existing `Preset` JSON schema
//! unchanged; the display name is the file stem (design.md §10).
use super::atomic_file;
use reverb_presets::{Preset, Scope};
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 2000;
const MAX_NAME: usize = 64;

pub(crate) struct Entry {
    pub name: String,
    pub path: PathBuf,
    /// Parsed preset, or the reason it cannot be used.
    pub preset: Result<Preset, String>,
}

impl Entry {
    pub fn scope(&self) -> Option<Scope> {
        self.preset.as_ref().ok().map(Preset::scope)
    }
}

#[derive(Default)]
pub(crate) struct Library {
    pub dir: Option<PathBuf>,
    pub entries: Vec<Entry>,
    pub scanned: bool,
    pub error: String,
}

pub(crate) fn scope_name(scope: Scope) -> &'static str {
    match scope {
        Scope::Full => "Full",
        Scope::Network => "Network",
        Scope::Chain => "FX Chain",
        Scope::Module => "Module",
        Scope::Decay => "Decay",
        Scope::Spatial => "Spatial",
        Scope::Hybrid => "Hybrid",
        Scope::Ir => "IR A/B",
        Scope::Modulation => "Modulation",
    }
}

/// Makes a portable file stem: no separators, reserved characters, control
/// characters, leading/trailing dots or spaces, or Windows device names.
pub(crate) fn sanitize(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed: String = cleaned
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(MAX_NAME)
        .collect();
    let trimmed = trimmed.trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        return None;
    }
    let base = trimmed
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ');
    let upper = base.to_ascii_uppercase();
    let reserved = matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].into_iter().any(|prefix| {
        upper.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if reserved {
        // The device name must be changed before the first extension.
        let mut escaped = trimmed;
        let index = escaped.find('.').unwrap_or(escaped.len());
        escaped.insert(index, '_');
        let escaped: String = escaped.chars().take(MAX_NAME).collect();
        return Some(escaped.trim_end_matches(['.', ' ']).to_owned());
    }
    Some(trimmed)
}

/// Reads and validates one preset file without applying it.
pub(crate) fn read_preset(path: &Path) -> Result<Preset, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_FILE_BYTES {
        return Err("File is larger than 4 MiB".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Preset::from_json(&text)
}

pub(crate) enum SaveError {
    Exists(PathBuf),
    Failed(String),
}

impl Library {
    pub fn set_dir(&mut self, dir: Option<PathBuf>) {
        if self.dir != dir {
            self.dir = dir;
            self.scanned = false;
        }
    }

    pub fn scan(&mut self) {
        self.scanned = true;
        self.entries.clear();
        self.error.clear();
        let Some(dir) = &self.dir else {
            self.error = "No preset folder is available".into();
            return;
        };
        let read = match std::fs::read_dir(dir) {
            Ok(read) => read,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                self.error = format!("Preset folder: {e}");
                return;
            }
        };
        for item in read.flatten().take(MAX_FILES) {
            let path = item.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                != Some("json".into())
                || !path.is_file()
            {
                continue;
            }
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let preset = read_preset(&path);
            self.entries.push(Entry { name, path, preset });
        }
        self.entries.sort_by_key(|e| e.name.to_lowercase());
    }

    pub fn path_for(&self, name: &str) -> Result<PathBuf, String> {
        let dir = self.dir.as_ref().ok_or("No preset folder is available")?;
        let stem = sanitize(name).ok_or("Enter a preset name")?;
        Ok(dir.join(format!("{stem}.json")))
    }

    /// Writes a preset. Without `overwrite`, an existing file is reported.
    pub fn save(
        &mut self,
        name: &str,
        preset: &Preset,
        overwrite: bool,
    ) -> Result<PathBuf, SaveError> {
        let path = self.path_for(name).map_err(SaveError::Failed)?;
        if path.exists() && !overwrite {
            return Err(SaveError::Exists(path));
        }
        let json = preset.to_json().map_err(SaveError::Failed)?;
        if json.len() as u64 > MAX_FILE_BYTES {
            return Err(SaveError::Failed(
                "Preset exceeds the existing 4 MiB file limit".into(),
            ));
        }
        atomic_file::write(&path, json.as_bytes(), overwrite).map_err(|e| {
            if !overwrite && e.kind() == std::io::ErrorKind::AlreadyExists {
                SaveError::Exists(path.clone())
            } else {
                SaveError::Failed(e.to_string())
            }
        })?;
        self.scanned = false;
        Ok(path)
    }

    /// Validates an external file and copies it into the library.
    pub fn import(&mut self, source: &Path, overwrite: bool) -> Result<PathBuf, SaveError> {
        let preset = read_preset(source).map_err(SaveError::Failed)?;
        let name = source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.save(&name, &preset, overwrite)
    }

    pub fn delete(&mut self, path: &Path) -> Result<(), String> {
        let inside = self
            .dir
            .as_ref()
            .is_some_and(|dir| path.parent() == Some(dir.as_path()));
        if !inside {
            return Err("Only presets inside the library folder can be deleted".into());
        }
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        self.scanned = false;
        Ok(())
    }
}

/// Case-insensitive substring match on the display name.
pub(crate) fn matches(name: &str, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || name.to_lowercase().contains(&query.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_presets::Settings;

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("  Hall A  ").as_deref(), Some("Hall A"));
        assert_eq!(sanitize("a/b\\c:d").as_deref(), Some("a_b_c_d"));
        assert_eq!(sanitize("...").as_deref(), None);
        assert_eq!(sanitize("con").as_deref(), Some("con_"));
        assert_eq!(sanitize("COM1.txt").as_deref(), Some("COM1_.txt"));
        assert_eq!(sanitize("NUL.wav").as_deref(), Some("NUL_.wav"));
        assert_eq!(sanitize("LPT².txt").as_deref(), Some("LPT²_.txt"));
        assert_eq!(sanitize("CONIN$").as_deref(), Some("CONIN$_"));
        assert_eq!(sanitize("CON .txt").as_deref(), Some("CON _.txt"));
        assert_eq!(sanitize("COM10.txt").as_deref(), Some("COM10.txt"));
        let long = sanitize(&format!("CON.{}", "x".repeat(100))).unwrap();
        assert!(long.starts_with("CON_."));
        assert_eq!(long.chars().count(), MAX_NAME);
        assert_eq!(sanitize(&"x".repeat(200)).map(|s| s.len()), Some(64));
        assert!(matches("Ambient Hall", "hall"));
        assert!(matches("Ambient Hall", " "));
        assert!(!matches("Dark Decay", "hall"));
    }

    #[test]
    fn save_scan_import_delete() {
        let dir = std::env::temp_dir().join(format!("ambimorph-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut library = Library::default();
        library.set_dir(Some(dir.clone()));
        library.scan();
        assert!(library.entries.is_empty() && library.error.is_empty());
        let preset = Preset::capture(&Settings::default(), Scope::Decay, 0, 0).unwrap();
        let path = library.save("Dark Decay", &preset, false).ok().unwrap();
        assert!(matches!(
            library.save("Dark Decay", &preset, false),
            Err(SaveError::Exists(_))
        ));
        assert!(library.save("Dark Decay", &preset, true).is_ok());
        std::fs::write(dir.join("broken.json"), "{}").unwrap();
        library.scan();
        assert_eq!(library.entries.len(), 2);
        let good = library
            .entries
            .iter()
            .find(|e| e.name == "Dark Decay")
            .unwrap();
        assert_eq!(good.scope(), Some(Scope::Decay));
        let broken = library.entries.iter().find(|e| e.name == "broken").unwrap();
        assert!(broken.preset.is_err());
        // Import copies a validated external file under its own name.
        let outside =
            std::env::temp_dir().join(format!("ambimorph-import-{}.json", std::process::id()));
        std::fs::write(&outside, preset.to_json().unwrap()).unwrap();
        let imported = library.import(&outside, false).ok().unwrap();
        assert!(imported.starts_with(&dir));
        assert!(library.delete(&outside).is_err());
        library.delete(&path).unwrap();
        library.scan();
        assert_eq!(library.entries.len(), 2);
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
