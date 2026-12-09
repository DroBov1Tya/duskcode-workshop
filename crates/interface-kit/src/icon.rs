//! The app's icon. The program is a bare binary, not an app bundle, so macOS would show a
//! blank executable's icon in the Dock and the app switcher; it gets Dusk Code's own icon
//! at start instead, the picture the desktop app's bundle and Dock use
//! (`projects/clients/desktop/assets/icon-mac.png` in Dusk Code).

use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::NSData;

static ICON: &[u8] = include_bytes!("../assets/duskcode.png");

/// Gives the program Dusk Code's icon in the Dock and the app switcher. Call it on the
/// main thread once the application exists (after the event loop is built).
pub fn set_app_icon() {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(ICON);
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        // SAFETY: on the main thread, with an image that lives past the call.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&image)) };
    }
}
