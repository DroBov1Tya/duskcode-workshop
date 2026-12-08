//! The side tab of the thread's agents: their list, or one agent's own thread with its
//! model and effort, beside the conversation, which narrows to make room.

use interface_ui::{
    conversation::{Fold, Transcript},
    data::effort_title,
    icons::icon,
    motion::{Appear, Resizer, width},
    state::{self, app},
};
use leptos::prelude::*;

use crate::panel::{agent_name, mark};

#[component]
pub fn SideTab() -> impl IntoView {
    let app = app();
    let close = move |_| {
        app.tab_open.set(false);
        app.tab.set(None);
    };
    let agent = move || app.tab.get().and_then(|id| app.chat(&id));
    let head = move || {
        agent().map(|agent| {
            let run = app
                .agent_runs
                .with(|runs| runs.get(&agent.id).cloned())
                .unwrap_or_default();
            let model = run
                .0
                .map(|model| model.split_once('/').map_or(model.clone(), |(_, name)| name.to_owned()));
            let said = match (model, run.1) {
                (Some(model), Some(effort)) => format!("{model} · {}", effort_title(&effort)),
                (Some(model), None) => model,
                (None, Some(effort)) => effort_title(&effort),
                (None, None) => agent.agent.clone().unwrap_or_default(),
            };
            view! {
                <div class="tab-agent">
                    <button class="ghost" title="All agents" on:click=move |_| app.tab.set(None)>{icon("left")}</button>
                    {mark(&agent)}
                    <span class="tab-agent-name">{agent_name(&agent)}</span>
                    <span class="grow"></span>
                    <span class="tab-agent-run">{said}</span>
                </div>
            }
        })
    };
    let list = move || {
        let agents = app.agents();
        view! {
            <div class="tab-list">
                {agents.is_empty().then(|| view! { <p class="hint">"This thread asked no agents."</p> })}
                {agents.into_iter().map(|agent| {
                    let id = agent.id.clone();
                    let at_work = app.working.with(|working| working.contains(&agent.id));
                    view! {
                        <button class="tab-row" on:click=move |_| state::show_agent(app, id.clone())>
                            {mark(&agent)}
                            <span class="stack">
                                <span>{agent_name(&agent)}</span>
                                <small>{agent.title.clone().unwrap_or_default()}</small>
                            </span>
                            {at_work.then(|| view! { <span class="spinner" title="At work"></span> })}
                        </button>
                    }
                }).collect_view()}
            </div>
        }
    };
    view! {
        <Appear when=Signal::derive(move || app.tab_open.get()) motion="slide">
            <aside class="side-tab" style:width=width("tab")>
                <Resizer name="tab" min=320.0 max=900.0 left=true/>
                <div class="tab-bar">
                    <div class="tab on">
                        {icon("agents")}<span>"Subagents"</span>
                        <button class="tab-close" title="Close" on:click=close>{icon("close")}</button>
                    </div>
                </div>
                {move || match agent() {
                    Some(_) => view! { {head} <Transcript fold=Fold::Time/> }.into_any(),
                    None => list().into_any(),
                }}
            </aside>
        </Appear>
    }
}
