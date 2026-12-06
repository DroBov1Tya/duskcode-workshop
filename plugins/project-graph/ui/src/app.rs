//! What the page knows and what it asks the core for: the project, its graph, the file
//! in focus, the describe run.

use std::{collections::BTreeSet, time::Duration};

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};

use crate::{
    canvas, host,
    model::{Edge, EdgesPage, FileDetail, Hit, Overview, Project, Run},
    panel,
    scene::Target,
    toolbar,
};

/// More files than this are drawn grouped by folder when the window opens.
const GROUP_FROM: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Every file and the links between files.
    Files,
    /// One file: its nodes, who uses them, what they use.
    Symbols,
}

#[derive(Clone, Copy)]
pub struct App {
    /// The saved projects, to choose from when the button was pressed outside one.
    pub projects: RwSignal<Vec<Project>>,
    pub project: RwSignal<Option<Project>>,
    pub overview: RwSignal<Option<Overview>>,
    pub edges: RwSignal<Vec<Edge>>,
    pub loading: RwSignal<bool>,
    pub mode: RwSignal<Mode>,
    /// The file in focus, with its nodes and their edges.
    pub detail: RwSignal<Option<FileDetail>>,
    pub picked: RwSignal<Option<Target>>,
    pub query: RwSignal<String>,
    /// What the core found for the query; none until Enter is pressed.
    pub hits: RwSignal<Option<Vec<Hit>>>,
    /// Files nothing is recorded about are drawn too.
    pub missing: RwSignal<bool>,
    pub only_stale: RwSignal<bool>,
    /// A folder is one cell until it is opened.
    pub grouped: RwSignal<bool>,
    /// The folders opened while grouped.
    pub open: RwSignal<BTreeSet<String>>,
    /// The folder looked into; empty for the whole project.
    pub within: RwSignal<String>,
    /// The kind of node shown in full in a file; empty for every kind.
    pub kind: RwSignal<String>,
    /// The describe run under way, or the last one.
    pub run: RwSignal<Option<Run>>,
    /// The user put the last run's result away.
    pub run_hidden: RwSignal<bool>,
    /// Now, in Unix milliseconds, once a second.
    pub clock: RwSignal<f64>,
    pub note: RwSignal<Option<String>>,
    /// Where the drawing is: moved by x and y, scaled.
    pub pan: RwSignal<(f64, f64, f64)>,
    /// Raised to fit the drawing to the window.
    pub fit: RwSignal<u32>,
}

impl App {
    fn new() -> Self {
        Self {
            projects: RwSignal::new(Vec::new()),
            project: RwSignal::new(None),
            overview: RwSignal::new(None),
            edges: RwSignal::new(Vec::new()),
            loading: RwSignal::new(true),
            mode: RwSignal::new(Mode::Files),
            detail: RwSignal::new(None),
            picked: RwSignal::new(None),
            query: RwSignal::new(String::new()),
            hits: RwSignal::new(None),
            missing: RwSignal::new(false),
            only_stale: RwSignal::new(false),
            grouped: RwSignal::new(false),
            open: RwSignal::new(BTreeSet::new()),
            within: RwSignal::new(String::new()),
            kind: RwSignal::new(String::new()),
            run: RwSignal::new(None),
            run_hidden: RwSignal::new(false),
            clock: RwSignal::new(js_sys::Date::now()),
            note: RwSignal::new(None),
            pan: RwSignal::new((24.0, 24.0, 1.0)),
            fit: RwSignal::new(0),
        }
    }

    pub fn project_id(&self) -> Option<String> {
        self.project
            .with_untracked(|project| project.as_ref().map(|project| project.id.clone()))
    }

    pub fn running(&self) -> bool {
        self.run.with(|run| run.as_ref().is_some_and(Run::running))
    }

    pub fn refit(&self) {
        self.fit.update(|times| *times += 1);
    }

    fn failed(&self, error: String) {
        host::log(&error);
        self.note.set(Some(error));
    }
}

pub fn page() -> impl IntoView {
    let app = App::new();
    host::install(move |frame| heard(app, frame));
    begin(app);

    let ticks = StoredValue::new(0u32);
    set_interval(
        move || {
            app.clock.set(js_sys::Date::now());
            ticks.update_value(|ticks| *ticks += 1);
            let ticks = ticks.get_value();
            let running = app
                .run
                .with_untracked(|run| run.as_ref().is_some_and(Run::running));
            if running && ticks.is_multiple_of(15) {
                // What the run has written so far.
                load(app, false);
            } else if running && ticks.is_multiple_of(3) {
                poll(app);
            }
        },
        Duration::from_secs(1),
    );

    view! {
        <div class="app">
            {toolbar::view(app)}
            <div class="body">
                {canvas::view(app)}
                {panel::view(app)}
            </div>
            {move || app.note.get().map(|text| view! {
                <div class="toast" on:click=move |_| app.note.set(None)>{text}</div>
            })}
        </div>
    }
}

/// The folder the button was pressed in, and the saved project it is.
fn begin(app: App) {
    spawn_local(async move {
        let folder = host::ask(json!("start"))
            .await
            .ok()
            .and_then(|start| start.get("project")?.as_str().map(str::to_owned))
            .unwrap_or_default();
        let projects: Vec<Project> =
            match host::request(json!({ "Project": "List" }), "Projects").await {
                Ok(projects) => projects,
                Err(error) => {
                    app.loading.set(false);
                    return app.failed(error);
                }
            };
        let folder = folder.trim_end_matches('/');
        let found = projects
            .iter()
            .find(|project| !folder.is_empty() && project.dir.trim_end_matches('/') == folder)
            .cloned();
        app.projects.set(projects);
        match found {
            Some(project) => open(app, project),
            None => app.loading.set(false),
        }
    });
}

pub fn open(app: App, project: Project) {
    app.project.set(Some(project));
    app.overview.set(None);
    app.edges.set(Vec::new());
    app.detail.set(None);
    app.picked.set(None);
    app.hits.set(None);
    app.run.set(None);
    app.open.set(BTreeSet::new());
    app.within.set(String::new());
    app.kind.set(String::new());
    app.mode.set(Mode::Files);
    load(app, true);
}

/// Reads the graph again; `fit` when the drawing is new to the user.
pub fn load(app: App, fit: bool) {
    let Some(id) = app.project_id() else {
        return;
    };
    app.loading.set(true);
    spawn_local(async move {
        let read = read(app, &id).await;
        app.loading.set(false);
        match read {
            // Fitted when new to the user, and when the first files were just described.
            Ok(first) if fit || first => app.refit(),
            Ok(_) => {}
            Err(error) => app.failed(error),
        }
    });
}

/// Reads the graph; true when it holds described files for the first time.
async fn read(app: App, id: &str) -> Result<bool, String> {
    let overview: Overview =
        host::request(json!({ "Project": { "Graph": { "id": id } } }), "Graph").await?;
    let mut edges = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page: EdgesPage = host::request(
            json!({ "Project": { "GraphEdges": { "id": id, "after": after, "limit": 5000 } } }),
            "GraphEdges",
        )
        .await?;
        edges.extend(page.edges);
        match page.next {
            Some(next) if Some(&next) != after.as_ref() => after = Some(next),
            _ => break,
        }
    }
    let run: Option<Run> = host::request(
        json!({ "Project": { "GraphRun": { "id": id } } }),
        "GraphRun",
    )
    .await?;
    let focus = app
        .detail
        .with_untracked(|detail| detail.as_ref().map(|detail| detail.path.clone()));
    let detail = match focus {
        Some(path) => file(id, &path).await?,
        None => None,
    };
    // The user chose another project while this was read.
    if app.project_id().as_deref() != Some(id) {
        return Ok(false);
    }
    let first = overview.described > 0
        && app
            .overview
            .with_untracked(|old| old.as_ref().is_some_and(|old| old.described == 0));
    // A project of many files is drawn a folder at a time at first.
    if app.overview.with_untracked(Option::is_none) {
        app.grouped.set(overview.files.len() > GROUP_FROM);
    }
    app.overview.set(Some(overview));
    app.edges.set(edges);
    app.detail.set(detail);
    took(app, run);
    Ok(first)
}

async fn file(id: &str, path: &str) -> Result<Option<FileDetail>, String> {
    host::request(
        json!({ "Project": { "GraphFile": { "id": id, "path": path } } }),
        "GraphFile",
    )
    .await
}

/// Brings the file at `path` into focus and picks `pick` in it.
fn focus(app: App, path: String, pick: Target, fit: bool) {
    let Some(id) = app.project_id() else {
        return;
    };
    spawn_local(async move {
        match file(&id, &path).await {
            Ok(Some(detail)) => {
                app.detail.set(Some(detail));
                app.picked.set(Some(pick));
                if fit {
                    app.refit();
                }
            }
            Ok(None) => app
                .note
                .set(Some(format!("Nothing is recorded about {path}."))),
            Err(error) => app.failed(error),
        }
    });
}

/// A click on what `target` stands for: picks it, in the file it is in.
pub fn go(app: App, target: Target) {
    let path = match &target {
        Target::Unresolved(_) | Target::Folder(_) => return app.picked.set(Some(target)),
        Target::File(path) | Target::Node { path, .. } => path.clone(),
    };
    let here = app
        .detail
        .with_untracked(|detail| detail.as_ref().is_some_and(|detail| detail.path == path));
    if here {
        app.picked.set(Some(target));
    } else {
        // Inside a file, another file becomes the one drawn.
        let fit = app.mode.get_untracked() == Mode::Symbols;
        focus(app, path, target, fit);
    }
}

/// Draws the folder's files and folders in place of its cell.
pub fn unfold(app: App, folder: String) {
    app.open.update(|open| {
        open.insert(folder);
    });
}

/// Draws the folder as one cell again, with every folder inside it.
pub fn fold(app: App, folder: &str) {
    app.open.update(|open| {
        open.retain(|other| {
            other != folder
                && !other
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'))
        });
    });
}

/// Shows `target` in the view of its file; a folder is opened in place.
pub fn inside(app: App, target: Target) {
    if let Target::Folder(folder) = target {
        app.mode.set(Mode::Files);
        app.grouped.set(true);
        return unfold(app, folder);
    }
    app.hits.set(None);
    app.mode.set(Mode::Symbols);
    go(app, target);
    app.refit();
}

pub fn mode(app: App, mode: Mode) {
    if app.mode.get_untracked() != mode {
        app.mode.set(mode);
        app.refit();
    }
}

/// Asks the core what holds the query.
pub fn find(app: App) {
    let text = app.query.get_untracked().trim().to_owned();
    let Some(id) = app.project_id().filter(|_| !text.is_empty()) else {
        return app.hits.set(None);
    };
    spawn_local(async move {
        let found: Result<Vec<Hit>, String> = host::request(
            json!({ "Project": { "GraphFind": { "id": id, "text": text } } }),
            "GraphFound",
        )
        .await;
        match found {
            Ok(hits) => app.hits.set(Some(hits)),
            Err(error) => app.failed(error),
        }
    });
}

/// Starts a describe run in the background: the whole project for no argument, the stale
/// files for `update`, one file for its path.
pub fn describe(app: App, argument: Option<String>) {
    let Some(id) = app.project_id() else {
        return;
    };
    spawn_local(async move {
        let started: Result<Option<Run>, String> = host::request(
            json!({ "Project": { "GraphDescribe": { "id": id, "argument": argument, "model": null } } }),
            "GraphRun",
        )
        .await;
        match started {
            Ok(run) => {
                app.run_hidden.set(false);
                took(app, run);
            }
            Err(error) => app.failed(error),
        }
    });
}

pub fn stop(app: App) {
    let Some(id) = app.project_id() else {
        return;
    };
    spawn_local(async move {
        let stopped: Result<Option<Run>, String> = host::request(
            json!({ "Project": { "GraphStop": { "id": id } } }),
            "GraphRun",
        )
        .await;
        match stopped {
            Ok(run) => took(app, run),
            Err(error) => app.failed(error),
        }
    });
}

fn poll(app: App) {
    let Some(id) = app.project_id() else {
        return;
    };
    spawn_local(async move {
        let run: Result<Option<Run>, String> = host::request(
            json!({ "Project": { "GraphRun": { "id": id } } }),
            "GraphRun",
        )
        .await;
        if let Ok(run) = run
            && app.project_id().as_deref() == Some(id.as_str())
        {
            took(app, run);
        }
    });
}

/// The run as the core tells it now; the graph is read again when a run just ended.
fn took(app: App, run: Option<Run>) {
    let was = app
        .run
        .with_untracked(|run| run.as_ref().is_some_and(Run::running));
    let ended = was && !run.as_ref().is_some_and(Run::running);
    if app.run.with_untracked(|old| *old != run) {
        app.run.set(run);
    }
    if ended {
        load(app, false);
    }
}

/// A line of the program's that answers nobody: an event of the core, a menu's choice.
fn heard(app: App, frame: Value) {
    if let Some(run) = frame.pointer("/Event/GraphRun") {
        if let Ok(run) = serde_json::from_value::<Run>(run.clone())
            && app.project_id().as_deref() == Some(run.project_id.as_str())
        {
            if run.running() {
                app.run_hidden.set(false);
            }
            took(app, Some(run));
        }
        return;
    }
    match frame.get("menu").and_then(Value::as_str) {
        Some("refresh") => load(app, false),
        Some("fit") => app.refit(),
        _ => {}
    }
}
