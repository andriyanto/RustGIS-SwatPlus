//! L3: runs a SWAT+ project with the [swatplus-rust](https://github.com/andriyanto/swatplus-rust)
//! engine (A1.1 of its roadmap).
//!
//! The engine is LGPL-2.1, as SWAT+ is; RustGIS-SwatPlus is Apache-2.0. So the engine is never
//! linked: natively it is the `swatplus-rust` program, run as a subprocess ([`runner`] finds it,
//! [`install`] downloads the pinned release), and the two meet through files and the program's
//! JSON-line events ([`run`]); its tables are read a row at a time ([`output`]). In the browser
//! the page loads the engine's WebAssembly module (`swat_wasm.wasm`, [`web`]) and runs it in a
//! Web Worker: the project goes in and the tables come out as tar archives, so there too the
//! module is run, not linked.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod event;
pub mod fingerprint;
#[cfg(not(target_arch = "wasm32"))]
pub mod install;
pub mod metrics;
#[cfg(not(target_arch = "wasm32"))]
pub mod output;
#[cfg(not(target_arch = "wasm32"))]
pub mod run;
#[cfg(not(target_arch = "wasm32"))]
pub mod runner;
pub mod web;

pub use event::Event;

/// The swatplus-rust release RustGIS-SwatPlus was tested with: the program [`install`] fetches,
/// and the WebAssembly module the browser loads ([`web::MODULE_SHA256`]). Moved forward by a pull
/// request, after checking the new release's events against [`Event`] and its module's checksum.
pub const RELEASE: &str = "1.2.0";
