//! Bounded, non-recursive folder index. No WAV decoding on the GUI thread.
use crate::controllers::ir_jobs::{IrJob, describe};
use crate::controllers::prefs::PrefsStore;
use reverb_ir::offline::Limits;
use std::path::{Path, PathBuf};

const MAX_FOLDERS: usize = 16;
const MAX_ENTRIES: u64 = 20_000;

#[derive(Default)]
pub(super) struct Library {
    folder: String,
    query: String,
    favorites_only: bool,
    entries: Vec<PathBuf>,
    selected: Option<PathBuf>,
    job: Option<IrJob<Vec<PathBuf>>>,
    initialized: bool,
    error: String,
}

fn is_wav(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("wave"))
}

impl Library {
    fn refresh(&mut self, folders: Vec<PathBuf>) {
        self.initialized = true;
        self.job = None;
        self.error.clear();
        match IrJob::spawn(
            "IR library",
            Limits {
                max_frames: 1,
                max_work: MAX_ENTRIES,
            },
            move |job| {
                let mut paths = Vec::new();
                for folder in folders.into_iter().take(MAX_FOLDERS) {
                    for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
                        job.step(1).map_err(describe)?;
                        let entry = entry.map_err(|e| e.to_string())?;
                        let path = entry.path();
                        if is_wav(&path) && entry.file_type().map_err(|e| e.to_string())?.is_file()
                        {
                            paths.push(path);
                        }
                    }
                }
                paths.sort();
                paths.dedup();
                Ok(paths)
            },
        ) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = e,
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, prefs: &mut PrefsStore) -> Option<String> {
        if !self.initialized {
            self.refresh(prefs.prefs.ir_folders.clone());
        }
        if let Some(result) = self.job.as_ref().and_then(IrJob::poll) {
            self.job = None;
            match result {
                Ok(entries) => self.entries = entries,
                Err(e) => self.error = e,
            }
        }
        if self.job.is_some() {
            ui.spinner();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.folder).hint_text("Absolute IR folder path"),
            );
            if ui.button("Add folder").clicked() {
                let path = PathBuf::from(self.folder.trim());
                if !path.is_absolute() {
                    self.error = "Enter an absolute folder path".into();
                } else if !prefs.prefs.ir_folders.contains(&path)
                    && prefs.prefs.ir_folders.len() < MAX_FOLDERS
                {
                    prefs.prefs.ir_folders.push(path);
                    prefs.save();
                    self.folder.clear();
                    self.refresh(prefs.prefs.ir_folders.clone());
                }
            }
            if ui.button("Refresh").clicked() {
                self.refresh(prefs.prefs.ir_folders.clone());
            }
        });
        let mut remove = None;
        for (i, folder) in prefs.prefs.ir_folders.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(folder.display().to_string());
                if ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            prefs.prefs.ir_folders.remove(i);
            prefs.save();
            self.entries.clear();
            self.refresh(prefs.prefs.ir_folders.clone());
        }
        ui.label("Folder contents only (non-recursive). Select a WAV to load & audition.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search WAVs"));
            ui.checkbox(&mut self.favorites_only, "Favorites");
        });
        let query = self.query.to_lowercase();
        let filtered: Vec<&PathBuf> = self
            .entries
            .iter()
            .filter(|path| {
                (!self.favorites_only || prefs.prefs.ir_favorites.contains(*path))
                    && path.to_string_lossy().to_lowercase().contains(&query)
            })
            .collect();
        let mut picked = None;
        let current = self
            .selected
            .as_ref()
            .and_then(|p| filtered.iter().position(|f| *f == p));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    current.is_some_and(|i| i > 0),
                    egui::Button::new("Previous"),
                )
                .clicked()
            {
                picked = current.and_then(|i| i.checked_sub(1));
            }
            if ui
                .add_enabled(
                    !filtered.is_empty() && current.is_none_or(|i| i + 1 < filtered.len()),
                    egui::Button::new("Next"),
                )
                .clicked()
            {
                picked = Some(current.map_or(0, |i| i + 1));
            }
            ui.label(format!("{} WAVs", filtered.len()));
        });
        let mut favorite = None;
        egui::ScrollArea::vertical()
            .id_salt("ir_library_list")
            .max_height(180.0)
            .show_rows(ui, 25.0, filtered.len(), |ui, rows| {
                for i in rows {
                    let path = filtered[i];
                    ui.push_id(path, |ui| {
                        ui.horizontal(|ui| {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            if ui
                                .selectable_label(current == Some(i), name.as_ref())
                                .on_hover_text(path.display().to_string())
                                .clicked()
                            {
                                picked = Some(i);
                            }
                            let star = if prefs.prefs.ir_favorites.contains(path) {
                                "★"
                            } else {
                                "☆"
                            };
                            if ui.small_button(star).clicked() {
                                favorite = Some(path.clone());
                            }
                        });
                    });
                }
            });
        if let Some(path) = favorite {
            if !prefs.prefs.ir_favorites.remove(&path) {
                prefs.prefs.ir_favorites.insert(path);
            }
            prefs.save();
        }
        if !self.error.is_empty() {
            crate::theme::error(ui, &self.error);
        }
        if !prefs.error.is_empty() {
            crate::theme::error(ui, &prefs.error);
        }
        let path = filtered.get(picked?).map(|p| (*p).clone())?;
        self.selected = Some(path.clone());
        Some(path.to_string_lossy().into_owned())
    }
}
