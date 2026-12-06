//! The page of Slate: the whole interface, drawn in the web view of the Slate program.
//! It asks the core through that program (`host`) and draws from the frames it passes on.
#![cfg(target_arch = "wasm32")]

mod composer;
mod data;
mod events;
mod host;
mod icons;
mod markdown;
mod settings;
mod sidebar;
mod state;
mod thread;

use leptos::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    leptos::mount::mount_to_body(page);
}

fn page() -> impl IntoView {
    let app = state::App::new();
    provide_context(app);
    host::install(move |frame| events::frame(app, frame));
    state::begin(app);

    // The look follows the system unless the user chose one.
    Effect::new(move |_| {
        let look = app.look.get();
        if let Some(root) = document().document_element() {
            let _ = match look.as_str() {
                "light" | "dark" => root.set_attribute("data-look", &look),
                _ => root.remove_attribute("data-look"),
            };
        }
    });

    view! {
        <div class="app" class:no-side=move || !app.sidebar.get()>
            <sidebar::Sidebar/>
            <thread::Main/>
            <settings::Settings/>
            {move || app.notice.get().map(|text| view! {
                <div class="toast" on:click=move |_| app.notice.set(None)>{text}</div>
            })}
        </div>
    }
}
