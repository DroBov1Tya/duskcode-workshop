//! The page of Crabby: the window's frame (the list of projects and threads with the
//! places Dusk Code keeps things, the thread in one centred column, and the panel of its
//! environment), laid out from the parts `interface_ui` shares with the other interfaces.
#![cfg(target_arch = "wasm32")]

mod panel;
mod sidebar;
mod thread;

use interface_ui::{composer::Shade, sheets::Sheets, state::app};
use leptos::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

const NOTICES: &str = include_str!("../../licenses/Third-party-notices.txt");

#[wasm_bindgen(start)]
pub fn start() {
    interface_ui::mount(page);
}

fn page() -> impl IntoView {
    let app = app();
    view! {
        <div class="app" class:no-side=move || !app.sidebar.get()>
            <sidebar::Sidebar/>
            <thread::Main/>
            <Shade/>
            <Sheets title="Crabby" notices=NOTICES/>
            {move || app.notice.get().map(|text| view! {
                <div class="toast" on:click=move |_| app.notice.set(None)>{text}</div>
            })}
        </div>
    }
}
