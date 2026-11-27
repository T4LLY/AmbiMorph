//! Provisional offline preview, intentionally disconnected from live audio.
use reverb_ir::offline::{
    ALGORITHM_VERSION, Alignment, EditRecipe, Job, JobControl, Limits, Procedural, Room,
    generate_procedural, generate_room, morph, render_edits, waveform,
};
use reverb_ir::{IrAsset, WavLimits, load_wav};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Load,
    Edit,
    Procedural,
    Room,
    Morph,
}

#[derive(serde::Deserialize)]
struct MorphRequest {
    alignment: Alignment,
    amount: f64,
}

struct Preview {
    original: Arc<IrAsset>,
    result: Arc<IrAsset>,
    waveform: Vec<Vec<[f32; 2]>>,
}

type Completion = Arc<Mutex<Option<Result<Preview, String>>>>;
struct Running {
    control: Arc<JobControl>,
    completion: Completion,
}

#[derive(Default)]
pub(crate) struct IrPreview {
    mode: Mode,
    path: String,
    json: String,
    max_frames: String,
    max_work: String,
    max_file_bytes: String,
    result: Option<Preview>,
    running: Option<Running>,
    error: String,
}

impl Drop for IrPreview {
    fn drop(&mut self) {
        if let Some(running) = &self.running {
            running.control.cancel();
        }
    }
}

impl IrPreview {
    fn start(&mut self) -> Result<(), String> {
        let limits = Limits {
            max_frames: self
                .max_frames
                .parse()
                .map_err(|_| "Enter an explicit frame limit")?,
            max_work: self
                .max_work
                .parse()
                .map_err(|_| "Enter an explicit work-unit limit")?,
        };
        let file_limit = if matches!(self.mode, Mode::Load | Mode::Morph) {
            self.max_file_bytes
                .parse()
                .map_err(|_| "Enter an explicit file byte limit")?
        } else {
            0
        };
        let original = self.result.as_ref().map(|p| Arc::clone(&p.original));
        let processed = self.result.as_ref().map(|p| Arc::clone(&p.result));
        let mode = self.mode;
        let path = self.path.clone();
        let json = self.json.clone();
        let control = Arc::new(JobControl::default());
        let completion: Completion = Arc::new(Mutex::new(None));
        let worker_control = Arc::clone(&control);
        let worker_completion = Arc::clone(&completion);
        let _worker = std::thread::Builder::new()
            .name("ambimorph-ir-preview".into())
            .spawn(move || {
                let mut job = Job::new(limits, &worker_control);
                let result = (|| -> Result<Preview, String> {
                    job.step(1).map_err(debug_error)?;
                    let load = || {
                        load_wav(
                            Path::new(&path),
                            WavLimits {
                                max_file_bytes: file_limit,
                                max_frames: limits.max_frames,
                            },
                        )
                        .map(Arc::new)
                        .map_err(debug_error)
                    };
                    let (original, result) = match mode {
                        Mode::Load => {
                            let asset = load()?;
                            (Arc::clone(&asset), asset)
                        }
                        Mode::Edit => {
                            let asset = original.ok_or("Load or generate an original first")?;
                            let recipe: EditRecipe =
                                serde_json::from_str(&json).map_err(debug_error)?;
                            let edited =
                                render_edits(&asset, &recipe, &mut job).map_err(debug_error)?;
                            (asset, Arc::new(edited))
                        }
                        Mode::Procedural => {
                            let config: Procedural =
                                serde_json::from_str(&json).map_err(debug_error)?;
                            let asset = Arc::new(
                                generate_procedural(&config, &mut job).map_err(debug_error)?,
                            );
                            (Arc::clone(&asset), asset)
                        }
                        Mode::Room => {
                            let config: Room = serde_json::from_str(&json).map_err(debug_error)?;
                            let asset =
                                Arc::new(generate_room(&config, &mut job).map_err(debug_error)?);
                            (Arc::clone(&asset), asset)
                        }
                        Mode::Morph => {
                            let a = processed.ok_or("Prepare the first IR before morphing")?;
                            let b = load()?;
                            let request: MorphRequest =
                                serde_json::from_str(&json).map_err(debug_error)?;
                            let asset = Arc::new(
                                morph(&a, &b, request.alignment, request.amount, &mut job)
                                    .map_err(debug_error)?,
                            );
                            (Arc::clone(&asset), asset)
                        }
                    };
                    let waveform = waveform(&result, 256, &mut job).map_err(debug_error)?;
                    job.step(1).map_err(debug_error)?;
                    Ok(Preview {
                        original,
                        result,
                        waveform,
                    })
                })();
                if let Ok(mut slot) = worker_completion.lock() {
                    *slot = Some(result);
                }
            })
            .map_err(debug_error)?;
        self.running = Some(Running {
            control,
            completion,
        });
        Ok(())
    }

    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        if let Some(running) = &self.running {
            let completed = running
                .completion
                .try_lock()
                .ok()
                .and_then(|mut v| v.take());
            if let Some(result) = completed {
                let cancelled = running.control.is_cancelled();
                self.running = None;
                if cancelled {
                    self.error = "Cancelled; previous preview retained".into();
                } else {
                    match result {
                        Ok(result) => {
                            self.result = Some(result);
                            self.error.clear();
                        }
                        Err(error) => self.error = error,
                    }
                }
            }
        }
        ui.heading("IR preparation — offline preview");
        ui.label("Experimental, not connected to the live Wet path. Explicit limits required; JSON recipe values are not product defaults.");
        ui.horizontal_wrapped(|ui| {
            for (mode, name) in [
                (Mode::Load, "Load WAV"),
                (Mode::Edit, "Edit"),
                (Mode::Procedural, "Procedural"),
                (Mode::Room, "Room"),
                (Mode::Morph, "Morph"),
            ] {
                ui.selectable_value(&mut self.mode, mode, name);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Max frames");
            ui.text_edit_singleline(&mut self.max_frames);
        });
        ui.horizontal(|ui| {
            ui.label("Max work units");
            ui.text_edit_singleline(&mut self.max_work);
        });
        if matches!(self.mode, Mode::Load | Mode::Morph) {
            ui.horizontal(|ui| {
                ui.label("Max file bytes");
                ui.text_edit_singleline(&mut self.max_file_bytes);
            });
            ui.label(if self.mode == Mode::Morph {
                "Second WAV path (same rate and channel order)"
            } else {
                "WAV path"
            });
            super::wav_picker::draw(ui, &mut self.path, &mut self.error);
        }
        if self.mode != Mode::Load {
            if self.mode == Mode::Edit
                && ui.button("Create empty edit recipe").clicked()
                && let Some(result) = &self.result
            {
                match serde_json::to_string_pretty(&EditRecipe {
                    version: ALGORITHM_VERSION,
                    original_id: result.original.content_id(),
                    edits: Vec::new(),
                }) {
                    Ok(json) => self.json = json,
                    Err(error) => self.error = debug_error(error),
                }
            }
            ui.label("Recipe JSON (see phase-7-status.md for the candidate schema)");
            ui.text_edit_multiline(&mut self.json);
        }
        if let Some(running) = &self.running {
            ui.label(format!(
                "Work units completed: {}",
                running.control.completed()
            ));
            if ui.button("Cancel").clicked() {
                running.control.cancel();
            }
        } else if ui.button("Prepare preview").clicked() {
            self.error = self.start().err().unwrap_or_default();
        }
        if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
        }
        if let Some(result) = &self.result {
            ui.label(format!(
                "Prepared: {} ch / {} frames / {} Hz / ID {:016x}",
                result.result.channels().len(),
                result.result.frames(),
                result.result.sample_rate(),
                result.result.content_id()
            ));
            for channel in &result.waveform {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(100.0), 70.0),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
                let peak = channel
                    .iter()
                    .flatten()
                    .map(|v| v.abs())
                    .fold(0.0_f32, f32::max)
                    .max(f32::MIN_POSITIVE);
                for (i, [lo, hi]) in channel.iter().copied().enumerate() {
                    let x = rect.left() + (i as f32 + 0.5) / channel.len() as f32 * rect.width();
                    let y = |v: f32| rect.center().y - (v / peak) * rect.height() * 0.45;
                    painter.line_segment(
                        [egui::pos2(x, y(lo)), egui::pos2(x, y(hi))],
                        egui::Stroke::new(1.0, egui::Color32::LIGHT_BLUE),
                    );
                }
            }
            ui.label("Each preview channel is visually peak-scaled; audio data is not normalized.");
        }
    }
}

fn debug_error(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}
