//! The list on the left: a new thread, the projects with their threads, the settings.

use std::collections::HashSet;

use leptos::prelude::*;
use serde_json::json;

use crate::{
    data::{Chat, ago, base},
    icons::icon,
    state::{self, app},
};

/// How many threads a project shows before "Show more".
const SHOWN: usize = 6;

struct Group {
    /// The folder; empty for threads that are in no project.
    dir: String,
    name: String,
    chats: Vec<Chat>,
}

#[component]
pub fn Sidebar() -> impl IntoView {
    let app = app();
    let searching = RwSignal::new(false);
    let filter = RwSignal::new(String::new());
    let all = RwSignal::new(HashSet::<String>::new());

    let groups = move || {
        let wanted = filter.get().trim().to_lowercase();
        let workspace = app.status.with(|status| status.workspace_dir.clone());
        let mut groups: Vec<Group> = app.projects.with(|projects| {
            projects
                .iter()
                .map(|project| Group {
                    dir: project.dir.clone(),
                    name: project.name.clone(),
                    chats: Vec::new(),
                })
                .collect()
        });
        let mut loose = Vec::new();
        app.chats.with(|chats| {
            for chat in chats {
                let title = chat.title.as_deref().unwrap_or_default().to_lowercase();
                if chat.parent_thread_id.is_some() || !title.contains(&wanted) {
                    continue;
                }
                match chat.project.as_deref().filter(|dir| *dir != workspace) {
                    None => loose.push(chat.clone()),
                    Some(dir) => match groups.iter_mut().find(|group| group.dir == dir) {
                        Some(group) => group.chats.push(chat.clone()),
                        None => groups.push(Group {
                            dir: dir.to_owned(),
                            name: base(dir).to_owned(),
                            chats: vec![chat.clone()],
                        }),
                    },
                }
            }
        });
        if !wanted.is_empty() {
            groups.retain(|group| !group.chats.is_empty());
        }
        if !loose.is_empty() {
            groups.push(Group {
                dir: String::new(),
                name: "No project".to_owned(),
                chats: loose,
            });
        }
        for group in &mut groups {
            group
                .chats
                .sort_by_key(|chat| std::cmp::Reverse(chat.active_at));
        }
        groups
    };

    let chat_row = move |chat: Chat| {
        let (id, shown, pressed) = (chat.id.clone(), chat.id.clone(), chat.id.clone());
        let (busy, asks) = (chat.id.clone(), chat.id.clone());
        let at = chat.active_at;
        view! {
            <button
                class="chat"
                class:current=move || app.open.with(|open| open.as_deref() == Some(shown.as_str()))
                on:click=move |_| state::show(app, pressed.clone())
            >
                <span class="chat-title">{chat.title.unwrap_or_else(|| "New thread".to_owned())}</span>
                {move || {
                    if app.approvals.with(|all| all.iter().any(|approval| approval.thread == asks)) {
                        view! { <span class="mark asks" title="Waits for your answer"></span> }.into_any()
                    } else if app.working.with(|working| working.contains(&busy)) {
                        view! { <span class="spinner"></span> }.into_any()
                    } else if chat.unread && app.open.with(|open| open.as_deref() != Some(id.as_str())) {
                        view! { <span class="mark"></span> }.into_any()
                    } else {
                        view! { <span class="chat-time">{ago(at, app.now.get())}</span> }.into_any()
                    }
                }}
            </button>
        }
    };

    let group_view = move |group: Group| {
        let Group { dir, name, chats } = group;
        let (fold, folded, start, more, more_key) = (
            dir.clone(),
            dir.clone(),
            dir.clone(),
            dir.clone(),
            dir.clone(),
        );
        let count = chats.len();
        let full = all.with(|all| all.contains(&dir));
        let rows = chats
            .into_iter()
            .take(if full { usize::MAX } else { SHOWN })
            .map(chat_row)
            .collect_view();
        let is_folded = move || app.folded.with(|set| set.contains(&folded));
        let is_folded_rows = is_folded.clone();
        view! {
            <div class="project">
                <div class="project-row">
                    <button
                        class="project-name"
                        on:click=move |_| {
                            app.folded.update(|set| {
                                if !set.remove(&fold) {
                                    set.insert(fold.clone());
                                }
                            });
                            app.keep("folded", json!(app.folded.get_untracked()));
                        }
                    >
                        <span class="twist" class:shut=is_folded>{icon("down")}</span>
                        {icon("folder")}
                        <span class="chat-title">{name}</span>
                    </button>
                    <button
                        class="ghost small"
                        title="New thread here"
                        on:click=move |_| state::fresh(app, (!start.is_empty()).then(|| start.clone()))
                    >
                        {icon("compose")}
                    </button>
                </div>
                <div class="project-chats" class:hidden=is_folded_rows>
                    {rows}
                    {(count == 0).then(|| view! { <div class="none">"No threads"</div> })}
                    {(count > SHOWN).then(|| view! {
                        <button
                            class="chat more"
                            on:click=move |_| all.update(|all| {
                                if !all.remove(&more) {
                                    all.insert(more.clone());
                                }
                            })
                        >
                            {if all.with_untracked(|all| all.contains(&more_key)) { "Show less" } else { "Show more" }}
                        </button>
                    })}
                </div>
            </div>
        }
    };

    view! {
        <aside class="side">
            <div class="side-top drag" on:mousedown=crate::thread::drag></div>
            <nav class="side-nav">
                <button class="nav" on:click=move |_| state::fresh(app, app.folder.get_untracked())>
                    {icon("compose")}<span>"New thread"</span>
                </button>
                <button class="nav" class:on=move || searching.get() on:click=move |_| {
                    searching.update(|on| *on = !*on);
                    filter.set(String::new());
                }>
                    {icon("search")}<span>"Search"</span>
                </button>
            </nav>
            {move || searching.get().then(|| view! {
                <input
                    class="side-search"
                    placeholder="Search threads"
                    autofocus
                    prop:value=move || filter.get()
                    on:input=move |event| filter.set(event_target_value(&event))
                />
            })}
            <div class="side-head">
                <span>"Projects"</span>
                <button class="ghost small" title="Add a project" on:click=move |_| state::add_project(app)>
                    {icon("plus")}
                </button>
            </div>
            <div class="side-list">
                {move || {
                    all.track();
                    groups().into_iter().map(group_view).collect_view()
                }}
            </div>
            <div class="side-foot">
                <button class="nav" on:click=move |_| app.settings.set(true)>
                    {icon("settings")}<span>"Settings"</span>
                </button>
            </div>
        </aside>
    }
}
