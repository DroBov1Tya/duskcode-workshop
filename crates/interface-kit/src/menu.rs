//! The application's menus. Edit is here so that copy and paste work in the web view;
//! the others name what the page does and reach it as `{"menu": id}`.

use std::sync::Arc;

use anyhow::Result;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem as System, Submenu};
use tao::event_loop::EventLoopProxy;

use crate::window::Happened;

pub fn install(title: &str, proxy: EventLoopProxy<Happened>) -> Result<Menu> {
    let bar = Menu::new();
    let item = |id: &str, title: &str, keys: &str| -> Result<MenuItem> {
        let keys = if keys.is_empty() {
            None
        } else {
            Some(keys.parse()?)
        };
        Ok(MenuItem::with_id(id, title, true, keys))
    };

    let app = Submenu::new(title, true);
    app.append_items(&[
        &item("settings", "Settings…", "CmdOrCtrl+,")?,
        &System::separator(),
        &System::hide(Some(&format!("Hide {title}"))),
        &System::hide_others(None),
        &System::show_all(None),
        &System::separator(),
        &item("quit", &format!("Quit {title}"), "CmdOrCtrl+Q")?,
    ])?;
    let file = Submenu::new("File", true);
    file.append_items(&[
        &item("new", "New Thread", "CmdOrCtrl+N")?,
        &item("project", "Add Project…", "CmdOrCtrl+O")?,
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
        &item("sidebar", "Toggle Sidebar", "CmdOrCtrl+B")?,
        &System::separator(),
        &item("reload", "Reload", "CmdOrCtrl+R")?,
        &item("fullscreen", "Toggle Full Screen", "")?,
    ])?;
    let windows = Submenu::new("Window", true);
    windows.append_items(&[
        &item("minimize", "Minimize", "CmdOrCtrl+M")?,
        &item("quit", "Close", "CmdOrCtrl+W")?,
    ])?;

    bar.append_items(&[&app, &file, &edit, &view, &windows])?;
    bar.init_for_nsapp();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = proxy.send_event(Happened::Menu(event.id.0));
    })));
    Ok(bar)
}
