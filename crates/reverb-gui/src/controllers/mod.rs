//! Editor-side controllers: worker threads, history, files and preferences.
//! None of these run in, or block, the audio callback.
pub(crate) mod atomic_file;
pub(crate) mod diagnostics;
pub(crate) mod file_dialog;
pub(crate) mod graph;
pub(crate) mod history;
pub(crate) mod ir_jobs;
pub(crate) mod prefs;
pub(crate) mod preset_library;
pub(crate) mod wav_picker;
