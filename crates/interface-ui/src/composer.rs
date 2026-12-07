//! The message box's parts, which each interface lays out in its own way: the text,
//! pictures to send with it, send and stop, and what the chat answers with: its approval
//! mode, model and reasoning effort.

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::{
    data::{EFFORTS, MODES, effort_title, mode_title},
    host,
    icons::icon,
    state::{self, App, app},
};

/// The core takes a picture of at most this many bytes from a client.
const MAX_PICTURE: f64 = 6.0 * 1024.0 * 1024.0;

/// A picture to send: its name, its bytes, and an address to draw it from.
#[derive(Clone)]
struct Picture {
    name: String,
    bytes: Vec<u8>,
    shown: String,
}

fn input() -> Option<web_sys::HtmlTextAreaElement> {
    document().get_element_by_id("input")?.dyn_into().ok()
}

/// The box is as tall as its text, up to a limit the style sets.
fn fit() {
    if let Some(input) = input() {
        let style = web_sys::HtmlElement::style(&input);
        let _ = style.set_property("height", "auto");
        let _ = style.set_property("height", &format!("{}px", input.scroll_height()));
    }
}

async fn take(app: App, pictures: RwSignal<Vec<Picture>>, files: web_sys::FileList) {
    for at in 0..files.length() {
        let Some(file) = files.get(at) else {
            continue;
        };
        let kind = file.type_();
        if kind != "image/png" && kind != "image/jpeg" {
            app.notice
                .set(Some("Only PNG and JPEG pictures can be sent.".to_owned()));
            continue;
        }
        if file.size() > MAX_PICTURE {
            app.notice
                .set(Some("A picture can be 6 MB at most.".to_owned()));
            continue;
        }
        let Ok(buffer) = JsFuture::from(file.array_buffer()).await else {
            continue;
        };
        let name = match file.name() {
            name if name.is_empty() || name == "image.png" => {
                format!("pasted-{}.png", js_sys::Date::now() as u64)
            }
            name => name,
        };
        pictures.update(|pictures| {
            pictures.push(Picture {
                name,
                bytes: js_sys::Uint8Array::new(&buffer).to_vec(),
                shown: web_sys::Url::create_object_url_with_blob(&file).unwrap_or_default(),
            })
        });
    }
}

/// What is being written: the text and the pictures that go with it.
#[derive(Clone, Copy)]
pub struct Draft {
    text: RwSignal<String>,
    pictures: RwSignal<Vec<Picture>>,
    sending: RwSignal<bool>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            text: RwSignal::new(String::new()),
            pictures: RwSignal::new(Vec::new()),
            sending: RwSignal::new(false),
        }
    }
}

impl Draft {
    fn can_send(self) -> bool {
        !self.sending.get()
            && (!self.text.with(|text| text.trim().is_empty())
                || !self.pictures.with(Vec::is_empty))
    }

    fn submit(self, app: App) {
        let Self {
            text,
            pictures,
            sending,
        } = self;
        let written = text.get_untracked();
        let attached = pictures.get_untracked();
        if sending.get_untracked() || (written.trim().is_empty() && attached.is_empty()) {
            return;
        }
        sending.set(true);
        text.set(String::new());
        pictures.set(Vec::new());
        request_animation_frame(fit);
        spawn_local(async move {
            let sent = attached
                .iter()
                .map(|picture| (picture.name.clone(), picture.bytes.clone()))
                .collect();
            if state::send(app, written.clone(), sent).await {
                for picture in &attached {
                    let _ = web_sys::Url::revoke_object_url(&picture.shown);
                }
            } else {
                // Nothing was sent: the user gets the message back to send again.
                text.set(written);
                pictures.set(attached);
                request_animation_frame(fit);
            }
            sending.set(false);
        });
    }
}

/// The pictures that go with the message, each with a way to take it off.
#[component]
pub fn Attached(draft: Draft) -> impl IntoView {
    let pictures = draft.pictures;
    move || {
        let attached = pictures.get();
        (!attached.is_empty()).then(|| {
            view! {
                <div class="attached">
                    {attached.into_iter().enumerate().map(|(at, picture)| view! {
                        <div class="thumb">
                            <img src=picture.shown alt=picture.name/>
                            <button title="Remove" on:click=move |_| pictures.update(|pictures| {
                                if at < pictures.len() {
                                    pictures.remove(at);
                                }
                            })>{icon("close")}</button>
                        </div>
                    }).collect_view()}
                </div>
            }
        })
    }
}

/// Where the message is written; Enter sends it, Shift-Enter starts a line. `new` is
/// the hint on the empty page, `follow` in a thread.
#[component]
pub fn Input(draft: Draft, new: &'static str, follow: &'static str) -> impl IntoView {
    let app = app();
    let Draft { text, pictures, .. } = draft;
    let pasted = move |event: web_sys::ClipboardEvent| {
        let files = event
            .clipboard_data()
            .and_then(|data| data.files())
            .filter(|files| files.length() > 0);
        if let Some(files) = files {
            event.prevent_default();
            spawn_local(take(app, pictures, files));
        }
    };
    view! {
        <textarea
            id="input"
            rows="1"
            placeholder=move || if app.open.with(Option::is_some) { follow } else { new }
            prop:value=move || text.get()
            on:input=move |event| {
                text.set(event_target_value(&event));
                fit();
            }
            on:keydown=move |event| {
                if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                    event.prevent_default();
                    draft.submit(app);
                } else if event.key() == "Escape" {
                    app.menu.set("");
                }
            }
            on:paste=pasted
        ></textarea>
    }
}

/// The "+" that adds PNG and JPEG pictures to the message.
#[component]
pub fn AddPicture(draft: Draft) -> impl IntoView {
    let app = app();
    let picked = move |event: web_sys::Event| {
        let Some(picker) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        if let Some(files) = picker.files() {
            spawn_local(async move {
                take(app, draft.pictures, files).await;
                picker.set_value("");
            });
        }
    };
    view! {
        <input type="file" id="pictures" class="hidden" accept="image/png,image/jpeg" multiple on:change=picked/>
        <button class="ghost round" title="Add pictures" on:click=move |_| {
            if let Some(picker) = document().get_element_by_id("pictures").and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok()) {
                picker.click();
            }
        }>{icon("plus")}</button>
    }
}

/// Send, or stop the turn at work while nothing new is written.
#[component]
pub fn SendStop(draft: Draft) -> impl IntoView {
    let app = app();
    move || {
        if app.busy() && !draft.can_send() {
            view! { <button class="go stop" title="Stop" on:click=move |_| state::stop(app)>{icon("stop")}</button> }.into_any()
        } else {
            view! { <button class="go" title="Send" disabled=move || !draft.can_send() on:click=move |_| draft.submit(app)>{icon("send")}</button> }.into_any()
        }
    }
}

/// Under an open menu: a click anywhere else closes it.
#[component]
pub fn Shade() -> impl IntoView {
    let app = app();
    move || {
        (!app.menu.get().is_empty())
            .then(|| view! { <div class="shade" on:click=move |_| app.menu.set("")></div> })
    }
}

/// A chip of the message box with the menu it opens above itself.
fn pick(
    app: App,
    name: &'static str,
    label: impl Fn() -> String + Send + 'static,
    menu: impl Fn() -> AnyView + Send + 'static,
) -> impl IntoView {
    view! {
        <div class=format!("pick {name}")>
            <button class="chip" class:on=move || app.menu.get() == name on:click=move |_| {
                app.menu.update(|open| *open = if *open == name { "" } else { name });
            }>
                <span>{label}</span>
            </button>
            {move || (app.menu.get() == name).then(&menu)}
        </div>
    }
}

fn item(title: String, about: String, chosen: bool, choose: impl Fn() + 'static) -> AnyView {
    view! {
        <button class="item" on:click=move |_| choose()>
            <span class="item-text">
                <span>{title}</span>
                {(!about.is_empty()).then(|| view! { <small>{about}</small> })}
            </span>
            {chosen.then(|| icon("check"))}
        </button>
    }
    .into_any()
}

/// The thread's approval mode.
#[component]
pub fn ModePick(#[prop(optional)] right: bool) -> impl IntoView {
    let app = app();
    let current = move || {
        app.mode
            .get()
            .unwrap_or_else(|| app.status.with(|status| status.approvals.clone()))
    };
    let choose = move |mode: &'static str| {
        app.menu.set("");
        let Some(id) = app.open.get_untracked() else {
            // A new chat starts in it.
            return app.mode.set(Some(mode.to_owned()));
        };
        spawn_local(async move {
            let set = json!({ "Thread": { "SetApprovals": { "thread_id": id, "policy": mode } } });
            match host::request(set).await {
                Ok(_) => app.mode.set(Some(mode.to_owned())),
                Err(error) => app.fail(error),
            }
        });
    };
    pick(
        app,
        "mode",
        move || mode_title(&current()).to_owned(),
        move || {
            let now = current();
            view! {
                <div class="menu wide" class:right=right>
                    <div class="menu-title">"Permissions"</div>
                    {MODES.iter().map(|(mode, title, about)| {
                        item((*title).to_owned(), (*about).to_owned(), now == *mode, move || choose(mode))
                    }).collect_view()}
                </div>
            }
            .into_any()
        },
    )
}

/// How hard the model thinks.
#[component]
pub fn EffortPick(#[prop(optional)] right: bool) -> impl IntoView {
    let app = app();
    // A chat that told its model also told its effort; before that the default shows.
    let current = move || {
        if app.model.with(Option::is_some) {
            app.effort.get()
        } else {
            app.status.with(|status| status.effort.clone())
        }
        .unwrap_or_else(|| "default".to_owned())
    };
    let choose = move |level: &'static str| {
        app.menu.set("");
        let id = app.open.get_untracked();
        spawn_local(async move {
            let set = json!({ "Command": { "Effort": { "level": level, "thread_id": id } } });
            match host::request_for(set, "Answer").await {
                Ok(answer) => {
                    if id.is_some() {
                        app.effort
                            .set(answer["Effort"]["current"].as_str().map(str::to_owned));
                    }
                }
                Err(error) => app.fail(error),
            }
        });
    };
    pick(
        app,
        "effort",
        move || effort_title(&current()),
        move || {
            let now = current();
            view! {
            <div class="menu" class:right=right>
                <div class="menu-title">"Reasoning effort"</div>
                {EFFORTS.iter().map(|level| {
                    item(effort_title(level), String::new(), now == *level, move || choose(level))
                }).collect_view()}
            </div>
        }
        .into_any()
        },
    )
}

/// The model the thread talks to, from the providers that are on.
#[component]
pub fn ModelPick() -> impl IntoView {
    let app = app();
    // Each provider with its models; none until the menu first opens.
    let providers = RwSignal::new(None::<Vec<(String, Result<Vec<String>, String>)>>);
    let filter = RwSignal::new(String::new());
    let current = move || {
        app.model
            .get()
            .or_else(|| app.status.with(|status| status.model.clone()))
    };
    let label = move || match current() {
        Some(model) => model
            .split_once('/')
            .map_or(model.clone(), |(_, name)| name.to_owned()),
        None => "No model".to_owned(),
    };
    Effect::new(move |_| {
        if app.menu.get() != "model" {
            return;
        }
        filter.set(String::new());
        let id = app.open.get_untracked();
        spawn_local(async move {
            let list = json!({ "Command": { "Model": { "name": null, "thread_id": id } } });
            match host::request_for(list, "Answer").await {
                Ok(answer) => providers.set(Some(listed(&answer["Providers"]["providers"]))),
                Err(error) => providers.set(Some(vec![("Models".to_owned(), Err(error))])),
            }
        });
    });
    let choose = move |model: String| {
        app.menu.set("");
        let id = app.open.get_untracked();
        spawn_local(async move {
            let set = json!({ "Command": { "Model": { "name": model, "thread_id": id } } });
            match host::request_for(set, "Answer").await {
                Ok(answer) => {
                    if id.is_some() {
                        app.model
                            .set(answer["ModelSwitched"]["name"].as_str().map(str::to_owned));
                    }
                }
                Err(error) => app.fail(error),
            }
        });
    };
    pick(app, "model", label, move || {
        view! {
            <div class="menu wide right">
                <input
                    class="menu-filter"
                    placeholder="Find a model"
                    autofocus
                    prop:value=move || filter.get()
                    on:input=move |event| filter.set(event_target_value(&event))
                />
                <div class="menu-scroll">
                    {move || {
                        let wanted = filter.get().to_lowercase();
                        let now = current();
                        match providers.get() {
                            None => view! { <div class="none">"Asking the providers"</div> }.into_any(),
                            Some(providers) => providers.into_iter().map(|(provider, models)| view! {
                                <div class="menu-title">{provider.clone()}</div>
                                {match models {
                                    Err(error) => view! { <div class="none">{error}</div> }.into_any(),
                                    Ok(models) => models.into_iter()
                                        .filter(|model| model.to_lowercase().contains(&wanted))
                                        .map(|model| {
                                            let full = format!("{provider}/{model}");
                                            let chosen = now.as_deref() == Some(full.as_str());
                                            item(model, String::new(), chosen, move || choose(full.clone()))
                                        })
                                        .collect_view()
                                        .into_any(),
                                }}
                            }).collect_view().into_any(),
                        }
                    }}
                </div>
            </div>
        }
        .into_any()
    })
}

/// The providers that are on, each with the models it lists or why it lists none.
fn listed(providers: &Value) -> Vec<(String, Result<Vec<String>, String>)> {
    providers
        .as_array()
        .map(|providers| {
            providers
                .iter()
                .filter(|provider| provider["enabled"] != false)
                .map(|provider| {
                    let hidden: Vec<&str> = provider["hidden"]
                        .as_array()
                        .map(|hidden| hidden.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    let models = match provider["models"]["Ok"].as_array() {
                        Some(models) => Ok(models
                            .iter()
                            .filter_map(|model| model["id"].as_str())
                            .filter(|id| !hidden.contains(id))
                            .map(str::to_owned)
                            .collect()),
                        None => Err(provider["models"]["Err"]
                            .as_str()
                            .unwrap_or("No models")
                            .to_owned()),
                    };
                    (
                        provider["name"].as_str().unwrap_or_default().to_owned(),
                        models,
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}
