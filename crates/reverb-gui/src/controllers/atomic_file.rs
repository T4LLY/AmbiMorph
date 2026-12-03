//! Shared editor-side file publication. Never called by the audio callback.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn temporary(parent: &Path) -> io::Result<(Temporary, File)> {
    loop {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".ambimorph-{}-{id}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((Temporary(path), file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Atomically publishes a complete sibling file. No-overwrite is enforced by
/// the filesystem at publication, not by an earlier existence check.
pub(super) fn write(path: &Path, bytes: &[u8], overwrite: bool) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    let parent = parent.unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let (temporary, mut file) = temporary(parent)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    result?;
    if overwrite {
        fs::rename(&temporary.0, path)
    } else {
        publish_new(&temporary.0, path)
    }
}

#[cfg(not(windows))]
fn publish_new(source: &Path, destination: &Path) -> io::Result<()> {
    // A hard link creates the destination atomically only if it is absent.
    // Temporary::drop removes the original link, including on failure.
    fs::hard_link(source, destination)
}

#[cfg(windows)]
fn publish_new(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    // Use the canonical parent to support extended-length Windows paths;
    // do not canonicalize the destination itself (which must not exist).
    let parent = fs::canonicalize(source.parent().unwrap_or_else(|| Path::new(".")))?;
    let source = parent.join(source.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let destination = parent.join(destination.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut value: Vec<_> = path.as_os_str().encode_wide().collect();
        if value.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        value.push(0);
        Ok(value)
    }
    let source = wide(&source)?;
    let destination = wide(&destination)?;
    // SAFETY: Both buffers are NUL-terminated and live for the call. Flags=0
    // disallows replacing an existing destination or copying across volumes.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::controllers) struct TestDir(pub PathBuf);

    impl TestDir {
        pub(in crate::controllers) fn new() -> Self {
            loop {
                let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir()
                    .join(format!("ambimorph-file-test-{}-{id}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("test directory: {e}"),
                }
            }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn no_overwrite_is_atomic_and_temporary_files_are_removed() {
        let dir = TestDir::new();
        let path = dir.0.join("preset.json");
        let start = std::sync::Barrier::new(2);
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                start.wait();
                write(&path, b"first", false)
            });
            let b = scope.spawn(|| {
                start.wait();
                write(&path, b"second", false)
            });
            (a.join().unwrap(), b.join().unwrap())
        });
        let expected: &[u8] = if let Err(error) = a {
            assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
            b.unwrap();
            b"second"
        } else {
            assert_eq!(b.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
            b"first"
        };
        assert_eq!(fs::read(&path).unwrap(), expected);
        write(&path, b"replacement", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}
