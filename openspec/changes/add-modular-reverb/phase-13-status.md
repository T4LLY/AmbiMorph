# Phase 13 — qualification and release preparation (0.1.20)

This is a status and evidence procedure, not approval of any pending requirement.

- Full 864-case offline basic FDN matrix, explicit kernel selection reporting,
  finite/fault/reset checks, block timing, energy/peak and existing FX memory.
- Long candidate/Freeze/transition diagnostics and hybrid cross-rate route tests.
- Windows qualification evidence script, optional supplied VST3 validator,
  local candidate packaging and hashes, manual DAW/listening/license checklist.
- Existing CI and four OpenSpec strict checks are retained. Workspace version
  advances to 0.1.20; preset schema and DSP behaviour are unchanged.

## Not established by this patch

Rust/PowerShell/OpenSpec execution and Windows VST3/DAW evidence were not run in
patch preparation. No acoustic, CPU, memory, Freeze drift or maximum graph
acceptance values are approved by the new tools. Dynamic retirement/idle,
remaining temporal semantics, feedback modulation, nonzero PDC, final factory
sounds, product metadata, distribution license audit and outstanding approval
questions remain open as applicable. The matrix does not cover every FX/IR
combination or actual host callbacks. Do not mark existing Phase 5/8/other
acceptance tasks complete or archive changes without evidence and approval.

Procedure: `docs/release-checklist.md`.
