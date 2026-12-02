## ADDED Requirements

### Requirement: Non-OpenGL Windows GUI rendering
AmbiMorph SHALL use WGPU for the embedded plug-in editor on Windows, preferring a compatible hardware DirectX 12 adapter over Vulkan and excluding OpenGL as the rendering adapter. Existing GUI and audio behavior SHALL be preserved.

#### Scenario: Compatible Windows adapters exist
- **WHEN** the GUI is initialized on a Windows system with compatible hardware DX12 and Vulkan adapters
- **THEN** the renderer selects a DX12 adapter
- **AND** it does not select an OpenGL adapter

#### Scenario: Only Vulkan hardware is available
- **WHEN** no compatible hardware DX12 adapter is available and a compatible hardware Vulkan adapter is available
- **THEN** the renderer selects Vulkan without selecting OpenGL

### Requirement: Editor lifecycle regression verification
The product SHALL be verified with repeated VST3 editor open, close, reopen and resize while audio is stopped and while audio is running. This SHALL NOT change audio routing, DSP configuration, host parameter IDs or saved state.

#### Scenario: Editor closed during active audio
- **WHEN** a user closes and reopens an embedded VST3 editor while audio is running
- **THEN** the host remains responsive and its GUI continues rendering
- **AND** the reopened editor retains normal controls and the configured audio path
