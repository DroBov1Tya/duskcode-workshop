//! PentaCore: what the PentaCore connector's memory holds, in a window of its own, as a
//! plugin. The desktop app starts this program when its button is pressed, with the
//! project's folder as the one argument. It opens and owns the window (the system's web
//! view), serves the page from inside itself, carries the page's requests to the core over
//! stdin and stdout, and reads or clears the memory itself (`memory`). Nothing but the
//! protocol's lines is ever written to stdout.

#[cfg(target_os = "macos")]
mod memory;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod wire;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("PentaCore runs on macOS only for now");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(error) = window::run() {
        // The app says this line in a notice.
        eprintln!("{error:#}");
        std::process::exit(2);
    }
}

#[cfg(target_os = "macos")]
mod window {
    use anyhow::Result;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use serde::Deserialize;
    use serde_json::{Value, json};
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::{Fullscreen, WindowBuilder},
    };
    use wry::{NewWindowResponse, WebViewBuilder};

    use crate::{
        memory, menu, page,
        wire::{self, Asker, Heard, Wire},
    };

    /// A request of the page is a few hundred bytes.
    const MAX_MESSAGE: usize = 64 * 1024;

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
        /// The folder of the project the button was pressed in.
        Start,
        /// What the memory holds, read by the connector's program at `binary`.
        Stats { binary: String, project: String },
        /// Deletes the memory's database files.
        Clear,
    }

    pub enum Happened {
        Call(Box<Call>),
        Menu(String),
        /// A line from the core.
        Line(String),
        /// Stdin ended: the app is gone or let this program go.
        End,
        OpenLink(String),
        /// The answer of work done away from the window's thread.
        Done(Asker, Value),
    }

    pub fn run() -> Result<()> {
        // The hello comes first: the app waits five seconds for it.
        let mut lines = wire::hello()?;
        let mut wire = Wire::default();
        // Empty when the button was pressed with no project open.
        let project = std::env::args().nth(1).unwrap_or_default();

        let event_loop = EventLoopBuilder::<Happened>::with_user_event().build();
        let window = WindowBuilder::new()
            .with_title("PentaCore")
            .with_inner_size(LogicalSize::new(880, 720))
            .with_min_inner_size(LogicalSize::new(560, 420))
            .build(&event_loop)?;
        let _menus = menu::install(event_loop.create_proxy())?;

        // Known to the top document alone, so nothing else can speak for the page.
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret)
            .map_err(|error| anyhow::anyhow!("cannot make the window's key: {error}"))?;
        let key = URL_SAFE_NO_PAD.encode(secret);
        let calls = event_loop.create_proxy();
        let links = event_loop.create_proxy();
        let workers = event_loop.create_proxy();
        let (served_key, heard_key) = (key.clone(), key);
        let webview = WebViewBuilder::new()
            // Nothing of the page is kept by the web view.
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
                Event::UserEvent(Happened::Done(asker, result)) => answer(&asker, result),
                Event::UserEvent(Happened::OpenLink(url)) => {
                    wire.open_link(&url);
                    return;
                }
                Event::UserEvent(Happened::Line(line)) => match wire.hear(line) {
                    Heard::Frame(frame) => frame,
                    Heard::Answer { asker, result } => answer(&asker, result),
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
                    // The page's own: refresh.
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
                        Ask::Start => json!({ "ok": { "project": project } }),
                        // Reading runs a program and copying the database takes a moment,
                        // so both go to a thread of their own and answer when done.
                        Ask::Stats { binary, project } => {
                            let workers = workers.clone();
                            std::thread::spawn(move || {
                                let result = outcome(memory::stats(&binary, &project));
                                let _ = workers.send_event(Happened::Done(asker, result));
                            });
                            return;
                        }
                        Ask::Clear => {
                            let workers = workers.clone();
                            std::thread::spawn(move || {
                                let result = outcome(memory::clear());
                                let _ = workers.send_event(Happened::Done(asker, result));
                            });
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

    /// What the page is answered: the value, or the error in one line.
    fn outcome(result: Result<Value>) -> Value {
        match result {
            Ok(value) => json!({ "ok": value }),
            Err(error) => json!({ "error": format!("{error:#}") }),
        }
    }

    fn answer(asker: &Asker, result: Value) -> String {
        json!({ "document": asker.document, "id": asker.id, "result": result }).to_string()
    }
}
