//! The card at the right of the open thread: what it changed in its project, the files
//! it made, and the agents it asked. A part with nothing to show is left out.

use interface_ui::{
    data::base,
    icons::icon,
    sheets::output_row,
    state::{App, Sheet, app},
};
use leptos::prelude::*;

/// How many outputs the card lists; the rest are under Outputs.
const OUTPUTS: usize = 4;

#[component]
pub fn Panel() -> impl IntoView {
    let app = app();
    move || {
        let chat = app.current().filter(|_| app.panel.get())?;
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

/// The agents the thread asked: a mark each, and how many are done.
fn agents(app: App) -> Option<impl IntoView> {
    let agents = app.agents();
    if agents.is_empty() {
        return None;
    }
    let working = app.working.with(|working| {
        agents
            .iter()
            .filter(|agent| working.contains(&agent.id))
            .count()
    });
    let done = agents.len() - working;
    let said = match (working, done) {
        (0, done) => format!("{done} done"),
        (working, 0) => format!("{working} at work"),
        (working, done) => format!("{working} at work, {done} done"),
    };
    Some(view! {
        <section>
            <div class="panel-head"><span>"Subagents"</span></div>
            <div class="panel-row agents">
                {agents.into_iter().enumerate().map(|(at, agent)| {
                    let title = match (agent.name, agent.title) {
                        (Some(name), Some(task)) => format!("{name}: {task}"),
                        (name, task) => name.or(task).unwrap_or_default(),
                    };
                    view! { <span class=format!("agent hue{}", at % 6) title=title></span> }
                }).collect_view()}
                <span class="panel-name">{said}</span>
            </div>
        </section>
    })
}
