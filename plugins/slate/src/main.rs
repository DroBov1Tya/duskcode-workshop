//! Slate: a desktop interface for Dusk Code, as a plugin. This program opens and owns the
//! window (the system's web view), serves the page from inside itself and carries the
//! page's requests to the core over stdin and stdout; the desktop app starts it in place
//! of its own window. Nothing but the protocol's lines is ever written to stdout.

#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod store;
#[cfg(target_os = "macos")]
mod wire;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Slate runs on macOS only for now");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(error) = window::run() {
        // The app shows its own window and says this line.
        eprintln!("{error:#}");
        std::process::exit(2);
    }
}

#[cfg(target_os = "macos")]
mod window {
    use std::collections::BTreeMap;

    use anyhow::Result;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use serde::Deserialize;
    use serde_json::{Value, json};
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        platform::macos::WindowBuilderExtMacOS,
        window::{Fullscreen, WindowBuilder},
    };
    use wry::{NewWindowResponse, WebViewBuilder};

    use crate::{
        menu, page,
        store::Store,
        wire::{self, Asker, Heard, Wire},
    };

    /// A picture goes to the core as numbers, about four bytes each: 6 MiB of it fit here.
    const MAX_MESSAGE: usize = 40 * 1024 * 1024;

    /// What the page sends: who asks, and for what.
    #[derive(Deserialize)]
    pub struct Call {
        key: String,
        /// Each loaded document has its own numbers, so an answer to the page before a
        /// reload is not taken by the one after.
        document: String,
        id: u64,
        ask: Ask,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Ask {
        /// A request to the core, answered by its response.
        Request(Value),
        /// A host line, for what the sandbox keeps from this program.
        Host(Value),
        /// The core's last status and what the window kept.
        Start,
        Keep(BTreeMap<String, Value>),
        PickFolder,
        DragWindow,
        Log(String),
    }

    pub enum Happened {
        Call(Box<Call>),
        Menu(String),
        /// A line from the core.
        Line(String),
        /// Stdin ended: the app is gone or let this program go.
        End,
        OpenLink(String),
    }

    pub fn run() -> Result<()> {
        // The hello comes first: the app waits five seconds for it.
        let mut lines = wire::hello()?;
        let mut wire = Wire::default();
        let mut store = Store::open();

        let event_loop = EventLoopBuilder::<Happened>::with_user_event().build();
        let window = WindowBuilder::new()
            .with_title("Slate")
            .with_inner_size(LogicalSize::new(1180, 780))
            .with_min_inner_size(LogicalSize::new(640, 420))
            .with_title_hidden(true)
            .with_titlebar_transparent(true)
            .with_fullsize_content_view(true)
            .build(&event_loop)?;
        let _menus = menu::install(event_loop.create_proxy())?;

        // Known to the top document alone, so nothing else can speak for the page.
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret)
            .map_err(|error| anyhow::anyhow!("cannot make the window's key: {error}"))?;
        let key = URL_SAFE_NO_PAD.encode(secret);
        let calls = event_loop.create_proxy();
        let links = event_loop.create_proxy();
        let (served_key, heard_key) = (key.clone(), key);
        let webview = WebViewBuilder::new()
            // Nothing of the page is kept by the web view; what it keeps is in `store`.
            .with_incognito(true)
            .with_custom_protocol(page::SCHEME.to_owned(), move |_, request| {
                page::serve(&served_key, &request)
            })
            .with_url(page::ROOT)
            .with_ipc_handler(move |message| {
                let uri = message.uri();
                if uri.scheme_str() != Some(page::SCHEME)
                    || uri.host() != Some(page::HOST)
                    || uri.path() != "/"
                    || message.body().len() > MAX_MESSAGE
                {
                    return;
                }
                if let Ok(call) = serde_json::from_str::<Call>(message.body())
                    && call.key == heard_key
                {
                    let _ = calls.send_event(Happened::Call(Box::new(call)));
                }
            })
            // The page never leaves its own document; a link opens in the user's browser.
            .with_navigation_handler(|url| url == page::ROOT)
            .with_new_window_req_handler(move |url, _| {
                let _ = links.send_event(Happened::OpenLink(url));
                NewWindowResponse::Deny
            })
            .build(&window)?;
        window.set_focus();

        let reader = event_loop.create_proxy();
        std::thread::spawn(move || {
            while let Some(line) = wire::next_line(&mut lines) {
                if reader.send_event(Happened::Line(line)).is_err() {
                    return;
                }
            }
            let _ = reader.send_event(Happened::End);
        });

        event_loop.run(move |event, _, flow| {
            *flow = ControlFlow::Wait;
            let delivery = match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                }
                | Event::UserEvent(Happened::End) => {
                    *flow = ControlFlow::Exit;
                    return;
                }
                Event::UserEvent(Happened::OpenLink(url)) => {
                    wire.open_link(&url);
                    return;
                }
                Event::UserEvent(Happened::Line(line)) => match wire.hear(line) {
                    Heard::Frame(frame) => frame,
                    Heard::Answer { asker, result } => answer(&asker, result),
                    Heard::Leave => {
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Heard::Closed(reason) => {
                        eprintln!("the app closed the stream: {reason}");
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Heard::Nothing => return,
                },
                Event::UserEvent(Happened::Menu(id)) => match id.as_str() {
                    "quit" => {
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    "reload" => {
                        let _ = webview.reload();
                        return;
                    }
                    "minimize" => {
                        window.set_minimized(true);
                        return;
                    }
                    "fullscreen" => {
                        let fullscreen = window
                            .fullscreen()
                            .is_none()
                            .then(|| Fullscreen::Borderless(window.current_monitor()));
                        window.set_fullscreen(fullscreen);
                        return;
                    }
                    _ => json!({ "menu": id }).to_string(),
                },
                Event::UserEvent(Happened::Call(call)) => {
                    let Call {
                        document, id, ask, ..
                    } = *call;
                    let asker = Asker { document, id };
                    let result = match ask {
                        // Answered when the core's line comes back.
                        Ask::Request(request) => {
                            wire.request(asker, &request);
                            return;
                        }
                        Ask::Host(call) => match wire.host(asker.clone(), call) {
                            Ok(()) => return,
                            Err(error) => json!({ "error": error }),
                        },
                        Ask::Start => json!({ "ok": {
                            "status": wire.status,
                            "kept": store.values(),
                        } }),
                        Ask::Keep(changes) => match store.save(changes) {
                            Ok(()) => json!({ "ok": null }),
                            Err(error) => json!({ "error": error.to_string() }),
                        },
                        Ask::PickFolder => json!({
                            "ok": rfd::FileDialog::new().set_parent(&window).pick_folder(),
                        }),
                        Ask::DragWindow => {
                            let _ = window.drag_window();
                            return;
                        }
                        Ask::Log(text) => {
                            // Into the app's debug log, where a user can find it.
                            eprintln!("page: {}", text.chars().take(400).collect::<String>());
                            return;
                        }
                    };
                    answer(&asker, result)
                }
                _ => return,
            };
            let _ = webview.evaluate_script(&page::deliver(&delivery));
        });
    }

    fn answer(asker: &Asker, result: Value) -> String {
        json!({ "document": asker.document, "id": asker.id, "result": result }).to_string()
    }
}
