## 1. Implementation

- [x] 1.1 Switch the GUI framework renderer to WGPU while retaining the existing egui version and application logic.
- [x] 1.2 Configure Windows non-GL adapter selection and add a pure priority regression test.
- [ ] 1.3 Resolve and inspect Cargo.lock; pass all Rust and strict OpenSpec checks on Windows.

## 2. Acceptance

- [ ] 2.1 Record baseline and individual/combined backend migration results, including repeated editor open/close/reopen and resize.
- [ ] 2.2 Verify controls, saved state, audio continuity and relevant RT diagnostics while closing editors during playback.
- [ ] 2.3 Record GPU/API and any remaining limitations; retain existing audio acceptance gates.
