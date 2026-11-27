//! Host-independent egui product editor (OpenSpec `redesign-product-editor`).
//!
//! Layout: `editor` (model, layout, synchronization), `theme`, `widgets`,
//! `pages` and `controllers` (workers, history, files, preferences). DSP,
//! host and preset responsibilities stay in their own crates.
mod controllers;
mod editor;
mod pages;
mod theme;
mod widgets;

pub use editor::actions::{Actions, HostParam, HostRequest};
pub use editor::{EditorModel, Snapshot};

#[cfg(test)]
mod tests;
