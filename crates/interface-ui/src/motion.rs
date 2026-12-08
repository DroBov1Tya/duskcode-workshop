//! What moves: parts that come and go with a short animation instead of popping, and
//! columns the user drags wider or narrower by their edge. The timing is in `base.css`
//! (`--enter`, `--leave`), which also stills it all for those who ask for less motion.

use std::{cell::RefCell, rc::Rc, time::Duration};

use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen::{JsCast, closure::Closure};

use crate::state::app;

/// How long a part takes to go; `--leave` in `base.css` is the same.
const LEAVE: Duration = Duration::from_millis(150);

/// Shows its children while `when` holds, animating them in and, before they are
/// removed, out. `motion` names the animation: `pop` (menus, popovers), `fade` (veils),
/// `rise` (cards, toasts), `slide` (side panels) or `sheet`.
#[component]
pub fn Appear(
    #[prop(into)] when: Signal<bool>,
    motion: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let mounted = RwSignal::new(when.get_untracked());
    let leaving = RwSignal::new(false);
    Effect::new(move |_| {
        if when.get() {
            leaving.set(false);
            mounted.set(true);
        } else if mounted.get_untracked() {
            leaving.set(true);
            set_timeout(
                move || {
                    if !when.get_untracked() {
                        mounted.set(false);
                        leaving.set(false);
                    }
                },
                LEAVE,
            );
        }
    });
    move || {
        mounted.get().then(|| {
            view! {
                <div class="appear" data-motion=motion class:leaving=move || leaving.get()>
                    {children()}
                </div>
            }
        })
    }
}

/// The width a column is drawn at: the one it was dragged to, else its style sheet's.
pub fn width(name: &'static str) -> impl Fn() -> Option<String> + Copy + Send + Sync {
    let app = app();
    move || {
        app.widths
            .with(|widths| widths.get(name).map(|width| format!("{width}px")))
    }
}

type Listeners = Rc<RefCell<Vec<(&'static str, Closure<dyn Fn(web_sys::MouseEvent)>)>>>;

/// The handle on a column's edge. Dragging it sets the column's width between `min` and
/// `max`, kept between runs under `name`; a double click gives the column its own width
/// back. `left` puts it on the column's left edge, for a column at the window's right.
#[component]
pub fn Resizer(
    name: &'static str,
    min: f64,
    max: f64,
    #[prop(optional)] left: bool,
) -> impl IntoView {
    let app = app();
    let listeners: Listeners = Rc::new(RefCell::new(Vec::new()));
    let start = move |event: web_sys::MouseEvent| {
        if event.button() != 0 {
            return;
        }
        event.prevent_default();
        let Some(column) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .and_then(|handle| handle.parent_element())
        else {
            return;
        };
        let (from, wide) = (
            f64::from(event.client_x()),
            column.get_bounding_client_rect().width(),
        );
        if let Some(body) = document().body() {
            let _ = body.class_list().add_1("resizing");
        }
        let moved =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
                let by = f64::from(event.client_x()) - from;
                let next = (if left { wide - by } else { wide + by })
                    .clamp(min, max)
                    .round();
                app.widths.update(|widths| {
                    widths.insert(name.to_owned(), next);
                });
            });
        let held = listeners.clone();
        let ended = Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |_: web_sys::MouseEvent| {
            if let Some(body) = document().body() {
                let _ = body.class_list().remove_1("resizing");
            }
            app.keep("widths", json!(app.widths.get_untracked()));
            // The listeners go after this call; dropping them inside it is not allowed.
            let held = held.clone();
            set_timeout(move || stop(&held), Duration::ZERO);
        });
        let window = window();
        for (kind, listener) in [("mousemove", moved), ("mouseup", ended)] {
            let _ =
                window.add_event_listener_with_callback(kind, listener.as_ref().unchecked_ref());
            listeners.borrow_mut().push((kind, listener));
        }
    };
    let reset = move |_| {
        app.widths.update(|widths| {
            widths.remove(name);
        });
        app.keep("widths", json!(app.widths.get_untracked()));
    };
    view! {
        <div class="resizer" class:left=left title="Drag to resize; double-click to reset"
            on:mousedown=start on:dblclick=reset></div>
    }
}

fn stop(listeners: &Listeners) {
    let window = window();
    for (kind, listener) in listeners.borrow_mut().drain(..) {
        let _ = window.remove_event_listener_with_callback(kind, listener.as_ref().unchecked_ref());
    }
}
