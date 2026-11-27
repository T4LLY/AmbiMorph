//! Explicitly embedded IR samples and non-destructive edit provenance.
use crate::preview::PreviewConfig;
use reverb_ir::IrAsset;
use reverb_ir::offline::{ALGORITHM_VERSION, EditRecipe};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditSource {
    pub original: Arc<IrAsset>,
    pub recipe: EditRecipe,
}

impl PreviewConfig {
    pub(crate) fn validate_assets(&self) -> Result<(), String> {
        let mut bytes = 0usize;
        for slot in self.slots.iter().flatten() {
            bytes = bytes.saturating_add(asset_bytes(&slot.asset));
            if slot.asset.frames() > self.limits.max_ir_frames || !slot.gain.is_finite() {
                return Err("Stored IR exceeds frame limit or has invalid gain".into());
            }
            slot.mapping
                .paths(&slot.asset)
                .map_err(|e| format!("IR mapping: {e:?}"))?;
            if let Some(source) = &slot.source {
                bytes = bytes.saturating_add(asset_bytes(&source.original));
                if source.original.frames() > self.limits.max_ir_frames
                    || source.recipe.version != ALGORITHM_VERSION
                    || source.recipe.original_id != source.original.content_id()
                {
                    return Err("Invalid IR edit provenance or frame limit".into());
                }
            }
        }
        if self.embed_in_state && self.max_embedded_bytes.is_none_or(|limit| bytes > limit) {
            return Err("Specify a sufficient decoded embedded IR byte limit".into());
        }
        Ok(())
    }
}

fn asset_bytes(asset: &IrAsset) -> usize {
    asset
        .frames()
        .saturating_mul(asset.channels().len())
        .saturating_mul(std::mem::size_of::<f32>())
}
