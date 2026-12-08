//! What the core tells without being asked: its status, and each chat's events, which
//! become the rows of the open chat and the marks beside the others.

use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;

use crate::{
    context::Context,
    conversation::to_bottom,
    data::{
        Approval, Branch, Call, Chat, Message, Question, RowKind, Segment, Status, step_label,
        typed,
    },
    state::{self, App, Sheet},
};

pub fn frame(app: App, mut frame: Value) {
    if let Some(status) = frame.get_mut("Status") {
        if let Ok(status) = serde_json::from_value::<Status>(status.take()) {
            app.status.set(status);
        }
        return;
    }
    if let Some(choice) = frame.get("menu").and_then(Value::as_str) {
        match choice {
            "new" => state::fresh(app, app.folder.get_untracked()),
            "project" => state::add_project(app),
            "settings" => app.sheet.update(|sheet| {
                *sheet = if *sheet == Sheet::Settings {
                    Sheet::None
                } else {
                    Sheet::Settings
                }
            }),
            "sidebar" => {
                app.sidebar.update(|shown| *shown = !*shown);
                app.keep("sidebar", app.sidebar.get_untracked().into());
            }
            _ => {}
        }
        return;
    }
    let Some((kind, mut body)) = frame.get_mut("Event").and_then(variant) else {
        return;
    };
    match kind.as_str() {
        "Thread" => {
            let id = body["thread_id"].as_str().unwrap_or_default().to_owned();
            thread(app, &id, body["event"].take());
        }
        "Ended" => {
            let id = body["thread_id"].as_str().unwrap_or_default().to_owned();
            app.working.update(|working| {
                working.remove(&id);
            });
            app.ended.update(|ended| {
                ended.insert(id);
            });
        }
        "ArchiveChanged" => spawn_local(state::refresh(app)),
        "CoreStopping" => app.notice.set(Some("Dusk Code is stopping.".to_owned())),
        _ => {}
    }
}

/// An enum of the protocol as its name and what it holds: `"Idle"` or `{"Name": ...}`.
fn variant(value: &mut Value) -> Option<(String, Value)> {
    match value {
        Value::String(name) => Some((std::mem::take(name), Value::Null)),
        Value::Object(map) => {
            let name = map.keys().next()?.clone();
            let body = map.remove(&name)?;
            Some((name, body))
        }
        _ => None,
    }
}

fn working(app: App, id: &str, on: bool) {
    let was = app.working.with_untracked(|working| working.contains(id));
    if was != on {
        app.working.update(|working| {
            if on {
                working.insert(id.to_owned());
            } else {
                working.remove(id);
            }
        });
    }
}

fn thread(app: App, id: &str, mut event: Value) {
    let Some((mut kind, mut body)) = variant(&mut event) else {
        return;
    };
    // An agent below the chat: only its wishes for a yes are the user's to answer here.
    let mut agent = None;
    while kind == "Subagent" {
        agent = body["thread_id"].as_str().map(str::to_owned);
        let Some(inner) = variant(&mut body["event"]) else {
            return;
        };
        (kind, body) = inner;
    }
    match kind.as_str() {
        "Approval" => {
            let approval = approval(id, agent, &body);
            app.approvals.update(|all| {
                all.retain(|other| other.id != approval.id);
                all.push(approval);
            });
            to_bottom(false);
            return;
        }
        "ApprovalClosed" => {
            let closed = body["id"].as_u64();
            app.approvals
                .update(|all| all.retain(|other| Some(other.id) != closed));
            return;
        }
        _ => {}
    }
    // Of an agent's own work, only whether it is at work shows.
    if let Some(agent) = agent {
        match kind.as_str() {
            "TurnStarted" | "TurnRunning" | "TurnWaiting" => working(app, &agent, true),
            "TurnFinished" | "TurnFailed" | "Idle" | "Failed" => {
                working(app, &agent, false);
                // The side tab shows the agent's last words once it is done.
                if app
                    .tab
                    .with_untracked(|tab| tab.as_deref() == Some(agent.as_str()))
                {
                    spawn_local(state::agent_messages(app, agent));
                }
            }
            _ => {}
        }
        return;
    }

    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    // What every chat in the list shows, open or not.
    match kind.as_str() {
        "TitleChanged" => {
            let title = body["title"].as_str().map(str::to_owned);
            app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.title = title;
                }
            });
        }
        "Unread" => {
            let unread = body.as_bool().unwrap_or_default()
                && app.open.with_untracked(|open| open.as_deref() != Some(id));
            app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.unread = unread;
                }
            });
        }
        "SubagentStarted" => {
            let agent = text(&body["thread_id"]);
            let known = app.chat(&agent).is_some();
            if !known {
                let now = js_sys::Date::now() as i64;
                app.chats.update(|chats| {
                    chats.push(Chat {
                        id: agent.clone(),
                        name: body["agent"].as_str().map(str::to_owned),
                        title: body["task"].as_str().map(str::to_owned),
                        parent_thread_id: Some(id.to_owned()),
                        created_at: now,
                        active_at: now,
                        ..Chat::default()
                    })
                });
            }
            let run = (
                body["model"].as_str().map(str::to_owned),
                body["effort"].as_str().map(str::to_owned),
            );
            app.agent_runs.update(|runs| {
                runs.insert(agent.clone(), run);
            });
            working(app, &agent, true);
        }
        "Pulls" => {
            let pulls = serde_json::from_value(body.clone()).unwrap_or_default();
            app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.pulls = pulls;
                }
            });
        }
        "Branch" => {
            let branch = serde_json::from_value::<Option<Branch>>(body.clone())
                .ok()
                .flatten();
            app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.branch = branch;
                }
            });
        }
        "TurnStarted" | "TurnRunning" | "TurnWaiting" => working(app, id, true),
        "TurnFinished" | "Idle" | "Failed" => {
            working(app, id, false);
            let now = js_sys::Date::now() as i64;
            app.chats.update(|chats| {
                if let Some(chat) = chats.iter_mut().find(|chat| chat.id == id) {
                    chat.active_at = now;
                }
            });
        }
        _ => {}
    }
    if app.open.with_untracked(|open| open.as_deref() != Some(id)) {
        return;
    }

    match kind.as_str() {
        "Tokens" => {
            let (total, limit) = (body["tokens"]["context"].as_u64(), body["limit"].as_u64());
            if let (Some(total), Some(limit)) = (total, limit) {
                app.context
                    .update(|context| Context::observe(context, total, limit));
            }
        }
        "ModelSelected" => {
            app.model.set(body["name"].as_str().map(str::to_owned));
            app.effort.set(body["effort"].as_str().map(str::to_owned));
            // Another model has a window of its own: read how full the chat is of it.
            spawn_local(state::read_context(app, id.to_owned()));
        }
        "UserMessage" => {
            let Ok(message) = serde_json::from_value::<Message>(body) else {
                return;
            };
            if message.from_thread_id.is_some() {
                app.segment().note(message.content, false);
            } else {
                app.queued.update(|queued| {
                    if let Some(at) = queued.iter().position(|text| *text == message.content) {
                        queued.remove(at);
                    }
                });
                app.questions.set(Vec::new());
                app.answers.set(Vec::new());
                let segment = Segment::new(Some(message.content), false);
                app.segments.update(|segments| segments.push(segment));
            }
            to_bottom(true);
        }
        "FromAgent" | "FromJob" => {
            app.segment().note(text(&body["content"]), false);
            to_bottom(false);
        }
        "TurnStarted" => {
            app.segment();
            app.since.set(body["started_at"].as_f64().unwrap_or_else(js_sys::Date::now));
            app.activity.set("Thinking".to_owned());
            to_bottom(false);
        }
        "TurnRunning" => {
            // Joined in the middle: what was read from the kept messages is this turn's.
            let last = app.segments.with_untracked(|segments| segments.last().cloned());
            match last {
                Some(last) => last.done.set(false),
                None => drop(app.segment()),
            }
            app.since.set(body["started_at"].as_f64().unwrap_or_else(js_sys::Date::now));
            if app.activity.with_untracked(|activity| activity.is_empty() || activity.starts_with("Waiting")) {
                app.activity.set("Working".to_owned());
            }
        }
        "TurnWaiting" => app.activity.set(
            if body["waiting"].get("Decision").is_some() {
                "Waiting for your decision"
            } else {
                "Waiting for the provider"
            }
            .to_owned(),
        ),
        "Retrying" => app.activity.set(format!(
            "Trying again after attempt {}: {}",
            body["attempt"],
            text(&body["error"])
        )),
        "Model" => {
            let Some((part, piece)) = variant(&mut body) else {
                return;
            };
            match part.as_str() {
                "Text" => {
                    app.segment().write(piece.as_str().unwrap_or_default());
                    app.activity.set("Writing".to_owned());
                }
                "Reasoning" => {
                    app.segment().think(piece.as_str().unwrap_or_default());
                    app.activity.set("Thinking".to_owned());
                }
                "ToolCall" => {
                    let (verb, _) = step_label(piece["name"].as_str().unwrap_or_default(), &Value::Null, true);
                    app.activity.set(verb);
                }
                _ => return,
            }
            to_bottom(false);
        }
        "ToolStarted" => {
            let Ok(call) = serde_json::from_value::<Call>(body) else {
                return;
            };
            let (verb, detail) = step_label(&call.name, &call.arguments, true);
            app.activity.set(format!("{verb} {detail}").trim().to_owned());
            app.segment().tool(call, false);
            to_bottom(false);
        }
        "ToolFinished" => {
            let call = text(&body["call_id"]);
            let result = (
                text(&body["result"]["content"]),
                body["result"]["is_error"].as_bool().unwrap_or_default(),
            );
            app.segments.with_untracked(|segments| {
                for segment in segments.iter().rev() {
                    let found = segment.rows.with_untracked(|rows| {
                        rows.iter().rev().find_map(|row| match &row.kind {
                            RowKind::Tool(tool) if tool.call_id == call => Some(tool.clone()),
                            _ => None,
                        })
                    });
                    if let Some(tool) = found {
                        tool.result.set(Some(result));
                        break;
                    }
                }
            });
            app.activity.set("Thinking".to_owned());
            spawn_local(state::changed(app, id.to_owned()));
        }
        "TurnFailed" => {
            app.segment().note(text(&body["error"]), true);
            to_bottom(false);
        }
        "TurnFinished" => {
            let worked = body["finished_at"]
                .as_i64()
                .zip(body["started_at"].as_i64())
                .map(|(finished, started)| finished - started);
            let stopped = body["status"] == "Interrupted";
            app.segments.with_untracked(|segments| {
                if let Some(last) = segments.last() {
                    if stopped {
                        last.note("Stopped", false);
                    }
                    last.worked.set(worked);
                    last.at.set(Some(
                        body["finished_at"]
                            .as_i64()
                            .unwrap_or_else(|| js_sys::Date::now() as i64),
                    ));
                }
                for segment in segments {
                    segment.done.set(true);
                }
            });
            app.activity.set(String::new());
            if stopped {
                app.questions.set(Vec::new());
                app.answers.set(Vec::new());
            }
            spawn_local(state::work(app, id.to_owned()));
            to_bottom(false);
        }
        "Idle" => app.activity.set(String::new()),
        "Failed" => {
            app.segment().note(text(&body), true);
            finish(app);
        }
        "Rejected" => {
            app.segment().note(text(&body["reason"]), true);
            finish(app);
        }
        "NoModel" => {
            app.segment().note("No model is chosen. Choose one below, then send again.", true);
            finish(app);
        }
        "Question" => {
            if let Ok(question) = serde_json::from_value::<Question>(body)
                && app.questions.with_untracked(|all| !all.contains(&question))
            {
                app.questions.update(|all| all.push(question));
                to_bottom(false);
            }
        }
        "CompactionStarted" => app.activity.set("Compacting the context".to_owned()),
        "CompactionFinished" => app.segment().note("Context compacted", false),
        "CompactionFailed" | "AnswerCut" => app.segment().note(text(&body["error"]), true),
        "OutputLimitReached" => app.segment().note("The model reached its output limit.", true),
        "ContextTooLarge" => app.segment().note(
            format!(
                "The context needs {} tokens of {} available. Compact the chat or choose another model.",
                body["tokens"], body["limit"]
            ),
            true,
        ),
        "LocalUnsent" => {
            let (typed, _) = typed(body["content"].as_str().unwrap_or_default());
            app.segment().note(format!("Kept as unsent: {typed}"), false);
        }
        "Goal" => {
            if let Some(note) = body["note"].as_str().filter(|note| !note.is_empty()) {
                app.segment().note(note, false);
            }
        }
        _ => {}
    }
}

/// The open chat's segments end without a turn's own end.
fn finish(app: App) {
    app.segments.with_untracked(|segments| {
        for segment in segments {
            segment.done.set(true);
        }
    });
    app.activity.set(String::new());
    to_bottom(false);
}

fn approval(thread: &str, agent: Option<String>, body: &Value) -> Approval {
    let steps: Vec<String> = body["steps"]
        .as_array()
        .map(|steps| {
            steps
                .iter()
                .map(|step| {
                    let allowed = if step["allowed"] == true {
                        " (already allowed)"
                    } else {
                        ""
                    };
                    format!("{}. {}{allowed}", step["number"], wish(&step["request"]))
                })
                .collect()
        })
        .unwrap_or_default();
    Approval {
        thread: thread.to_owned(),
        agent,
        id: body["id"].as_u64().unwrap_or_default(),
        title: if steps.is_empty() {
            wish(&body["request"])
        } else {
            format!("Run these {} steps", steps.len())
        },
        steps,
        diff: body["diff"].as_str().map(str::to_owned),
        session: body["session"].as_str().map(str::to_owned),
    }
}

/// What a tool asks to do, in a line.
fn wish(request: &Value) -> String {
    let mut request = request.clone();
    let Some((kind, body)) = variant(&mut request) else {
        return "Do something".to_owned();
    };
    let text = |name: &str| body[name].as_str().unwrap_or_default().to_owned();
    match kind.as_str() {
        "Path" if body["write"] == true => format!("Write {}", text("path")),
        "Path" => format!("Read {}", text("path")),
        "Command" => format!("Run {}", text("command")),
        "Screen" => format!("Use the screen: {}", text("action")),
        "SystemPointer" => format!("Control your pointer: {}", text("action")),
        "Window" => format!("Use window tools: {}", text("action")),
        "Keyboard" => format!("Use the keyboard: {}", text("action")),
        "Settings" => format!("Change your settings: {}", text("change")),
        "Git" => text("action"),
        "Terminal" => format!("Type into terminal {}: {}", text("terminal"), text("input")),
        other => other.to_owned(),
    }
}
