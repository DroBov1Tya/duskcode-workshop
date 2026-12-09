//! The program side of an interface plugin: it opens and owns the window (the system's
//! web view), serves the page from inside itself and carries the page's requests to the
//! core over stdin and stdout, as "Interfaces" in Dusk Code's `docs/plugins.md` says.
//! A plugin's `main.rs` is one line, [`main!`]; what makes it its own is its page (`ui/`,
//! built by [`build::page`]) and its style sheet (`web/<name>.css`).

#[cfg(feature = "build")]
pub mod build;

#[cfg(all(feature = "icon", target_os = "macos"))]
mod icon;
#[cfg(all(feature = "window", target_os = "macos"))]
mod menu;
#[cfg(all(feature = "window", target_os = "macos"))]
mod page;
#[cfg(all(feature = "window", target_os = "macos"))]
mod store;
#[cfg(all(feature = "window", target_os = "macos"))]
mod window;
#[cfg(all(feature = "window", target_os = "macos"))]
mod wire;

#[cfg(all(feature = "icon", target_os = "macos"))]
pub use icon::set_app_icon;
#[cfg(all(feature = "window", target_os = "macos"))]
pub use window::run;

/// What makes one interface its own.
pub struct Interface {
    /// The plugin's name: its name to the core and the file it keeps, such as `excode`.
    pub name: &'static str,
    /// The window's and the application menu's title, such as `ExCode`.
    pub title: &'static str,
    pub version: &'static str,
    /// Its own style sheet, served after the shared one.
    pub style: &'static [u8],
    /// The page's bindings and program, as [`build::page`] wrote them.
    pub bindings: &'static [u8],
    pub program: &'static [u8],
}

/// The program's `main`: the window on macOS, a refusal elsewhere. The page comes from
/// the build script's output folder and the style sheet from `web/<name>.css`.
#[macro_export]
macro_rules! main {
    ($name:literal, $title:literal) => {
        #[cfg(target_os = "macos")]
        fn main() {
            static INTERFACE: $crate::Interface = $crate::Interface {
                name: $name,
                title: $title,
                version: env!("CARGO_PKG_VERSION"),
                style: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/", $name, ".css")),
                bindings: include_bytes!(concat!(env!("OUT_DIR"), "/page/page.js")),
                program: include_bytes!(concat!(env!("OUT_DIR"), "/page/page_bg.wasm")),
            };
            $crate::run(&INTERFACE)
        }

        #[cfg(not(target_os = "macos"))]
        fn main() {
            eprintln!(concat!($title, " runs on macOS only for now"));
            std::process::exit(2);
        }
    };
}
