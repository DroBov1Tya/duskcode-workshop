//! The interface's own icons: a few strokes each on a 20 by 20 grid, drawn for Slate.

use leptos::prelude::*;

pub fn icon(name: &'static str) -> impl IntoView {
    let path = match name {
        "compose" => {
            "M10 4H5.5A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16h9a1.5 1.5 0 0 0 1.5-1.5V10M14.5 3.5l2 2L10 12l-2.6.6.6-2.6z"
        }
        "search" => "M9 15A6 6 0 1 0 9 3a6 6 0 0 0 0 12zM13.5 13.5 17 17",
        "folder" => {
            "M3 6.5A1.5 1.5 0 0 1 4.5 5h3l1.5 2h6.5A1.5 1.5 0 0 1 17 8.5v6a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5z"
        }
        "settings" => "M4 6h7M15 6h1M4 14h1M9 14h7M13 4v4M7 12v4",
        "plus" => "M10 4v12M4 10h12",
        "send" => "M10 16V4M5 9l5-5 5 5",
        "stop" => "M6.5 6.5h7v7h-7z",
        "right" => "M8 5l5 5-5 5",
        "down" => "M5 8l5 5 5-5",
        "side" => {
            "M3.5 5.5A1.5 1.5 0 0 1 5 4h10a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 15 16H5a1.5 1.5 0 0 1-1.5-1.5zM8 4v12"
        }
        "check" => "M4.5 10.5l3.5 3.5 7.5-8",
        "close" => "M5 5l10 10M15 5 5 15",
        "command" => "M4 6l4 4-4 4M10 14h6",
        "file" => {
            "M6 3h5l4 4v9.5a.5.5 0 0 1-.5.5h-8.5a.5.5 0 0 1-.5-.5v-13A.5.5 0 0 1 6 3zM11 3v4h4"
        }
        "shield" => "M10 3l6 2v4.5c0 3.5-2.5 6-6 7.5-3.5-1.5-6-4-6-7.5V5z",
        "effort" => "M4 14a6 6 0 1 1 12 0M10 14l3-4",
        "model" => "M10 3l6 3.5v7L10 17l-6-3.5v-7zM4 6.5l6 3.5 6-3.5M10 10v7",
        "chat" => {
            "M4 5.5A1.5 1.5 0 0 1 5.5 4h9A1.5 1.5 0 0 1 16 5.5v6a1.5 1.5 0 0 1-1.5 1.5H9l-3.5 3v-3A1.5 1.5 0 0 1 4 11.5z"
        }
        _ => "M10 10h.01",
    };
    view! {
        <svg class="icon" class:solid=name == "stop" viewBox="0 0 20 20" aria-hidden="true">
            <path d=path/>
        </svg>
    }
}
