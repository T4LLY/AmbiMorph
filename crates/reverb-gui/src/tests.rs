//! Headless smoke tests: every page renders at the default and minimum
//! editor sizes, and edits flow through the synchronization path.
use crate::editor::state::Page;
use crate::{Actions, EditorModel, HostParam, HostRequest, Snapshot};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_presets::Settings;
use std::time::{Duration, Instant};

struct Host {
    settings: Settings,
    gain: f32,
    modulation_depth: f32,
    bypass: bool,
    freeze: u32,
    measure: bool,
}

impl Host {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            gain: 0.0,
            modulation_depth: 100.0,
            bypass: false,
            freeze: 0,
            measure: true,
        }
    }
}

fn config_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ambimorph-gui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn frame(
    ctx: &egui::Context,
    model: &mut EditorModel,
    host: &mut Host,
    size: egui::Vec2,
    time: f64,
) -> Actions {
    frame_with_output(ctx, model, host, size, time).0
}

/// Like [`frame`], also returning what was drawn.
fn frame_with_output(
    ctx: &egui::Context,
    model: &mut EditorModel,
    host: &mut Host,
    size: egui::Vec2,
    time: f64,
) -> (Actions, egui::FullOutput) {
    let spec = PrepareSpec::new(48_000.0, 256, BusLayout::StereoToStereo).unwrap();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        time: Some(time),
        ..Default::default()
    };
    let settings = host.settings.clone();
    let snapshot = Snapshot {
        settings: &settings,
        accepted: &settings,
        spec,
        active: true,
        gain: host.gain,
        modulation_depth: host.modulation_depth,
        bypass: host.bypass,
        host_control: true,
        message: "Settings applied.",
        load: 0.12,
        peak: 0.3,
        mean: 0.1,
        p99: 0.2,
        overloads: 0,
        modules: 0,
        chain_bytes: 0,
        compensation: 1.0,
        fault: false,
        pending: false,
        hybrid_active: false,
        freeze_request: host.freeze,
        freeze_status: 0,
        measure: host.measure,
        levels: [0.0; 4],
        transition_stage: 0,
        modulation_values: [None; reverb_engine::modulation::MAX_SOURCES],
    };
    let mut actions = None;
    let mut output = ctx.run_ui(input, |ui| actions = Some(model.draw(ui, &snapshot)));
    output.textures_delta.clear();
    let actions = actions.expect("editor drew a frame");
    if let Some(next) = &actions.settings {
        host.settings = next.clone();
    }
    for request in &actions.host {
        match request {
            HostRequest::SetOutputGain(v) => host.gain = *v,
            HostRequest::SetBypass(v) => host.bypass = *v,
            HostRequest::SetModulationDepth(v) => host.modulation_depth = *v,
            HostRequest::Begin(_) | HostRequest::End(_) => {}
        }
    }
    host.freeze = actions.freeze;
    host.measure = actions.measure;
    (actions, output)
}

/// Screen rect and clip rect of the first drawn text equal to `needle`.
fn drawn_text(output: &egui::FullOutput, needle: &str) -> Option<(egui::Rect, egui::Rect)> {
    fn walk(
        shape: &egui::Shape,
        clip: egui::Rect,
        needle: &str,
    ) -> Option<(egui::Rect, egui::Rect)> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == needle => {
                Some((text.visual_bounding_rect(), clip))
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| walk(s, clip, needle)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, clipped.clip_rect, needle))
}

#[test]
fn preset_actions_stay_on_screen_below_a_scrolling_list() {
    let dir = config_dir("preset-pin");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    model.page = Page::Presets;
    let ctx = egui::Context::default();
    let mut host = Host::new();
    // Default editor size; very short windows fall back to scrolling the page.
    let size = egui::vec2(1100.0, 780.0);
    let mut output = None;
    for step in 0..4 {
        output =
            Some(frame_with_output(&ctx, &mut model, &mut host, size, 0.05 * f64::from(step)).1);
    }
    let output = output.unwrap();
    for needle in [
        "Save the current settings",
        "Rescan",
        "Advanced: preset JSON text",
    ] {
        let (rect, clip) =
            drawn_text(&output, needle).unwrap_or_else(|| panic!("{needle} not drawn"));
        assert!(
            rect.bottom() <= size.y && clip.contains_rect(rect),
            "{needle} at {rect:?} is not visible (clip {clip:?})"
        );
    }
    // The candidate list is longer than its area, so its last entry sits
    // outside the list viewport (it scrolls) while the actions stay visible.
    let last = reverb_presets::AUDITION_NAMES.last().unwrap();
    // egui skips painting rows scrolled fully out of view.
    if let Some((rect, clip)) = drawn_text(&output, last) {
        assert!(
            !clip.contains_rect(rect),
            "{last} unexpectedly fully visible: {rect:?} in {clip:?}"
        );
    }
    let (first, clip) =
        drawn_text(&output, reverb_presets::AUDITION_NAMES[0]).expect("first candidate drawn");
    assert!(
        clip.contains_rect(first),
        "list top is not visible: {first:?} in {clip:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_page_renders_at_default_and_minimum_size() {
    let dir = config_dir("pages");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    let ctx = egui::Context::default();
    let mut host = Host::new();
    let mut time = 0.0;
    for size in [egui::vec2(1100.0, 780.0), egui::vec2(860.0, 600.0)] {
        for (page, _) in Page::ALL {
            model.page = page;
            for _ in 0..3 {
                time += 0.05;
                let actions = frame(&ctx, &mut model, &mut host, size, time);
                assert!(
                    actions.settings.is_none(),
                    "{page:?} changed settings without input"
                );
            }
        }
    }
    assert_eq!(host.settings, Settings::default());
    model.page = Page::Network;
    for size in [
        egui::vec2(1100.0, 650.0),
        egui::vec2(860.0, 600.0),
        egui::vec2(680.0, 600.0),
    ] {
        host.settings.network.lines = reverb_parameters::DelayLines::Sixteen;
        time += 0.05;
        frame(&ctx, &mut model, &mut host, size, time);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn structural_draft_edit_is_validated_and_applied_without_apply_button() {
    let dir = config_dir("sync");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    let ctx = egui::Context::default();
    let mut host = Host::new();
    let size = egui::vec2(1100.0, 780.0);
    let mut time = 0.0;
    frame(&ctx, &mut model, &mut host, size, time);
    model.sync.draft.pre_delay_ms = 25.0;
    model
        .sync
        .draft
        .chains
        .definitions
        .push(reverb_engine::chains::ChainDefinition {
            modules: Vec::new(),
            mix: 1.0,
            bypass: false,
        });
    let deadline = Instant::now() + Duration::from_secs(20);
    while host.settings.pre_delay_ms != 25.0 {
        assert!(Instant::now() < deadline, "edit was not applied");
        time += 0.05;
        frame(&ctx, &mut model, &mut host, size, time);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(host.settings.chains.definitions.len(), 1);
    // Every page still renders with a chain present.
    for (page, _) in Page::ALL {
        model.page = page;
        time += 0.05;
        frame(&ctx, &mut model, &mut host, size, time);
    }
    // Undo returns to the defaults in one step.
    let current = host.settings.clone();
    let mut actions = Actions {
        settings: None,
        freeze: 0,
        measure: false,
        host: Vec::new(),
    };
    let spec = PrepareSpec::new(48_000.0, 256, BusLayout::StereoToStereo).unwrap();
    let snapshot_settings = current.clone();
    let snapshot = Snapshot {
        settings: &snapshot_settings,
        accepted: &snapshot_settings,
        spec,
        active: true,
        gain: 0.0,
        modulation_depth: 100.0,
        bypass: false,
        host_control: true,
        message: "",
        load: 0.0,
        peak: 0.0,
        mean: 0.0,
        p99: 0.0,
        overloads: 0,
        modules: 0,
        chain_bytes: 0,
        compensation: 1.0,
        fault: false,
        pending: false,
        hybrid_active: false,
        freeze_request: 0,
        freeze_status: 0,
        measure: false,
        levels: [0.0; 4],
        transition_stage: 0,
        modulation_values: [None; reverb_engine::modulation::MAX_SOURCES],
    };
    model.undo(&snapshot, time, &mut actions);
    assert_eq!(actions.settings, Some(Settings::default()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn host_requests_are_complete_gestures() {
    let mut actions = Actions {
        settings: None,
        freeze: 0,
        measure: false,
        host: Vec::new(),
    };
    actions.push_gesture(HostParam::Bypass, HostRequest::SetBypass(true));
    assert_eq!(
        actions.host,
        vec![
            HostRequest::Begin(HostParam::Bypass),
            HostRequest::SetBypass(true),
            HostRequest::End(HostParam::Bypass)
        ]
    );
}

/// Smallest rectangle drawn around the text `needle` whose left edge is at
/// or left of `left`: the card that starts there.
fn card_around(output: &egui::FullOutput, needle: &str, left: f32) -> egui::Rect {
    fn rects(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => v.iter().for_each(|s| rects(s, out)),
            _ => {}
        }
    }
    let (text, _) = drawn_text(output, needle).unwrap_or_else(|| panic!("{needle} not drawn"));
    let mut all = Vec::new();
    output.shapes.iter().for_each(|c| rects(&c.shape, &mut all));
    all.into_iter()
        .filter(|r| {
            r.contains(text.center()) && r.width() > text.width() + 10.0 && r.left() <= left
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap_or_else(|| panic!("no card around {needle}"))
}

#[test]
fn cards_span_the_page_width() {
    let dir = config_dir("card-width");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    let ctx = egui::Context::default();
    let mut host = Host::new();
    // 960 px is too narrow for the network generator to sit beside the
    // line / engine controls, which used to leave a gap on the right.
    for size in [egui::vec2(960.0, 700.0), egui::vec2(1100.0, 780.0)] {
        for (page, heading) in [
            (Page::Network, "Delay Network  /  Matrix"),
            (Page::Network, "Line 01  /  Inspector"),
            (Page::Effects, "Wet FX routing"),
            (Page::Modulation, "Sources"),
            (Page::Settings, "Editor"),
        ] {
            model.page = page;
            let mut output = None;
            for step in 0..3 {
                output = Some(
                    frame_with_output(&ctx, &mut model, &mut host, size, 0.05 * f64::from(step)).1,
                );
            }
            let card = card_around(&output.unwrap(), heading, size.x);
            // Central panel margin is 16 px on each side.
            assert!(
                card.right() >= size.x - 16.5,
                "{page:?} {heading} card {card:?} leaves a gap on the right at {size:?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn preset_categories_fill_the_column_height() {
    let dir = config_dir("preset-height");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    model.page = Page::Presets;
    let ctx = egui::Context::default();
    let mut host = Host::new();
    let size = egui::vec2(1100.0, 780.0);
    let mut output = None;
    for step in 0..3 {
        output =
            Some(frame_with_output(&ctx, &mut model, &mut host, size, 0.05 * f64::from(step)).1);
    }
    let output = output.unwrap();
    // Both cards start at their column's left edge (page margin / after the gap).
    let categories = card_around(&output, "Categories", 16.5);
    let browser = card_around(&output, "Preset Browser", 200.5);
    assert!(
        (categories.bottom() - browser.bottom()).abs() < 1.0,
        "categories {categories:?} vs browser {browser:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_drawn_character_has_a_glyph() {
    // The editor uses egui's bundled fonts; symbols outside them render as
    // boxes in the host. Every page's visible text must be drawable.
    let dir = config_dir("glyphs");
    let mut model = EditorModel::with_config_dir(Some(dir.clone()));
    let ctx = egui::Context::default();
    let mut host = Host::new();
    host.settings
        .chains
        .definitions
        .push(reverb_engine::chains::ChainDefinition {
            modules: Vec::new(),
            mix: 1.0,
            bypass: false,
        });
    let size = egui::vec2(1100.0, 780.0);
    let mut time = 0.0;
    let mut missing = std::collections::BTreeSet::new();
    for (page, _) in Page::ALL {
        model.page = page;
        let mut output = None;
        for _ in 0..3 {
            time += 0.05;
            output = Some(frame_with_output(&ctx, &mut model, &mut host, size, time).1);
        }
        let mut texts = Vec::new();
        fn collect(shape: &egui::Shape, out: &mut Vec<std::sync::Arc<egui::Galley>>) {
            match shape {
                egui::Shape::Text(text) => out.push(text.galley.clone()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        for clipped in &output.unwrap().shapes {
            collect(&clipped.shape, &mut texts);
        }
        for galley in texts {
            for section in &galley.job.sections {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                for c in galley.job.text[range].chars() {
                    if c.is_whitespace() {
                        continue;
                    }
                    if !ctx.fonts_mut(|f| f.has_glyph(&section.format.font_id, c)) {
                        missing.insert(format!("{page:?}: {c:?} in {:?}", galley.text()));
                    }
                }
            }
        }
    }
    // Glyph lookups can queue font atlas updates; take them like a frame would.
    frame(&ctx, &mut model, &mut host, size, time + 0.05);
    assert!(
        missing.is_empty(),
        "characters without a glyph: {missing:#?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
