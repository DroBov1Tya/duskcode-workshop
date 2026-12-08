//! The page side of an interface plugin: the way to its program (`host`), what the
//! core's answers and events become (`data`, `events`, `state`), and the parts every
//! look draws alike: the conversation, the message box's parts, the sheets, the Plugins
//! page, and what moves (`motion`: parts that ease in and out, columns that resize). A
//! plugin's page lays these out in its own frame and style sheet and starts with
//! [`mount`].
#![cfg(target_arch = "wasm32")]

pub mod composer;
pub mod conversation;
pub mod data;
pub mod events;
pub mod host;
pub mod icons;
pub mod list;
pub mod markdown;
pub mod menus;
pub mod motion;
pub mod plugins;
pub mod sheets;
pub mod state;

use leptos::prelude::*;

/// Draws `page` in the document, with the state and the program's lines behind it.
pub fn mount<V: IntoView + 'static>(page: fn() -> V) {
    leptos::mount::mount_to_body(move || {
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
        page()
    });
}
