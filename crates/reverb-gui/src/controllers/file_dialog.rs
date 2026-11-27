//! Native file selection, only called from the editor UI thread.
//! Moved from `wav_picker.rs`; adds JSON open/save dialogs for presets.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Wav,
    Json,
}

/// True when native dialogs exist on this platform.
pub(crate) const AVAILABLE: bool = cfg!(windows);

/// Path text field plus a Browse button for WAV files. Cancel keeps the
/// previous selection; failures are reported through `error`.
pub(crate) fn wav_path_field(ui: &mut egui::Ui, path: &mut String, error: &mut String) -> bool {
    let mut picked = false;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 90.0).max(120.0);
        ui.add_sized(
            [width, 24.0],
            egui::TextEdit::singleline(path).hint_text("Absolute path to a .wav file"),
        );
        let browse = ui
            .add_enabled(AVAILABLE, egui::Button::new("Browse..."))
            .on_disabled_hover_text("Native file selection is available on Windows.");
        if browse.clicked() {
            match open(Kind::Wav) {
                Ok(Some(selected)) => {
                    *path = selected;
                    error.clear();
                    picked = true;
                }
                Ok(None) => {} // Cancel preserves the previous selection.
                Err(message) => *error = message,
            }
        }
    });
    picked
}

/// Shows an open dialog. `Ok(None)` means the user cancelled.
pub(crate) fn open(kind: Kind) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        native::dialog(kind, false, "")
    }
    #[cfg(not(windows))]
    {
        let _ = kind;
        Ok(None)
    }
}

/// Shows a save dialog with overwrite confirmation. `Ok(None)` = cancelled.
pub(crate) fn save(kind: Kind, suggested: &str) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        native::dialog(kind, true, suggested)
    }
    #[cfg(not(windows))]
    {
        let _ = (kind, suggested);
        Ok(None)
    }
}

#[cfg(windows)]
mod native {
    use super::{Kind, decode_path};
    use std::mem::size_of;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
        OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::core::w;

    const CAPACITY: usize = 32_768;

    pub(super) fn dialog(
        kind: Kind,
        save: bool,
        suggested: &str,
    ) -> Result<Option<String>, String> {
        let mut file = vec![0_u16; CAPACITY];
        for (dst, src) in file
            .iter_mut()
            .zip(suggested.encode_utf16().take(CAPACITY - 1))
        {
            *dst = src;
        }
        // SAFETY: OPENFILENAMEW contains only integer fields, raw pointers and
        // an optional callback. Zero initializes all unused fields to valid values.
        let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        // SAFETY: This is the active window of the calling GUI thread (or null).
        dialog.hwndOwner = unsafe { GetActiveWindow() };
        let (filter, title, extension) = match (kind, save) {
            (Kind::Wav, _) => (
                w!("WAV audio (*.wav;*.wave)\0*.wav;*.wave\0\0"),
                w!("Select impulse response WAV"),
                w!("wav"),
            ),
            (Kind::Json, false) => (
                w!("AmbiMorph preset (*.json)\0*.json\0\0"),
                w!("Import AmbiMorph preset"),
                w!("json"),
            ),
            (Kind::Json, true) => (
                w!("AmbiMorph preset (*.json)\0*.json\0\0"),
                w!("Export AmbiMorph preset"),
                w!("json"),
            ),
        };
        dialog.lpstrFilter = filter;
        dialog.nFilterIndex = 1;
        dialog.lpstrFile = file.as_mut_ptr();
        dialog.nMaxFile = CAPACITY as u32;
        dialog.lpstrTitle = title;
        dialog.lpstrDefExt = extension;
        dialog.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
        dialog.Flags |= if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        };
        // SAFETY: All pointers refer to static UTF-16 strings or the writable
        // buffer, which stays alive throughout the synchronous UI-thread call.
        let accepted = unsafe {
            if save {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };
        if accepted == 0 {
            // SAFETY: Query the error of the immediately preceding dialog call.
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 {
                Ok(None)
            } else {
                Err(format!(
                    "File selection failed (Windows error 0x{code:04X})"
                ))
            };
        }
        decode_path(&file).map(Some)
    }
}

#[cfg(any(windows, test))]
fn decode_path(buffer: &[u16]) -> Result<String, String> {
    let end = buffer
        .iter()
        .position(|&unit| unit == 0)
        .filter(|&end| end != 0)
        .ok_or("Windows returned an empty or unterminated path")?;
    String::from_utf16(&buffer[..end]).map_err(|_| "Path is not valid Unicode".into())
}

#[cfg(test)]
mod tests {
    use super::decode_path;

    #[test]
    fn unicode_path_preserves_spaces_and_ignores_buffer_padding() {
        let path = r"C:\IR素材\Hall A.wav";
        let mut buffer: Vec<u16> = path.encode_utf16().collect();
        buffer.extend([0, 0, 42]);
        assert_eq!(decode_path(&buffer).unwrap(), path);
    }

    #[test]
    fn invalid_dialog_paths_are_rejected() {
        assert!(decode_path(&[0]).is_err());
        assert!(decode_path(&[65]).is_err());
        assert!(decode_path(&[0xd800, 0]).is_err());
    }
}
