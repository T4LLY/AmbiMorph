//! IR waveform view with zoom, scroll and Trim/Fade handles (design.md §8).
//! Display is visually peak-scaled; audio data is never normalized.
use crate::theme::palette;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};

/// Visible window as fractions of the total length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub start: f64,
    pub end: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: 1.0,
        }
    }
}

impl View {
    pub const MIN_SPAN: f64 = 0.002;
    /// Zooms around `anchor` (fraction of total) by `factor` (<1 zooms in).
    pub fn zoom(&mut self, anchor: f64, factor: f64) {
        let span = ((self.end - self.start) * factor).clamp(Self::MIN_SPAN, 1.0);
        let rel = if self.end > self.start {
            ((anchor - self.start) / (self.end - self.start)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.start = anchor - rel * span;
        self.end = self.start + span;
        self.clamp();
    }
    pub fn pan(&mut self, delta: f64) {
        self.start += delta;
        self.end += delta;
        self.clamp();
    }
    fn clamp(&mut self) {
        let span = (self.end - self.start).clamp(Self::MIN_SPAN, 1.0);
        if self.start < 0.0 {
            self.start = 0.0;
        }
        if self.start + span > 1.0 {
            self.start = 1.0 - span;
        }
        self.end = self.start + span;
    }
}

/// Editable positions, all in frames of the original IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Handles {
    pub trim_start: usize,
    pub trim_end: usize,
    pub fade_in: usize,
    pub fade_out: usize,
}

impl Handles {
    /// Enforces 0 <= start < end <= frames and fades within the trimmed span.
    pub fn constrain(&mut self, frames: usize) {
        self.trim_end = self.trim_end.clamp(1, frames.max(1));
        self.trim_start = self.trim_start.min(self.trim_end - 1);
        let span = self.trim_end - self.trim_start;
        self.fade_in = self.fade_in.min(span);
        self.fade_out = self.fade_out.min(span - self.fade_in);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grab {
    TrimStart,
    TrimEnd,
    FadeIn,
    FadeOut,
}

/// Per-column min/max cache for the visible window.
#[derive(Default)]
pub(crate) struct Cache {
    key: Option<(u64, u64, u64, u32)>,
    columns: Vec<Vec<[f32; 2]>>,
    peak: f32,
}

impl Cache {
    fn update(&mut self, id: u64, channels: &[Vec<f32>], view: View, width: u32) {
        let key = (id, view.start.to_bits(), view.end.to_bits(), width);
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.peak = channels
            .iter()
            .flatten()
            .fold(0.0_f32, |m, v| m.max(v.abs()))
            .max(f32::MIN_POSITIVE);
        self.columns = channels
            .iter()
            .map(|channel| {
                let frames = channel.len();
                let first = (view.start * frames as f64) as usize;
                let last = ((view.end * frames as f64).ceil() as usize).min(frames);
                let visible = last.saturating_sub(first);
                (0..width as usize)
                    .map(|x| {
                        let a = first + visible * x / width as usize;
                        let b = (first + visible * (x + 1) / width as usize)
                            .max(a + 1)
                            .min(last);
                        channel
                            .get(a..b)
                            .unwrap_or(&[])
                            .iter()
                            .fold([0.0_f32, 0.0_f32], |[lo, hi], &v| [lo.min(v), hi.max(v)])
                    })
                    .collect()
            })
            .collect();
    }
}

pub(crate) struct Waveform<'a> {
    pub id: u64,
    pub channels: &'a [Vec<f32>],
    pub rate: u32,
    pub color: Color32,
}

/// Draws the waveform. Returns true when `handles` changed.
pub(crate) fn show(
    ui: &mut egui::Ui,
    wave: &Waveform<'_>,
    cache: &mut Cache,
    view: &mut View,
    handles: Option<&mut Handles>,
    height: f32,
) -> bool {
    let frames = wave.channels.first().map_or(0, Vec::len);
    let width = ui.available_width().max(240.0);
    let (outer, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let rect = Rect::from_min_max(outer.min + vec2(4.0, 4.0), outer.max - vec2(4.0, 20.0));
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 6.0, palette::FIELD);
    if frames == 0 || wave.channels.is_empty() {
        painter.text(
            outer.center(),
            Align2::CENTER_CENTER,
            "No IR prepared",
            FontId::proportional(13.0),
            palette::TEXT_DIM,
        );
        return false;
    }
    // Zoom (Ctrl+wheel) and pan (Shift+wheel or horizontal scroll).
    if response.hovered() {
        // egui turns Ctrl+wheel into a zoom delta instead of a scroll delta.
        let (scroll, zoom, shift) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .map_or(0.5, |p| f64::from((p.x - rect.left()) / rect.width()));
        let anchor = view.start + pointer.clamp(0.0, 1.0) * (view.end - view.start);
        if zoom != 1.0 && zoom.is_finite() && zoom > 0.0 {
            view.zoom(anchor, f64::from(1.0 / zoom));
        } else if shift && scroll.y != 0.0 || scroll.x != 0.0 {
            let delta = if scroll.x != 0.0 { scroll.x } else { scroll.y };
            view.pan(-f64::from(delta / rect.width()) * (view.end - view.start));
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    let x_of = |frame: f64| -> f32 {
        let t = (frame / frames as f64 - view.start) / (view.end - view.start);
        rect.left() + (t as f32) * rect.width()
    };
    let frame_of = |x: f32| -> usize {
        let t = f64::from((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        ((view.start + t * (view.end - view.start)) * frames as f64).round() as usize
    };
    cache.update(wave.id, wave.channels, *view, rect.width().max(1.0) as u32);
    let lanes = wave.channels.len() as f32;
    let lane_h = rect.height() / lanes;
    for (c, columns) in cache.columns.iter().enumerate() {
        let mid = rect.top() + lane_h * (c as f32 + 0.5);
        painter.line_segment(
            [pos2(rect.left(), mid), pos2(rect.right(), mid)],
            Stroke::new(1.0, palette::GRID),
        );
        for (x, [lo, hi]) in columns.iter().enumerate() {
            let px = rect.left() + x as f32 + 0.5;
            let scale = lane_h * 0.45 / cache.peak;
            painter.line_segment(
                [pos2(px, mid - hi * scale), pos2(px, mid - lo * scale + 0.5)],
                Stroke::new(1.0, wave.color),
            );
        }
    }
    // Time axis.
    let seconds = frames as f64 / f64::from(wave.rate.max(1));
    let visible = seconds * (view.end - view.start);
    let step = [
        0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0,
    ]
    .into_iter()
    .find(|s| visible / s <= 8.0)
    .unwrap_or(20.0);
    let mut t = (view.start * seconds / step).ceil() * step;
    while t <= view.end * seconds + 1e-9 {
        let x = x_of(t * f64::from(wave.rate));
        painter.text(
            pos2(x, rect.bottom() + 3.0),
            Align2::CENTER_TOP,
            if step < 0.1 {
                format!("{:.0} ms", t * 1000.0)
            } else {
                format!("{t:.1} s")
            },
            FontId::proportional(10.0),
            palette::TEXT_DIM,
        );
        t += step;
    }
    let mut changed = false;
    if let Some(h) = handles {
        h.constrain(frames);
        let shade = Color32::from_black_alpha(140);
        let xs = x_of(h.trim_start as f64);
        let xe = x_of(h.trim_end as f64);
        if xs > rect.left() {
            painter.rect_filled(
                Rect::from_min_max(rect.min, pos2(xs.min(rect.right()), rect.bottom())),
                0.0,
                shade,
            );
        }
        if xe < rect.right() {
            painter.rect_filled(
                Rect::from_min_max(pos2(xe.max(rect.left()), rect.top()), rect.max),
                0.0,
                shade,
            );
        }
        let top = rect.top() + 6.0;
        let bottom = rect.bottom() - 6.0;
        let fi = x_of((h.trim_start + h.fade_in) as f64);
        let fo = x_of((h.trim_end - h.fade_out) as f64);
        painter.add(egui::Shape::line(
            vec![
                pos2(xs, bottom),
                pos2(fi, top),
                pos2(fo, top),
                pos2(xe, bottom),
            ],
            Stroke::new(2.0, palette::ENVELOPE),
        ));
        for x in [xs, xe] {
            painter.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                Stroke::new(2.0, Color32::WHITE),
            );
        }
        for x in [fi, fo] {
            painter.rect_filled(
                Rect::from_center_size(pos2(x, top), vec2(9.0, 9.0)),
                2.0,
                palette::ENVELOPE,
            );
        }
        let targets = [
            (
                Grab::FadeIn,
                Rect::from_center_size(pos2(fi, top), vec2(14.0, 14.0)),
            ),
            (
                Grab::FadeOut,
                Rect::from_center_size(pos2(fo, top), vec2(14.0, 14.0)),
            ),
            (
                Grab::TrimStart,
                Rect::from_center_size(pos2(xs, rect.center().y), vec2(10.0, rect.height())),
            ),
            (
                Grab::TrimEnd,
                Rect::from_center_size(pos2(xe, rect.center().y), vec2(10.0, rect.height())),
            ),
        ];
        for (grab, target) in targets {
            if !rect.expand(6.0).intersects(target) {
                continue;
            }
            let r = ui.interact(target, response.id.with(grab as u8), Sense::drag());
            let r = r.on_hover_text(match grab {
                Grab::TrimStart => "Trim start",
                Grab::TrimEnd => "Trim end",
                Grab::FadeIn => "Fade in",
                Grab::FadeOut => "Fade out",
            });
            if r.dragged()
                && let Some(pos) = r.interact_pointer_pos()
            {
                let frame = frame_of(pos.x);
                let before = *h;
                match grab {
                    Grab::TrimStart => h.trim_start = frame.min(h.trim_end.saturating_sub(1)),
                    Grab::TrimEnd => h.trim_end = frame.max(h.trim_start + 1),
                    Grab::FadeIn => h.fade_in = frame.saturating_sub(h.trim_start),
                    Grab::FadeOut => h.fade_out = h.trim_end.saturating_sub(frame),
                }
                h.constrain(frames);
                changed |= *h != before;
            }
        }
    }
    painter.text(
        outer.right_top() + vec2(-8.0, 6.0),
        Align2::RIGHT_TOP,
        "Ctrl+wheel: zoom · Shift+wheel: scroll · visual peak scaling",
        FontId::proportional(10.0),
        palette::TEXT_DIM,
    );
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_zoom_and_pan_stay_in_range() {
        let mut view = View::default();
        view.zoom(0.9, 0.1);
        assert!((view.end - view.start - 0.1).abs() < 1e-9);
        assert!(view.start >= 0.0 && view.end <= 1.0);
        view.pan(5.0);
        assert!((view.end - 1.0).abs() < 1e-12);
        view.zoom(0.5, 1e-9);
        assert!(view.end - view.start >= View::MIN_SPAN - 1e-12);
        view.zoom(0.5, 1e9);
        assert_eq!(view, View::default());
    }

    #[test]
    fn handles_are_constrained() {
        let mut h = Handles {
            trim_start: 900,
            trim_end: 5000,
            fade_in: 400,
            fade_out: 400,
        };
        h.constrain(1000);
        assert_eq!(h.trim_end, 1000);
        assert!(h.trim_start < h.trim_end);
        assert!(h.fade_in + h.fade_out <= h.trim_end - h.trim_start);
    }

    #[test]
    fn cache_columns_cover_visible_range() {
        let mut cache = Cache::default();
        let channel: Vec<f32> = (0..1000)
            .map(|i| if i == 500 { 1.0 } else { 0.0 })
            .collect();
        cache.update(1, &[channel], View::default(), 10);
        assert_eq!(cache.columns[0].len(), 10);
        assert_eq!(cache.columns[0][5], [0.0, 1.0]);
        assert_eq!(cache.peak, 1.0);
    }
}
