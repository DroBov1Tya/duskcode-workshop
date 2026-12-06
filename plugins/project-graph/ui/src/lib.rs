//! The page of Project Graph, drawn in the web view of the `project-graph` program.
//! What is drawn is plain Rust (`model`, `scene`, `draw`) with its tests; the views that
//! ask the core through the program and react to the pointer are for the web view only.

pub mod draw;
pub mod model;
pub mod scene;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod canvas;
#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
mod panel;
#[cfg(target_arch = "wasm32")]
mod toolbar;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    leptos::mount::mount_to_body(app::page);
}
