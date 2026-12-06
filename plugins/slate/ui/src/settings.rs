//! The settings: the look, the way back to the native window, and what Slate is made of.

use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

use crate::{data::mode_title, host, icons::icon, state::app};

const NOTICES: &str = include_str!("../../licenses/Third-party-notices.txt");

#[component]
pub fn Settings() -> impl IntoView {
    let app = app();
    let notices = RwSignal::new(false);
    let look = move |name: &'static str, title: &'static str| {
        view! {
            <button
                class="choice"
                class:on=move || app.look.with(|look| look == name)
                on:click=move |_| {
                    app.look.set(name.to_owned());
                    app.keep("look", json!(name));
                }
            >
                {title}
            </button>
        }
    };
    let native = move |_| {
        spawn_local(async move {
            if let Err(error) = host::host(json!({ "op": "use", "interface": "native" })).await {
                app.fail(format!("The native window could not be opened: {error}"));
            }
        });
    };
    move || {
        app.settings.get().then(|| {
            let status = app.status.get();
            view! {
                <div class="veil" on:click=move |_| app.settings.set(false)>
                    <div class="sheet" on:click=|event| event.stop_propagation()>
                        <header class="sheet-head">
                            <h2>"Settings"</h2>
                            <button class="ghost" on:click=move |_| app.settings.set(false)>{icon("close")}</button>
                        </header>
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
                                <button class="plain" on:click=native>"Use the native interface"</button>
                            </div>
                        </section>
                        <section>
                            <h3>"About"</h3>
                            <div class="setting">
                                <span>{format!("Slate {}", host::meta("slate-version"))}</span>
                                <button class="plain" on:click=move |_| notices.update(|shown| *shown = !*shown)>
                                    "Third-party notices"
                                </button>
                            </div>
                            {move || notices.get().then(|| view! { <pre class="notices">{NOTICES}</pre> })}
                        </section>
                    </div>
                </div>
            }
        })
    }
}
