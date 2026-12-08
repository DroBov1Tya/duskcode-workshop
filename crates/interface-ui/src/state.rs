//! Everything the page shows, as signals, and what the user does with it.

use std::collections::{HashMap, HashSet};

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};

use crate::{
    data::{
        Approval, Change, ChangeSum, Chat, Context, Edit, Git, Job, Message, Output, Project,
        Question, RowKind, Segment, Status, base,
    },
    host,
};

/// The model and effort an agent was started on, as far as they are known.
pub type Run = (Option<String>, Option<String>);

/// What covers the window, if anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sheet {
    None,
    Settings,
    /// The plugins, as the core lists them.
    Plugins,
    /// Every file the open thread changed, with its diff.
    Changes,
    /// The files the agents made or keep.
    Outputs,
}

/// An output opened to be read.
#[derive(Clone, Debug, PartialEq)]
pub enum Preview {
    Text(String),
    /// A picture, from memory (`blob:`).
    Picture(String),
}

#[derive(Clone, Copy)]
pub struct App {
    pub status: RwSignal<Status>,
    pub chats: RwSignal<Vec<Chat>>,
    pub projects: RwSignal<Vec<Project>>,
    /// The chat on screen; none is the empty page, where a new one starts.
    pub open: RwSignal<Option<String>>,
    /// The folder a new chat starts in; none is the workspace.
    pub folder: RwSignal<Option<String>>,
    pub segments: RwSignal<Vec<Segment>>,
    pub loading: RwSignal<bool>,
    /// Chats with a turn at work, by id.
    pub working: RwSignal<HashSet<String>>,
    /// Chats whose task ended: they are opened again before a message goes to them.
    pub ended: RwSignal<HashSet<String>>,
    /// The one line that says what the open chat's turn is doing now.
    pub activity: RwSignal<String>,
    pub since: RwSignal<f64>,
    pub now: RwSignal<f64>,
    pub approvals: RwSignal<Vec<Approval>>,
    pub questions: RwSignal<Vec<Question>>,
    pub answers: RwSignal<Vec<String>>,
    /// Messages sent while a turn runs, until the chat takes them in.
    pub queued: RwSignal<Vec<String>>,
    /// The open chat's own model, effort and approval mode; none is the default.
    pub model: RwSignal<Option<String>>,
    pub effort: RwSignal<Option<String>>,
    pub mode: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
    pub look: RwSignal<String>,
    pub sidebar: RwSignal<bool>,
    /// The side panel of the open thread.
    pub panel: RwSignal<bool>,
    pub sheet: RwSignal<Sheet>,
    pub preview: RwSignal<Option<(String, Preview)>>,
    pub folded: RwSignal<HashSet<String>>,
    /// Which menu is open: one of the composer's, or another of the window's.
    pub menu: RwSignal<&'static str>,
    /// The open thread's title is being written.
    pub renaming: RwSignal<bool>,
    /// The threads shown before and after the one on screen; none is the empty page.
    pub back: RwSignal<Vec<Option<String>>>,
    pub forward: RwSignal<Vec<Option<String>>>,
    /// What the open thread changed in files, newest first, and the sum of it.
    pub changes: RwSignal<Vec<Change>>,
    pub sum: RwSignal<ChangeSum>,
    /// Its project's repository, when its folder is a saved project.
    pub git: RwSignal<Option<Git>>,
    pub context: RwSignal<Option<Context>>,
    /// Files the agents made or changed since the thread started, newest first.
    pub outputs: RwSignal<Vec<Output>>,
    /// The open thread's background commands, oldest first.
    pub jobs: RwSignal<Vec<Job>>,
    /// The side panel's data of the open thread is still being read.
    pub reading: RwSignal<bool>,
    /// The widths the user dragged the window's columns to, by name.
    pub widths: RwSignal<HashMap<String, f64>>,
    /// The parts of the side panel that are open, by name.
    pub sections: RwSignal<HashSet<String>>,
    /// The providers folded away in the model menu.
    pub providers: RwSignal<HashSet<String>>,
    /// The model and effort each agent was started on, by its thread, as the core told.
    pub agent_runs: RwSignal<HashMap<String, Run>>,
    /// The agent whose thread the side tab shows; none when it lists them all.
    pub tab: RwSignal<Option<String>>,
    /// The side tab of the agents is open.
    pub tab_open: RwSignal<bool>,
    /// What the agent in the side tab said and did.
    pub tab_segments: RwSignal<Vec<Segment>>,
}

pub fn app() -> App {
    expect_context()
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            status: RwSignal::new(Status::default()),
            chats: RwSignal::new(Vec::new()),
            projects: RwSignal::new(Vec::new()),
            open: RwSignal::new(None),
            folder: RwSignal::new(None),
            segments: RwSignal::new(Vec::new()),
            loading: RwSignal::new(false),
            working: RwSignal::new(HashSet::new()),
            ended: RwSignal::new(HashSet::new()),
            activity: RwSignal::new(String::new()),
            since: RwSignal::new(0.0),
            now: RwSignal::new(js_sys::Date::now()),
            approvals: RwSignal::new(Vec::new()),
            questions: RwSignal::new(Vec::new()),
            answers: RwSignal::new(Vec::new()),
            queued: RwSignal::new(Vec::new()),
            model: RwSignal::new(None),
            effort: RwSignal::new(None),
            mode: RwSignal::new(None),
            notice: RwSignal::new(None),
            look: RwSignal::new("system".to_owned()),
            sidebar: RwSignal::new(true),
            panel: RwSignal::new(true),
            sheet: RwSignal::new(Sheet::None),
            preview: RwSignal::new(None),
            folded: RwSignal::new(HashSet::new()),
            menu: RwSignal::new(""),
            renaming: RwSignal::new(false),
            back: RwSignal::new(Vec::new()),
            forward: RwSignal::new(Vec::new()),
            changes: RwSignal::new(Vec::new()),
            sum: RwSignal::new(ChangeSum::default()),
            git: RwSignal::new(None),
            context: RwSignal::new(None),
            outputs: RwSignal::new(Vec::new()),
            jobs: RwSignal::new(Vec::new()),
            reading: RwSignal::new(false),
            widths: RwSignal::new(HashMap::new()),
            sections: RwSignal::new(HashSet::new()),
            providers: RwSignal::new(HashSet::new()),
            agent_runs: RwSignal::new(HashMap::new()),
            tab: RwSignal::new(None),
            tab_open: RwSignal::new(false),
            tab_segments: RwSignal::new(Vec::new()),
        }
    }

    /// Whether the open chat has a turn at work.
    pub fn busy(self) -> bool {
        self.open.with(|open| {
            open.as_ref()
                .is_some_and(|id| self.working.with(|set| set.contains(id)))
        })
    }

    pub fn fail(self, error: String) {
        host::log(&error);
        self.notice.set(Some(error));
    }

    /// The segment new rows go to: the last one still at work, or a new one.
    pub fn segment(self) -> Segment {
        let last = self.segments.with_untracked(|segments| {
            segments.last().filter(|s| !s.done.get_untracked()).cloned()
        });
        last.unwrap_or_else(|| {
            let segment = Segment::new(None, false);
            self.segments
                .update(|segments| segments.push(segment.clone()));
            segment
        })
    }

    /// The open thread, as the list has it.
    pub fn current(self) -> Option<Chat> {
        let id = self.open.get()?;
        self.chats
            .with(|chats| chats.iter().find(|chat| chat.id == id).cloned())
    }

    /// The agents the open thread asked, oldest first.
    pub fn agents(self) -> Vec<Chat> {
        let Some(id) = self.open.get() else {
            return Vec::new();
        };
        let mut agents: Vec<Chat> = self.chats.with(|chats| {
            chats
                .iter()
                .filter(|chat| chat.parent_thread_id.as_deref() == Some(id.as_str()))
                .cloned()
                .collect()
        });
        agents.sort_by_key(|agent| agent.created_at);
        agents
    }

    pub fn chat(self, id: &str) -> Option<Chat> {
        self.chats
            .with_untracked(|chats| chats.iter().find(|chat| chat.id == id).cloned())
    }

    /// Where a chat's tools work: its worktree, the folder it started in, or the workspace.
    pub fn folder_of(self, id: &str) -> String {
        let chat = self.chat(id);
        chat.as_ref()
            .and_then(|chat| chat.branch.as_ref().map(|branch| branch.dir.clone()))
            .or_else(|| chat.and_then(|chat| chat.project))
            .unwrap_or_else(|| {
                self.status
                    .with_untracked(|status| status.workspace_dir.clone())
            })
    }

    pub fn keep(self, name: &str, value: Value) {
        host::tell(json!({ "keep": { name: value } }));
    }

    /// The agents of the open thread at work now.
    pub fn agents_working(self) -> usize {
        let agents = self.agents();
        self.working.with(|working| {
            agents
                .iter()
                .filter(|agent| working.contains(&agent.id))
                .count()
        })
    }

    /// Opens or closes a part of the side panel, and keeps the choice.
    pub fn toggle_section(self, name: &str) {
        self.sections.update(|open| {
            if !open.remove(name) {
                open.insert(name.to_owned());
            }
        });
        self.keep("sections", json!(self.sections.get_untracked()));
    }

    /// The width a column was dragged to, or its own.
    pub fn width(self, name: &str, own: f64) -> f64 {
        self.widths
            .with(|widths| widths.get(name).copied())
            .unwrap_or(own)
    }
}

/// Starts the page: the core's status and what the window kept, then the lists.
pub fn begin(app: App) {
    set_interval(
        move || app.now.set(js_sys::Date::now()),
        std::time::Duration::from_secs(1),
    );
    // While something runs in the background, its list and the agent's tab follow it.
    set_interval(
        move || {
            let Some(id) = app.open.get_untracked() else {
                return;
            };
            let running = app
                .jobs
                .with_untracked(|jobs| jobs.iter().any(|job| job.running));
            if running {
                spawn_local(jobs(app, id));
            }
            if let Some(agent) = app.tab.get_untracked()
                && app
                    .working
                    .with_untracked(|working| working.contains(&agent))
            {
                spawn_local(agent_messages(app, agent));
            }
        },
        std::time::Duration::from_secs(3),
    );
    spawn_local(async move {
        let first = match host::ask(json!("start")).await {
            Ok(first) => first,
            Err(error) => return app.fail(error),
        };
        if let Ok(status) = serde_json::from_value::<Status>(first["status"].clone()) {
            app.status.set(status);
        }
        let kept = &first["kept"];
        if let Some(look) = kept["look"].as_str() {
            app.look.set(look.to_owned());
        }
        if let Some(shown) = kept["sidebar"].as_bool() {
            app.sidebar.set(shown);
        }
        if let Some(shown) = kept["panel"].as_bool() {
            app.panel.set(shown);
        }
        if let Ok(folded) = serde_json::from_value::<HashSet<String>>(kept["folded"].clone()) {
            app.folded.set(folded);
        }
        if let Ok(widths) = serde_json::from_value(kept["widths"].clone()) {
            app.widths.set(widths);
        }
        if let Ok(open) = serde_json::from_value(kept["sections"].clone()) {
            app.sections.set(open);
        }
        if let Ok(folded) = serde_json::from_value(kept["providers"].clone()) {
            app.providers.set(folded);
        }
        refresh(app).await;
        let last = kept["chat"].as_str().and_then(|id| app.chat(id));
        if let Some(chat) = last {
            show(app, chat.id);
        }
    });
}

/// Reads the chats and the projects again.
pub async fn refresh(app: App) {
    match host::request_for(json!({ "Thread": "List" }), "Threads").await {
        Ok(chats) => app
            .chats
            .set(serde_json::from_value(chats).unwrap_or_default()),
        Err(error) => app.fail(error),
    }
    // A scope without projects still has its chats.
    if let Ok(projects) = host::request_for(json!({ "Project": "List" }), "Projects").await {
        app.projects
            .set(serde_json::from_value(projects).unwrap_or_default());
    }
}

/// The empty page, for a new chat in `folder`.
pub fn fresh(app: App, folder: Option<String>) {
    remember(app, None);
    app.folder.set(folder);
    clear(app);
    app.keep("chat", Value::Null);
    focus_input();
}

/// Forgets what the thread on screen showed.
fn clear(app: App) {
    app.segments.set(Vec::new());
    app.model.set(None);
    app.effort.set(None);
    app.mode.set(None);
    app.questions.set(Vec::new());
    app.answers.set(Vec::new());
    app.queued.set(Vec::new());
    app.activity.set(String::new());
    app.renaming.set(false);
    app.changes.set(Vec::new());
    app.sum.set(ChangeSum::default());
    app.git.set(None);
    app.context.set(None);
    app.outputs.set(Vec::new());
    app.jobs.set(Vec::new());
    app.tab.set(None);
    app.tab_open.set(false);
    app.tab_segments.set(Vec::new());
}

/// Puts `next` on screen and what was there before it in the way back.
fn remember(app: App, next: Option<String>) {
    // A thread opened from the list leaves the Plugins page.
    if app.sheet.get_untracked() == Sheet::Plugins {
        app.sheet.set(Sheet::None);
    }
    let now = app.open.get_untracked();
    if now != next {
        app.back.update(|back| back.push(now));
        app.forward.set(Vec::new());
    }
    app.open.set(next);
}

/// Goes back to the thread shown before, or forward again.
pub fn step(app: App, back: bool) {
    let (from, to) = if back {
        (app.back, app.forward)
    } else {
        (app.forward, app.back)
    };
    let Some(next) = from.try_update(Vec::pop).flatten() else {
        return;
    };
    to.update(|to| to.push(app.open.get_untracked()));
    match next {
        Some(id) => load(app, id),
        None => {
            app.open.set(None);
            clear(app);
            app.keep("chat", Value::Null);
        }
    }
}

pub fn focus_input() {
    if let Some(input) = document().get_element_by_id("input") {
        use wasm_bindgen::JsCast;
        if let Ok(input) = input.dyn_into::<web_sys::HtmlElement>() {
            let _ = input.focus();
        }
    }
}

/// Puts a chat on screen: its messages as they are kept, then its events as they come.
pub fn show(app: App, id: String) {
    remember(app, Some(id.clone()));
    load(app, id);
}

fn load(app: App, id: String) {
    app.open.set(Some(id.clone()));
    clear(app);
    app.loading.set(true);
    app.reading.set(true);
    app.keep("chat", json!(id));
    spawn_local(async move {
        // The user may have gone to another chat while this one was read.
        let shown = {
            let id = id.clone();
            move || {
                app.open
                    .with_untracked(|open| open.as_deref() == Some(id.as_str()))
            }
        };
        let messages = host::request_for(
            json!({ "Thread": { "Messages": { "thread_id": id } } }),
            "Messages",
        )
        .await;
        if !shown() {
            return;
        }
        match messages {
            Ok(messages) => {
                let messages: Vec<Message> = serde_json::from_value(messages).unwrap_or_default();
                app.questions.set(waiting_questions(&messages));
                app.segments.set(history(&messages));
                remember_agents(app, &id, &messages);
            }
            Err(error) => app.fail(error),
        }
        app.loading.set(false);
        crate::conversation::to_bottom(true);
        // Opening it brings its events: the model it talks to, a turn at work, a wish
        // for a yes that still waits.
        let cwd = app.folder_of(&id);
        match host::request(json!({ "Thread": { "Resume": { "thread_id": id, "cwd": cwd } } }))
            .await
        {
            Ok(_) => app.ended.update(|ended| {
                ended.remove(&id);
            }),
            Err(error) => app.fail(error),
        }
        let _ = host::request(json!({ "Thread": { "Seen": { "thread_id": id } } })).await;
        if let Ok(mode) = host::request_for(
            json!({ "Thread": { "GetApprovals": { "thread_id": id } } }),
            "Approvals",
        )
        .await
            && shown()
        {
            app.mode.set(mode.as_str().map(str::to_owned));
        }
        work(app, id).await;
        focus_input();
    });
}

/// The agents a thread asked, as its `ask_agent` answers name them: the thread list
/// leaves agents' threads out, and these answers are where a kept thread says which
/// they were, with the model and effort each was started on.
fn remember_agents(app: App, parent: &str, messages: &[Message]) {
    let asked: std::collections::HashMap<&str, i64> = messages
        .iter()
        .flat_map(|message| {
            message
                .tool_calls
                .iter()
                .filter(|call| call.name == "ask_agent")
                .map(move |call| (call.id.as_str(), message.created_at))
        })
        .collect();
    for message in messages {
        let Some(at) = message.tool_call_id.as_deref().and_then(|id| asked.get(id)) else {
            continue;
        };
        let Some(agent) = asked_agent(&message.content) else {
            continue;
        };
        let (name, kind, id, run) = agent;
        if app.chat(&id).is_none() {
            app.chats.update(|chats| {
                chats.push(Chat {
                    id: id.clone(),
                    name: Some(name),
                    agent: Some(kind),
                    parent_thread_id: Some(parent.to_owned()),
                    created_at: *at,
                    active_at: *at,
                    ..Chat::default()
                })
            });
        }
        app.agent_runs.update(|runs| {
            runs.entry(id).or_insert(run);
        });
    }
}

/// `Name (agent kind, thread id, model m, effort e) works on it…`, as its parts.
fn asked_agent(text: &str) -> Option<(String, String, String, Run)> {
    let (name, rest) = text.split_once(" (agent ")?;
    let (kind, rest) = rest.split_once(", thread ")?;
    let (id, rest) = rest.split_once(", model ")?;
    let (model, rest) = rest.split_once(", effort ")?;
    let (effort, _) = rest.split_once(')')?;
    let known = |value: &str, none: &str| (value != none).then(|| value.to_owned());
    Some((
        name.trim().to_owned(),
        kind.to_owned(),
        id.to_owned(),
        (
            known(model, "no model"),
            known(effort, "the provider's default"),
        ),
    ))
}

/// The questions the agent asked since the user last spoke: they still wait.
fn waiting_questions(messages: &[Message]) -> Vec<Question> {
    let mut waiting = Vec::new();
    for message in messages {
        if message.role == "User" && message.from_thread_id.is_none() {
            waiting.clear();
        }
        for call in &message.tool_calls {
            if call.name == "ask_user"
                && let Ok(question) = serde_json::from_value::<Question>(call.arguments.clone())
                && !question.options.is_empty()
            {
                waiting.push(question);
            }
        }
    }
    waiting
}

/// The kept messages as the page draws them: every turn done, its steps folded.
fn history(messages: &[Message]) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut started = 0;
    let mut tools = std::collections::HashMap::new();
    for message in messages {
        if !matches!(message.role.as_str(), "User" | "Assistant" | "Tool" | "Job") {
            continue;
        }
        let user = message.role == "User" && message.from_thread_id.is_none();
        if user || segments.is_empty() {
            let text = user.then(|| message.content.clone());
            segments.push(Segment::new(text, true));
            started = message.created_at;
            if user {
                continue;
            }
        }
        let Some(segment) = segments.last() else {
            continue;
        };
        match message.role.as_str() {
            "Assistant" => {
                if let Some(thought) = message
                    .reasoning
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                {
                    segment.think(thought);
                }
                if !message.content.trim().is_empty() {
                    segment.push(RowKind::Text(ArcRwSignal::new(message.content.clone())));
                }
                for call in &message.tool_calls {
                    let tool = segment.tool(call.clone(), false);
                    tools.insert(tool.call_id.clone(), tool);
                }
                if segment.user.is_some() && started > 0 {
                    segment.worked.set(Some(message.created_at - started));
                }
                segment.at.set(Some(message.created_at));
            }
            "Tool" => {
                if let Some(tool) = message.tool_call_id.as_ref().and_then(|id| tools.get(id)) {
                    tool.result.set(Some((message.content.clone(), false)));
                }
            }
            "User" | "Job" => segment.note(message.content.clone(), false),
            _ => {}
        }
    }
    segments
}

/// Reads what the chat's calls changed in files and puts each change under its step.
pub async fn edits(app: App, id: String) {
    let Ok(changes) = host::request_for(
        json!({ "Work": { "FileChanges": { "thread_id": id } } }),
        "FileChanges",
    )
    .await
    else {
        return;
    };
    if app
        .open
        .with_untracked(|open| open.as_deref() != Some(id.as_str()))
    {
        return;
    }
    let changes: Vec<Change> = serde_json::from_value(changes).unwrap_or_default();
    let show = app.status.with_untracked(|status| status.edit_diffs);
    app.segments.with_untracked(|segments| {
        for segment in segments {
            segment.rows.with_untracked(|rows| {
                for row in rows {
                    let RowKind::Tool(tool) = &row.kind else {
                        continue;
                    };
                    // Oldest first under the step; the core lists the newest first.
                    let found: Vec<Edit> = changes
                        .iter()
                        .rev()
                        .filter(|change| change.call_id.as_deref() == Some(tool.call_id.as_str()))
                        .map(|change| Edit {
                            path: change.path.clone(),
                            diff: change.diff.clone().unwrap_or_default(),
                        })
                        .collect();
                    if !found.is_empty() && tool.edits.with_untracked(|old| *old != found) {
                        if show && tool.edits.with_untracked(Vec::is_empty) {
                            tool.open.set(true);
                        }
                        tool.edits.set(found);
                    }
                }
            });
        }
    });
    app.changes.set(changes);
}

/// Reads again what the thread changed in files, and the core's sum of it.
pub async fn changed(app: App, id: String) {
    edits(app, id.clone()).await;
    let overview = host::request_for(
        json!({ "Work": { "Overview": { "thread_id": id } } }),
        "Overview",
    )
    .await;
    if let Ok(overview) = overview
        && app
            .open
            .with_untracked(|open| open.as_deref() == Some(id.as_str()))
    {
        app.sum
            .set(serde_json::from_value(overview["changes"].clone()).unwrap_or_default());
    }
}

/// Reads how full the thread's context is and what it is made of, and shows it if the
/// thread is still the open one.
pub async fn read_context(app: App, id: String) {
    let report = host::request_for(
        json!({ "Command": { "Context": { "thread_id": id } } }),
        "Answer",
    )
    .await;
    if let Ok(report) = report
        && app
            .open
            .with_untracked(|open| open.as_deref() == Some(id.as_str()))
    {
        app.context.set(Some(context(&report["Context"])));
    }
}

/// Reads what the open thread's side panel shows: its changes, its project's branch,
/// how full its context is and the files made since it started.
pub async fn work(app: App, id: String) {
    let shown = || {
        app.open
            .with_untracked(|open| open.as_deref() == Some(id.as_str()))
    };
    // Each part shows as soon as it is read; what is slow does not hold the others.
    spawn_local(read_context(app, id.clone()));
    spawn_local(jobs(app, id.clone()));
    changed(app, id.clone()).await;
    let Some(chat) = app.chat(&id) else {
        return;
    };
    let project = chat.project.as_deref().and_then(|dir| {
        app.projects
            .with_untracked(|projects| projects.iter().find(|p| p.dir == dir).map(|p| p.id.clone()))
    });
    if let Some(project) = project
        && let Ok(git) =
            host::request_for(json!({ "Project": { "Git": { "id": project } } }), "Git").await
        && shown()
    {
        app.git.set(serde_json::from_value(git).ok());
    }
    if let Ok(outputs) = host::request_for(json!({ "Project": "Outputs" }), "Outputs").await
        && shown()
    {
        let mut outputs: Vec<Output> = serde_json::from_value(outputs).unwrap_or_default();
        outputs.retain(|output| output.modified >= chat.created_at);
        outputs.sort_by_key(|output| std::cmp::Reverse(output.modified));
        app.outputs.set(outputs);
    }
    if shown() {
        app.reading.set(false);
    }
}

/// Reads the open thread's background commands again.
pub async fn jobs(app: App, id: String) {
    let listed =
        host::request_for(json!({ "Work": { "Jobs": { "thread_id": id } } }), "Jobs").await;
    if let Ok(listed) = listed
        && app
            .open
            .with_untracked(|open| open.as_deref() == Some(id.as_str()))
    {
        app.jobs
            .set(serde_json::from_value(listed).unwrap_or_default());
    }
}

/// Stops a background command of the open thread.
pub fn stop_job(app: App, job: String) {
    let Some(id) = app.open.get_untracked() else {
        return;
    };
    spawn_local(async move {
        let stop = json!({ "Work": { "StopJob": { "thread_id": id, "job_id": job } } });
        match host::request(stop).await {
            Ok(_) => jobs(app, id).await,
            Err(error) => app.fail(error),
        }
    });
}

/// Stops an agent the open thread asked.
pub fn stop_agent(app: App, agent: String) {
    spawn_local(async move {
        if let Err(error) =
            host::request(json!({ "Thread": { "StopAgent": { "thread_id": agent } } })).await
        {
            app.fail(error);
        }
    });
}

/// Shows an agent's own thread in the side tab.
pub fn show_agent(app: App, agent: String) {
    app.tab_open.set(true);
    app.tab.set(Some(agent.clone()));
    app.tab_segments.set(Vec::new());
    spawn_local(agent_messages(app, agent));
}

/// Reads an agent's thread for the side tab.
pub async fn agent_messages(app: App, agent: String) {
    let messages = host::request_for(
        json!({ "Thread": { "Messages": { "thread_id": agent } } }),
        "Messages",
    )
    .await;
    if app
        .tab
        .with_untracked(|tab| tab.as_deref() != Some(agent.as_str()))
    {
        return;
    }
    match messages {
        Ok(messages) => {
            let messages: Vec<Message> = serde_json::from_value(messages).unwrap_or_default();
            app.tab_segments.set(history(&messages));
        }
        Err(error) => app.fail(error),
    }
}

/// Opens a file a message names: in the editor the settings name, else in the file
/// manager. Only files inside a saved project are opened; the app refuses the rest.
pub fn open_file(app: App, path: String) {
    spawn_local(async move {
        let editor = app
            .status
            .with_untracked(|status| status.open_files_with.clone());
        let call = match editor {
            Some(editor) => json!({ "op": "edit", "path": path, "editor": editor }),
            None => json!({ "op": "reveal", "path": path }),
        };
        if let Err(error) = host::host(call).await {
            app.fail(format!("{path} could not be opened: {error}"));
        }
    });
}

/// A context report as the panel shows it.
fn context(report: &Value) -> Context {
    let sections = report["sections"].as_array().cloned().unwrap_or_default();
    let instructions = sections
        .iter()
        .filter(|section| section["name"] == "system prompt")
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .filter_map(|item| item[0].as_str().map(str::to_owned))
        .collect();
    let memory = sections
        .iter()
        .flat_map(|section| section["details"].as_array().cloned().unwrap_or_default())
        .filter(|detail| {
            detail["kind"]
                .as_str()
                .is_some_and(|kind| kind.contains("memory"))
        })
        .filter_map(|detail| detail["name"].as_str().map(str::to_owned))
        .collect();
    let mut categories: Vec<(String, u64)> = report["sources"]
        .as_array()
        .map(|sources| {
            sources
                .iter()
                .filter_map(|source| {
                    Some((
                        source["category"].as_str()?.to_owned(),
                        source["tokens"].as_u64()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    if categories.is_empty() {
        categories = sections
            .iter()
            .filter_map(|section| {
                Some((
                    section["name"].as_str()?.to_owned(),
                    section["tokens"].as_u64()?,
                ))
            })
            .filter(|(_, tokens)| *tokens > 0)
            .collect();
    }
    categories.sort_by_key(|(_, tokens)| std::cmp::Reverse(*tokens));
    Context {
        categories,
        total: report["total"].as_u64().unwrap_or_default(),
        limit: report["limit"].as_u64().unwrap_or_default(),
        instructions,
        memory,
    }
}

/// Gives the open thread a new title.
pub fn rename(app: App, title: String) {
    app.renaming.set(false);
    let title = title.trim().to_owned();
    let Some(id) = app.open.get_untracked().filter(|_| !title.is_empty()) else {
        return;
    };
    spawn_local(async move {
        let rename = json!({ "Thread": { "Rename": { "thread_id": id, "title": title } } });
        match host::request(rename).await {
            Ok(_) => app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.title = Some(title);
                }
            }),
            Err(error) => app.fail(error),
        }
    });
}

/// Puts the open thread in the archive and shows the empty page.
pub fn archive(app: App) {
    let Some(id) = app.open.get_untracked() else {
        return;
    };
    spawn_local(async move {
        match host::request(json!({ "Thread": { "Archive": { "thread_id": id } } })).await {
            Ok(_) => {
                app.chats.update(|chats| chats.retain(|chat| chat.id != id));
                fresh(app, app.folder.get_untracked());
            }
            Err(error) => app.fail(error),
        }
    });
}

/// Opens an output to be read: a text as it is, a picture from memory.
pub fn read_output(app: App, output: Output) {
    let name = base(&output.path).to_owned();
    spawn_local(async move {
        let preview = match output.kind.as_str() {
            "Image" => host::host(json!({ "op": "picture", "path": output.path }))
                .await
                .map(|bytes| Preview::Picture(picture(bytes.as_str().unwrap_or_default()))),
            _ => host::request_for(
                json!({ "Project": { "ReadOutput": { "path": output.path } } }),
                "Text",
            )
            .await
            .map(|text| Preview::Text(text.as_str().unwrap_or_default().to_owned())),
        };
        match preview {
            Ok(preview) => app.preview.set(Some((name, preview))),
            Err(error) => app.fail(error),
        }
    });
}

/// A picture's base64 as an address to draw it from.
fn picture(base64: &str) -> String {
    let Ok(binary) = window().atob(base64) else {
        return String::new();
    };
    let bytes: Vec<u8> = binary.chars().map(|c| c as u8).collect();
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes.as_slice()));
    web_sys::Blob::new_with_u8_array_sequence(&parts)
        .and_then(|blob| web_sys::Url::create_object_url_with_blob(&blob))
        .unwrap_or_default()
}

/// Sends what the user wrote, with the pictures it comes with, to the open chat or to a
/// new one. Gives back false when nothing was sent, so the composer keeps the text.
pub async fn send(app: App, text: String, pictures: Vec<(String, Vec<u8>)>) -> bool {
    let id = match app.open.get_untracked() {
        Some(id) => id,
        None => {
            let cwd = app.folder.get_untracked().unwrap_or_else(|| {
                app.status
                    .with_untracked(|status| status.workspace_dir.clone())
            });
            let new = json!({ "Thread": { "New": { "cwd": cwd, "approvals": app.mode.get_untracked() } } });
            match host::request_for(new, "Opened").await {
                Ok(opened) => {
                    let id = opened["thread_id"].as_str().unwrap_or_default().to_owned();
                    let now = js_sys::Date::now() as i64;
                    app.chats.update(|chats| {
                        chats.insert(
                            0,
                            Chat {
                                id: id.clone(),
                                project: Some(cwd),
                                created_at: now,
                                active_at: now,
                                ..Chat::default()
                            },
                        )
                    });
                    app.open.set(Some(id.clone()));
                    app.keep("chat", json!(id));
                    id
                }
                Err(error) => {
                    app.fail(error);
                    return false;
                }
            }
        }
    };
    if app.ended.with_untracked(|ended| ended.contains(&id)) {
        let cwd = app.folder_of(&id);
        if let Err(error) =
            host::request(json!({ "Thread": { "Resume": { "thread_id": id, "cwd": cwd } } })).await
        {
            app.fail(error);
            return false;
        }
        app.ended.update(|ended| {
            ended.remove(&id);
        });
    }
    let mut parts = vec![text.clone()];
    for (name, bytes) in pictures {
        let upload = json!({ "Work": { "UploadPicture": { "thread_id": id, "name": name, "bytes": bytes } } });
        match host::request_for(upload, "Text").await {
            Ok(tag) => parts.push(tag.as_str().unwrap_or_default().to_owned()),
            Err(error) => {
                app.fail(error);
                return false;
            }
        }
    }
    let content = parts.join("\n").trim().to_owned();
    let busy = app.working.with_untracked(|working| working.contains(&id));
    if busy {
        app.queued.update(|queued| queued.push(content.clone()));
    }
    let sent = host::request(
        json!({ "Thread": { "Send": { "thread_id": id, "text": content, "now": false } } }),
    )
    .await;
    if let Err(error) = sent {
        app.queued
            .update(|queued| queued.retain(|text| *text != content));
        app.fail(error);
        return false;
    }
    true
}

pub fn stop(app: App) {
    let Some(id) = app.open.get_untracked() else {
        return;
    };
    app.activity.set("Stopping".to_owned());
    spawn_local(async move {
        if let Err(error) =
            host::request(json!({ "Thread": { "Cancel": { "thread_id": id } } })).await
        {
            app.fail(error);
        }
    });
}

pub fn decide(app: App, approval: Approval, decision: &'static str) {
    spawn_local(async move {
        let answer = json!({ "Thread": { "Approve": {
            "thread_id": approval.thread, "id": approval.id, "decision": decision,
        } } });
        match host::request(answer).await {
            Ok(_) => app
                .approvals
                .update(|all| all.retain(|other| other.id != approval.id)),
            Err(error) => app.fail(error),
        }
    });
}

/// Answers the question shown; the answers go to the agent together after the last one.
pub fn answer(app: App, question: Question, chosen: String) {
    let reply = format!("QUESTION: {}\nANSWER: {chosen}", question.question);
    app.answers.update(|answers| answers.push(reply));
    app.questions.update(|questions| {
        if !questions.is_empty() {
            questions.remove(0);
        }
    });
    if app.questions.with_untracked(Vec::is_empty) {
        let text = app.answers.get_untracked().join("\n\n");
        app.answers.set(Vec::new());
        spawn_local(async move {
            send(app, text, Vec::new()).await;
        });
    }
}

/// Lets the user choose a folder and saves it as a project.
pub fn add_project(app: App) {
    spawn_local(async move {
        let Ok(Value::String(dir)) = host::ask(json!("pick_folder")).await else {
            return;
        };
        let known = app
            .projects
            .with_untracked(|projects| projects.iter().any(|p| p.dir == dir));
        if !known {
            let save = json!({ "Project": { "Save": {
                "id": null, "name": base(&dir), "description": "", "dir": dir,
            } } });
            match host::request_for(save, "Project").await {
                Ok(project) => {
                    if let Ok(project) = serde_json::from_value::<Project>(project) {
                        app.projects.update(|projects| projects.push(project));
                    }
                }
                Err(error) => return app.fail(error),
            }
        }
        fresh(app, Some(dir));
    });
}
