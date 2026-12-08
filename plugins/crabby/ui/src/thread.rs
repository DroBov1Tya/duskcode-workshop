//! The middle of the window: the open thread's title with its menu, its conversation as
//! one centred column, and the message box with what it answers with under it.

use interface_ui::{
    composer::{AddPicture, Attached, Draft, EffortPick, Input, ModePick, ModelPick, SendStop},
    conversation::{Conversation, Fold, Waiting, drag},
    data::base,
    icons::icon,
    menus::{MenuButton, Title, thread_items},
    plugins::PluginsPage,
    state::{Sheet, app},
};
use leptos::prelude::*;
use serde_json::json;

use crate::{panel::Panel, sidebar::steps};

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
                <span class="side-off">{steps(app)}</span>
                <Title/>
                <MenuButton name="thread" title="Thread" items=thread_items>{icon("down")}</MenuButton>
                <span class="grow"></span>
                <button class="ghost" class:on=move || app.panel.get()
                    title=move || if app.panel.get() { "Hide the panel" } else { "Show the panel" }
                    on:click=move |_| {
                    app.panel.update(|shown| *shown = !*shown);
                    app.keep("panel", json!(app.panel.get_untracked()));
                }>
                    {icon("panel")}
                </button>
            </header>
            {move || (app.sheet.get() == Sheet::Plugins).then(|| view! { <PluginsPage/> })}
            <div class="body" class:hidden=move || app.sheet.get() == Sheet::Plugins>
                <div class="thread">
                    <Conversation fold=Fold::Steps/>
                    <div class="dock">
                        <div class="column">
                            {move || blank().then(|| view! {
                                <div class="welcome">
                                    <h1>{move || match place() {
                                        place if place.is_empty() => "Where shall we start?".to_owned(),
                                        place => format!("Back to {place}"),
                                    }}</h1>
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

/// The message box in one line, with the model, effort and mode under it.
#[component]
fn Composer() -> impl IntoView {
    let draft = Draft::default();
    view! {
        <div class="composer">
            <Attached draft/>
            <div class="composer-row">
                <AddPicture draft/>
                <Input draft new="What should we do?" follow="Reply"/>
                <SendStop draft/>
            </div>
        </div>
        <div class="under">
            <ModelPick/>
            <EffortPick right=true/>
            <ModePick right=true/>
        </div>
    }
}
