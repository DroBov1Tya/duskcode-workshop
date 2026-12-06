//! Compact: a desktop interface for Dusk Code, as a plugin. This program opens and owns
//! the window (the system's web view), serves the page from inside itself and carries the
//! page's requests to the core over stdin and stdout; the desktop app starts it in place of
//! its own window. Nothing but the protocol's lines is ever written to stdout.

#[cfg(target_os = "macos")]
mod core;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod state;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Compact runs on macOS only for now");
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
use window::WindowMessage;

#[cfg(target_os = "macos")]
mod window {
    use std::{
        collections::BTreeMap,
        time::{Duration, Instant},
    };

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
        core::{self, Asker, Line, Wire},
        menu, page, state,
    };

    /// A request with pictures is at most 32 MiB on the wire; base64 and its frame fit here.
    const MAX_MESSAGE: usize = 40 * 1024 * 1024;
    /// How long the page has to hand over its last drafts when the window closes.
    const LAST_WORDS: Duration = Duration::from_millis(300);

    #[derive(Deserialize)]
    pub struct Message {
        key: String,
        // Each document has its own namespace for in-flight promises, including after reload.
        document: String,
        id: u64,
        command: Command,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    enum Command {
        Request(Value),
        Host(Value),
        SaveState(state::Patch),
        SetShortcuts(BTreeMap<String, String>),
        Log(String),
        Start,
        Ready,
        PickFolder,
        DragWindow,
        Attention,
        Focus,
    }

    pub enum WindowMessage {
        Command(Box<Message>),
        Menu(String),
        /// A line from the core.
        Line(String),
        /// Stdin ended: the app is gone or let this program go.
        End,
        OpenLink(String),
    }

    pub fn run() -> Result<()> {
        // The hello comes first: the app waits five seconds for it.
        let mut lines = core::hello()?;
        let mut wire = Wire::default();
        let mut store = state::Store::open();

        let event_loop = EventLoopBuilder::<WindowMessage>::with_user_event().build();
        let window = WindowBuilder::new()
            .with_title("Duskcode")
            .with_inner_size(LogicalSize::new(1320, 860))
            .with_title_hidden(true)
            .with_titlebar_transparent(true)
            .with_fullsize_content_view(true)
            .build(&event_loop)?;
        let menus = menu::Menus::install(event_loop.create_proxy())?;
        dock_icon();

        // A capability for the top document alone, so no frame can speak for the page.
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret)
            .map_err(|error| anyhow::anyhow!("cannot make the window's key: {error}"))?;
        let key = URL_SAFE_NO_PAD.encode(secret);
        let ipc = event_loop.create_proxy();
        let links = event_loop.create_proxy();
        let page_key = key.clone();
        let webview = WebViewBuilder::new()
            // Nothing of the page is kept by the web view; what it keeps is in `state`.
            .with_incognito(true)
            .with_initialization_script(page::bridge(&key))
            .with_custom_protocol(page::SCHEME.to_owned(), |_, request| page::serve(&request))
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
                if let Ok(call) = serde_json::from_str::<Message>(message.body())
                    && call.key == page_key
                {
                    let _ = ipc.send_event(WindowMessage::Command(Box::new(call)));
                }
            })
            .with_navigation_handler(|url| {
                // The page itself, with the conversation it shows after the #.
                if url
                    .strip_prefix(page::ROOT)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
                    || url.starts_with("blob:dusk://app/")
                    || matches!(url.as_str(), "about:blank" | "about:srcdoc")
                {
                    return true;
                }
                // A frame may show the user's development server on this machine.
                url.parse::<wry::http::Uri>().is_ok_and(|uri| {
                    matches!(uri.scheme_str(), Some("http" | "https"))
                        && uri.host() == Some("localhost")
                })
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = links.send_event(WindowMessage::OpenLink(url));
                NewWindowResponse::Deny
            })
            .build(&window)?;
        window.set_focus();

        let reader = event_loop.create_proxy();
        std::thread::spawn(move || {
            while let Some(line) = core::read(&mut lines) {
                if reader.send_event(WindowMessage::Line(line)).is_err() {
                    return;
                }
            }
            let _ = reader.send_event(WindowMessage::End);
        });

        let mut leaving: Option<Instant> = None;
        event_loop.run(move |event, _, flow| {
            if let Some(at) = leaving {
                if Instant::now() >= at {
                    *flow = ControlFlow::Exit;
                    return;
                }
                *flow = ControlFlow::WaitUntil(at);
            } else {
                *flow = ControlFlow::Wait;
            }
            // The page saves its drafts a moment after a keystroke: ask for them now.
            let mut leave = || {
                let _ = webview
                    .evaluate_script("window.saveDrafts?.();window.compactStorage?.flush(true)");
                let at = Instant::now() + LAST_WORDS;
                leaving = Some(at);
                at
            };
            let delivery = match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    *flow = ControlFlow::WaitUntil(leave());
                    return;
                }
                Event::UserEvent(WindowMessage::End) => {
                    *flow = ControlFlow::Exit;
                    return;
                }
                Event::UserEvent(WindowMessage::OpenLink(url)) => {
                    wire.open_link(&url);
                    return;
                }
                Event::UserEvent(WindowMessage::Line(line)) => match wire.hear(line) {
                    Line::Frame(frame) => frame,
                    Line::Answer { asker, result } => answer(&asker, result),
                    Line::Leave => {
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Line::Closed(reason) => {
                        eprintln!("the app closed the stream: {reason}");
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Line::Nothing => return,
                },
                Event::UserEvent(WindowMessage::Menu(id)) => match id.as_str() {
                    "quit" | "quit_window" => {
                        *flow = ControlFlow::WaitUntil(leave());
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
                    "folder" => {
                        let Some(path) = rfd::FileDialog::new().set_parent(&window).pick_folder()
                        else {
                            return;
                        };
                        json!({ "menu": "folder", "value": path }).to_string()
                    }
                    "switcher" => json!({ "menu": "find" }).to_string(),
                    "files" | "git" | "terminal" | "tasks" | "health" => {
                        json!({ "menu": "workbench", "value": id }).to_string()
                    }
                    "help" => json!({ "menu": "workbench", "value": "health" }).to_string(),
                    _ => json!({ "menu": id }).to_string(),
                },
                Event::UserEvent(WindowMessage::Command(call)) => {
                    let Message {
                        document,
                        id,
                        command,
                        ..
                    } = *call;
                    let asker = Asker { document, id };
                    let failed = |error: anyhow::Error| json!({ "Error": error.to_string() });
                    let result = match command {
                        // Answered when the core's line comes back.
                        Command::Request(request) => {
                            wire.request(asker, request);
                            return;
                        }
                        Command::Host(call) => match wire.host(asker.clone(), call) {
                            Ok(()) => return,
                            Err(error) => json!({ "Error": error }),
                        },
                        Command::Start => json!({
                            "status": wire.status.as_deref()
                                .and_then(|status| serde_json::from_str::<Value>(status).ok()),
                            "state": store.values(),
                        }),
                        Command::Ready => {
                            eprintln!("the page is up");
                            Value::Null
                        }
                        Command::SaveState(patch) => match store.patch(patch) {
                            Ok(()) => Value::Null,
                            Err(error) => failed(error),
                        },
                        Command::SetShortcuts(keys) => match menus.shortcuts(keys) {
                            Ok(()) => Value::Null,
                            Err(error) => failed(error),
                        },
                        Command::Log(text) => {
                            eprintln!("page: {text}");
                            return;
                        }
                        Command::PickFolder => {
                            json!(rfd::FileDialog::new().set_parent(&window).pick_folder())
                        }
                        Command::DragWindow => {
                            let _ = window.drag_window();
                            Value::Null
                        }
                        // The Dock badge is the app's, which hears the same turns.
                        Command::Attention => Value::Null,
                        Command::Focus => {
                            window.set_focus();
                            Value::Null
                        }
                    };
                    answer(&asker, result)
                }
                _ => return,
            };
            let _ = webview.evaluate_script(&page::deliver(&delivery));
        });
    }

    /// The program is not an app bundle, so the Dock would show a blank icon for it.
    fn dock_icon() {
        use objc2::{AllocAnyThread, MainThreadMarker};
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::NSData;

        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let data = NSData::with_bytes(include_bytes!("../web/apple-touch-icon.png"));
        if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
            // SAFETY: on the main thread, with an image that lives past the call.
            unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&image)) };
        }
    }

    fn answer(asker: &Asker, result: Value) -> String {
        json!({ "document": asker.document, "id": asker.id, "result": result }).to_string()
    }
}
