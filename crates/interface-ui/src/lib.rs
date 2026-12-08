//! The page side of an interface plugin: the way to its program (`host`), what the
//! core's answers and events become (`data`, `events`, `state`), and the parts every
//! look draws alike: the conversation, the message box's parts, the sheets, the Plugins
//! page, and what moves (`motion`: parts that ease in and out, columns that resize). A
//! plugin's page lays these out in its own frame and style sheet and starts with
//! [`mount`].

// What a context's numbers come to is plain arithmetic, kept apart from the web view so it
// is tested on the host; everything that draws is for the web view only.
pub mod context;

#[cfg(target_arch = "wasm32")]
pub mod composer;
#[cfg(target_arch = "wasm32")]
pub mod context_view;
#[cfg(target_arch = "wasm32")]
pub mod conversation;
#[cfg(target_arch = "wasm32")]
pub mod data;
#[cfg(target_arch = "wasm32")]
pub mod events;
#[cfg(target_arch = "wasm32")]
pub mod host;
#[cfg(target_arch = "wasm32")]
pub mod icons;
#[cfg(target_arch = "wasm32")]
pub mod list;
#[cfg(target_arch = "wasm32")]
pub mod markdown;
#[cfg(target_arch = "wasm32")]
pub mod menus;
#[cfg(target_arch = "wasm32")]
pub mod motion;
#[cfg(target_arch = "wasm32")]
pub mod plugins;
#[cfg(target_arch = "wasm32")]
pub mod sheets;
#[cfg(target_arch = "wasm32")]
pub mod state;

#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;

#[cfg(target_arch = "wasm32")]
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
