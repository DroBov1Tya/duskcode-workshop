//! The middle of the window: the open thread as one centred column, with what waits for
//! the user and the message box under it.

use std::cell::Cell;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;

use crate::{
    composer::Composer,
    data::{
        Approval, Edit, Question, Row, RowKind, Segment, Tool, base, lasted, step_label, typed,
    },
    host,
    icons::icon,
    markdown,
    state::{self, app},
};

thread_local! {
    /// The view follows new rows while the user has not scrolled away from the end.
    static FOLLOWS: Cell<bool> = const { Cell::new(true) };
}

/// Scrolls to the newest row, if the view follows it or `always`.
pub fn to_bottom(always: bool) {
    if always {
        FOLLOWS.set(true);
    }
    request_animation_frame(|| {
        if FOLLOWS.get()
            && let Some(view) = document().get_element_by_id("scroll")
        {
            view.set_scroll_top(view.scroll_height());
        }
    });
}

/// The window moves by its empty top strips.
pub fn drag(event: web_sys::MouseEvent) {
    let on_control = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|element| element.closest("button, input, a").ok().flatten().is_some());
    if event.button() == 0 && !on_control {
        host::tell(json!("drag_window"));
    }
}

/// A click in an answer: a web link opens in the user's browser, Copy copies its code.
fn clicked(event: web_sys::MouseEvent) {
    let Some(target) = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    if let Ok(Some(link)) = target.closest("a") {
        event.prevent_default();
        let url = link.get_attribute("href").unwrap_or_default();
        if url.starts_with("https://") || url.starts_with("http://") {
            leptos::task::spawn_local(async move {
                let _ = host::host(json!({ "op": "open_link", "url": url })).await;
            });
        }
    } else if target.has_attribute("data-copy")
        && let Ok(Some(block)) = target.closest(".code")
        && let Ok(Some(code)) = block.query_selector("code")
    {
        copy(&code);
        target.set_text_content(Some("Copied"));
    }
}

fn copy(node: &web_sys::Element) {
    let Some(selection) = window().get_selection().ok().flatten() else {
        return;
    };
    let Ok(range) = document().create_range() else {
        return;
    };
    let _ = range.select_node_contents(node);
    let _ = selection.remove_all_ranges();
    let _ = selection.add_range(&range);
    if let Ok(page) = document().dyn_into::<web_sys::HtmlDocument>() {
        let _ = page.exec_command("copy");
    }
    let _ = selection.remove_all_ranges();
}

#[component]
pub fn Main() -> impl IntoView {
    let app = app();
    let title = move || {
        let open = app.open.get();
        open.and_then(|id| {
            app.chats.with(|chats| {
                chats
                    .iter()
                    .find(|chat| chat.id == id)
                    .and_then(|chat| chat.title.clone())
            })
        })
        .unwrap_or_else(|| "New thread".to_owned())
    };
    let place = move || {
        let folder = match app.open.get() {
            Some(id) => app.chats.with(|chats| {
                chats
                    .iter()
                    .find(|chat| chat.id == id)
                    .and_then(|chat| chat.project.clone())
            }),
            None => app.folder.get(),
        };
        let workspace = app.status.with(|status| status.workspace_dir.clone());
        folder
            .filter(|folder| *folder != workspace)
            .map(|folder| base(&folder).to_owned())
            .unwrap_or_default()
    };
    let blank = move || app.open.with(Option::is_none) && app.segments.with(Vec::is_empty);
    view! {
        <main class="main" class:blank=blank>
            <header class="bar drag" on:mousedown=drag>
                <button class="ghost" title="Toggle the sidebar" on:click=move |_| {
                    app.sidebar.update(|shown| *shown = !*shown);
                    app.keep("sidebar", json!(app.sidebar.get_untracked()));
                }>
                    {icon("side")}
                </button>
                <span class="bar-title">{title}</span>
                <span class="bar-place">{place}</span>
            </header>
            <div
                class="scroll"
                id="scroll"
                on:click=clicked
                on:scroll=move |event| {
                    if let Some(view) = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()) {
                        FOLLOWS.set(view.scroll_height() - view.scroll_top() - view.client_height() < 80);
                    }
                }
            >
                <div class="column">
                    <For each=move || app.segments.get() key=|segment| segment.id let:segment>
                        <SegmentView segment/>
                    </For>
                    {move || app.loading.get().then(|| view! { <div class="activity"><span class="shimmer">"Opening"</span></div> })}
                    {move || app.busy().then(|| view! {
                        <div class="activity">
                            <span class="shimmer">{move || app.activity.get()}</span>
                            <span class="elapsed">
                                {move || lasted((app.now.get() - app.since.get()) as i64)}
                            </span>
                        </div>
                    })}
                </div>
            </div>
            <div class="dock">
                <div class="column">
                    {move || blank().then(|| view! {
                        <div class="welcome">
                            <h1>"What are we working on?"</h1>
                            <p>{move || match place() {
                                place if place.is_empty() => "A new thread, in no project".to_owned(),
                                place => format!("A new thread in {place}"),
                            }}</p>
                        </div>
                    })}
                    <Waiting/>
                    <Composer/>
                </div>
            </div>
        </main>
    }
}

/// What waits for the user above the message box: a yes, a choice, messages not yet read.
#[component]
fn Waiting() -> impl IntoView {
    let app = app();
    let approval = move || {
        let open = app.open.get()?;
        app.approvals
            .with(|all| all.iter().find(|approval| approval.thread == open).cloned())
    };
    view! {
        {move || approval().map(|approval| view! { <ApprovalCard approval/> })}
        {move || app.questions.with(|all| all.first().cloned()).map(|question| view! { <QuestionCard question/> })}
        {move || {
            let queued = app.queued.get();
            (!queued.is_empty()).then(|| view! {
                <div class="queued">
                    {queued.into_iter().map(|text| view! {
                        <div class="queued-row"><span>"Queued"</span>{typed(&text).0}</div>
                    }).collect_view()}
                </div>
            })
        }}
    }
}

#[component]
fn ApprovalCard(approval: Approval) -> impl IntoView {
    let app = app();
    let (deny, once, session) = (approval.clone(), approval.clone(), approval.clone());
    view! {
        <div class="card ask">
            <div class="card-title">
                {icon("shield")}
                <span>{if approval.agent.is_some() { "An agent asks to" } else { "Dusk asks to" }}</span>
            </div>
            <pre class="wish">{approval.title.clone()}</pre>
            {(!approval.steps.is_empty()).then(|| view! {
                <pre class="wish">{approval.steps.join("\n")}</pre>
            })}
            {approval.diff.clone().map(|diff| diff_view(&diff))}
            <div class="card-actions">
                <button class="plain" on:click=move |_| state::decide(app, deny.clone(), "Deny")>"Deny"</button>
                {approval.session.clone().map(|covers| view! {
                    <button class="plain" on:click=move |_| state::decide(app, session.clone(), "Session")>
                        {format!("Allow for this session: {covers}")}
                    </button>
                })}
                <button class="primary" on:click=move |_| state::decide(app, once.clone(), "Once")>"Allow once"</button>
            </div>
        </div>
    }
}

#[component]
fn QuestionCard(question: Question) -> impl IntoView {
    let app = app();
    let chosen = RwSignal::new(Vec::<String>::new());
    let multiple = question.multiple;
    let asked = question.clone();
    let options = question
        .options
        .iter()
        .cloned()
        .map(|option| {
            let (shown, picked, asked) = (option.clone(), option.clone(), question.clone());
            view! {
                <button
                    class="option"
                    class:on=move || chosen.with(|chosen| chosen.contains(&shown))
                    on:click=move |_| {
                        if multiple {
                            chosen.update(|chosen| match chosen.iter().position(|other| *other == picked) {
                                Some(at) => drop(chosen.remove(at)),
                                None => chosen.push(picked.clone()),
                            });
                        } else {
                            state::answer(app, asked.clone(), picked.clone());
                        }
                    }
                >
                    {option}
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="card ask">
            <div class="card-title"><span>{question.question.clone()}</span></div>
            <div class="options">{options}</div>
            <div class="card-actions">
                <span class="hint">"Or write your own answer below."</span>
                {multiple.then(|| view! {
                    <button
                        class="primary"
                        disabled=move || chosen.with(Vec::is_empty)
                        on:click=move |_| state::answer(app, asked.clone(), chosen.get_untracked().join("; "))
                    >
                        "Answer"
                    </button>
                })}
            </div>
        </div>
    }
}

/// Whether a row stays when its segment's steps are folded away: the interface's own
/// lines, and the answer the work ended with.
fn stays(row: &Row, last: bool) -> bool {
    match row.kind {
        RowKind::Note { .. } => true,
        RowKind::Text(_) => last,
        _ => false,
    }
}

#[component]
fn SegmentView(segment: Segment) -> impl IntoView {
    let Segment {
        user,
        rows,
        done,
        worked,
        open,
        ..
    } = segment;
    let message = user.map(|content| {
        let (text, files) = typed(&content);
        view! {
            <div class="user">
                {(!files.is_empty()).then(|| view! {
                    <div class="files">
                        {files.into_iter().map(|name| view! { <span class="file">{icon("file")}{name}</span> }).collect_view()}
                    </div>
                })}
                {(!text.is_empty()).then(|| view! { <div class="bubble">{text}</div> })}
            </div>
        }
    });
    let folds = {
        let rows = rows.clone();
        move || {
            rows.with(|rows| {
                rows.iter()
                    .enumerate()
                    .any(|(at, row)| !stays(row, at + 1 == rows.len()))
            })
        }
    };
    let head = {
        let (done, open, worked) = (done.clone(), open.clone(), worked.clone());
        move || {
            let (open, toggled) = (open.clone(), open.clone());
            (done.get() && folds()).then(|| view! {
                <button class="worked" class:open=move || open.get() on:click=move |_| toggled.update(|open| *open = !*open)>
                    <span>{match worked.get() {
                        Some(time) if time >= 1000 => format!("Worked for {}", lasted(time)),
                        _ => "Worked".to_owned(),
                    }}</span>
                    {icon("right")}
                </button>
            })
        }
    };
    let last = {
        let rows = rows.clone();
        move |id: u64| rows.with(|rows| rows.last().is_some_and(|row| row.id == id))
    };
    let each = rows.clone();
    view! {
        <section class="segment" class:folded=move || done.get() && !open.get()>
            {message}
            {head}
            <For each=move || each.get() key=|row| row.id let:row>
                {row_view(row, last.clone())}
            </For>
        </section>
    }
}

fn row_view(row: Row, last: impl Fn(u64) -> bool + Clone + Send + 'static) -> AnyView {
    let id = row.id;
    match row.kind {
        RowKind::Text(text) => view! {
            <div class="row answer markdown" class:stays=move || last(id) inner_html=move || markdown::render(&text.get())></div>
        }
        .into_any(),
        RowKind::Thought(text, open) => {
            let (shown, toggled) = (open.clone(), open.clone());
            view! {
                <div class="row step">
                    <button class="step-head" class:open=move || shown.get() on:click=move |_| toggled.update(|open| *open = !*open)>
                        <span class="verb">"Thought"</span>{icon("right")}
                    </button>
                    {move || open.get().then(|| view! { <div class="step-body thought">{text.get()}</div> })}
                </div>
            }
            .into_any()
        }
        RowKind::Tool(tool) => tool_view(tool),
        RowKind::Note { text, bad } => view! { <div class="row note stays" class:bad=bad>{text}</div> }.into_any(),
    }
}

fn tool_view(tool: Tool) -> AnyView {
    let Tool {
        name,
        arguments,
        result,
        edits,
        open,
        ..
    } = tool;
    let (shown, toggled, body_open) = (open.clone(), open.clone(), open);
    let head = {
        let (name, arguments, result, edits) = (
            name.clone(),
            arguments.clone(),
            result.clone(),
            edits.clone(),
        );
        move || {
            let edits = edits.get();
            let state = result.get();
            let failed = state.as_ref().is_some_and(|(_, failed)| *failed);
            let (verb, detail, counts) = match edits.first() {
                Some(first) => {
                    let (added, removed) = edits
                        .iter()
                        .map(|edit| counts(&edit.diff))
                        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
                    let more = if edits.len() > 1 {
                        format!(" and {} more", edits.len() - 1)
                    } else {
                        String::new()
                    };
                    (
                        "Edited".to_owned(),
                        format!("{}{more}", first.path),
                        Some((added, removed)),
                    )
                }
                None => {
                    let (verb, detail) = step_label(&name, &arguments, state.is_none());
                    (verb, detail, None)
                }
            };
            view! {
                <span class="verb" class:bad=failed>{verb}</span>
                <span class="detail">{detail}</span>
                {counts.map(|(added, removed)| view! {
                    <span class="count add">{format!("+{added}")}</span>
                    <span class="count del">{format!("-{removed}")}</span>
                })}
                {failed.then(|| view! { <span class="count del">"failed"</span> })}
            }
        }
    };
    let body = move || {
        body_open.get().then(|| {
            let edits = edits.get();
            let output = result.get().map(|(text, _)| text).unwrap_or_default();
            if edits.is_empty() {
                view! {
                    <div class="step-body">
                        <pre class="call">{call_text(&name, &arguments)}</pre>
                        {(!output.is_empty()).then(|| view! { <pre class="output">{clip(&output)}</pre> })}
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <div class="step-body">
                        {edits.into_iter().map(|Edit { path, diff }| view! {
                            <div class="edit">
                                <div class="edit-path">{icon("file")}{path}</div>
                                {if diff.is_empty() {
                                    view! { <div class="none">"No text to show for this change."</div> }.into_any()
                                } else {
                                    diff_view(&diff).into_any()
                                }}
                            </div>
                        }).collect_view()}
                    </div>
                }
                .into_any()
            }
        })
    };
    view! {
        <div class="row step">
            <button class="step-head" class:open=move || shown.get() on:click=move |_| toggled.update(|open| *open = !*open)>
                {head}{icon("right")}
            </button>
            {body}
        </div>
    }
    .into_any()
}

/// What was asked of a tool, as text: a command as it is, anything else as its arguments.
fn call_text(name: &str, arguments: &Value) -> String {
    match arguments.get("command").and_then(Value::as_str) {
        Some(command) => format!("$ {command}"),
        None => format!(
            "{name} {}",
            serde_json::to_string_pretty(arguments).unwrap_or_default()
        ),
    }
}

/// A long output is cut for the page; the core keeps it whole.
fn clip(text: &str) -> String {
    const MOST: usize = 20_000;
    if text.len() <= MOST {
        return text.to_owned();
    }
    let mut end = MOST;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… {} more bytes", &text[..end], text.len() - end)
}

fn counts(diff: &str) -> (usize, usize) {
    diff.lines().fold((0, 0), |(added, removed), line| {
        if line.starts_with('+') && !line.starts_with("+++") {
            (added + 1, removed)
        } else if line.starts_with('-') && !line.starts_with("---") {
            (added, removed + 1)
        } else {
            (added, removed)
        }
    })
}

/// A unified diff, a line each with its numbers in the old and the new file.
pub fn diff_view(diff: &str) -> impl IntoView + use<> {
    let (mut old, mut new) = (0u32, 0u32);
    let lines = diff
        .lines()
        .filter(|line| !line.starts_with("+++") && !line.starts_with("---") && !line.starts_with("diff ") && !line.starts_with("index "))
        .map(|line| {
            let number = |at: u32| if at == 0 { String::new() } else { at.to_string() };
            if line.starts_with("@@") {
                // `@@ -a,b +c,d @@`: where the lines that follow are in each file.
                let mut parts = line.split_whitespace().skip(1);
                let start = |part: Option<&str>| {
                    part.and_then(|part| part[1..].split(',').next()?.parse::<u32>().ok())
                        .unwrap_or(1)
                };
                old = start(parts.next());
                new = start(parts.next());
                return view! { <div class="dl hunk"><span class="dn"></span><span class="dn"></span><span class="dt">{line.to_owned()}</span></div> }.into_any();
            }
            let (class, left, right) = match line.chars().next() {
                Some('+') => {
                    new += 1;
                    ("dl add", String::new(), number(new - 1))
                }
                Some('-') => {
                    old += 1;
                    ("dl del", number(old - 1), String::new())
                }
                _ => {
                    old += 1;
                    new += 1;
                    ("dl", number(old - 1), number(new - 1))
                }
            };
            view! { <div class=class><span class="dn">{left}</span><span class="dn">{right}</span><span class="dt">{line.to_owned()}</span></div> }.into_any()
        })
        .collect_view();
    view! { <div class="diff">{lines}</div> }
}
