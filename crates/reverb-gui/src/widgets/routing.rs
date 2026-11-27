//! Schematic wet-path diagrams of the routes defined by `hybrid-routing`.
//! Display only: common Dry, delay compensation and gains are omitted.
use crate::theme::palette;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Route {
    #[default]
    FdnOnly,
    IrOnly,
    Parallel,
    IrThenFdn,
    FdnThenIr,
    ErTail,
}

impl Route {
    pub const ALL: [Self; 6] = [
        Self::FdnOnly,
        Self::IrOnly,
        Self::Parallel,
        Self::IrThenFdn,
        Self::FdnThenIr,
        Self::ErTail,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::FdnOnly => "FDN only",
            Self::IrOnly => "IR only",
            Self::Parallel => "Parallel",
            Self::IrThenFdn => "IR → FDN",
            Self::FdnThenIr => "FDN → IR",
            Self::ErTail => "ER / Tail",
        }
    }
    pub fn structure(self) -> &'static str {
        match self {
            Self::FdnOnly => "Algorithmic FDN alone (current audio path)",
            Self::IrOnly => "Convolution alone",
            Self::Parallel => "FDN and IR generated independently, mixed in the wet path",
            Self::IrThenFdn => "IR wet output feeds the FDN (serial A)",
            Self::FdnThenIr => "FDN wet output feeds the IR (serial B)",
            Self::ErTail => "Early IR and late FDN share the response",
        }
    }
    /// Freeze status per route; only the existing FDN path is integrated.
    pub fn freeze(self) -> &'static str {
        match self {
            Self::FdnOnly => "Existing Static / Dynamic Freeze",
            Self::IrOnly => "Not integrated: a finite IR is never presented as infinite hold",
            _ => "Not integrated: per-route input and hold policy pending approval",
        }
    }
}

struct Node {
    label: &'static str,
    at: [f32; 2],
    fill: Color32,
}

pub(crate) fn show(ui: &mut egui::Ui, route: Route, height: f32) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width().max(320.0), height),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, palette::FIELD);
    let fdn = palette::ACCENT_DARK;
    let ir = palette::PURPLE;
    let io = palette::CONTROL;
    let (nodes, edges): (Vec<Node>, Vec<(usize, usize)>) = match route {
        Route::FdnOnly | Route::IrOnly => (
            vec![
                Node {
                    label: "Input",
                    at: [0.1, 0.5],
                    fill: io,
                },
                Node {
                    label: if route == Route::FdnOnly {
                        "FDN"
                    } else {
                        "Convolution"
                    },
                    at: [0.4, 0.5],
                    fill: if route == Route::FdnOnly { fdn } else { ir },
                },
                Node {
                    label: "Wet Mix",
                    at: [0.68, 0.5],
                    fill: io,
                },
                Node {
                    label: "Output",
                    at: [0.9, 0.5],
                    fill: io,
                },
            ],
            vec![(0, 1), (1, 2), (2, 3)],
        ),
        Route::Parallel | Route::ErTail => (
            vec![
                Node {
                    label: "Input",
                    at: [0.1, 0.5],
                    fill: io,
                },
                Node {
                    label: if route == Route::ErTail {
                        "FDN (late tail)"
                    } else {
                        "FDN"
                    },
                    at: [0.4, 0.25],
                    fill: fdn,
                },
                Node {
                    label: if route == Route::ErTail {
                        "IR (early part)"
                    } else {
                        "Convolution"
                    },
                    at: [0.4, 0.75],
                    fill: ir,
                },
                Node {
                    label: "Wet Mix",
                    at: [0.68, 0.5],
                    fill: io,
                },
                Node {
                    label: "Output",
                    at: [0.9, 0.5],
                    fill: io,
                },
            ],
            vec![(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)],
        ),
        Route::IrThenFdn | Route::FdnThenIr => {
            let (first, second) = if route == Route::IrThenFdn {
                (("Convolution", ir), ("FDN", fdn))
            } else {
                (("FDN", fdn), ("Convolution", ir))
            };
            (
                vec![
                    Node {
                        label: "Input",
                        at: [0.08, 0.5],
                        fill: io,
                    },
                    Node {
                        label: first.0,
                        at: [0.3, 0.5],
                        fill: first.1,
                    },
                    Node {
                        label: second.0,
                        at: [0.52, 0.5],
                        fill: second.1,
                    },
                    Node {
                        label: "Wet Mix",
                        at: [0.73, 0.5],
                        fill: io,
                    },
                    Node {
                        label: "Output",
                        at: [0.92, 0.5],
                        fill: io,
                    },
                ],
                vec![(0, 1), (1, 2), (2, 3), (3, 4)],
            )
        }
    };
    let size = vec2((rect.width() * 0.16).clamp(80.0, 170.0), 46.0);
    let boxes: Vec<Rect> = nodes
        .iter()
        .map(|n| {
            Rect::from_center_size(
                pos2(
                    rect.left() + n.at[0] * rect.width(),
                    rect.top() + n.at[1] * rect.height(),
                ),
                size,
            )
        })
        .collect();
    let wire = Stroke::new(2.0, palette::SECONDARY);
    for &(a, b) in &edges {
        let from = boxes[a].right_center();
        let to = boxes[b].left_center();
        let mid = (from.x + to.x) * 0.5;
        let points: Vec<Pos2> = if (from.y - to.y).abs() < 1.0 {
            vec![from, to]
        } else {
            vec![from, pos2(mid, from.y), pos2(mid, to.y), to]
        };
        painter.add(egui::Shape::line(points, wire));
    }
    for (node, rect) in nodes.iter().zip(&boxes) {
        painter.rect_filled(*rect, 6.0, node.fill);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            node.label,
            FontId::proportional(14.0),
            palette::TEXT,
        );
    }
    painter.text(
        rect.left_bottom() + vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        "Wet-path schematic: common Dry, gains and delay compensation omitted",
        FontId::proportional(11.0),
        palette::TEXT_DIM,
    );
}
