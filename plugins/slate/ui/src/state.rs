//! Everything the page shows, as signals, and what the user does with it.

use std::collections::HashSet;

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};

use crate::{
    data::{
        Approval, Change, Chat, Edit, Message, Project, Question, RowKind, Segment, Status, base,
    },
    host,
};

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
    pub settings: RwSignal<bool>,
    pub folded: RwSignal<HashSet<String>>,
    /// Which of the composer's menus is open.
    pub menu: RwSignal<&'static str>,
}

pub fn app() -> App {
    expect_context()
}

impl App {
    pub fn new() -> Self {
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
            settings: RwSignal::new(false),
            folded: RwSignal::new(HashSet::new()),
            menu: RwSignal::new(""),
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
}

/// Starts the page: the core's status and what the window kept, then the lists.
pub fn begin(app: App) {
    set_interval(
        move || app.now.set(js_sys::Date::now()),
        std::time::Duration::from_secs(1),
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
        if let Ok(folded) = serde_json::from_value::<HashSet<String>>(kept["folded"].clone()) {
            app.folded.set(folded);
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
    app.open.set(None);
    app.folder.set(folder);
    app.segments.set(Vec::new());
    app.model.set(None);
    app.effort.set(None);
    app.mode.set(None);
    app.questions.set(Vec::new());
    app.answers.set(Vec::new());
    app.queued.set(Vec::new());
    app.keep("chat", Value::Null);
    focus_input();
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
    app.open.set(Some(id.clone()));
    app.segments.set(Vec::new());
    app.loading.set(true);
    app.model.set(None);
    app.effort.set(None);
    app.mode.set(None);
    app.questions.set(Vec::new());
    app.answers.set(Vec::new());
    app.queued.set(Vec::new());
    app.activity.set(String::new());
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
            }
            Err(error) => app.fail(error),
        }
        app.loading.set(false);
        crate::thread::to_bottom(true);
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
        edits(app, id).await;
        focus_input();
    });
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
