//! The bar over the drawing: the two views, the search, the zoom, and the describe run
//! with what it does now.

use std::collections::BTreeSet;

use leptos::prelude::*;

use crate::{
    app::{self, App, Mode},
    canvas,
    model::{Mark, RunState, elapsed, split},
};

pub fn view(app: App) -> impl IntoView {
    let idle = move || app.project.with(Option::is_some) && !app.running();
    let headline = move || {
        app.overview.with(|overview| {
            overview.as_ref().map(|overview| {
                let built = match &overview.commit {
                    Some(commit) => format!(
                        " · built from {}{}",
                        commit.sha.get(..8).unwrap_or(&commit.sha),
                        if commit.dirty { "+" } else { "" }
                    ),
                    None => String::new(),
                };
                let missing = overview
                    .files
                    .iter()
                    .filter(|file| file.mark == Mark::Missing)
                    .count();
                let bare: u32 = overview.files.iter().map(|file| file.bare).sum();
                let mut text = format!(
                    "{} of {} files described · {} stale · {missing} not described",
                    overview.described,
                    overview.files.len(),
                    overview.stale
                );
                if bare > 0 {
                    text.push_str(&format!(" · {bare} nodes without a summary"));
                }
                text.push_str(&built);
                text
            })
        })
    };
    // Every folder of the project, to look into one.
    let folders = Memo::new(move |_| {
        app.overview.with(|overview| {
            let mut folders = BTreeSet::new();
            for file in overview.iter().flat_map(|overview| &overview.files) {
                let mut folder = split(&file.path).1;
                while !folder.is_empty() {
                    folders.insert(folder.to_owned());
                    folder = split(folder).1;
                }
            }
            folders.into_iter().collect::<Vec<_>>()
        })
    });
    // The kinds of the nodes of the file in focus.
    let kinds = Memo::new(move |_| {
        app.detail.with(|detail| {
            detail
                .iter()
                .flat_map(|detail| &detail.nodes)
                .map(|node| node.kind.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        })
    });
    let files_mode = move || app.mode.get() == Mode::Files;
    view! {
        <header class="bar">
            <div class="tabs">
                <button
                    class:on=move || app.mode.get() == Mode::Files
                    title="Every file and the links between files"
                    on:click=move |_| app::mode(app, Mode::Files)
                >"Files"</button>
                <button
                    class:on=move || app.mode.get() == Mode::Symbols
                    title="One file: its functions and types, who uses them and what they use"
                    on:click=move |_| app::mode(app, Mode::Symbols)
                >"Symbols"</button>
            </div>
            <input
                class="search"
                type="search"
                placeholder="Filter by name · Enter searches summaries"
                prop:value=move || app.query.get()
                on:input=move |event| {
                    let text = event_target_value(&event);
                    if text.is_empty() {
                        app.hits.set(None);
                    }
                    app.query.set(text);
                }
                on:keydown=move |event| {
                    if event.key() == "Enter" {
                        app::find(app);
                    }
                }
            />
            {move || if files_mode() {
                view! {
                    <select
                        title="Look into one folder: its files and what they are linked with"
                        prop:value=move || app.within.get()
                        on:change=move |event| {
                            app.within.set(event_target_value(&event));
                            app.picked.set(None);
                            app.refit();
                        }
                    >
                        <option value="">"Whole project"</option>
                        {move || folders.get().into_iter().map(|folder| {
                            let shown = format!("{folder}/");
                            view! { <option value=folder>{shown}</option> }
                        }).collect_view()}
                    </select>
                    <label class="check" title="Draw a folder as one cell until it is opened">
                        <input
                            type="checkbox"
                            prop:checked=move || app.grouped.get()
                            on:change=move |event| {
                                app.grouped.set(event_target_checked(&event));
                                app.refit();
                            }
                        />
                        "Folders"
                    </label>
                    {move || (app.grouped.get() && app.open.with(|open| !open.is_empty())).then(|| view! {
                        <button
                            class="small"
                            title="Draw every folder as one cell again"
                            on:click=move |_| {
                                app.open.set(BTreeSet::new());
                                app.refit();
                            }
                        >"Fold all"</button>
                    })}
                    <label class="check" title="Draw the files nothing is recorded about too">
                        <input
                            type="checkbox"
                            prop:checked=move || app.missing.get()
                            on:change=move |event| app.missing.set(event_target_checked(&event))
                        />
                        "Not described"
                    </label>
                }.into_any()
            } else {
                view! {
                    <select
                        title="Show nodes of one kind in full"
                        prop:value=move || app.kind.get()
                        on:change=move |event| app.kind.set(event_target_value(&event))
                    >
                        <option value="">"Every kind"</option>
                        {move || kinds.get().into_iter().map(|kind| {
                            let shown = kind.clone();
                            view! { <option value=kind>{shown}</option> }
                        }).collect_view()}
                    </select>
                }.into_any()
            }}
            <label class="check" title="Dim what did not change since it was described">
                <input
                    type="checkbox"
                    prop:checked=move || app.only_stale.get()
                    on:change=move |event| app.only_stale.set(event_target_checked(&event))
                />
                "Stale only"
            </label>
            <div class="zoom">
                <button title="Zoom out" on:click=move |_| canvas::zoom(app, 0.8, None)>"−"</button>
                <button title="Fit to the window" on:click=move |_| app.refit()>"Fit"</button>
                <button title="Zoom in" on:click=move |_| canvas::zoom(app, 1.25, None)>"+"</button>
            </div>
            <span class="grow"></span>
            <button
                class="act"
                title="Read every file nothing is recorded about and describe it, in the background"
                disabled=move || !idle()
                on:click=move |_| app::describe(app, None)
            >"Describe project"</button>
            <button
                class="act second"
                title="Describe again what changed, and what has no summary, in the background"
                disabled=move || !idle()
                on:click=move |_| app::describe(app, Some("update".to_owned()))
            >"Update stale"</button>
        </header>
        <div class="under">
            <span class="project">
                {move || app.project.with(|project| project.as_ref().map(|project| project.name.clone()))}
            </span>
            <span class="counts">{headline}</span>
            {status(app)}
        </div>
    }
}

/// The describe run: what it does and for how long, or how it ended.
fn status(app: App) -> impl IntoView {
    let shown = Memo::new(move |_| app.run.with(Option::is_some) && !app.run_hidden.get());
    let running = Memo::new(move |_| app.running());
    let failed = Memo::new(move |_| {
        app.run.with(|run| {
            matches!(
                run.as_ref().map(|run| &run.state),
                Some(RunState::Failed { .. })
            )
        })
    });
    let text = Memo::new(move |_| {
        app.run.with(|run| {
            let Some(run) = run else {
                return String::new();
            };
            match run.outcome() {
                None => format!(
                    "{} · {} of {} files described · {} stale",
                    run.title(),
                    run.now.described,
                    run.now.files,
                    run.now.stale
                ),
                Some(outcome) => format!("{} — {outcome}", run.title()),
            }
        })
    });
    let time = move || {
        app.run.with(|run| {
            let Some(run) = run else {
                return String::new();
            };
            let until = match run.ended_at {
                Some(ended) => ended,
                None => app.clock.get() as i64,
            };
            elapsed(until - run.started_at)
        })
    };
    // Of every file, how many are described and not stale.
    let done = Memo::new(move |_| {
        app.run.with(|run| {
            run.as_ref().map_or(0.0, |run| {
                let good = run.now.described.saturating_sub(run.now.stale);
                f64::from(good) / f64::from(run.now.files.max(1))
            })
        })
    });
    let model = Memo::new(move |_| {
        app.run
            .with(|run| run.as_ref().and_then(|run| run.model.clone()))
    });
    move || {
        shown.get().then(|| {
            view! {
                <div class="status" class:running=move || running.get() class:failed=move || failed.get()>
                    {move || running.get().then(|| view! { <span class="spin"></span> })}
                    <span class="what">{move || text.get()}</span>
                    {move || running.get().then(|| view! {
                        <span class="meter" title="Files described and not stale, of every file">
                            <i style:width=move || format!("{:.1}%", done.get() * 100.0)></i>
                        </span>
                    })}
                    <span class="time">{time}</span>
                    {move || model.get().map(|model| view! { <span class="model">{model}</span> })}
                    {move || if running.get() {
                        view! { <button on:click=move |_| app::stop(app)>"Stop"</button> }.into_any()
                    } else {
                        view! {
                            <button title="Put this away" on:click=move |_| app.run_hidden.set(true)>"Dismiss"</button>
                        }
                        .into_any()
                    }}
                </div>
            }
        })
    }
}
