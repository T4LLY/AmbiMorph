//! A decay measurement belongs to one decoded result and analysis configuration.
use reverb_ir::IrAsset;
use reverb_ir::offline::{BandMeasurement, DecayAnalysis};

pub(super) struct Measurement {
    pub(super) asset_id: u64,
    pub(super) edges: Vec<f64>,
    pub(super) config: DecayAnalysis,
    pub(super) bands: Vec<BandMeasurement>,
}

impl Measurement {
    pub(super) fn matching(
        &self,
        asset: &IrAsset,
        edges: &[f64],
        config: DecayAnalysis,
    ) -> Option<&[BandMeasurement]> {
        let matches = self.asset_id == asset.content_id()
            && self.edges.as_slice() == edges
            && self.config == config;
        matches.then_some(self.bands.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurement_requires_matching_asset_and_conditions() {
        let asset = IrAsset::from_channels(48_000, vec![vec![0.25; 64]], 64).unwrap();
        let changed = IrAsset::from_channels(48_000, vec![vec![0.5; 64]], 64).unwrap();
        let config = DecayAnalysis {
            upper_db: -5.0,
            lower_db: -25.0,
            min_points: 64,
            min_r_squared: 0.9,
        };
        let measurement = Measurement {
            asset_id: asset.content_id(),
            edges: vec![500.0, 2000.0],
            config,
            bands: Vec::new(),
        };
        let edges = [500.0, 2000.0];
        assert!(measurement.matching(&asset, &edges, config).is_some());
        assert!(measurement.matching(&changed, &edges, config).is_none());
        let different_edges = [250.0, 2000.0];
        let result = measurement.matching(&asset, &different_edges, config);
        assert!(result.is_none());
        let different = DecayAnalysis {
            lower_db: -30.0,
            ..config
        };
        assert!(measurement.matching(&asset, &edges, different).is_none());
    }
}
