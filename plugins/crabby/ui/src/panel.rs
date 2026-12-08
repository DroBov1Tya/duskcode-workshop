//! The panel at the right of the thread: a row each for where it works, how full its
//! context is, its connectors, the files it made and what it changed, each with what it
//! comes to at the right and opening to show the rest; then what runs in the background.
//! It opens at once with what is known, the rest showing as it is read; a row the core
//! has nothing for is left out.

use interface_ui::{
    data::{Chat, base, lasted, tokens},
    icons::icon,
    motion::{Appear, Resizer, width},
    sheets::output_row,
    state::{self, App, Sheet, app},
};
use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

/// The colours of the context's parts, in the order they are listed.
const HUES: [&str; 6] = ["blue", "orange", "green", "gold", "grey", "dim"];

#[component]
pub fn Panel() -> impl IntoView {
    let app = app();
    view! {
        <Appear when=Signal::derive(move || app.panel.get()) motion="slide">
            <aside class="panel" style:width=width("panel")>
                <Resizer name="panel" min=260.0 max=560.0 left=true/>
                <div class="panel-scroll">
                    <Environment/>
                    {move || app.open.with(Option::is_some).then(|| view! {
                        <ContextRow/>
                        <Connectors/>
                        <Outputs/>
                        <Changes/>
                        <Tasks/>
                    })}
                    {move || app.open.with(Option::is_none).then(|| view! { <Connectors/> })}
                </div>
            </aside>
        </Appear>
    }
}

/// A row that opens: its title and chevron, what it comes to at the right, and what it
/// holds, kept open or shut between runs under `name`.
#[component]
fn Row(
    name: &'static str,
    title: &'static str,
    #[prop(into)] aside: ViewFn,
    children: ChildrenFn,
) -> impl IntoView {
    let app = app();
    let open = move || app.sections.with(|open| open.contains(name));
    view! {
        <section class="panel-section" class:open=open>
            <button class="panel-row-head" on:click=move |_| app.toggle_section(name)>
                <span class="panel-title">{title}</span>
                {icon("right")}
                <span class="grow"></span>
                <span class="panel-aside">{move || aside.run()}</span>
            </button>
            <div class="folds" class:shut=move || !open()>
                <div class="folds-inner">
                    <div class="panel-body">{children()}</div>
                </div>
            </div>
        </section>
    }
}

/// A line of shimmer where a value is still being read.
fn waiting() -> AnyView {
    view! { <span class="placeholder-line"></span> }.into_any()
}

/// A path with the home folder written as `~`.
fn short(path: &str) -> String {
    let parts: Vec<&str> = path.splitn(4, '/').collect();
    match parts.as_slice() {
        ["", "Users", _, rest] => format!("~/{rest}"),
        _ => path.to_owned(),
    }
}

fn line(glyph: &'static str, name: String, aside: String) -> impl IntoView {
    let title = format!("{name} {aside}");
    view! {
        <div class="panel-line" title=title>
            {icon(glyph)}
            <span class="panel-name">{name}</span>
            {(!aside.is_empty()).then(|| view! { <span class="panel-note">{aside}</span> })}
        </div>
    }
}

/// The folder a thread works in, or a new one would.
fn folder(app: App, chat: Option<&Chat>) -> String {
    let workspace = app.status.with(|status| status.workspace_dir.clone());
    match chat {
        Some(chat) => chat.project.clone(),
        None => app.folder.get(),
    }
    .unwrap_or(workspace)
}

/// Where the thread works and what it reads before every turn.
#[component]
fn Environment() -> impl IntoView {
    let app = app();
    let aside = move || {
        let chat = app.current();
        let folder = folder(app, chat.as_ref());
        let name = app
            .projects
            .with(|projects| {
                projects
                    .iter()
                    .find(|p| p.dir == folder)
                    .map(|p| p.name.clone())
            })
            .unwrap_or_else(|| base(&folder).to_owned());
        view! { <span>{name}</span> }
    };
    let body = move || {
        let chat = app.current();
        let folder = folder(app, chat.as_ref());
        let repos: Vec<String> = chat
            .as_ref()
            .map(|chat| {
                let mut repos: Vec<String> = chat
                    .pulls
                    .iter()
                    .map(|pull| pull.repository.clone())
                    .collect();
                repos.dedup();
                repos
            })
            .unwrap_or_default();
        let worktree = chat
            .as_ref()
            .and_then(|chat| chat.branch.clone())
            .filter(|branch| branch.dir != folder);
        let branch = app
            .git
            .with(|git| git.as_ref().and_then(|git| git.branch.clone()));
        let context = app.context.get();
        let reading = context.is_none() && app.open.with(Option::is_some);
        let (instructions, memory) = context
            .map(|context| (context.instructions, context.memory))
            .unwrap_or_default();
        let files = |names: &[String]| match names.len() {
            0 => "None".to_owned(),
            1 => "1 file".to_owned(),
            count => format!("{count} files"),
        };
        let parent = folder
            .rsplit_once('/')
            .map(|(parent, _)| short(parent))
            .unwrap_or_default();
        view! {
            {repos.into_iter().map(|repo| line("repo", repo, String::new())).collect_view()}
            <div class="panel-line" title=folder.clone()>
                {icon("folder")}
                <span class="panel-name">{base(&folder).to_owned()}</span>
                <span class="panel-note inline">{format!("· {parent}")}</span>
            </div>
            {branch.map(|branch| line("branch", branch, String::new()))}
            {worktree.map(|tree| view! {
                {line("folder", base(&tree.dir).to_owned(), "worktree".to_owned())}
                {line("branch", tree.branch, String::new())}
            })}
            {chat.is_some().then(|| view! {
            <div class="panel-line" title=instructions.join("\n")>
                {icon("note")}<span class="panel-name">"Instructions"</span>
                <span class="panel-note">{if reading { waiting() } else { files(&instructions).into_any() }}</span>
            </div>
            <div class="panel-line" title=memory.join("\n")>
                {icon("brain")}<span class="panel-name">"Memory"</span>
                <span class="panel-note">{if reading { waiting() } else { files(&memory).into_any() }}</span>
            </div>
            })}
        }
    };
    view! {
        <Row name="environment" title="Environment" aside=aside>{body}</Row>
    }
}

/// How full the context is, and what it is made of.
#[component]
fn ContextRow() -> impl IntoView {
    let app = app();
    let shown = move || {
        app.context
            .with(|context| context.as_ref().is_none_or(|context| context.limit > 0))
    };
    let aside = move || match app.context.get() {
        None => waiting(),
        Some(context) => {
            let percent = context.percent();
            view! {
                <span>{format!("{percent}%")}</span>
                <span class="meter"><span style:width=format!("{percent}%")></span></span>
            }
            .into_any()
        }
    };
    let body = move || {
        let Some(context) = app.context.get() else {
            return view! { <div class="panel-line">{waiting()}</div> }.into_any();
        };
        let limit = context.limit.max(1);
        let share = |count: u64| count as f64 * 100.0 / limit as f64;
        let free = context.limit.saturating_sub(context.total);
        let compact = app.status.with(|status| status.auto_compact_at);
        let parts: Vec<(String, u64, &'static str)> = context
            .categories
            .iter()
            .enumerate()
            .map(|(at, (name, count))| (name.clone(), *count, HUES[at.min(HUES.len() - 1)]))
            .collect();
        view! {
            <div class="context-head">
                <span>{format!("{}% used", context.percent())}</span>
                <span class="panel-note">{format!("{} / {}", tokens(context.total), tokens(context.limit))}</span>
            </div>
            <div class="context-bar">
                {parts.iter().map(|(name, count, hue)| view! {
                    <span class=format!("hue-{hue}") title=name.clone() style:width=format!("{:.2}%", share(*count))></span>
                }).collect_view()}
            </div>
            <div class="context-line">
                <span>"Auto-compact at"</span>
                <span class="panel-note">{match compact {
                    Some(percent) => format!("{percent}% ({})", tokens(context.limit * percent / 100)),
                    None => "Off".to_owned(),
                }}</span>
            </div>
            {parts.into_iter().map(|(name, count, hue)| {
                let mut title = name.clone();
                if let Some(first) = title.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                view! {
                    <div class="context-line part">
                        <span class=format!("swatch hue-{hue}")></span>
                        <span class="panel-name">{title}</span>
                        <span class="panel-note">{tokens(count)}</span>
                        <span class="context-share">{format!("{:.1}%", share(count))}</span>
                    </div>
                }
            }).collect_view()}
            <div class="context-line part free">
                <span class="swatch hue-none"></span>
                <span class="panel-name">"Free space"</span>
                <span class="panel-note">{tokens(free)}</span>
                <span class="context-share">{format!("{:.1}%", share(free))}</span>
            </div>
        }
        .into_any()
    };
    move || shown().then(|| view! { <Row name="context" title="Context" aside=aside>{body}</Row> })
}

/// The MCP servers and how each stands.
#[component]
fn Connectors() -> impl IntoView {
    let app = app();
    let aside = move || {
        let (failed, ready, all) = app.status.with(|status| {
            let failed = status
                .mcp
                .iter()
                .filter(|server| server.standing().1)
                .count();
            let ready = status
                .mcp
                .iter()
                .filter(|server| server.state.get("Ready").is_some())
                .count();
            (failed, ready, status.mcp.len())
        });
        let said = match (failed, ready) {
            (0, 0) => format!("{all}"),
            (0, ready) => format!("{ready} connected"),
            (failed, _) => format!("{failed} to reconnect"),
        };
        view! { <span>{said}</span> }
    };
    let body = move || {
        app.status
            .with(|status| status.mcp.clone())
            .into_iter()
            .map(|server| {
                let (standing, bad) = server.standing();
                let letter = server
                    .name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_ascii_uppercase();
                view! {
                    <div class="panel-line">
                        <span class="letter">{letter.to_string()}</span>
                        <span class="panel-name">{server.name}</span>
                        <span class="panel-note" class:bad=bad>{standing}</span>
                    </div>
                }
            })
            .collect_view()
    };
    move || {
        app.status
            .with(|status| !status.mcp.is_empty())
            .then(|| view! { <Row name="connectors" title="Connectors" aside=aside>{body}</Row> })
    }
}

/// The files the agents made since the thread started.
#[component]
fn Outputs() -> impl IntoView {
    let app = app();
    let shown = move || app.reading.get() || app.outputs.with(|outputs| !outputs.is_empty());
    let aside = move || {
        if app.reading.get() && app.outputs.with(Vec::is_empty) {
            waiting()
        } else {
            view! { <span>{app.outputs.with(Vec::len)}</span> }.into_any()
        }
    };
    let body = move || {
        view! {
            {app.outputs.get().into_iter().map(|output| output_row(app, output)).collect_view()}
            <button class="panel-more" on:click=move |_| app.sheet.set(Sheet::Outputs)>"All outputs"</button>
        }
    };
    move || shown().then(|| view! { <Row name="outputs" title="Outputs" aside=aside>{body}</Row> })
}

/// The lines the thread changed in its folder, and the pull requests it linked.
#[component]
fn Changes() -> impl IntoView {
    let app = app();
    let pulls = move || app.current().map(|chat| chat.pulls).unwrap_or_default();
    let shown = move || app.sum.get().files > 0 || !pulls().is_empty();
    let aside = move || {
        let count = pulls().len();
        let sum = app.sum.get();
        if count > 0 {
            view! { <span>{format!("{count} pull request{}", if count == 1 { "" } else { "s" })}</span> }.into_any()
        } else {
            view! {
                <span class="count add">{format!("+{}", sum.added)}</span>
                <span class="count del">{format!("-{}", sum.removed)}</span>
            }
            .into_any()
        }
    };
    let body = move || {
        let sum = app.sum.get();
        let folder = app
            .current()
            .and_then(|chat| chat.project)
            .unwrap_or_else(|| app.status.with(|status| status.workspace_dir.clone()));
        view! {
            {(sum.files > 0).then(|| view! {
                <button class="panel-line link-line" on:click=move |_| app.sheet.set(Sheet::Changes)>
                    {icon("diff")}
                    <span class="panel-name">{format!("{} · {} file{}", base(&folder), sum.files, if sum.files == 1 { "" } else { "s" })}</span>
                    <span class="count add">{format!("+{}", sum.added)}</span>
                    <span class="count del">{format!("-{}", sum.removed)}</span>
                </button>
            })}
            {pulls().into_iter().map(|pull| {
                let url = pull.url.clone();
                view! {
                    <button class="panel-line link-line" title=pull.url.clone() on:click=move |_| {
                        let url = url.clone();
                        if url.starts_with("https://") {
                            spawn_local(async move {
                                let _ = interface_ui::host::host(json!({ "op": "open_link", "url": url })).await;
                            });
                        }
                    }>
                        {icon("pr")}
                        <span class="panel-name">{format!("{} #{}", pull.repository, pull.number)}</span>
                    </button>
                }
            }).collect_view()}
        }
    };
    move || shown().then(|| view! { <Row name="changes" title="Changes" aside=aside>{body}</Row> })
}

/// What runs in the background: commands and agents at work, then how many ended.
#[component]
fn Tasks() -> impl IntoView {
    let app = app();
    move || {
        let jobs = app.jobs.get();
        let agents = app.agents();
        if jobs.is_empty() && agents.is_empty() {
            return None;
        }
        let now = app.now.get();
        let working: Vec<_> = app.working.with(|working| {
            agents
                .iter()
                .filter(|agent| working.contains(&agent.id))
                .cloned()
                .collect()
        });
        let finished =
            jobs.iter().filter(|job| !job.running).count() + agents.len() - working.len();
        let failed = jobs.iter().filter(|job| job.failed()).count();
        Some(view! {
            <section class="panel-section tasks">
                <div class="panel-title tasks-title">"Background tasks"</div>
                {working.into_iter().map(|agent| {
                    let (id, open) = (agent.id.clone(), agent.id.clone());
                    let name = agent.title.clone().or(agent.name.clone()).unwrap_or_else(|| "An agent".to_owned());
                    view! {
                        <div class="task">
                            {icon("diamonds")}
                            <button class="task-name" title=name.clone() on:click=move |_| state::show_agent(app, open.clone())>{name.clone()}</button>
                            <span class="task-time">{lasted((now - agent.created_at as f64) as i64)}</span>
                            <button class="task-stop" title="Stop this agent" on:click=move |_| state::stop_agent(app, id.clone())>{icon("square")}</button>
                        </div>
                    }
                }).collect_view()}
                {jobs.iter().filter(|job| job.running).map(|job| {
                    let name = if job.name.is_empty() { job.command.clone() } else { job.name.clone() };
                    let id = job.job_id.clone();
                    view! {
                        <div class="task" title=job.command.clone()>
                            {icon("terminal")}
                            <span class="task-name">{name}</span>
                            <span class="task-time">{lasted((now - job.started_at as f64) as i64)}</span>
                            {job.stoppable.then(|| view! {
                                <button class="task-stop" title="Stop this command" on:click=move |_| state::stop_job(app, id.clone())>{icon("square")}</button>
                            })}
                        </div>
                    }
                }).collect_view()}
                {(finished > 0 || failed > 0).then(|| view! {
                    <div class="task done">
                        {icon("diamonds")}
                        <span class="task-name">{format!("{finished} finished")}</span>
                        {(failed > 0).then(|| view! { <span class="task-failed">{format!("{failed} failed")}</span> })}
                    </div>
                })}
            </section>
        })
    }
}
