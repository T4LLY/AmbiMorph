# Isolate AmbiMorph GUI rendering from foreign OpenGL contexts

## Why
Closing the AmbiMorph VST3 editor can leave CrossSonex black. The supplied egui-baseview 0.9.0 OpenGL renderer calls painter.destroy() in Drop without selecting its own GL context. Deletion of objects in the host's current context is a plausible failure mechanism; hardware reproduction and confirmation remain open. The user approved moving both products to WGPU.

## What Changes
- Use WGPU for the embedded plug-in editor, with Windows DX12 preference and Vulkan as an alternative available adapter, never GL as the rendering adapter.
- Preserve egui widgets, layout, configuration and audio/DSP behavior. No changes to plug-in IDs, routing, buffering, scheduling or VST3 lifecycle.
- Resolve the renderer's dependency graph and verify Windows build, editor lifecycle and audio regression before acceptance.

## Capabilities
### New Capabilities
- `gui-renderer-isolation`: Non-GL Windows GUI rendering and editor lifecycle acceptance.

### Modified Capabilities
None.

## Impact
Keep nice-plug 0.4.2, nice-plug-egui 0.6.0 and egui 0.37.0. Disable nice-plug-egui defaults and enable wgpu. The supplied egui-baseview 0.9.0 uses egui-wgpu 0.37 and wgpu 30; it creates its own Instance, then RenderState::create applies the adapter enumeration mask and custom selector. Direct egui-wgpu 0.37.0 on Windows exposes the configuration types, not another renderer. Its default instance initialization may still probe other APIs; we exclude GL as a selected rendering adapter. Other platforms retain the WGPU framework defaults. No upstream crate is patched or forked.
Version 0.1.25 and existing release gates remain unchanged. No hardware acceptance or tag is claimed.
