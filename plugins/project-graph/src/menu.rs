//! The application's menus. Edit is here so that copy and paste work in the web view;
//! the others are the window's own.

use std::sync::Arc;

use anyhow::Result;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem as System, Submenu};
use tao::event_loop::EventLoopProxy;

use crate::window::Happened;

pub fn install(proxy: EventLoopProxy<Happened>) -> Result<Menu> {
    let bar = Menu::new();
    let item = |id: &str, title: &str, keys: &str| -> Result<MenuItem> {
        let keys = if keys.is_empty() {
            None
        } else {
            Some(keys.parse()?)
        };
        Ok(MenuItem::with_id(id, title, true, keys))
    };

    let app = Submenu::new("Project Graph", true);
    app.append_items(&[
        &System::hide(Some("Hide Project Graph")),
        &System::hide_others(None),
        &System::show_all(None),
        &System::separator(),
        &item("quit", "Quit Project Graph", "CmdOrCtrl+Q")?,
    ])?;
    let edit = Submenu::new("Edit", true);
    edit.append_items(&[
        &System::undo(None),
        &System::redo(None),
        &System::separator(),
        &System::cut(None),
        &System::copy(None),
        &System::paste(None),
        &System::select_all(None),
    ])?;
    let view = Submenu::new("View", true);
    view.append_items(&[
        &item("refresh", "Read the Graph Again", "CmdOrCtrl+R")?,
        &item("fit", "Fit to Window", "CmdOrCtrl+0")?,
        &System::separator(),
        &item("fullscreen", "Toggle Full Screen", "")?,
    ])?;
    let windows = Submenu::new("Window", true);
    windows.append_items(&[
        &item("minimize", "Minimize", "CmdOrCtrl+M")?,
        &item("quit", "Close", "CmdOrCtrl+W")?,
    ])?;

    bar.append_items(&[&app, &edit, &view, &windows])?;
    bar.init_for_nsapp();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = proxy.send_event(Happened::Menu(event.id.0));
    })));
    Ok(bar)
}
