//! The marks at the conversation's left edge, by the list's wall: one short line for each
//! message of the user's, top to bottom, the ones on screen brighter. Pointing at them
//! swells the nearest and its neighbours, and a card beside it shows the start of that
//! message and of its answer; a click scrolls the conversation to the message.

use std::cell::Cell;

use interface_ui::{
    data::{RowKind, typed},
    markdown,
    state::app,
};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};

/// From one mark to the next.
const STEP: f64 = 20.0;
/// Above the first mark and under the last.
const PAD: f64 = 10.0;
/// The width of the mark pointed at and of its neighbours, nearest first.
const SWELL: [f64; 4] = [52.0, 40.0, 28.0, 20.0];
/// The width of every other mark.
const REST: f64 = 12.0;
/// The most marks drawn at once, however tall the window: a short rail reads at a glance.
const MOST: f64 = 24.0;
/// The conversation's scrolling view, as `interface_ui::conversation` draws it.
const SCROLL: &str = "scroll";
/// Each message of the user's with the work it started, in order.
const SEGMENTS: &str = ".column > .segment";

/// What is on screen: the view's height and, for each segment, whether any of it shows.
#[derive(Clone, Default, PartialEq)]
struct Seen {
    height: f64,
    shown: Vec<bool>,
}

thread_local! {
    static PENDING: Cell<bool> = const { Cell::new(false) };
}

fn sections(view: &web_sys::Element) -> Vec<web_sys::Element> {
    let Ok(list) = view.query_selector_all(SEGMENTS) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|at| list.item(at)?.dyn_into::<web_sys::Element>().ok())
        .collect()
}

fn measure() -> Option<Seen> {
    let view = document().get_element_by_id(SCROLL)?;
    let bounds = view.get_bounding_client_rect();
    let shown = sections(&view)
        .iter()
        .map(|section| {
            let rect = section.get_bounding_client_rect();
            rect.bottom() > bounds.top() && rect.top() < bounds.bottom()
        })
        .collect();
    Some(Seen {
        height: f64::from(view.client_height()),
        shown,
    })
}

/// Measures again at the next frame, once however often it is asked.
fn remeasure(seen: RwSignal<Seen>) {
    if PENDING.replace(true) {
        return;
    }
    request_animation_frame(move || {
        PENDING.set(false);
        if let Some(next) = measure()
            && seen.try_with_untracked(|seen| *seen != next) == Some(true)
        {
            seen.try_set(next);
        }
    });
}

/// Scrolls the conversation so that segment `at` starts at its top.
fn go_to(at: usize) {
    let Some(view) = document().get_element_by_id(SCROLL) else {
        return;
    };
    let Some(section) = sections(&view).into_iter().nth(at) else {
        return;
    };
    let by = section.get_bounding_client_rect().top() - view.get_bounding_client_rect().top();
    view.set_scroll_top((f64::from(view.scroll_top()) + by).max(0.0) as i32);
}

/// How far a mark is from the one pointed at, while one is.
fn near(mark: usize, pointed: Option<usize>) -> Option<usize> {
    pointed
        .map(|pointed| mark.abs_diff(pointed))
        .filter(|far| *far < SWELL.len())
}

/// What the card shows: the start of the message and of the answer to it.
#[derive(Clone, Default, PartialEq)]
struct Preview {
    asked: String,
    answer: String,
    /// Where the card's middle is, from the top of the conversation's view.
    middle: f64,
}

#[component]
pub fn Marks() -> impl IntoView {
    let app = app();
    let seen = RwSignal::new(Seen::default());
    // The segments that start with a message of the user's, by their place in the thread.
    let marks = Memo::new(move |_| {
        app.segments.with(|all| {
            all.iter()
                .enumerate()
                .filter(|(_, segment)| segment.user.is_some())
                .map(|(at, _)| at)
                .collect::<Vec<_>>()
        })
    });
    let pointed = RwSignal::new(None::<usize>);
    // While the pointer is on the marks they hold still, even if the thread scrolls.
    let held = RwSignal::new(None::<usize>);

    // Scrolls are seen as they reach the window; they do not bubble up to it.
    let scrolled = Closure::<dyn Fn()>::new(move || remeasure(seen));
    let _ = window().add_event_listener_with_callback_and_bool(
        "scroll",
        scrolled.as_ref().unchecked_ref(),
        true,
    );
    // The marks live as long as the page.
    scrolled.forget();
    let resized = window_event_listener(leptos::ev::resize, move |_| remeasure(seen));
    on_cleanup(move || resized.remove());
    Effect::new(move |_| {
        app.segments.track();
        app.open.track();
        app.sheet.track();
        app.sidebar.track();
        app.panel.track();
        app.tab_open.track();
        remeasure(seen);
    });

    let shown = move |mark: usize| {
        marks
            .with(|marks| marks.get(mark).copied())
            .and_then(|at| seen.with(|seen| seen.shown.get(at).copied()))
            .unwrap_or(false)
    };
    // How many marks are drawn, and the first: a window around what is on screen.
    let room = move || {
        seen.with(|seen| {
            ((seen.height - 2.0 * PAD - 2.0 * STEP) / STEP)
                .floor()
                .clamp(2.0, MOST)
        }) as usize
    };
    let first = move || {
        let (count, room) = (marks.with(Vec::len), room());
        if count <= room {
            return 0;
        }
        let latest = count - room;
        if let Some(first) = held.get() {
            return first.min(latest);
        }
        let on_screen: Vec<usize> = (0..count).filter(|mark| shown(*mark)).collect();
        let middle = match (on_screen.first(), on_screen.last()) {
            (Some(top), Some(bottom)) => (top + bottom) / 2,
            _ => count - 1,
        };
        middle.saturating_sub(room / 2).min(latest)
    };
    let drawn = move || {
        let first = first();
        let last = marks.with(Vec::len).min(first + room());
        (first..last).collect::<Vec<_>>()
    };
    let visible = move || marks.with(Vec::len) >= 2 && seen.with(|seen| seen.height > 4.0 * STEP);

    let point = move |event: web_sys::MouseEvent| {
        let Some(rail) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let into = f64::from(event.client_y()) - rail.get_bounding_client_rect().top() - PAD;
        let shown = drawn();
        let (Some(top), Some(bottom)) = (shown.first(), shown.last()) else {
            return;
        };
        let mark = (top + (into / STEP).floor().max(0.0) as usize).min(*bottom);
        if pointed.get_untracked() != Some(mark) {
            pointed.set(Some(mark));
        }
    };
    let wheel = move |event: web_sys::WheelEvent| {
        if let Some(view) = document().get_element_by_id(SCROLL) {
            view.set_scroll_top(view.scroll_top() + event.delta_y() as i32);
        }
    };

    // The card keeps what it last showed while it fades out.
    let preview = RwSignal::new(Preview::default());
    Effect::new(move |_| {
        let Some(mark) = pointed.get() else {
            return;
        };
        let Some(segment) = marks
            .with(|marks| marks.get(mark).copied())
            .and_then(|at| app.segments.with(|all| all.get(at).cloned()))
        else {
            return;
        };
        let asked = markdown::plain(&typed(segment.user.as_deref().unwrap_or_default()).0, 200);
        let answer = segment.rows.with(|rows| {
            rows.iter().rev().find_map(|row| match &row.kind {
                RowKind::Text(text) => Some(text.get()),
                _ => None,
            })
        });
        let answer = answer
            .map(|text| markdown::plain(&text, 420))
            .unwrap_or_default();
        let (height, count) = (seen.with_untracked(|seen| seen.height), drawn().len());
        let top = (height - (count as f64 * STEP + 2.0 * PAD)) / 2.0;
        let at = mark.saturating_sub(first()) as f64;
        let middle = (top + PAD + at * STEP + STEP / 2.0).clamp(64.0, (height - 64.0).max(64.0));
        preview.set(Preview {
            asked,
            answer,
            middle,
        });
    });

    move || {
        visible().then(|| {
            view! {
                <div class="marks" style:height=move || format!("{}px", seen.with(|seen| seen.height))>
                    <div
                        class="marks-rail"
                        class:pointing=move || pointed.with(Option::is_some)
                        on:mouseenter=move |_| held.set(Some(first()))
                        on:mousemove=point
                        on:mouseleave=move |_| {
                            pointed.set(None);
                            held.set(None);
                        }
                        on:wheel=wheel
                    >
                        <For each=drawn key=|mark| *mark let:mark>
                            <button
                                class="mark-row"
                                aria-label=format!("Go to message {}", mark + 1)
                                on:click=move |_| {
                                    if let Some(at) = marks.with_untracked(|marks| marks.get(mark).copied()) {
                                        go_to(at);
                                    }
                                }
                            >
                                <span
                                    class="mark"
                                    class:seen=move || shown(mark)
                                    data-near=move || near(mark, pointed.get()).map(|far| far.to_string())
                                    style:width=move || {
                                        let wide = near(mark, pointed.get()).map_or(REST, |far| SWELL[far]);
                                        format!("{wide}px")
                                    }
                                ></span>
                            </button>
                        </For>
                    </div>
                    <div
                        class="marks-card"
                        class:on=move || pointed.with(Option::is_some)
                        style:top=move || format!("{}px", preview.with(|preview| preview.middle))
                        aria-hidden="true"
                    >
                        <div class="marks-asked">{move || preview.with(|preview| preview.asked.clone())}</div>
                        {move || {
                            let answer = preview.with(|preview| preview.answer.clone());
                            (!answer.is_empty()).then(|| view! { <div class="marks-answer">{answer}</div> })
                        }}
                    </div>
                </div>
            }
        })
    }
}
