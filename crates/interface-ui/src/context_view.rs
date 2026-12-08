//! The details of how full the open chat's context is, drawn alike by every interface:
//! the percent and tokens used, the bar of what fills it, the tokens over the window when
//! it is overfull, the auto-compact point and what each kind of content takes.

use crate::{context::Context, data::tokens, state::app};
use leptos::prelude::*;

/// The colours of the context's parts, in the order they are listed.
pub const HUES: [&str; 6] = ["blue", "orange", "green", "gold", "grey", "dim"];

/// What the open chat's context is made of; a line of shimmer while it is being read.
#[component]
pub fn ContextDetails() -> impl IntoView {
    let app = app();
    move || {
        let Some(context) = app.context.get() else {
            return view! { <div class="context-line"><span class="placeholder-line"></span></div> }
                .into_any();
        };
        let compact = app.status.with(|status| status.auto_compact_at);
        details(&context, compact).into_any()
    }
}

/// The details of `context` as they are drawn.
pub fn details(context: &Context, compact: Option<u64>) -> impl IntoView + use<> {
    let gauge = context.gauge(compact);
    let counts: Vec<u64> = context.categories.iter().map(|(_, count)| *count).collect();
    let widths = gauge.widths(&counts);
    let parts: Vec<(String, u64, &'static str, f64)> = context
        .categories
        .iter()
        .enumerate()
        .map(|(at, (name, count))| {
            (
                name.clone(),
                *count,
                HUES[at.min(HUES.len() - 1)],
                gauge.share(*count),
            )
        })
        .collect();
    view! {
        <div class="context-head">
            <span>{format!("{}% used", gauge.percent)}</span>
            <span class="context-note">{format!("{} / {}", tokens(gauge.total), tokens(gauge.limit))}</span>
        </div>
        <div class="context-bar">
            {parts.iter().zip(widths).filter(|((_, count, _, _), _)| *count > 0).map(|((name, _, hue, _), width)| view! {
                <span class=format!("hue-{hue}") title=name.clone() style:width=format!("{width:.2}%")></span>
            }).collect_view()}
        </div>
        {(gauge.over > 0).then(|| view! {
            <div class="context-line over">
                <span>{format!("{} over the limit", tokens(gauge.over))}</span>
            </div>
        })}
        <div class="context-line">
            <span>"Auto-compact at"</span>
            <span class="context-note">{match gauge.compact {
                Some((percent, count)) => format!("{percent}% ({})", tokens(count)),
                None => "Off".to_owned(),
            }}</span>
        </div>
        {parts.into_iter().map(|(name, count, hue, share)| {
            let mut title = name;
            if let Some(first) = title.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            view! {
                <div class="context-line part">
                    <span class=format!("swatch hue-{hue}")></span>
                    <span class="context-name">{title}</span>
                    <span class="context-note">{tokens(count)}</span>
                    <span class="context-share">{format!("{share:.1}%")}</span>
                </div>
            }
        }).collect_view()}
        <div class="context-line part free">
            <span class="swatch hue-none"></span>
            <span class="context-name">"Free space"</span>
            <span class="context-note">{tokens(gauge.free)}</span>
            <span class="context-share">{format!("{:.1}%", gauge.share(gauge.free))}</span>
        </div>
    }
}
