//! Editor-local navigation and selection state (never persisted to DSP).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Main,
    Network,
    Effects,
    Modulation,
    Ir,
    Hybrid,
    Presets,
    Performance,
    Settings,
}

impl Page {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::Main, "Main"),
        (Self::Network, "Network"),
        (Self::Effects, "Effects"),
        (Self::Modulation, "Modulation"),
        (Self::Ir, "IR"),
        (Self::Hybrid, "Hybrid"),
        (Self::Presets, "Presets"),
        (Self::Performance, "Performance"),
        (Self::Settings, "Settings"),
    ];
}

/// Shared selection so partial presets, Effects and Network agree.
#[derive(Debug, Default)]
pub(crate) struct Selection {
    pub chain: usize,
    pub module: usize,
    /// Selected delay lines; the first is the inspector's primary line.
    pub lines: Vec<usize>,
    pub decay_point: Option<usize>,
}

impl Selection {
    pub fn primary_line(&self) -> usize {
        self.lines.first().copied().unwrap_or(0)
    }
    /// Plain click selects one line; Ctrl+click toggles membership.
    pub fn click_line(&mut self, line: usize, additive: bool) {
        if additive {
            if let Some(i) = self.lines.iter().position(|&l| l == line) {
                if self.lines.len() > 1 {
                    self.lines.remove(i);
                }
            } else {
                self.lines.push(line);
            }
        } else {
            self.lines = vec![line];
        }
    }
    pub fn clamp(&mut self, lines: usize, chains: usize) {
        self.lines.retain(|&l| l < lines);
        if self.lines.is_empty() {
            self.lines.push(0);
        }
        self.chain = self.chain.min(chains.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_selection_rules() {
        let mut s = Selection::default();
        s.click_line(3, false);
        s.click_line(5, true);
        assert_eq!(s.lines, vec![3, 5]);
        s.click_line(3, true);
        assert_eq!(s.lines, vec![5]);
        s.click_line(5, true);
        assert_eq!(s.lines, vec![5], "the last selected line stays selected");
        s.clamp(4, 0);
        assert_eq!(s.primary_line(), 0);
        assert_eq!(s.chain, 0);
    }
}
