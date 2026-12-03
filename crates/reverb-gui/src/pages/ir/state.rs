//! IR page state: slots, explicit limits and offline worker jobs.
use super::analysis::Measurement;
use super::generate;
use crate::controllers::ir_jobs::{IrJob, describe};
use crate::widgets::waveform::{Cache, View};
use crate::widgets::{caption, top_row};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_hybrid::render::{RenderRecipe, render_algorithmic};
use reverb_ir::offline::{
    ALGORITHM_VERSION, BandMeasurement, DecayAnalysis, Edit, EditRecipe, Limits,
    generate_procedural, generate_room, render_edits,
};
use reverb_ir::{IrAsset, WavLimits, load_wav};
use reverb_presets::Settings;
use std::path::Path;
use std::sync::Arc;

pub(super) const RENDER_DELAY: f64 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SlotId {
    #[default]
    A,
    B,
    Morph,
}

impl SlotId {
    pub(super) fn index(self) -> usize {
        self as usize
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::A => "IR A",
            Self::B => "IR B",
            Self::Morph => "Morph result",
        }
    }
}

pub(super) enum Output {
    Source {
        asset: Arc<IrAsset>,
        source: String,
    },
    Rendered {
        asset: Arc<IrAsset>,
        edits: Vec<Edit>,
    },
    Analysis(Measurement),
}

#[derive(Default)]
pub(super) struct Slot {
    pub(super) source: String,
    pub(super) original: Option<Arc<IrAsset>>,
    pub(super) result: Option<Arc<IrAsset>>,
    pub(super) rendered: Vec<Edit>,
    pub(super) edits: Vec<Edit>,
    pub(super) changed_at: f64,
    pub(super) job: Option<IrJob<Output>>,
    pub(super) superseded: bool,
    pub(super) failed_edits: Option<Vec<Edit>>,
    rendering_edits: Option<Vec<Edit>>,
    pub(super) error: String,
    analysis: Option<Measurement>,
}

impl Slot {
    fn replace_result(&mut self, asset: Arc<IrAsset>) {
        self.result = Some(asset);
        self.analysis = None;
    }

    pub(super) fn analysis_for(
        &self,
        edges: &[f64],
        config: DecayAnalysis,
    ) -> Option<&[BandMeasurement]> {
        let result = self.result.as_ref()?;
        self.analysis.as_ref()?.matching(result, edges, config)
    }

    pub(super) fn needs_render(&self) -> bool {
        self.original.is_some() && self.edits != self.rendered
    }
}

/// Bounded audition profile; editable, not a final product resource policy.
pub(crate) struct LimitsInput {
    pub frames: String,
    pub work: String,
    pub file_bytes: String,
}

impl Default for LimitsInput {
    fn default() -> Self {
        Self {
            frames: "524288".into(),
            work: "134217728".into(),
            file_bytes: "16777216".into(),
        }
    }
}

impl LimitsInput {
    pub fn parse(&self) -> Result<Limits, String> {
        Ok(Limits {
            max_frames: self
                .frames
                .trim()
                .parse()
                .map_err(|_| "Enter an explicit Max frames limit")?,
            max_work: self
                .work
                .trim()
                .parse()
                .map_err(|_| "Enter an explicit Max work units limit")?,
        })
    }
    pub fn file_bytes(&self) -> Result<usize, String> {
        self.file_bytes
            .trim()
            .parse()
            .map_err(|_| "Enter an explicit Max file bytes limit".into())
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        top_row(ui, |ui| {
            for (label, value, hint) in [
                ("Max frames", &mut self.frames, "e.g. 100000"),
                ("Max work units", &mut self.work, "e.g. 20000000"),
                ("Max file bytes", &mut self.file_bytes, "e.g. 4000000"),
            ] {
                ui.vertical(|ui| {
                    caption(ui, label);
                    ui.add_sized(
                        [130.0, 24.0],
                        egui::TextEdit::singleline(value).hint_text(hint),
                    );
                });
            }
        });
    }
}

pub(super) struct MorphForm {
    pub(super) delay_a: usize,
    pub(super) delay_b: usize,
    pub(super) gain_a: f64,
    pub(super) gain_b: f64,
    pub(super) invert_a: bool,
    pub(super) invert_b: bool,
    pub(super) amount: f64,
}

impl Default for MorphForm {
    fn default() -> Self {
        Self {
            delay_a: 0,
            delay_b: 0,
            gain_a: 1.0,
            gain_b: 1.0,
            invert_a: false,
            invert_b: false,
            amount: 0.5,
        }
    }
}

pub(crate) struct IrPage {
    pub(super) active: SlotId,
    pub(super) slots: [Slot; 3],
    pub(crate) limits: LimitsInput,
    pub(super) path: String,
    pub(super) picker: Option<(SlotId, crate::controllers::wav_picker::Picker)>,
    pub(super) show_original: bool,
    pub(super) view: View,
    pub(super) cache: Cache,
    pub(super) generate: generate::Form,
    pub(super) morph: MorphForm,
    pub(super) analysis_edges: Vec<f64>,
    pub(super) analysis: DecayAnalysis,
    pub(super) json: String,
    pub(super) message: String,
    pub(super) library: super::library::Library,
}

impl Default for IrPage {
    fn default() -> Self {
        Self {
            active: SlotId::A,
            slots: Default::default(),
            limits: LimitsInput::default(),
            path: String::new(),
            picker: None,
            show_original: false,
            view: View::default(),
            cache: Cache::default(),
            generate: generate::Form::default(),
            morph: MorphForm::default(),
            analysis_edges: vec![500.0, 2000.0],
            analysis: DecayAnalysis {
                upper_db: -5.0,
                lower_db: -25.0,
                min_points: 64,
                min_r_squared: 0.9,
            },
            json: String::new(),
            message: String::new(),
            library: super::library::Library::default(),
        }
    }
}

impl IrPage {
    /// A completed, up-to-date edited asset; never use a stale preview.
    pub(crate) fn hybrid_asset(&self, index: usize) -> Option<Arc<IrAsset>> {
        let slot = self.slots.get(index)?;
        if slot.job.is_some() || slot.needs_render() {
            return None;
        }
        slot.result.clone()
    }
    pub(crate) fn hybrid_source(
        &self,
        index: usize,
    ) -> Option<reverb_hybrid::asset_state::EditSource> {
        let slot = self.slots.get(index)?;
        if slot.job.is_some() || slot.needs_render() || slot.rendered.is_empty() {
            return None;
        }
        let original = slot.original.clone()?;
        Some(reverb_hybrid::asset_state::EditSource {
            recipe: EditRecipe {
                version: ALGORITHM_VERSION,
                original_id: original.content_id(),
                edits: slot.rendered.clone(),
            },
            original,
        })
    }

    /// Explicitly replace the editor's A/B drafts from a saved graph snapshot.
    pub(crate) fn restore_hybrid(&mut self, config: &reverb_hybrid::preview::PreviewConfig) {
        self.picker = None;
        for (dst, saved) in self.slots[..2].iter_mut().zip(&config.slots) {
            if let Some(saved) = saved {
                let (original, edits) = saved.source.as_ref().map_or_else(
                    || (saved.asset.clone(), Vec::new()),
                    |source| (source.original.clone(), source.recipe.edits.clone()),
                );
                *dst = Slot {
                    source: "Restored hybrid snapshot".into(),
                    original: Some(original),
                    result: Some(saved.asset.clone()),
                    rendered: edits.clone(),
                    edits,
                    ..Slot::default()
                };
            } else {
                *dst = Slot::default();
            }
        }
        self.view = View::default();
        self.cache = Cache::default();
    }

    pub(crate) fn busy(&self) -> bool {
        // Pending recipe renders are started by the host's periodic repaint.
        self.picker.is_some()
            || self.slots.iter().any(|s| {
                s.job.is_some() || (s.needs_render() && s.failed_edits.as_ref() != Some(&s.edits))
            })
    }

    pub(super) fn poll(&mut self) -> [bool; 2] {
        let mut loaded = [false; 2];
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let Some(job) = &slot.job else { continue };
            let Some(result) = job.poll() else { continue };
            let cancelled = job.cancelled();
            let audition = job.label == "load";
            let rendering = job.label == "render";
            let rendered_recipe = slot.rendering_edits.take();
            slot.job = None;
            if std::mem::take(&mut slot.superseded)
                || (rendering && rendered_recipe.as_ref() != Some(&slot.edits))
            {
                continue;
            }
            if cancelled {
                if rendering {
                    slot.failed_edits = Some(slot.edits.clone());
                }
                slot.error = "Cancelled; previous preview retained".into();
                continue;
            }
            match result {
                Ok(Output::Source { asset, source }) => {
                    if audition && index < 2 {
                        loaded[index] = true;
                    }
                    slot.failed_edits = None;
                    slot.original = Some(Arc::clone(&asset));
                    slot.replace_result(asset);
                    slot.source = source;
                    let had_steps = !slot.edits.is_empty();
                    slot.edits.clear();
                    slot.rendered.clear();
                    slot.error = if had_steps {
                        "New source: the previous recipe was cleared".into()
                    } else {
                        String::new()
                    };
                }
                Ok(Output::Rendered { asset, edits }) => {
                    slot.failed_edits = None;
                    slot.replace_result(asset);
                    slot.rendered = edits;
                    slot.error.clear();
                }
                Ok(Output::Analysis(measurement)) => {
                    slot.analysis = Some(measurement);
                    slot.error.clear();
                }
                Err(error) => {
                    if rendering {
                        slot.failed_edits = Some(slot.edits.clone());
                    }
                    slot.error = error;
                }
            }
        }
        loaded
    }

    /// Starts a render when the recipe settled; supersedes stale renders.
    pub(super) fn schedule_renders(&mut self, now: f64) {
        let limits = self.limits.parse();
        for slot in &mut self.slots {
            if let Some(job) = &slot.job {
                if job.label == "render"
                    && !slot.superseded
                    && slot.rendering_edits.as_ref() != Some(&slot.edits)
                {
                    job.cancel();
                    slot.superseded = true;
                }
                continue;
            }
            if !slot.needs_render() {
                slot.failed_edits = None;
                continue;
            }
            if slot.failed_edits.as_ref() == Some(&slot.edits) {
                continue;
            }
            if now - slot.changed_at < RENDER_DELAY {
                continue;
            }
            let Some(original) = slot.original.clone() else {
                continue;
            };
            if slot.edits.is_empty() {
                slot.replace_result(original);
                slot.rendered.clear();
                continue;
            }
            let limits = match &limits {
                Ok(limits) => *limits,
                Err(e) => {
                    slot.error = format!("{e} to render the recipe");
                    slot.failed_edits = Some(slot.edits.clone());
                    continue;
                }
            };
            let edits = slot.edits.clone();
            match IrJob::spawn("render", limits, move |job| {
                let recipe = EditRecipe {
                    version: ALGORITHM_VERSION,
                    original_id: original.content_id(),
                    edits: edits.clone(),
                };
                let asset = render_edits(&original, &recipe, job).map_err(describe)?;
                Ok(Output::Rendered {
                    asset: Arc::new(asset),
                    edits,
                })
            }) {
                Ok(job) => {
                    slot.rendering_edits = Some(slot.edits.clone());
                    slot.job = Some(job);
                }
                Err(e) => {
                    slot.error = e;
                    slot.failed_edits = Some(slot.edits.clone());
                }
            }
        }
    }

    pub(super) fn start(
        &mut self,
        target: SlotId,
        label: &str,
        work: impl FnOnce(&mut reverb_ir::offline::Job<'_>) -> Result<Output, String> + Send + 'static,
    ) {
        let slot = &mut self.slots[target.index()];
        if slot.job.is_some() {
            slot.error = "Wait for or cancel the running job first".into();
            return;
        }
        match self
            .limits
            .parse()
            .and_then(|limits| IrJob::spawn(label, limits, work))
        {
            Ok(job) => {
                slot.job = Some(job);
                slot.error.clear();
            }
            Err(e) => slot.error = e,
        }
    }

    pub(super) fn load(&mut self, target: SlotId, path: String) {
        let file_bytes = match self.limits.file_bytes() {
            Ok(bytes) => bytes,
            Err(e) => {
                self.slots[target.index()].error = e;
                return;
            }
        };
        if path.trim().is_empty() {
            self.slots[target.index()].error = "Choose a WAV file first".into();
            return;
        }
        self.view = View::default();
        self.start(target, "load", move |job| {
            job.step(1).map_err(describe)?;
            let asset = load_wav(
                Path::new(&path),
                WavLimits {
                    max_file_bytes: file_bytes,
                    max_frames: job.max_frames(),
                },
            )
            .map_err(|e| format!("WAV: {}", describe(e)))?;
            job.frames(asset.frames(), asset.channels().len())
                .map_err(describe)?;
            let name = Path::new(&path)
                .file_name()
                .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            Ok(Output::Source {
                asset: Arc::new(asset),
                source: format!("WAV: {name}"),
            })
        });
    }
}

pub(super) fn start_generation(page: &mut IrPage, draft: &Settings, spec: PrepareSpec, rate: u32) {
    let target = page.active;
    page.view = View::default();
    match page.generate.kind {
        generate::Kind::Procedural => {
            let config = page.generate.procedural(rate);
            page.start(target, "procedural", move |job| {
                let asset = generate_procedural(&config, job).map_err(describe)?;
                Ok(Output::Source {
                    asset: Arc::new(asset),
                    source: format!("Procedural (seed {})", config.seed),
                })
            });
        }
        generate::Kind::Room => {
            let config = page.generate.room(rate);
            page.start(target, "room", move |job| {
                let asset = generate_room(&config, job).map_err(describe)?;
                Ok(Output::Source {
                    asset: Arc::new(asset),
                    source: format!(
                        "Room {:.1}×{:.1}×{:.1} m",
                        config.dimensions_m[0], config.dimensions_m[1], config.dimensions_m[2]
                    ),
                })
            });
        }
        generate::Kind::Render => {
            let recipe = RenderRecipe {
                version: ALGORITHM_VERSION,
                settings: draft.clone(),
                spec: PrepareSpec::new(
                    spec.sample_rate().round(),
                    spec.max_block_size(),
                    spec.layout(),
                )
                .unwrap_or(spec),
                frames: page.generate.frames,
                stimulus: page.generate.stimulus,
            };
            let layout = match spec.layout() {
                BusLayout::MonoToStereo => "mono",
                BusLayout::StereoToStereo => "stereo",
            };
            page.start(target, "FDN render", move |job| {
                let rendered = render_algorithmic(&recipe, job).map_err(describe)?;
                Ok(Output::Source {
                    asset: Arc::new(rendered.asset),
                    source: format!("FDN render ({layout})"),
                })
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restoring_original_invalidates_edited_analysis() {
        let mut page = IrPage::default();
        let original = Arc::new(IrAsset::from_channels(48_000, vec![vec![0.25; 64]], 64).unwrap());
        let edited = Arc::new(IrAsset::from_channels(48_000, vec![vec![0.5; 64]], 64).unwrap());
        let slot = &mut page.slots[0];
        slot.original = Some(original.clone());
        slot.replace_result(edited.clone());
        slot.rendered = vec![Edit::GainDb(6.0)];
        slot.analysis = Some(Measurement {
            asset_id: edited.content_id(),
            edges: page.analysis_edges.clone(),
            config: page.analysis,
            bands: Vec::new(),
        });
        assert!(
            slot.analysis_for(&page.analysis_edges, page.analysis)
                .is_some()
        );
        page.schedule_renders(1.0);
        let slot = &page.slots[0];
        assert_eq!(
            slot.result.as_ref().unwrap().content_id(),
            original.content_id()
        );
        assert!(slot.analysis.is_none());
    }

    #[test]
    fn unchanged_inflight_recipe_is_not_cancelled() {
        let mut page = IrPage::default();
        let original = Arc::new(IrAsset::from_channels(48_000, vec![vec![0.25; 64]], 64).unwrap());
        let slot = &mut page.slots[0];
        slot.original = Some(original.clone());
        slot.result = Some(original);
        slot.edits = vec![Edit::GainDb(6.0)];
        page.schedule_renders(1.0);
        assert!(page.slots[0].job.is_some());
        page.schedule_renders(1.1);
        assert!(!page.slots[0].job.as_ref().unwrap().cancelled());
        page.slots[0].edits = vec![Edit::Reverse];
        page.schedule_renders(1.2);
        assert!(page.slots[0].job.as_ref().unwrap().cancelled());
        assert!(page.slots[0].superseded);
    }
}
