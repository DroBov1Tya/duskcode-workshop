//! The card at the right of the open thread: what it changed in its project, the files
//! it made, and the agents it asked. A part with nothing to show is left out.

use interface_ui::{
    data::{Chat, base},
    icons::icon,
    motion::Appear,
    sheets::output_row,
    state::{self, App, Sheet, app},
};
use leptos::prelude::*;

/// How many outputs the card lists; the rest are under Outputs.
const OUTPUTS: usize = 4;

/// An agent's mark: its own shape and colour, the same each time it is drawn.
pub fn mark(agent: &Chat) -> impl IntoView + use<> {
    let seed = agent.id.bytes().fold(7u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    let glyph = ["glyph0", "glyph1", "glyph2", "glyph3", "glyph4", "glyph5"][(seed % 6) as usize];
    view! { <span class=format!("agent-mark hue{}", (seed / 6) % 6)>{icon(glyph)}</span> }
}

/// What an agent goes by: its name, else its task.
pub fn agent_name(agent: &Chat) -> String {
    agent
        .name
        .clone()
        .or_else(|| agent.title.clone())
        .or_else(|| agent.agent.clone())
        .unwrap_or_else(|| "Agent".to_owned())
}

#[component]
pub fn Panel() -> impl IntoView {
    let app = app();
    let shown = move || app.panel.get() && !app.tab_open.get() && app.current().is_some();
    view! {
        <Appear when=Signal::derive(shown) motion="pop">{card}</Appear>
    }
}

fn card() -> impl IntoView {
    let app = app();
    move || {
        let chat = app.current()?;
        let changes = changes(
            app,
            chat.project.clone(),
            chat.branch.map(|branch| branch.branch),
        );
        let outputs = app.outputs.get();
        let agents = agents(app);
        if changes.is_none() && outputs.is_empty() && agents.is_none() {
            return None;
        }
        Some(view! {
            <aside class="panel">
                {changes}
                {(!outputs.is_empty()).then(|| view! {
                    <section>
                        <div class="panel-head">
                            <span>"Outputs"</span>
                            <button class="ghost small" title="All outputs" on:click=move |_| app.sheet.set(Sheet::Outputs)>{icon("right")}</button>
                        </div>
                        {outputs.into_iter().take(OUTPUTS).map(|output| output_row(app, output)).collect_view()}
                    </section>
                })}
                {agents}
            </aside>
        })
    }
}

/// The thread's folder and branch with the lines it changed; a click shows each diff.
fn changes(app: App, folder: Option<String>, branch: Option<String>) -> Option<impl IntoView> {
    let workspace = app.status.with(|status| status.workspace_dir.clone());
    let sum = app.sum.get();
    let folder = folder.filter(|folder| *folder != workspace);
    if folder.is_none() && sum.files == 0 {
        return None;
    }
    let branch = branch.or_else(|| {
        app.git
            .with(|git| git.as_ref().and_then(|git| git.branch.clone()))
    });
    let name = match (&folder, branch) {
        (Some(folder), Some(branch)) => format!("{} · {branch}", base(folder)),
        (Some(folder), None) => base(folder).to_owned(),
        (None, _) => "Workspace".to_owned(),
    };
    Some(view! {
        <section>
            <div class="panel-head"><span>"Changes"</span></div>
            <button class="panel-row" title=folder on:click=move |_| app.sheet.set(Sheet::Changes)>
                {icon("branch")}
                <span class="panel-name">{name}</span>
                {(sum.files > 0).then(|| view! {
                    <span class="count add">{format!("+{}", sum.added)}</span>
                    <span class="count del">{format!("-{}", sum.removed)}</span>
                })}
            </button>
        </section>
    })
}

/// The agents the thread asked, each with its mark and name; a click opens its thread.
fn agents(app: App) -> Option<impl IntoView> {
    let agents = app.agents();
    if agents.is_empty() {
        return None;
    }
    Some(view! {
        <section>
            <div class="panel-head"><span>"Subagents"</span></div>
            {agents.into_iter().map(|agent| {
                let id = agent.id.clone();
                let at_work = app.working.with(|working| working.contains(&agent.id));
                view! {
                    <button class="panel-row" title=agent.title.clone().unwrap_or_default()
                        on:click=move |_| state::show_agent(app, id.clone())>
                        {mark(&agent)}
                        <span class="panel-name">{agent_name(&agent)}</span>
                        {at_work.then(|| view! { <span class="spinner" title="At work"></span> })}
                    </button>
                }
            }).collect_view()}
        </section>
    })
}
