//! The drawing: the scene as SVG in one group that is moved and scaled as a whole, so a
//! line stays on its cells whatever the zoom. A drag or two fingers move it, a pinch or
//! a wheel with ⌘ scales it about the pointer, a click picks a cell.
//!
//! A large scene is written only around what is in sight (three times the window each
//! way), and written again when the view leaves that part; far out, the second lines and
//! then every word are left to the cell's tooltip (`far`, `farther` in the stylesheet).

use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

use crate::{
    app::{self, App, Mode},
    draw::{self, Look},
    scene::{self, Scene, Target},
};

const SMALLEST: f64 = 0.04;
const LARGEST: f64 = 2.5;
/// A scene of more cells than this is written around what is in sight only.
const CULL_FROM: usize = 160;
/// Below these scales the second lines, then every word, are not drawn.
const FAR: f64 = 0.5;
const FARTHER: f64 = 0.22;

/// The part of the scene in sight: left, top, right, bottom.
fn sight(pan: (f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let (_, _, width, height) = frame()?;
    let (x, y, scale) = pan;
    let (left, top) = (-x / scale, -y / scale);
    Some((left, top, left + width / scale, top + height / scale))
}

fn holds(outer: (f64, f64, f64, f64), inner: (f64, f64, f64, f64)) -> bool {
    outer.0 <= inner.0 && outer.1 <= inner.1 && outer.2 >= inner.2 && outer.3 >= inner.3
}

/// Where the drawing's frame is in the window, and its size.
fn frame() -> Option<(f64, f64, f64, f64)> {
    let frame = document().query_selector("svg.canvas").ok()??;
    let rect = frame.get_bounding_client_rect();
    Some((rect.left(), rect.top(), rect.width(), rect.height()))
}

/// Scales the drawing by `by` about a point of the frame, its middle when none is given.
pub fn zoom(app: App, by: f64, about: Option<(f64, f64)>) {
    let Some((_, _, width, height)) = frame() else {
        return;
    };
    let (px, py) = about.unwrap_or((width / 2.0, height / 2.0));
    app.pan.update(|(x, y, scale)| {
        let next = (*scale * by).clamp(SMALLEST, LARGEST);
        *x = px - (px - *x) * next / *scale;
        *y = py - (py - *y) * next / *scale;
        *scale = next;
    });
}

fn fit(app: App, scene: &Scene) {
    let Some((_, _, width, height)) = frame() else {
        return;
    };
    if scene.width <= 0.0 || scene.height <= 0.0 {
        return app.pan.set((24.0, 24.0, 1.0));
    }
    let scale = ((width - 48.0) / scene.width)
        .min((height - 48.0) / scene.height)
        .clamp(SMALLEST, 1.0);
    let x = (width - scene.width * scale) / 2.0;
    let y = (height - scene.height * scale) / 2.0;
    app.pan.set((x, y, scale));
}

/// The cell under a click.
fn hit(event: &ev::MouseEvent) -> Option<usize> {
    let target = event.target()?.dyn_into::<web_sys::Element>().ok()?;
    let cell = target.closest("[data-id]").ok()??;
    cell.get_attribute("data-id")?.parse().ok()
}

pub fn view(app: App) -> impl IntoView {
    let scene = Memo::new(move |_| match app.mode.get() {
        Mode::Files => app.overview.with(|overview| match overview {
            Some(overview) => {
                let within = app.within.get();
                let (missing, grouped) = (app.missing.get(), app.grouped.get());
                app.open.with(|open| {
                    let how = scene::Files {
                        missing,
                        grouped,
                        open: Some(open),
                        within: (!within.is_empty()).then_some(within.as_str()),
                    };
                    app.edges.with(|edges| scene::files(overview, edges, &how))
                })
            }
            None => Scene::default(),
        }),
        Mode::Symbols => app
            .detail
            .with(|detail| detail.as_ref().map(scene::symbols).unwrap_or_default()),
    });
    // The part of the scene written, for a large one.
    let region = RwSignal::new(None::<(f64, f64, f64, f64)>);
    Effect::new(move |_| {
        let pan = app.pan.get();
        let large = scene.with(|scene| scene.cells.len() > CULL_FROM);
        let wanted = match sight(pan) {
            Some(seen) if large => {
                let now = region.get_untracked();
                // Kept while it holds what is in sight and is not far larger (zoomed in).
                let (w, h) = (seen.2 - seen.0, seen.3 - seen.1);
                if now.is_some_and(|now| holds(now, seen) && now.2 - now.0 <= w * 4.0) {
                    return;
                }
                Some((seen.0 - w, seen.1 - h, seen.2 + w, seen.3 + h))
            }
            _ => None,
        };
        if region.get_untracked() != wanted {
            region.set(wanted);
        }
    });
    let drawn = Memo::new(move |_| {
        let query = app.query.get();
        let only_stale = app.only_stale.get();
        let kind = if app.mode.get() == Mode::Symbols {
            app.kind.get()
        } else {
            String::new()
        };
        let within = region.get();
        scene.with(|scene| {
            app.picked.with(|picked| {
                draw::svg(
                    scene,
                    &Look {
                        picked: picked.as_ref(),
                        query: &query,
                        only_stale,
                        kind: &kind,
                        within,
                    },
                )
            })
        })
    });
    Effect::new(move |_| {
        app.fit.get();
        scene.with_untracked(|scene| fit(app, scene));
    });

    // Where a drag began: the pointer, and the drawing then.
    let drag = RwSignal::new(None::<(f64, f64, f64, f64)>);
    let dragged = RwSignal::new(false);
    let target = move |event: &ev::MouseEvent| -> Option<Target> {
        let at = hit(event)?;
        scene.with_untracked(|scene| scene.cells.get(at).map(|cell| cell.target.clone()))
    };

    let empty = move || {
        if app.project.with(Option::is_none) {
            return None;
        }
        let nothing = scene.with(|scene| scene.cells.is_empty());
        let text = match app.mode.get() {
            _ if !nothing => return None,
            _ if app.loading.get() && app.overview.with(Option::is_none) => "Reading the graph…",
            Mode::Files => {
                "Nothing is recorded about this project yet. “Describe project” reads its \
                 files and builds the graph in the background."
            }
            Mode::Symbols => "Pick a file in Files to see what is inside it.",
        };
        Some(view! { <div class="empty">{text}</div> })
    };
    let chooser = move || {
        if app.project.with(Option::is_some) {
            return None;
        }
        if app.loading.get() {
            return Some(view! { <div class="empty">"Asking Dusk Code…"</div> }.into_any());
        }
        let projects = app.projects.get();
        Some(
            view! {
                <div class="empty chooser">
                    <p>{if projects.is_empty() {
                        "Dusk Code has no saved project yet. Add one in the app, then press the button again."
                    } else {
                        "Which project's graph?"
                    }}</p>
                    {projects.into_iter().map(|project| {
                        let (name, folder) = (project.name.clone(), project.dir.clone());
                        view! {
                            <button class="choice" on:click=move |_| app::open(app, project.clone())>
                                <b>{name}</b><span>{folder}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            }
            .into_any(),
        )
    };

    view! {
        <main class="stage">
            <svg
                class="canvas"
                class:dragging=move || dragged.get() && drag.with(Option::is_some)
                class:far=move || app.pan.with(|pan| pan.2 < FAR)
                class:farther=move || app.pan.with(|pan| pan.2 < FARTHER)
                on:mousedown=move |event| {
                    let (x, y, _) = app.pan.get_untracked();
                    drag.set(Some((f64::from(event.client_x()), f64::from(event.client_y()), x, y)));
                    dragged.set(false);
                }
                on:mousemove=move |event| {
                    let Some((from_x, from_y, x, y)) = drag.get_untracked() else {
                        return;
                    };
                    let (by_x, by_y) = (
                        f64::from(event.client_x()) - from_x,
                        f64::from(event.client_y()) - from_y,
                    );
                    if !dragged.get_untracked() && by_x.abs() + by_y.abs() < 4.0 {
                        return;
                    }
                    dragged.set(true);
                    app.pan.update(|pan| {
                        pan.0 = x + by_x;
                        pan.1 = y + by_y;
                    });
                }
                on:mouseup=move |_| drag.set(None)
                on:mouseleave=move |_| drag.set(None)
                on:click=move |event| {
                    // The end of a drag is not a click.
                    if dragged.get_untracked() {
                        return;
                    }
                    match target(&event) {
                        Some(target) => app::go(app, target),
                        None => app.picked.set(None),
                    }
                }
                on:dblclick=move |event| {
                    if app.mode.get_untracked() == Mode::Files
                        && let Some(target) = target(&event)
                        && !matches!(target, Target::Unresolved(_))
                    {
                        app::inside(app, target);
                    }
                }
                on:wheel=move |event| {
                    event.prevent_default();
                    if event.ctrl_key() || event.meta_key() {
                        let about = frame().map(|(left, top, _, _)| {
                            (f64::from(event.client_x()) - left, f64::from(event.client_y()) - top)
                        });
                        zoom(app, (-event.delta_y() * 0.01).exp(), about);
                    } else {
                        app.pan.update(|pan| {
                            pan.0 -= event.delta_x();
                            pan.1 -= event.delta_y();
                        });
                    }
                }
            >
                <g
                    transform=move || {
                        let (x, y, scale) = app.pan.get();
                        format!("translate({x:.2} {y:.2}) scale({scale:.4})")
                    }
                    inner_html=move || drawn.get()
                ></g>
            </svg>
            {empty}
            {chooser}
            <div class="legend">
                <span><i class="arrow"></i>"uses → used"</span>
                <span><i class="count">"3"</i>"edges on one line"</span>
                <span><i class="mark stale"></i>"stale"</span>
                <span><i class="mark bare"></i>"no summary"</span>
                <span><i class="mark unresolved"></i>"not in the graph"</span>
                <span class="hint">"Drag to move · pinch or ⌘ scroll to zoom · double-click a folder to open it, a file to look inside"</span>
            </div>
        </main>
    }
}
