//! The window's own menus and the open thread's title: what the thread can have done to
//! it (a new title, the archive), and what the interface can open.

use leptos::prelude::*;

use crate::{
    icons::icon,
    sheets::use_native,
    state::{self, App, Sheet, app},
};

/// The open thread's title; while it is renamed, a box to write the new one in.
#[component]
pub fn Title() -> impl IntoView {
    let app = app();
    let title = move || {
        app.current()
            .and_then(|chat| chat.title)
            .unwrap_or_else(|| "New thread".to_owned())
    };
    move || {
        if app.renaming.get() {
            view! {
                <input
                    class="rename"
                    autofocus
                    prop:value=title()
                    on:keydown=move |event| match event.key().as_str() {
                        "Enter" => state::rename(app, event_target_value(&event)),
                        "Escape" => app.renaming.set(false),
                        _ => {}
                    }
                    on:blur=move |_| app.renaming.set(false)
                />
            }
            .into_any()
        } else {
            view! { <span class="bar-title">{title}</span> }.into_any()
        }
    }
}

/// A button that opens the menu `name` under it, with `items` in it.
#[component]
pub fn MenuButton(
    name: &'static str,
    #[prop(into)] title: String,
    /// The menu opens toward the left, for a button at the window's right edge.
    #[prop(optional)]
    right: bool,
    /// The button's class; `ghost` when none is given.
    #[prop(optional, into)]
    class: Option<String>,
    items: fn(App) -> AnyView,
    children: Children,
) -> impl IntoView {
    let app = app();
    view! {
        <div class="pick">
            <button class=class.unwrap_or_else(|| "ghost".to_owned()) class:on=move || app.menu.get() == name title=title on:click=move |_| {
                app.menu.update(|open| *open = if *open == name { "" } else { name });
            }>
                {children()}
            </button>
            {move || (app.menu.get() == name).then(|| view! {
                <div class="menu down" class:right=right>{items(app)}</div>
            })}
        </div>
    }
}

fn entry(app: App, glyph: &'static str, title: &'static str, run: fn(App)) -> impl IntoView {
    view! {
        <button class="item" on:click=move |_| {
            app.menu.set("");
            run(app);
        }>
            {icon(glyph)}<span class="item-text">{title}</span>
        </button>
    }
}

/// What can be done to the open thread.
pub fn thread_items(app: App) -> AnyView {
    if app.open.get_untracked().is_none() {
        return view! { <div class="none">"Send a message to start the thread."</div> }.into_any();
    }
    view! {
        {entry(app, "compose", "Rename", |app| app.renaming.set(true))}
        {entry(app, "box", "Archive", state::archive)}
    }
    .into_any()
}

/// What the interface can open.
pub fn app_items(app: App) -> AnyView {
    view! {
        {entry(app, "compose", "New thread", |app| state::fresh(app, app.folder.get_untracked()))}
        {entry(app, "folder", "Add a project", state::add_project)}
        {entry(app, "box", "Outputs", |app| app.sheet.set(Sheet::Outputs))}
        {entry(app, "plug", "Plugins", |app| app.sheet.set(Sheet::Plugins))}
        {entry(app, "settings", "Settings", |app| app.sheet.set(Sheet::Settings))}
        {entry(app, "side", "Use the native interface", use_native)}
    }
    .into_any()
}
