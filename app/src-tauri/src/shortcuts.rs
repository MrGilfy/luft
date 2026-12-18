//! The app's own keys in Play, caught natively on the window.
//!
//! While a play WebView has the keyboard focus, key presses never reach our UI WebView, and the
//! page must not be read or touched (rule 2). So the few keys of the play screen are caught on
//! the window before any WebView sees them, and only combinations no site uses for typing:
//! Ctrl+Shift+F (sidebar), F11 (full screen) and, only while in full screen, Esc (leaves it, as
//! in browsers). On any other screen nothing is taken. Nothing in the page is read.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Window};

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shortcut {
    ToggleSidebar,
    ToggleFullscreen,
    LeaveFullscreen,
}

pub fn emit(app: &AppHandle, shortcut: Shortcut) {
    if let Err(err) = app.emit("shortcut", shortcut) {
        eprintln!("[shortcuts] could not notify the UI: {err}");
    }
}

#[cfg(target_os = "linux")]
pub fn install(app: AppHandle, window: &Window) -> tauri::Result<()> {
    use gtk::{gdk, glib, prelude::*};
    use gdk::keys::constants as key;

    let gtk_window = window.gtk_window()?;
    let keys_app = app.clone();
    // Runs before the focused widget (a WebView) gets the key: the window's own handler is
    // what hands keys on to the focus widget.
    gtk_window.connect_key_press_event(move |_, event| {
        let (in_play, in_fullscreen) = crate::play::keys();
        if !in_play {
            return glib::Propagation::Proceed;
        }
        // Only the modifiers that make a combination (not Num Lock or Caps Lock).
        let wanted = gdk::ModifierType::CONTROL_MASK
            | gdk::ModifierType::SHIFT_MASK
            | gdk::ModifierType::MOD1_MASK
            | gdk::ModifierType::SUPER_MASK
            | gdk::ModifierType::META_MASK;
        let mods = event.state() & wanted;
        let none = mods.is_empty();
        let ctrl_shift = mods == gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        let k = event.keyval();
        let shortcut = if ctrl_shift && (k == key::F || k == key::f) {
            Some(Shortcut::ToggleSidebar)
        } else if none && k == key::F11 {
            Some(Shortcut::ToggleFullscreen)
        } else if none && in_fullscreen && k == key::Escape {
            Some(Shortcut::LeaveFullscreen)
        } else {
            None
        };
        match shortcut {
            Some(s) => {
                emit(&keys_app, s);
                glib::Propagation::Stop
            }
            None => glib::Propagation::Proceed,
        }
    });
    // Full screen ended or began without us (the window manager): tell the UI, so the sidebar
    // and the button follow.
    let was = std::cell::Cell::new(false);
    gtk_window.connect_window_state_event(move |_, event| {
        let on = event.new_window_state().contains(gdk::WindowState::FULLSCREEN);
        if on != was.get() {
            was.set(on);
            crate::play::fullscreen_changed(on);
            if let Err(err) = app.emit("window-fullscreen", on) {
                eprintln!("[shortcuts] could not notify the UI: {err}");
            }
        }
        glib::Propagation::Proceed
    });
    Ok(())
}

/// Windows: not yet implemented natively (WebView2's `AcceleratorKeyPressed` on each play view's
/// controller, to be built and tested with the Windows VM on the main machine). Until then the
/// keys work while Luft's own UI has the focus (the play bar), and the buttons always work.
#[cfg(windows)]
pub fn install(_app: AppHandle, _window: &Window) -> tauri::Result<()> {
    Ok(())
}
