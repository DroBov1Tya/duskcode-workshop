//! The left of the window: a rail of icons for what ExCode can open, and the list of
//! projects with their threads, then the recent threads in no project.

use std::collections::HashSet;

use interface_ui::{
    conversation::drag,
    data::Chat,
    icons::icon,
    list::{Group, Mark, groups},
    menus::{MenuButton, app_items},
    state::{self, App, Sheet, app},
};
use leptos::prelude::*;
use serde_json::json;

/// How many threads a project shows before "Show more".
const SHOWN: usize = 5;

#[component]
pub fn Left() -> impl IntoView {
    let app = app();
    let back = move || app.back.with(Vec::is_empty);
    let forward = move || app.forward.with(Vec::is_empty);
    view! {
        <div class="left">
            <div class="left-top drag" on:mousedown=drag>
                <button class="ghost" title="Hide the sidebar" on:click=move |_| toggle_side(app)>{icon("side")}</button>
                <span class="grow"></span>
                <button class="ghost" title="Back" disabled=back on:click=move |_| state::step(app, true)>{icon("left")}</button>
                <button class="ghost" title="Forward" disabled=forward on:click=move |_| state::step(app, false)>{icon("right")}</button>
            </div>
            <div class="left-body">
                <Rail/>
                <Side/>
            </div>
        </div>
    }
}

pub fn toggle_side(app: App) {
    app.sidebar.update(|shown| *shown = !*shown);
    app.keep("sidebar", json!(app.sidebar.get_untracked()));
}

/// What ExCode can open, one icon each.
#[component]
fn Rail() -> impl IntoView {
    let app = app();
    let sheet = move |sheet: Sheet| move || app.sheet.get() == sheet;
    view! {
        <nav class="rail">
            <button class="rail-button" class:on=move || app.open.with(Option::is_none) && app.sheet.get() == Sheet::None
                title="New thread" on:click=move |_| {
                    app.sheet.set(Sheet::None);
                    state::fresh(app, app.folder.get_untracked());
                }>
                {icon("home")}
            </button>
            <button class="rail-button" class:on=sheet(Sheet::Outputs) title="Outputs" on:click=move |_| app.sheet.set(Sheet::Outputs)>
                {icon("box")}
            </button>
            <button class="rail-button" class:on=sheet(Sheet::Plugins) title="Plugins" on:click=move |_| app.sheet.set(Sheet::Plugins)>
                {icon("plug")}
            </button>
            <MenuButton name="rail" title="More" class="rail-button" items=app_items>{icon("more")}</MenuButton>
            <span class="grow"></span>
            <button class="rail-button" class:on=sheet(Sheet::Settings) title="Settings" on:click=move |_| app.sheet.set(Sheet::Settings)>
                {icon("settings")}
            </button>
        </nav>
    }
}

#[component]
fn Side() -> impl IntoView {
    let app = app();
    let searching = RwSignal::new(false);
    let alive = RwSignal::new(false);
    let filter = RwSignal::new(String::new());
    let all = RwSignal::new(HashSet::<String>::new());

    let lists = move || {
        all.track();
        let mut groups = groups(app, &filter.get(), alive.get());
        let recents = groups.pop().map(|group| group.chats).unwrap_or_default();
        view! {
            <div class="side-head">
                <span>"Projects"</span>
                <button class="ghost small" title="Add a project" on:click=move |_| state::add_project(app)>
                    {icon("plus")}
                </button>
            </div>
            {groups.into_iter().map(|group| project(app, group, all)).collect_view()}
            {(!recents.is_empty()).then(|| view! {
                <div class="side-head"><span>"Recents"</span></div>
                {recents.into_iter().map(|chat| chat_row(app, chat, false)).collect_view()}
            })}
        }
    };

    view! {
        <aside class="side">
            <div class="side-title">
                <MenuButton name="excode" title="ExCode" class="title-button" items=app_items>
                    <span>"ExCode"</span>{icon("down")}
                </MenuButton>
                <span class="grow"></span>
                <button class="ghost" class:on=move || alive.get()
                    title="Only threads at work, waiting or unread"
                    on:click=move |_| alive.update(|on| *on = !*on)>
                    {icon("filter")}
                </button>
                <button class="ghost" class:on=move || searching.get() title="Search threads" on:click=move |_| {
                    searching.update(|on| *on = !*on);
                    filter.set(String::new());
                }>
                    {icon("search")}
                </button>
            </div>
            {move || searching.get().then(|| view! {
                <input
                    class="side-search"
                    placeholder="Search threads"
                    autofocus
                    prop:value=move || filter.get()
                    on:input=move |event| filter.set(event_target_value(&event))
                />
            })}
            <button class="nav" on:click=move |_| state::fresh(app, app.folder.get_untracked())>
                {icon("compose")}<span>"New chat"</span>
            </button>
            <div class="side-list">{lists}</div>
        </aside>
    }
}

fn chat_row(app: App, chat: Chat, nested: bool) -> impl IntoView {
    let (shown, pressed) = (chat.id.clone(), chat.id.clone());
    let title = chat
        .title
        .clone()
        .unwrap_or_else(|| "New thread".to_owned());
    view! {
        <button
            class="chat"
            class:nested=nested
            class:current=move || app.open.with(|open| open.as_deref() == Some(shown.as_str()))
            on:click=move |_| state::show(app, pressed.clone())
        >
            <span class="chat-title">{title}</span>
            <Mark app chat/>
        </button>
    }
}

fn project(app: App, group: Group, all: RwSignal<HashSet<String>>) -> impl IntoView {
    let Group { dir, name, chats } = group;
    let full = all.with_untracked(|all| all.contains(&dir));
    let count = chats.len();
    let rows = chats
        .into_iter()
        .take(if full { usize::MAX } else { SHOWN })
        .map(|chat| chat_row(app, chat, true))
        .collect_view();
    let (fold, folded, start, more) = (dir.clone(), dir.clone(), dir.clone(), dir);
    let shut = move || app.folded.with(|set| set.contains(&folded));
    view! {
        <div class="project">
            <div class="project-row">
                <button class="project-name" on:click=move |_| {
                    app.folded.update(|set| {
                        if !set.remove(&fold) {
                            set.insert(fold.clone());
                        }
                    });
                    app.keep("folded", json!(app.folded.get_untracked()));
                }>
                    {icon("folder")}
                    <span class="chat-title">{name}</span>
                </button>
                <button class="ghost small" title="New thread here"
                    on:click=move |_| state::fresh(app, (!start.is_empty()).then(|| start.clone()))>
                    {icon("compose")}
                </button>
            </div>
            <div class="project-chats" class:hidden=shut>
                {rows}
                {(count > SHOWN).then(|| view! {
                    <button class="chat nested more" on:click=move |_| all.update(|all| {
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
