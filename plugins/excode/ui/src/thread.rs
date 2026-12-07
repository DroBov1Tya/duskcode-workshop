//! The middle of the window: the open thread's title and buttons, its conversation as
//! one centred column, and the rounded message box under it.

use interface_ui::{
    composer::{AddPicture, Attached, Draft, EffortPick, Input, ModePick, ModelPick, SendStop},
    conversation::{Conversation, Fold, Waiting, drag},
    data::base,
    icons::icon,
    menus::{MenuButton, Title, thread_items},
    state::app,
};
use leptos::prelude::*;
use serde_json::json;

use crate::{panel::Panel, sidebar::toggle_side};

#[component]
pub fn Main() -> impl IntoView {
    let app = app();
    let place = move || {
        let folder = match app.current() {
            Some(chat) => chat.project,
            None => app.folder.get(),
        };
        let workspace = app.status.with(|status| status.workspace_dir.clone());
        folder
            .filter(|folder| *folder != workspace)
            .map(|folder| base(&folder).to_owned())
            .unwrap_or_default()
    };
    let blank = move || app.open.with(Option::is_none) && app.segments.with(Vec::is_empty);
    view! {
        <main class="main" class:blank=blank>
            <header class="bar drag" on:mousedown=drag>
                <button class="ghost side-off" title="Show the sidebar" on:click=move |_| toggle_side(app)>{icon("side")}</button>
                {icon("folder")}
                <Title/>
                <span class="grow"></span>
                <MenuButton name="thread" title="More" right=true items=thread_items>{icon("more")}</MenuButton>
                <button class="ghost" class:on=move || app.panel.get() title="Changes, outputs and agents" on:click=move |_| {
                    app.panel.update(|shown| *shown = !*shown);
                    app.keep("panel", json!(app.panel.get_untracked()));
                }>
                    {icon("panel")}
                </button>
            </header>
            <div class="body">
                <div class="thread">
                    <Conversation fold=Fold::Time/>
                    <div class="dock">
                        <div class="column">
                            {move || blank().then(|| view! {
                                <div class="welcome">
                                    <h1>"What should we build?"</h1>
                                    <p>{move || match place() {
                                        place if place.is_empty() => "A new thread, in no project".to_owned(),
                                        place => format!("A new thread in {place}"),
                                    }}</p>
                                </div>
                            })}
                            <Waiting/>
                            <Composer/>
                        </div>
                    </div>
                </div>
                <Panel/>
            </div>
        </main>
    }
}

/// The message box: the text over one row of what goes with it.
#[component]
fn Composer() -> impl IntoView {
    let draft = Draft::default();
    view! {
        <div class="composer">
            <Attached draft/>
            <Input draft new="Describe a task" follow="Ask for a follow-up"/>
            <div class="composer-row">
                <AddPicture draft/>
                <ModePick/>
                <span class="grow"></span>
                <ModelPick/>
                <EffortPick right=true/>
                <SendStop draft/>
            </div>
        </div>
    }
}
