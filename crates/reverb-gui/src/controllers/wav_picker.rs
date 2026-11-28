//! Run the Windows file picker in a separate process. A modal shell dialog
//! must not pump the DAW editor's window messages while egui is drawing.
#[cfg(any(windows, test))]
use std::path::Path;

pub(crate) const AVAILABLE: bool = cfg!(windows);

#[cfg(windows)]
pub(crate) use windows::Picker;

#[cfg(not(windows))]
pub(crate) struct Picker;

#[cfg(not(windows))]
impl Picker {
    pub(crate) fn start() -> Result<Self, String> {
        Err("Native WAV selection is available on Windows; enter a path instead".into())
    }

    pub(crate) fn poll(&mut self) -> Option<Result<Option<String>, String>> {
        None
    }
}

#[cfg(any(windows, test))]
fn selected_path(bytes: &[u8]) -> Result<Option<String>, String> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let path = String::from_utf8(bytes.to_vec()).map_err(|_| "Invalid file picker encoding")?;
    if !Path::new(&path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("wave"))
    {
        return Err("Select a WAV file".into());
    }
    Ok(Some(path))
}

#[cfg(windows)]
mod windows {
    use super::selected_path;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // No user-provided path is interpolated into the command. The dialog
    // returns the exact UTF-8 path without a trailing newline.
    const SCRIPT: &str = r#"$ErrorActionPreference = 'Stop';
Add-Type -AssemblyName System.Windows.Forms;
$d = New-Object System.Windows.Forms.OpenFileDialog;
$d.Filter = 'WAV audio (*.wav;*.wave)|*.wav;*.wave';
$d.Title = 'Select impulse response WAV';
$d.CheckFileExists = $true;
$d.Multiselect = $false;
try {
    if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false);
        [Console]::Write($d.FileName);
    }
} finally { $d.Dispose() }"#;

    pub(crate) struct Picker {
        child: Child,
        output: Option<File>,
        path: PathBuf,
    }

    impl Picker {
        pub(crate) fn start() -> Result<Self, String> {
            let root =
                std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable")?;
            let exe = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let (path, output) = loop {
                let id = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("ambimorph-wav-{}-{id}.tmp", std::process::id()));
                match OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(&path)
                {
                    Ok(file) => break (path, file),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(format!("Could not create picker output: {e}")),
                }
            };
            let launch = output.try_clone().and_then(|stdout| {
                Command::new(exe)
                    .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", SCRIPT])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(stdout))
                    .stderr(Stdio::null())
                    .spawn()
            });
            match launch {
                Ok(child) => Ok(Self {
                    child,
                    output: Some(output),
                    path,
                }),
                Err(e) => {
                    drop(output);
                    let _ = std::fs::remove_file(path);
                    Err(format!(
                        "Could not launch WAV picker: {e}; enter a path instead"
                    ))
                }
            }
        }

        pub(crate) fn poll(&mut self) -> Option<Result<Option<String>, String>> {
            match self.child.try_wait() {
                Ok(None) => None,
                Ok(Some(status)) if status.success() => Some(self.read_selection()),
                Ok(Some(status)) => Some(Err(format!(
                    "WAV picker failed ({status}); enter a path instead"
                ))),
                Err(e) => Some(Err(format!("WAV picker status: {e}"))),
            }
        }

        fn read_selection(&mut self) -> Result<Option<String>, String> {
            let file = self.output.as_mut().ok_or("Picker output unavailable")?;
            file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            file.take(131_073)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 131_072 {
                return Err("File picker path exceeds limit".into());
            }
            selected_path(&bytes)
        }
    }

    impl Drop for Picker {
        fn drop(&mut self) {
            if !matches!(self.child.try_wait(), Ok(Some(_))) && self.child.kill().is_ok() {
                let _ = self.child.wait();
            }
            drop(self.output.take());
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::selected_path;

    #[test]
    fn picker_preserves_unicode_and_cancel() {
        let path = r"C:\IR 素材\Hall A.WAV";
        assert_eq!(selected_path(path.as_bytes()), Ok(Some(path.into())));
        assert_eq!(selected_path(b""), Ok(None));
        assert!(selected_path(b"bad.txt").is_err());
        assert!(selected_path(&[0xff]).is_err());
    }
}
