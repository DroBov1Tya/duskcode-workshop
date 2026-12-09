//! The page of PentaCore, drawn in the web view of the `pentacore-memory` program. What
//! it shows is read into plain Rust (`model`) with its tests; the views that ask the core
//! and the program are for the web view only.

pub mod model;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod host;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    leptos::mount::mount_to_body(app::page);
}
