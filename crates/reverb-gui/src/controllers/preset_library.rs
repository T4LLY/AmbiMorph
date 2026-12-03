//! File-based preset library. Files use the existing `Preset` JSON schema
//! unchanged; the display name is the file stem (design.md §10).
use super::atomic_file;
use reverb_presets::{Preset, Scope};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 2000;
const MAX_NAME: usize = 64;

#[derive(Clone)]
pub(crate) struct Entry {
    pub name: String,
    pub path: PathBuf,
    /// Validated scope, or the reason the file cannot be used. Never retain
    /// the decoded graph (which may include large embedded IR assets).
    pub validation: Result<Scope, String>,
}

impl Entry {
    pub fn scope(&self) -> Option<Scope> {
        self.validation.as_ref().ok().copied()
    }

    /// Revalidate on explicit use: the file may have changed since scanning.
    pub fn load(&self) -> Result<Preset, String> {
        let expected = self.validation.clone()?;
        let preset = read_preset(&self.path)?;
        if preset.scope() != expected {
            return Err(
                "Preset scope changed; review the refreshed library before applying".into(),
            );
        }
        Ok(preset)
    }
}

type ScanResult = Result<Vec<Entry>, String>;

struct ScanJob {
    receiver: mpsc::Receiver<ScanResult>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for ScanJob {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Library {
    pub dir: Option<PathBuf>,
    pub entries: Vec<Entry>,
    scanned: bool,
    requested: bool,
    worker: Option<ScanJob>,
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
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Not a regular preset file".into());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err("File is larger than 4 MiB".into());
    }
    let mut text = String::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err("File is larger than 4 MiB".into());
    }
    Preset::from_json(&text)
}

pub(crate) enum SaveError {
    Exists(PathBuf),
    Failed(String),
}

fn scan_directory(dir: Option<&Path>, cancelled: &AtomicBool) -> ScanResult {
    let dir = dir.ok_or("No preset folder is available")?;
    let read = match std::fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Preset folder: {e}")),
    };
    let mut entries = Vec::new();
    for item in read.flatten().take(MAX_FILES) {
        if cancelled.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let path = item.path();
        if !path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            || !path.is_file()
        {
            continue;
        }
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let validation = read_preset(&path).map(|preset| preset.scope());
        entries.push(Entry {
            name,
            path,
            validation,
        });
    }
    entries.sort_by_key(|e| e.name.to_lowercase());
    Ok(entries)
}

impl Library {
    pub fn set_dir(&mut self, dir: Option<PathBuf>) {
        if self.dir != dir {
            self.dir = dir;
            self.invalidate();
        }
    }

    fn invalidate(&mut self) {
        self.scanned = false;
        self.requested = false;
        self.entries.clear();
        self.error.clear();
        if let Some(worker) = &self.worker {
            worker.cancelled.store(true, Ordering::Relaxed);
        }
    }

    /// Request a fresh scan. Keep at most one worker per editor, even if the
    /// folder changes or the user repeatedly requests a rescan.
    pub fn scan(&mut self) {
        self.invalidate();
        self.ensure_scan();
    }

    pub fn ensure_scan(&mut self) {
        self.requested = true;
        if self.scanned || self.worker.is_some() {
            return;
        }
        let dir = self.dir.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("ambimorph-preset-scan".into())
            .spawn(move || {
                let result = scan_directory(dir.as_deref(), &worker_cancelled);
                let _ = sender.send(result);
            }) {
            Ok(_) => {
                self.worker = Some(ScanJob {
                    receiver,
                    cancelled,
                });
            }
            Err(e) => {
                self.scanned = true;
                self.error = format!("Could not start preset scanner: {e}");
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }

    pub fn poll(&mut self) {
        let Some(worker) = &self.worker else {
            return;
        };
        let result = match worker.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("Preset scanner stopped".into()),
        };
        let cancelled = worker.cancelled.load(Ordering::Relaxed);
        self.worker = None;
        if !cancelled {
            self.scanned = true;
            match result {
                Ok(entries) => self.entries = entries,
                Err(error) => self.error = error,
            }
        } else if self.requested {
            self.ensure_scan();
        }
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
        self.scan();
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
        self.scan();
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

    fn finish_scan(library: &mut Library) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while library.busy() {
            library.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn stale_scan_is_discarded_and_new_folder_is_scanned() {
        let dir = std::env::temp_dir().join(format!("ambimorph-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let old = dir.join("old");
        let new = dir.join("new");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        let preset = Preset::capture(&Settings::default(), Scope::Decay, 0, 0).unwrap();
        let json = preset.to_json().unwrap();
        std::fs::write(old.join("old.json"), &json).unwrap();
        std::fs::write(new.join("new.json"), &json).unwrap();
        let mut library = Library::default();
        library.set_dir(Some(old));
        library.ensure_scan();
        assert!(library.busy());
        library.set_dir(Some(new.clone()));
        library.ensure_scan();
        assert!(library.entries.is_empty());
        finish_scan(&mut library);
        assert_eq!(library.entries.len(), 1);
        assert_eq!(library.entries[0].name, "new");
        assert_eq!(library.entries[0].load().unwrap().scope(), Scope::Decay);
        let changed = Preset::capture(&Settings::default(), Scope::Full, 0, 0).unwrap();
        std::fs::write(new.join("new.json"), changed.to_json().unwrap()).unwrap();
        assert!(library.entries[0].load().is_err());
        std::fs::write(new.join("new.json"), "{}").unwrap();
        assert!(library.entries[0].load().is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_scan_import_delete() {
        let dir = std::env::temp_dir().join(format!("ambimorph-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut library = Library::default();
        library.set_dir(Some(dir.clone()));
        library.scan();
        finish_scan(&mut library);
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
        finish_scan(&mut library);
        assert_eq!(library.entries.len(), 2);
        let good = library
            .entries
            .iter()
            .find(|e| e.name == "Dark Decay")
            .unwrap();
        assert_eq!(good.scope(), Some(Scope::Decay));
        let broken = library.entries.iter().find(|e| e.name == "broken").unwrap();
        assert!(broken.validation.is_err());
        // Import copies a validated external file under its own name.
        let outside =
            std::env::temp_dir().join(format!("ambimorph-import-{}.json", std::process::id()));
        std::fs::write(&outside, preset.to_json().unwrap()).unwrap();
        let imported = library.import(&outside, false).ok().unwrap();
        assert!(imported.starts_with(&dir));
        assert!(library.delete(&outside).is_err());
        library.delete(&path).unwrap();
        library.scan();
        finish_scan(&mut library);
        assert_eq!(library.entries.len(), 2);
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
