//! The left of the window: a rail of icons for what ExCode can open, and the list of
//! projects with their threads, then the recent threads in no project.

use std::collections::HashSet;

use interface_ui::{
    context::Tone,
    context_view::ContextDetails,
    conversation::drag,
    data::{Chat, span},
    icons::icon,
    list::{Group, Mark, groups},
    menus::{MenuButton, app_items},
    motion::{Appear, Resizer, width},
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
            <button class="rail-button" class:on=sheet(Sheet::Plugins) title="Plugins" on:click=move |_| {
                app.sheet.update(|open| *open = if *open == Sheet::Plugins { Sheet::None } else { Sheet::Plugins });
            }>
                {icon("plug")}
            </button>
            <MenuButton name="rail" title="More" class="rail-button" items=app_items>{icon("more")}</MenuButton>
            <span class="grow"></span>
            <Limits/>
            <button class="rail-avatar" class:on=sheet(Sheet::Settings) title="Settings" on:click=move |_| app.sheet.set(Sheet::Settings)>
                "DC"
            </button>
        </nav>
    }
}

/// The ring at the rail's foot: how full the open chat's context is, opening the details
/// of that and, below, of the provider's own limits.
#[component]
fn Limits() -> impl IntoView {
    let app = app();
    // The chat's context; none while no chat is open or its report is not read yet.
    let gauge = move || {
        let compact = app.status.with(|status| status.auto_compact_at);
        app.context.with(|context| {
            context
                .as_ref()
                .filter(|c| c.limit > 0)
                .map(|c| c.gauge(compact))
        })
    };
    let used = move || gauge().map(|gauge| gauge.percent);
    let tone = move || gauge().map(|gauge| gauge.tone);
    // The ring's circumference is 2π·7.
    let dash = move || format!("{:.2} 44", used().unwrap_or(0) as f64 * 43.98 / 100.0);
    let provider = move || {
        let (limits, page) = app
            .status
            .with(|status| (status.limits.clone(), status.usage_url.clone()));
        let windows = limits
            .as_ref()
            .map(|limits| limits.plan.clone())
            .unwrap_or_default();
        let rates: Vec<(&'static str, interface_ui::data::RateLimit)> = limits
            .as_ref()
            .map(|limits| {
                [
                    ("Requests a minute", limits.requests.clone()),
                    ("Tokens a minute", limits.tokens.clone()),
                ]
                .into_iter()
                .filter_map(|(name, rate)| Some((name, rate?)))
                .filter(|(_, rate)| rate.limit > 0)
                .collect()
            })
            .unwrap_or_default();
        let empty = windows.is_empty() && rates.is_empty();
        view! {
            <div class="menu-title">"Provider limits"</div>
            {empty.then(|| view! { <div class="none">"This provider reports no limits"</div> })}
            {windows.into_iter().map(|window| {
                let used = window.used_percent.min(100);
                view! {
                    <div class="limit">
                        <div class="limit-head">
                            <span>{window.name()}</span>
                            <span class="limit-note">{format!("{used}% used")}</span>
                        </div>
                        <div class="limit-bar" class:warn={used >= 80}><span style:width=format!("{used}%")></span></div>
                        {window.resets_in.map(|seconds| view! { <div class="limit-note">{format!("Resets in {}", span(seconds))}</div> })}
                    </div>
                }
            }).collect_view()}
            {rates.into_iter().map(|(name, rate)| {
                let used = 100 - rate.remaining.min(rate.limit) * 100 / rate.limit;
                view! {
                    <div class="limit">
                        <div class="limit-head">
                            <span>{name}</span>
                            <span class="limit-note">{format!("{} of {} left", rate.remaining, rate.limit)}</span>
                        </div>
                        <div class="limit-bar" class:warn={used >= 80}><span style:width=format!("{used}%")></span></div>
                    </div>
                }
            }).collect_view()}
            {page.filter(|url| url.starts_with("https://")).map(|url| view! {
                <button class="item" on:click=move |_| {
                    app.menu.set("");
                    let url = url.clone();
                    leptos::task::spawn_local(async move {
                        let _ = interface_ui::host::host(serde_json::json!({ "op": "open_link", "url": url })).await;
                    });
                }>{icon("globe")}<span class="item-text">"Open the provider's usage page"</span></button>
            })}
        }
    };
    let details = move || {
        view! {
            <div class="menu popover limits">
                <div class="menu-title">"Context"</div>
                {move || if app.open.with(Option::is_some) {
                    view! { <div class="context-details"><ContextDetails/></div> }.into_any()
                } else {
                    view! { <div class="none">"Open a chat to see its context"</div> }.into_any()
                }}
                {provider()}
            </div>
        }
    };
    view! {
        <div class="pick limits-pick">
            <button class="rail-button ring" class:on=move || app.menu.get() == "limits"
                title=move || match used() { Some(used) => format!("Context: {used}% used"), None => "Context".to_owned() }
                on:click=move |_| app.menu.update(|open| *open = if *open == "limits" { "" } else { "limits" })>
                <svg class="ring-icon" viewBox="0 0 20 20" aria-hidden="true">
                    <circle class="ring-track" cx="10" cy="10" r="7"></circle>
                    <circle class="ring-used" class:hidden=move || used().is_none_or(|used| used == 0)
                        class:warn=move || tone() == Some(Tone::Near) class:full=move || tone() == Some(Tone::Full)
                        cx="10" cy="10" r="7" stroke-dasharray=dash></circle>
                </svg>
            </button>
            <Appear when=Signal::derive(move || app.menu.get() == "limits") motion="pop">{details}</Appear>
        </div>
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
        <aside class="side" style:width=width("side")>
            <Resizer name="side" min=200.0 max=420.0/>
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
            <button class="nav" on:click=move |_| {
                app.sheet.set(Sheet::None);
                state::fresh(app, app.folder.get_untracked());
            }>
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
