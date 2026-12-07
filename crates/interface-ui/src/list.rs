//! The threads as the lists show them: by project, newest first, each with a mark for
//! what it waits for.

use leptos::prelude::*;

use crate::{
    data::{Chat, ago, base},
    icons::icon,
    state::App,
};

pub struct Group {
    /// The folder; empty for threads that are in no project.
    pub dir: String,
    pub name: String,
    pub chats: Vec<Chat>,
}

/// The saved projects, then folders that are not saved, each with its threads; the
/// threads in no project come last, with an empty `dir`. Agents' threads are left out,
/// and so are threads whose title does not hold `wanted` or, with `only_alive`, that
/// neither work, wait nor were unread.
pub fn groups(app: App, wanted: &str, only_alive: bool) -> Vec<Group> {
    let wanted = wanted.trim().to_lowercase();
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
            if chat.parent_thread_id.is_some()
                || !title.contains(&wanted)
                || (only_alive && !alive(app, chat))
            {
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
    if !wanted.is_empty() || only_alive {
        groups.retain(|group| !group.chats.is_empty());
    }
    groups.push(Group {
        dir: String::new(),
        name: "No project".to_owned(),
        chats: loose,
    });
    for group in &mut groups {
        group
            .chats
            .sort_by_key(|chat| std::cmp::Reverse(chat.active_at));
    }
    groups
}

/// Whether a thread works, waits for the user or has news.
fn alive(app: App, chat: &Chat) -> bool {
    chat.unread
        || app.working.with(|working| working.contains(&chat.id))
        || app
            .approvals
            .with(|all| all.iter().any(|approval| approval.thread == chat.id))
}

/// What a thread in the list waits for: a yes, its work, a reading; else how long ago
/// it was active. A thread on its own branch says so.
#[component]
pub fn Mark(app: App, chat: Chat) -> impl IntoView {
    let id = chat.id;
    let branch = chat.branch.map(|branch| branch.branch);
    view! {
        {branch.map(|branch| view! { <span class="mark-branch" title=branch>{icon("branch")}</span> })}
        {move || {
            if app.approvals.with(|all| all.iter().any(|approval| approval.thread == id)) {
                view! { <span class="mark asks" title="Waits for your answer"></span> }.into_any()
            } else if app.working.with(|working| working.contains(&id)) {
                view! { <span class="spinner" title="At work"></span> }.into_any()
            } else if chat.unread && app.open.with(|open| open.as_deref() != Some(id.as_str())) {
                view! { <span class="mark" title="Unread"></span> }.into_any()
            } else {
                view! { <span class="chat-time">{ago(chat.active_at, app.now.get())}</span> }.into_any()
            }
        }}
    }
}
