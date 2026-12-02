//! Select a non-GL rendering adapter for the embedded VST3 editor on Windows.

use egui_wgpu::{WgpuConfiguration, WgpuSetupCreateNew, wgpu};
use nice_plug_egui::GraphicsConfig;
use std::sync::Arc;

pub(super) fn windows_graphics() -> GraphicsConfig {
    let mut setup = WgpuSetupCreateNew {
        native_adapter_selector: Some(Arc::new(select_adapter)),
        ..WgpuSetupCreateNew::without_display_handle()
    };
    // egui-baseview 0.9 creates the instance itself. Its RenderState::create
    // still enumerates adapters using this mask and invokes our selector.
    setup.instance_descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    GraphicsConfig {
        wgpu_options: WgpuConfiguration {
            wgpu_setup: setup.into(),
            ..WgpuConfiguration::default()
        },
        ..GraphicsConfig::default()
    }
}

fn adapter_priority(
    backend: wgpu::Backend,
    device_type: wgpu::DeviceType,
) -> Option<(bool, u8, bool)> {
    let backend = match backend {
        wgpu::Backend::Dx12 => 0,
        wgpu::Backend::Vulkan => 1,
        _ => return None,
    };
    // Prefer hardware, then DX12, then a discrete adapter within that backend.
    Some((
        device_type == wgpu::DeviceType::Cpu,
        backend,
        device_type != wgpu::DeviceType::DiscreteGpu,
    ))
}

fn select_adapter(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    adapters
        .iter()
        .filter_map(|adapter| {
            let info = adapter.get_info();
            let priority = adapter_priority(info.backend, info.device_type)?;
            if surface.is_some_and(|surface| !adapter.is_surface_supported(surface)) {
                return None;
            }
            Some((priority, adapter))
        })
        .min_by_key(|(priority, _)| *priority)
        .map(|(_, adapter)| wgpu::Adapter::clone(adapter))
        .ok_or_else(|| "No compatible DirectX 12 or Vulkan graphics adapter".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_adapter_priority_excludes_gl_and_prefers_hardware_dx12() {
        use wgpu::{Backend, DeviceType};
        let dx12 = adapter_priority(Backend::Dx12, DeviceType::DiscreteGpu).unwrap();
        let vulkan = adapter_priority(Backend::Vulkan, DeviceType::DiscreteGpu).unwrap();
        let software = adapter_priority(Backend::Dx12, DeviceType::Cpu).unwrap();
        assert!(dx12 < vulkan);
        assert!(vulkan < software);
        assert!(adapter_priority(Backend::Gl, DeviceType::DiscreteGpu).is_none());
    }
}
