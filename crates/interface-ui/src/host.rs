//! The page's way out: messages to the interface's program, which answers itself or
//! passes them to the core. The program's lines come back through `window.__duskDeliver`.

use std::{cell::RefCell, collections::HashMap};

use futures_channel::oneshot;
use js_sys::{Function, Reflect};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

type Waiting = oneshot::Sender<Result<Value, String>>;

thread_local! {
    static PENDING: RefCell<HashMap<u64, Waiting>> = RefCell::new(HashMap::new());
    static NEXT: RefCell<u64> = const { RefCell::new(0) };
    /// This document's own name: an answer to the page before a reload is not ours.
    static DOCUMENT: String = web_sys::window()
        .and_then(|window| window.crypto().ok())
        .map(|crypto| crypto.random_uuid())
        .unwrap_or_default();
    static KEY: String = meta("interface-key");
}

/// A value the program wrote into the document it served.
pub fn meta(name: &str) -> String {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| {
            document
                .query_selector(&format!("meta[name=\"{name}\"]"))
                .ok()
                .flatten()
        })
        .and_then(|node| node.get_attribute("content"))
        .unwrap_or_default()
}

fn post(id: u64, ask: Value) -> Result<(), String> {
    let message = json!({
        "key": KEY.with(String::clone),
        "document": DOCUMENT.with(String::clone),
        "id": id,
        "ask": ask,
    })
    .to_string();
    let window = web_sys::window().ok_or("no window")?;
    let ipc = Reflect::get(&window, &"ipc".into()).map_err(|_| "no way to the program")?;
    let send: Function = Reflect::get(&ipc, &"postMessage".into())
        .ok()
        .and_then(|value| value.dyn_into().ok())
        .ok_or("no way to the program")?;
    send.call1(&ipc, &JsValue::from_str(&message))
        .map(|_| ())
        .map_err(|_| "the program did not take the message".to_owned())
}

/// Asks the program and waits for its answer.
pub async fn ask(ask: Value) -> Result<Value, String> {
    let id = NEXT.with(|next| {
        *next.borrow_mut() += 1;
        *next.borrow()
    });
    let (sender, receiver) = oneshot::channel();
    PENDING.with(|pending| pending.borrow_mut().insert(id, sender));
    if let Err(error) = post(id, ask) {
        PENDING.with(|pending| pending.borrow_mut().remove(&id));
        return Err(error);
    }
    receiver
        .await
        .unwrap_or_else(|_| Err("the window is closing".to_owned()))
}

/// Tells the program something nobody waits for.
pub fn tell(ask: Value) {
    let _ = post(0, ask);
}

/// A request to the core; its `Error` answer is the error here.
pub async fn request(request: Value) -> Result<Value, String> {
    let response = ask(json!({ "request": request })).await?;
    match response.get("Error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None => Ok(response),
    }
}

/// A request whose answer is `{name: value}`: gives the value.
pub async fn request_for(request: Value, name: &str) -> Result<Value, String> {
    let mut response = self::request(request).await?;
    match response.get_mut(name) {
        Some(value) => Ok(value.take()),
        None => Err(format!("Dusk Code answered something else than {name}")),
    }
}

/// A host line: what the sandbox keeps from the program, done by the app.
pub async fn host(call: Value) -> Result<Value, String> {
    ask(json!({ "host": call })).await
}

pub fn log(text: &str) {
    tell(json!({ "log": text }));
}

/// Takes the program's lines: answers go to who asked, frames and menu choices to `frames`.
pub fn install(frames: impl Fn(Value) + 'static) {
    let deliver = Closure::<dyn Fn(String)>::new(move |text: String| {
        let Ok(mut message) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let Some(document) = message.get("document").and_then(Value::as_str) else {
            frames(message);
            return;
        };
        if DOCUMENT.with(|ours| ours != document) {
            return;
        }
        let id = message
            .get("id")
            .and_then(Value::as_u64)
            .unwrap_or_default();
        let Some(waiting) = PENDING.with(|pending| pending.borrow_mut().remove(&id)) else {
            return;
        };
        let result = &mut message["result"];
        let _ = waiting.send(match result.get("error").and_then(Value::as_str) {
            Some(error) => Err(error.to_owned()),
            None => Ok(result["ok"].take()),
        });
    });
    if let Some(window) = web_sys::window() {
        let _ = Reflect::set(&window, &"__duskDeliver".into(), deliver.as_ref());
    }
    // It lives as long as the page.
    deliver.forget();
}
