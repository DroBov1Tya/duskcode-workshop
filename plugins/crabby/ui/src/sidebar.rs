//! The list on the left: a new thread, search, the places Dusk Code keeps things, the
//! projects with their threads, and the way to the settings at the bottom.

use std::collections::HashSet;

use interface_ui::{
    conversation::drag,
    data::{Chat, base},
    icons::icon,
    list::{Group, Mark, groups},
    menus::{MenuButton, app_items},
    motion::{Resizer, width},
    state::{self, App, Sheet, app},
};
use leptos::prelude::*;
use serde_json::json;

/// How many threads a project shows before "Show more".
const SHOWN: usize = 6;

/// The sidebar's switch and the way back and forward through the threads shown.
pub fn steps(app: App) -> impl IntoView {
    view! {
        <button class="ghost" title="Toggle the sidebar" on:click=move |_| {
            app.sidebar.update(|shown| *shown = !*shown);
            app.keep("sidebar", json!(app.sidebar.get_untracked()));
        }>{icon("side")}</button>
        <button class="ghost" title="Back" disabled=move || app.back.with(Vec::is_empty)
            on:click=move |_| state::step(app, true)>{icon("left")}</button>
        <button class="ghost" title="Forward" disabled=move || app.forward.with(Vec::is_empty)
            on:click=move |_| state::step(app, false)>{icon("right")}</button>
    }
}

#[component]
pub fn Sidebar() -> impl IntoView {
    let app = app();
    let searching = RwSignal::new(false);
    let filter = RwSignal::new(String::new());
    let all = RwSignal::new(HashSet::<String>::new());
    let place = move |glyph: &'static str, title: &'static str, sheet: Sheet| {
        view! {
            <button class="nav" class:on=move || app.sheet.get() == sheet on:click=move |_| {
                app.sheet.update(|open| *open = if *open == sheet && sheet == Sheet::Plugins { Sheet::None } else { sheet });
            }>
                {icon(glyph)}<span>{title}</span>
            </button>
        }
    };
    let lists = move || {
        all.track();
        groups(app, &filter.get(), false)
            .into_iter()
            .filter(|group| !group.chats.is_empty() || !group.dir.is_empty())
            .map(|group| project(app, group, all))
            .collect_view()
    };
    let model = move || {
        app.status
            .with(|status| status.model.clone())
            .map(|model| {
                model
                    .split_once('/')
                    .map_or(model.clone(), |(provider, _)| provider.to_owned())
            })
            .unwrap_or_else(|| "No model chosen".to_owned())
    };
    view! {
        <aside class="side" style:width=width("side")>
            <Resizer name="side" min=200.0 max=420.0/>
            <div class="side-top drag" on:mousedown=drag>{steps(app)}</div>
            <nav class="side-nav">
                <button class="nav" on:click=move |_| {
                    app.sheet.set(Sheet::None);
                    state::fresh(app, app.folder.get_untracked());
                }>
                    {icon("plus")}<span>"New"</span>
                </button>
                <button class="nav" class:on=move || searching.get() on:click=move |_| {
                    searching.update(|on| *on = !*on);
                    filter.set(String::new());
                }>
                    {icon("search")}<span>"Search"</span>
                </button>
                {move || searching.get().then(|| view! {
                    <input
                        class="side-search"
                        placeholder="Search threads"
                        autofocus
                        prop:value=move || filter.get()
                        on:input=move |event| filter.set(event_target_value(&event))
                    />
                })}
                <button class="nav" on:click=move |_| state::add_project(app)>
                    {icon("folder")}<span>"Add a project"</span>
                </button>
                {place("box", "Outputs", Sheet::Outputs)}
                {place("plug", "Plugins", Sheet::Plugins)}
                <MenuButton name="more" title="More" class="nav" items=app_items>
                    {icon("more")}<span>"More"</span>
                </MenuButton>
            </nav>
            <div class="side-list">{lists}</div>
            <button class="account" title="Settings" on:click=move |_| app.sheet.set(Sheet::Settings)>
                <span class="avatar">"D"</span>
                <span class="account-name">"Dusk Code"<small>{move || format!(" · {}", model())}</small></span>
                {icon("settings")}
            </button>
        </aside>
    }
}

fn project(app: App, group: Group, all: RwSignal<HashSet<String>>) -> impl IntoView {
    let Group { dir, name, chats } = group;
    let full = all.with_untracked(|all| all.contains(&dir));
    let count = chats.len();
    let rows = chats
        .into_iter()
        .take(if full { usize::MAX } else { SHOWN })
        .map(|chat| chat_row(app, chat))
        .collect_view();
    let (fold, folded, shut, start, more) =
        (dir.clone(), dir.clone(), dir.clone(), dir.clone(), dir);
    let is_shut = move || app.folded.with(|set| set.contains(&shut));
    view! {
        <div class="project">
            <div class="project-row">
                <button class="project-name" title=start.clone() on:click=move |_| {
                    app.folded.update(|set| {
                        if !set.remove(&fold) {
                            set.insert(fold.clone());
                        }
                    });
                    app.keep("folded", json!(app.folded.get_untracked()));
                }>
                    <span>{name}</span>
                    {move || if app.folded.with(|set| set.contains(&folded)) { icon("right").into_any() } else { icon("down").into_any() }}
                </button>
                <button class="ghost small" title=format!("New thread in {}", base(&start))
                    on:click=move |_| state::fresh(app, (!start.is_empty()).then(|| start.clone()))>
                    {icon("plus")}
                </button>
            </div>
            <div class="project-chats" class:hidden=is_shut>
                {rows}
                {(count > SHOWN).then(|| view! {
                    <button class="chat more" on:click=move |_| all.update(|all| {
                        if !all.remove(&more) {
                            all.insert(more.clone());
                        }
                    })>
                        {if full { "Show less" } else { "Show more" }}
                    </button>
                })}
            </div>
        </div>
    }
}

fn chat_row(app: App, chat: Chat) -> impl IntoView {
    let (shown, pressed) = (chat.id.clone(), chat.id.clone());
    let title = chat
        .title
        .clone()
        .unwrap_or_else(|| "New thread".to_owned());
    view! {
        <button
            class="chat"
            class:current=move || app.open.with(|open| open.as_deref() == Some(shown.as_str()))
            on:click=move |_| state::show(app, pressed.clone())
        >
            <span class="chat-title">{title}</span>
            <Mark app chat/>
        </button>
    }
}
