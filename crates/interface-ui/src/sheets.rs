//! What covers the window: the settings, the plugins, every change of the open thread,
//! the outputs, and an output opened to be read.

use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

use crate::{
    conversation::{counts, diff_view},
    data::{Output, ago, base, mode_title},
    host,
    icons::icon,
    motion::Appear,
    state::{self, App, Preview, Sheet, app},
};

/// The sheets of an interface called `title`, whose About shows `notices`.
#[component]
pub fn Sheets(title: &'static str, notices: &'static str) -> impl IntoView {
    let app = app();
    // The sheet last shown, which stays drawn while it goes away.
    let shown = RwSignal::new(Sheet::None);
    Effect::new(move |_| {
        let sheet = app.sheet.get();
        if covers(sheet) {
            shown.set(sheet);
        }
    });
    let preview = RwSignal::new(None);
    Effect::new(move |_| {
        if let Some(opened) = app.preview.get() {
            preview.set(Some(opened));
        }
    });
    view! {
        <Appear when=Signal::derive(move || covers(app.sheet.get())) motion="sheet">
        {move || {
            let sheet = shown.get();
            let (name, body) = match sheet {
                Sheet::None | Sheet::Plugins => return None,
                Sheet::Settings => ("Settings", settings(app, title, notices).into_any()),
                Sheet::Changes => ("Changes", changes(app).into_any()),
                Sheet::Outputs => ("Outputs", outputs(app).into_any()),
            };
            Some(view! {
                <div class="veil" on:click=move |_| app.sheet.set(Sheet::None)>
                    <div class="sheet" class:wide=sheet == Sheet::Changes on:click=|event| event.stop_propagation()>
                        <header class="sheet-head">
                            <h2>{name}</h2>
                            <button class="ghost" title="Close" on:click=move |_| app.sheet.set(Sheet::None)>{icon("close")}</button>
                        </header>
                        {body}
                    </div>
                </div>
            })
        }}
        </Appear>
        <Appear when=Signal::derive(move || app.preview.with(Option::is_some)) motion="sheet">
        {move || preview.get().map(|(name, preview)| view! {
            <div class="veil" on:click=move |_| app.preview.set(None)>
                <div class="sheet wide" on:click=|event| event.stop_propagation()>
                    <header class="sheet-head">
                        <h2>{name}</h2>
                        <button class="ghost" title="Close" on:click=move |_| app.preview.set(None)>{icon("close")}</button>
                    </header>
                    {match preview {
                        Preview::Text(text) => view! { <pre class="preview">{text}</pre> }.into_any(),
                        Preview::Picture(shown) => view! { <img class="preview" src=shown/> }.into_any(),
                    }}
                </div>
            </div>
        })}
        </Appear>
    }
}

/// Whether a sheet covers the window; the plugins are a page of their own.
fn covers(sheet: Sheet) -> bool {
    !matches!(sheet, Sheet::None | Sheet::Plugins)
}

/// Back to the window Dusk Code comes with: this program exits and the app opens it.
pub fn use_native(app: App) {
    spawn_local(async move {
        if let Err(error) = host::host(json!({ "op": "use", "interface": "native" })).await {
            app.fail(format!("The native window could not be opened: {error}"));
        }
    });
}

fn settings(app: App, title: &'static str, notices: &'static str) -> impl IntoView {
    let shown = RwSignal::new(false);
    let look = move |name: &'static str, label: &'static str| {
        view! {
            <button
                class="choice"
                class:on=move || app.look.with(|look| look == name)
                on:click=move |_| {
                    app.look.set(name.to_owned());
                    app.keep("look", json!(name));
                }
            >
                {label}
            </button>
        }
    };
    let status = app.status.get_untracked();
    view! {
        <section>
            <h3>"Appearance"</h3>
            <div class="setting">
                <span>"Look"</span>
                <div class="choices">
                    {look("system", "System")}{look("light", "Light")}{look("dark", "Dark")}
                </div>
            </div>
        </section>
        <section>
            <h3>"New threads start with"</h3>
            <div class="setting">
                <span>"Model"</span>
                <span class="value">{status.model.unwrap_or_else(|| "None chosen".to_owned())}</span>
            </div>
            <div class="setting">
                <span>"Reasoning effort"</span>
                <span class="value">{status.effort.unwrap_or_else(|| "default".to_owned())}</span>
            </div>
            <div class="setting">
                <span>"Permissions"</span>
                <span class="value">{mode_title(&status.approvals)}</span>
            </div>
            <p class="hint">
                "Choose these under the message box with no thread open. Everything else is in the native window's settings."
            </p>
        </section>
        <section>
            <h3>"Interface"</h3>
            <div class="setting">
                <span>"Go back to the window Dusk Code comes with"</span>
                <button class="plain" on:click=move |_| use_native(app)>"Use the native interface"</button>
            </div>
        </section>
        <section>
            <h3>"About"</h3>
            <div class="setting">
                <span>{format!("{title} {}", host::meta("interface-version"))}</span>
                <button class="plain" on:click=move |_| shown.update(|shown| *shown = !*shown)>
                    "Third-party notices"
                </button>
            </div>
            {move || shown.get().then(|| view! { <pre class="notices">{notices}</pre> })}
        </section>
    }
}

fn changes(app: App) -> impl IntoView {
    let changes = app.changes.get_untracked();
    view! {
        <section class="changes">
            {changes.is_empty().then(|| view! { <p class="hint">"This thread changed no files."</p> })}
            {changes.into_iter().map(|change| {
                let (added, removed) = change.diff.as_deref().map(counts).unwrap_or_default();
                view! {
                    <details class="change">
                        <summary>
                            {icon("file")}
                            <span class="change-path">{change.path}</span>
                            <span class="change-kind">{change.kind}</span>
                            <span class="count add">{format!("+{added}")}</span>
                            <span class="count del">{format!("-{removed}")}</span>
                        </summary>
                        {match change.diff {
                            Some(diff) => diff_view(&diff).into_any(),
                            None => view! { <div class="none">"No text to show for this change."</div> }.into_any(),
                        }}
                    </details>
                }
            }).collect_view()}
        </section>
    }
}

fn outputs(app: App) -> impl IntoView {
    let listed = RwSignal::new(None::<Vec<Output>>);
    spawn_local(async move {
        match host::request_for(json!({ "Project": "Outputs" }), "Outputs").await {
            Ok(outputs) => listed.set(Some(serde_json::from_value(outputs).unwrap_or_default())),
            Err(error) => {
                listed.set(Some(Vec::new()));
                app.fail(error);
            }
        }
    });
    view! {
        <section class="outputs">
            {move || match listed.get() {
                None => view! { <p class="hint">"Reading the outputs"</p> }.into_any(),
                Some(outputs) if outputs.is_empty() => view! { <p class="hint">"No outputs yet."</p> }.into_any(),
                Some(outputs) => outputs.into_iter().map(|output| output_row(app, output)).collect_view().into_any(),
            }}
        </section>
    }
}

/// An output in a list: a click opens it to be read.
pub fn output_row(app: App, output: Output) -> impl IntoView {
    let name = base(&output.path).to_owned();
    let glyph = if output.kind == "Image" {
        "box"
    } else {
        "file"
    };
    let (at, path) = (output.modified, output.path.clone());
    view! {
        <button class="output-row" title=path on:click=move |_| state::read_output(app, output.clone())>
            {icon(glyph)}
            <span class="output-name">{name}</span>
            <span class="output-time">{move || ago(at, app.now.get())}</span>
        </button>
    }
}
