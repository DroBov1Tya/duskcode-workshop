//! The window: whether Dusk Code has the PentaCore connector, what its memory holds for
//! every project and for this one, where it lives and how large it is, Refresh, and
//! Clear database behind a confirmation of its own.

use std::time::Duration;

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use wasm_bindgen::JsValue;

use crate::{
    host,
    model::{self, Brief, Cleared, Connector, McpServer, Resume, State, Stats},
};

/// How long the page waits for Dusk Code's PentaCore to stop after it is switched off.
const STOP_TIME: Duration = Duration::from_secs(6);

#[derive(Clone, Copy)]
struct App {
    /// The folder the button was pressed in; empty outside a project.
    folder: RwSignal<String>,
    connector: RwSignal<Option<Connector>>,
    stats: RwSignal<Option<Stats>>,
    /// What is being done now, such as "Reading the memory"; none when idle.
    busy: RwSignal<Option<&'static str>>,
    /// The confirmation of Clear database is open.
    confirming: RwSignal<bool>,
    /// What the last Clear did.
    cleared: RwSignal<Option<String>>,
    note: RwSignal<Option<String>>,
}

pub fn page() -> impl IntoView {
    let app = App {
        folder: RwSignal::new(String::new()),
        connector: RwSignal::new(None),
        stats: RwSignal::new(None),
        busy: RwSignal::new(Some("Reading the memory")),
        confirming: RwSignal::new(false),
        cleared: RwSignal::new(None),
        note: RwSignal::new(None),
    };
    host::install(move |frame| {
        if frame.get("menu").and_then(Value::as_str) == Some("refresh") {
            refresh(app);
        }
    });
    spawn_local(async move {
        let folder = host::ask(json!("start"))
            .await
            .ok()
            .and_then(|start| start.get("project")?.as_str().map(str::to_owned))
            .unwrap_or_default();
        app.folder.set(folder);
        load(app).await;
    });

    view! {
        <div class="app">
            {bar(app)}
            {under(app)}
            <main class="memory">
                {move || match app.connector.get() {
                    Some(Connector::Absent) => absent().into_any(),
                    _ => ().into_any(),
                }}
                {move || app.stats.get().map(|stats| contents(app, stats))}
            </main>
            {move || app.confirming.get().then(|| confirm(app))}
            {move || app.note.get().map(|text| view! {
                <div class="toast" on:click=move |_| app.note.set(None)>{text}</div>
            })}
        </div>
    }
}

fn bar(app: App) -> impl IntoView {
    let state = move || match app.connector.get() {
        Some(Connector::Installed { state, .. }) => Some(state),
        _ => None,
    };
    let can_clear = move || {
        app.busy.get().is_none()
            && app
                .stats
                .with(|stats| stats.as_ref().is_some_and(Stats::has_database))
    };
    view! {
        <header class="bar">
            <b class="title">"PentaCore memory"</b>
            {move || state().map(|state| {
                let class = match &state {
                    State::Ready => "chip ready",
                    State::Failed(_) => "chip failed",
                    State::Off | State::Starting => "chip",
                };
                let title = match &state {
                    State::Failed(why) => why.clone(),
                    _ => "The PentaCore connector as Dusk Code runs it".to_owned(),
                };
                view! { <span class=class title=title>{state.word().to_owned()}</span> }
            })}
            <span class="grow"></span>
            {move || app.busy.get().map(|what| view! {
                <span class="working"><i class="spin"></i>{what}</span>
            })}
            <button
                disabled=move || app.busy.get().is_some()
                title="Read the memory again"
                on:click=move |_| refresh(app)
            >"Refresh"</button>
            <button
                class="danger"
                disabled=move || !can_clear()
                title="Delete PentaCore's database so it starts empty"
                on:click=move |_| app.confirming.set(true)
            >"Clear database"</button>
        </header>
    }
}

/// Where the memory is, how large, when it was last written.
fn under(app: App) -> impl IntoView {
    move || {
        app.stats.get().map(|stats| {
            let size = match stats.has_database() {
                true => format!("{} on disk", model::bytes(stats.database_bytes())),
                false => "no database".to_owned(),
            };
            let written = stats
                .written
                .map(|time| format!("last written {}", when(time)))
                .unwrap_or_default();
            view! {
                <div class="under">
                    <span class="project">{stats.home.clone()}</span>
                    <span class="counts">{size}</span>
                    <span>{written}</span>
                </div>
            }
        })
    }
}

fn absent() -> impl IntoView {
    view! {
        <section class="notice">
            <h2>"PentaCore is not installed"</h2>
            <p>
                "This window shows the memory of the PentaCore connector. Add it in Dusk Code "
                "under Customize, Connectors, Discover: PentaCore, then press Refresh."
            </p>
        </section>
    }
}

fn contents(app: App, stats: Stats) -> impl IntoView {
    let project = stats.project_name.clone();
    let this_project = stats.project.clone();
    let has_database = stats.has_database();
    // Without the connector the window says that alone.
    let absent = app.connector.get() == Some(Connector::Absent);
    view! {
        {app.cleared.get().map(|text| view! { <p class="done">{text}</p> })}
        {stats.read_error.clone().map(|error| view! {
            <p class="problem">{format!("The memory could not be read: {error}")}</p>
        })}
        {(!has_database && !absent).then(|| view! {
            <section class="notice">
                <h2>"The memory is empty"</h2>
                <p>"PentaCore has no database yet. It makes one the first time an agent writes to it."</p>
            </section>
        })}
        {stats.all.clone().map(|all| section("Every project", all))}
        {match (project, this_project) {
            (Some(name), Some(resume)) => {
                section_owned(format!("This project: {name}"), resume).into_any()
            }
            _ => ().into_any(),
        }}
        {disk(&stats)}
    }
}

fn section(title: &'static str, resume: Resume) -> impl IntoView {
    section_owned(title.to_owned(), resume)
}

fn section_owned(title: String, resume: Resume) -> impl IntoView {
    let kinds = resume.entity_kinds();
    let checkpoint = resume.checkpoint.clone().map(|checkpoint| {
        view! {
            <p class="sub">
                {format!("Last checkpoint {}: ", day(&checkpoint.created_at))}
                <span class="text">{checkpoint.summary}</span>
            </p>
        }
    });
    view! {
        <section class="part">
            <h3>{title}</h3>
            <div class="tiles">
                {tile("Notes", resume.total_notes.to_string())}
                {tile("Entities", resume.entities().to_string())}
                {tile("Open goals", model::listed(resume.goals.len()))}
                {tile("Active steps", model::listed(resume.active_steps.len()))}
                {tile("Open questions", model::listed(resume.open_questions.len()))}
            </div>
            {(!kinds.is_empty()).then(|| view! { <p class="sub">{format!("Entities: {kinds}")}</p> })}
            {checkpoint}
            {briefs("Open goals", resume.goals)}
            {briefs("Active steps", resume.active_steps)}
            {briefs("Open questions", resume.open_questions)}
        </section>
    }
}

fn tile(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="tile"><b>{value}</b><span>{label}</span></div>
    }
}

fn briefs(title: &'static str, items: Vec<Brief>) -> impl IntoView {
    (!items.is_empty()).then(|| {
        view! {
            <h4>{title}</h4>
            <ul class="list plain">
                {items.into_iter().map(|item| view! {
                    <li><div class="line">
                        <span>{item.title}</span>
                        <span class="kind">{format!("#{} · {}", item.id, item.project)}</span>
                    </div></li>
                }).collect_view()}
            </ul>
        }
    })
}

fn disk(stats: &Stats) -> impl IntoView + use<> {
    let rows = stats
        .files
        .iter()
        .map(|file| (file.name.clone(), model::bytes(file.bytes)))
        .collect::<Vec<_>>();
    let models = stats.models_bytes.map(model::bytes);
    let home = stats.home.clone();
    let exists = stats.exists;
    view! {
        <section class="part">
            <h3>"On disk"</h3>
            {(!exists).then(|| view! { <p class="sub">{format!("{home} does not exist yet.")}</p> })}
            <ul class="list plain">
                {rows.into_iter().map(|(name, size)| view! {
                    <li><div class="line"><span>{name}</span><span class="kind">{size}</span></div></li>
                }).collect_view()}
                {models.map(|size| view! {
                    <li><div class="line">
                        <span>"models/ (the embedding model, kept by Clear database)"</span>
                        <span class="kind">{size}</span>
                    </div></li>
                })}
            </ul>
        </section>
    }
}

/// The confirmation of Clear database: what goes, what stays, and that it is final.
fn confirm(app: App) -> impl IntoView {
    let home = app
        .stats
        .with_untracked(|stats| stats.as_ref().map(|stats| stats.home.clone()))
        .unwrap_or_default();
    let files = app
        .stats
        .with_untracked(|stats| {
            stats.as_ref().map(|stats| {
                stats
                    .files
                    .iter()
                    .map(|file| file.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        })
        .unwrap_or_default();
    view! {
        <div class="sheet" on:click=move |_| app.confirming.set(false)>
            <div class="dialog" on:click=|event| event.stop_propagation()>
                <h2>"Clear PentaCore's database?"</h2>
                <p>{format!(
                    "Every goal, step, attempt, finding, lesson and entity PentaCore holds, \
                     for every project, is deleted: {files} in {home}. This cannot be undone."
                )}</p>
                <p>
                    "Kept: models/ (the embedding model) and anything else in the folder. Dusk \
                     Code's PentaCore is switched off while the files go and on again after, \
                     starting empty."
                </p>
                <p class="sub">
                    "A PentaCore another program runs, such as another agent's, keeps the \
                     memory it has open until it restarts."
                </p>
                <div class="acts">
                    <button on:click=move |_| app.confirming.set(false)>"Cancel"</button>
                    <button class="danger strong" on:click=move |_| {
                        app.confirming.set(false);
                        clear(app);
                    }>"Delete the database"</button>
                </div>
            </div>
        </div>
    }
}

fn refresh(app: App) {
    if app.busy.get_untracked().is_some() && app.stats.with_untracked(Option::is_some) {
        return;
    }
    app.cleared.set(None);
    spawn_local(load(app));
}

/// Asks Dusk Code for its PentaCore, then the program for what the memory holds.
async fn load(app: App) {
    app.busy.set(Some("Reading the memory"));
    let connector = match servers().await {
        Ok(servers) => Connector::find(&servers),
        Err(error) => {
            app.note.set(Some(error));
            Connector::Absent
        }
    };
    let binary = match &connector {
        Connector::Installed { binary, .. } => binary.clone().unwrap_or_default(),
        Connector::Absent => String::new(),
    };
    app.connector.set(Some(connector));
    let asked = json!({ "stats": { "binary": binary, "project": app.folder.get_untracked() } });
    match host::ask(asked).await {
        Ok(value) => match serde_json::from_value::<Stats>(value) {
            Ok(stats) => app.stats.set(Some(stats)),
            Err(error) => app
                .note
                .set(Some(format!("cannot read the answer: {error}"))),
        },
        Err(error) => app.note.set(Some(error)),
    }
    app.busy.set(None);
}

async fn servers() -> Result<Vec<McpServer>, String> {
    host::request(json!({ "Catalog": "McpServers" }), "Mcp").await
}

/// Dusk Code's PentaCore on or off; the answer is `Done`.
async fn switch(on: bool) -> Result<(), String> {
    let request =
        json!({ "Settings": { "Switch": { "switch": { "Mcp": model::CONNECTOR }, "on": on } } });
    let response = host::ask(json!({ "request": request })).await?;
    match response.get("Error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None => Ok(()),
    }
}

/// Switches Dusk Code's PentaCore off, deletes the database, switches it on again and
/// reads the empty memory.
fn clear(app: App) {
    spawn_local(async move {
        let was_on = matches!(
            app.connector.get_untracked(),
            Some(Connector::Installed { ref state, .. }) if *state != State::Off
        );
        if was_on {
            app.busy.set(Some("Switching PentaCore off"));
            if let Err(error) = switch(false).await {
                app.busy.set(None);
                app.note.set(Some(format!(
                    "PentaCore could not be switched off: {error}"
                )));
                return;
            }
            wait_until_off().await;
        }
        app.busy.set(Some("Deleting the database"));
        let cleared = host::ask(json!("clear")).await;
        if was_on {
            app.busy.set(Some("Switching PentaCore on"));
            if let Err(error) = switch(true).await {
                app.note.set(Some(format!(
                    "PentaCore could not be switched on again: {error}"
                )));
            }
        }
        let message = match cleared {
            Ok(value) => {
                let cleared: Cleared = serde_json::from_value(value).unwrap_or_default();
                let mut text = match cleared.deleted.is_empty() {
                    true => "There was no database to delete.".to_owned(),
                    false => format!(
                        "Deleted {}. PentaCore starts empty.",
                        cleared.deleted.join(", ")
                    ),
                };
                if let Some(open) = cleared.still_open.filter(|open| *open > 0) {
                    text.push_str(&format!(
                        " {open} other program{} still had the old memory open and keeps it until it restarts.",
                        if open == 1 { "" } else { "s" }
                    ));
                }
                Some(text)
            }
            Err(error) => {
                app.note
                    .set(Some(format!("The database was not deleted: {error}")));
                None
            }
        };
        load(app).await;
        app.cleared.set(message);
    });
}

/// Until Dusk Code says its PentaCore is off, or a few seconds pass.
async fn wait_until_off() {
    let mut waited = Duration::ZERO;
    let step = Duration::from_millis(250);
    while waited < STOP_TIME {
        let off = servers().await.is_ok_and(|servers| {
            matches!(
                Connector::find(&servers),
                Connector::Installed {
                    state: State::Off,
                    ..
                } | Connector::Absent
            )
        });
        if off {
            return;
        }
        sleep(step).await;
        waited += step;
    }
}

async fn sleep(time: Duration) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                &resolve,
                time.as_millis() as i32,
            );
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// A time in Unix milliseconds as the system words it.
fn when(time: f64) -> String {
    js_sys::Date::new(&time.into())
        .to_locale_string("en-US", &JsValue::UNDEFINED)
        .as_string()
        .unwrap_or_default()
}

/// An RFC 3339 time of PentaCore's, by its date and minute.
fn day(text: &str) -> String {
    let time = js_sys::Date::parse(text);
    match time.is_nan() {
        true => text.to_owned(),
        false => when(time),
    }
}
