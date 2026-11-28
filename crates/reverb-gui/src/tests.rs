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
    actions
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
