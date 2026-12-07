//! The panel at the right of the open thread: where it works (folders, branch, the
//! instructions and memory it reads, how full its context is), the MCP servers it can
//! reach, the files it made and what it changed. A part with nothing to show is left out.

use interface_ui::{
    data::{Chat, Server, base},
    icons::icon,
    sheets::output_row,
    state::{App, Sheet, app},
};
use leptos::prelude::*;

/// How many servers and outputs show before "Show more".
const FEW: usize = 3;

#[component]
pub fn Panel() -> impl IntoView {
    let app = app();
    move || {
        let chat = app.current().filter(|_| app.panel.get())?;
        Some(view! {
            <aside class="panel">
                {environment(app, chat)}
                {context(app)}
                <Connectors/>
                {outputs(app)}
                {changes(app)}
            </aside>
        })
    }
}

fn row(glyph: &'static str, name: String, aside: String) -> impl IntoView {
    let title = name.clone();
    view! {
        <div class="panel-row" title=title>
            {icon(glyph)}
            <span class="panel-name">{name}</span>
            {(!aside.is_empty()).then(|| view! { <span class="panel-aside">{aside}</span> })}
        </div>
    }
}

/// Where the thread works and what it reads before every turn.
fn environment(app: App, chat: Chat) -> impl IntoView {
    let workspace = app.status.with(|status| status.workspace_dir.clone());
    let folder = chat.project.unwrap_or(workspace);
    let worktree = chat
        .branch
        .as_ref()
        .map(|branch| branch.dir.clone())
        .filter(|dir| *dir != folder);
    let branch = chat.branch.map(|branch| branch.branch).or_else(|| {
        app.git
            .with(|git| git.as_ref().and_then(|git| git.branch.clone()))
    });
    let (instructions, memory) = app
        .context
        .with(|context| {
            context
                .as_ref()
                .map(|context| (context.instructions.clone(), context.memory.clone()))
        })
        .unwrap_or_default();
    let files = |names: &[String]| match names.len() {
        0 => "None".to_owned(),
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    };
    view! {
        <section>
            <div class="panel-head">"Environment"</div>
            {row("folder", base(&folder).to_owned(), folder.clone())}
            {worktree.map(|dir| row("folder", base(&dir).to_owned(), "worktree".to_owned()))}
            {branch.map(|branch| row("branch", branch, String::new()))}
            <div class="panel-row" title=instructions.join("\n")>
                {icon("book")}<span class="panel-name">"Instructions"</span>
                <span class="panel-aside">{files(&instructions)}</span>
            </div>
            <div class="panel-row" title=memory.join("\n")>
                {icon("memory")}<span class="panel-name">"Memory"</span>
                <span class="panel-aside">{files(&memory)}</span>
            </div>
        </section>
    }
}

/// How full the context is, as a share of the model's limit.
fn context(app: App) -> Option<impl IntoView> {
    let context = app.context.get().filter(|context| context.limit > 0)?;
    let percent = context.percent();
    Some(view! {
        <section>
            <div class="panel-row context" title=format!("{} of {} tokens", context.total, context.limit)>
                <span class="panel-name">"Context"</span>
                <span class="panel-aside">{format!("{percent}%")}</span>
                <span class="meter"><span style=format!("width: {percent}%")></span></span>
            </div>
        </section>
    })
}

/// The MCP servers and how each stands.
#[component]
fn Connectors() -> impl IntoView {
    let app = app();
    let all = RwSignal::new(false);
    move || {
        let servers: Vec<Server> = app.status.with(|status| status.mcp.clone());
        if servers.is_empty() {
            return None;
        }
        let more = servers.len() > FEW;
        let shown = if all.get() { servers.len() } else { FEW };
        Some(view! {
            <section>
                <div class="panel-head">"Connectors"</div>
                {servers.into_iter().take(shown).map(|server| {
                    let (standing, bad) = server.standing();
                    let letter = server.name.chars().next().unwrap_or('?').to_ascii_uppercase();
                    view! {
                        <div class="panel-row">
                            <span class="letter">{letter.to_string()}</span>
                            <span class="panel-name">{server.name}</span>
                            <span class="panel-aside" class:bad=bad>{standing}</span>
                        </div>
                    }
                }).collect_view()}
                {more.then(|| view! {
                    <button class="panel-more" on:click=move |_| all.update(|all| *all = !*all)>
                        {move || if all.get() { "Show less" } else { "Show more" }}
                    </button>
                })}
            </section>
        })
    }
}

fn outputs(app: App) -> Option<impl IntoView> {
    let outputs = app.outputs.get();
    (!outputs.is_empty()).then(|| {
        view! {
            <section>
                <div class="panel-head">"Outputs"</div>
                {outputs.into_iter().take(FEW).map(|output| output_row(app, output)).collect_view()}
            </section>
        }
    })
}

/// The lines the thread changed in its folder; "View changes" shows each diff.
fn changes(app: App) -> Option<impl IntoView> {
    let sum = app.sum.get();
    let folder = app.current().and_then(|chat| chat.project)?;
    (sum.files > 0).then(|| view! {
        <section>
            <div class="panel-head">"Changes"</div>
            <div class="panel-row">
                {icon("diff")}
                <span class="panel-name">{base(&folder).to_owned()}</span>
                <span class="count add">{format!("+{}", sum.added)}</span>
                <span class="count del">{format!("-{}", sum.removed)}</span>
                <button class="link" on:click=move |_| app.sheet.set(Sheet::Changes)>"View changes"</button>
            </div>
        </section>
    })
}
