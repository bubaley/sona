use crate::delivery::Delivery;
#[cfg(target_os = "linux")]
use tauri::{AppHandle, Manager};
type Clipboard = std::sync::Mutex<Option<arboard::Clipboard>>;
#[cfg(target_os = "macos")]
pub use native::{mic_state, open_privacy};

#[cfg(target_os = "linux")]
pub fn prepare_linux(app: &AppHandle) -> tauri::Result<()> {
    use gtk::{
        cairo::{RectangleInt, Region},
        prelude::*,
    };
    if let Some(w) = app.get_webview_window("main") {
        let win = w.gtk_window()?;
        // Clip the native window too, including on X11 without a compositor.
        win.connect_size_allocate(|win, size| {
            if win.is_maximized() || size.width() < 32 || size.height() < 32 {
                win.shape_combine_region(None);
                return;
            }
            let (width, height) = (size.width(), size.height());
            let mut rows = vec![RectangleInt::new(0, 16, width, height - 32)];
            for y in 0..16 {
                let dy = 15.5 - y as f64;
                let inset = (16.0 - (256.0 - dy * dy).sqrt()).round() as i32;
                for pos in [y, height - 1 - y] {
                    rows.push(RectangleInt::new(inset, pos, width - 2 * inset, 1));
                }
            }
            win.shape_combine_region(Some(&Region::create_rectangles(&rows)));
        });
    }
    if let Some(w) = app.get_webview_window("hud") {
        let win = w.gtk_window()?;
        win.set_focus_on_map(false);
        win.set_accept_focus(false);
        win.set_type_hint(gtk::gdk::WindowTypeHint::Notification);
        win.set_skip_pager_hint(true);
        win.input_shape_combine_region(Some(&Region::create_rectangle(&RectangleInt::new(
            0, 0, 0, 0,
        ))));
    }
    Ok(())
}

// Called on the app's main thread once the HUD frame is positioned.
pub fn present(w: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    if let Ok(ptr) = w.ns_window() {
        // The Tauri window owns the HUD webview, AppKit hosts it in a
        // nonactivating panel while the recording is visible.
        unsafe { native::sona_present(ptr) };
    }
    #[cfg(target_os = "windows")]
    let _ = w.set_ignore_cursor_events(true);
    #[cfg(not(target_os = "macos"))]
    let _ = w.show();
}

pub fn hide_hud(w: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    let _ = w.run_on_main_thread(|| unsafe { native::sona_hide_hud() });
    #[cfg(not(target_os = "macos"))]
    let _ = w.hide();
}

#[cfg(target_os = "macos")]
pub fn hud_bounds(w: &tauri::WebviewWindow, x: i32, y: i32, width: i32, height: i32) {
    let _ = w.run_on_main_thread(move || unsafe { native::sona_hud_bounds(x, y, width, height) });
}

#[cfg(target_os = "macos")]
pub fn hud_click() -> bool {
    // Called only during the AppKit reopen callback.
    unsafe { native::sona_hud_click() }
}

#[cfg(target_os = "macos")]
mod native {
    unsafe extern "C" {
        pub fn sona_present(window: *mut std::ffi::c_void);
        pub fn sona_hide_hud();
        pub fn sona_hud_bounds(x: i32, y: i32, width: i32, height: i32);
        pub fn sona_hud_click() -> bool;
        fn sona_mic() -> bool;
        fn sona_access(prompt: bool) -> bool;
        fn sona_paste(bytes: *const u8, len: usize, keep: bool) -> i32;
        fn sona_mic_state() -> i32;
        fn sona_open_privacy(mic: bool);
    }
    pub fn access(prompt: bool) -> bool {
        unsafe { sona_access(prompt) }
    }
    pub fn paste(text: &str, keep: bool, _: &crate::Service) -> super::Delivery {
        let flags = unsafe { sona_paste(text.as_ptr(), text.len(), keep) };
        super::Delivery {
            sent: flags & 1 != 0,
            copied: flags & 2 != 0,
            restore_failed: flags & 4 != 0,
        }
    }
    pub fn mic_state() -> &'static str {
        match unsafe { sona_mic_state() } {
            3 => "granted",
            0 => "ask",
            _ => "denied",
        }
    }
    pub fn open_privacy(mic: bool) {
        unsafe {
            sona_open_privacy(mic);
        }
    }
    pub fn microphone() -> bool {
        unsafe { sona_mic() }
    }
}

#[cfg(target_os = "windows")]
mod native {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    pub fn access(_: bool) -> bool {
        true
    }
    pub fn microphone() -> bool {
        true
    }
    pub fn paste(text: &str, keep: bool, service: &crate::Service) -> super::Delivery {
        let copied = keep && super::write(&service.clipboard, text);
        let key = |vk, scan, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let keys = if copied {
            vec![
                key(VK_CONTROL, 0, 0),
                key(VK_V, 0, 0),
                key(VK_V, 0, KEYEVENTF_KEYUP),
                key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
            ]
        } else {
            text.encode_utf16()
                .flat_map(|u| {
                    [
                        key(0, u, KEYEVENTF_UNICODE),
                        key(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                    ]
                })
                .collect()
        };
        let sent = unsafe {
            SendInput(
                keys.len() as u32,
                keys.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        } == keys.len() as u32;
        super::Delivery {
            sent,
            copied,
            ..Default::default()
        }
    }
}

#[cfg(target_os = "linux")]
mod native {
    use x11rb::{
        connection::Connection,
        protocol::{xproto::*, xtest::ConnectionExt as _},
    };
    pub fn microphone() -> bool {
        true
    }
    pub fn access(_: bool) -> bool {
        if crate::keys::wayland() {
            false
        } else {
            std::env::var_os("DISPLAY").is_some()
        }
    }
    fn owner() -> anyhow::Result<u32> {
        let (c, _) = x11rb::connect(None)?;
        let atom = c.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
        Ok(c.get_selection_owner(atom)?.reply()?.owner)
    }

    fn inject() -> anyhow::Result<()> {
        let (c, _) = x11rb::connect(None)?;
        let info = c.setup();
        let map = c
            .get_keyboard_mapping(info.min_keycode, info.max_keycode - info.min_keycode + 1)?
            .reply()?;
        let code = |sym| {
            map.keysyms
                .chunks(map.keysyms_per_keycode as usize)
                .position(|row| row.contains(&sym))
                .map(|i| i as u8 + info.min_keycode)
        };
        let ctrl = code(0xffe3).ok_or_else(|| anyhow::anyhow!("Control"))?;
        let v = code(0x76).ok_or_else(|| anyhow::anyhow!("V"))?;
        anyhow::ensure!(c.get_input_focus()?.reply()?.focus > 1, "Focus changed");
        for (event, key) in [
            (KEY_PRESS_EVENT, ctrl),
            (KEY_PRESS_EVENT, v),
            (KEY_RELEASE_EVENT, v),
            (KEY_RELEASE_EVENT, ctrl),
        ] {
            c.xtest_fake_input(event, key, 0, 0, 0, 0, 0)?.check()?;
        }
        c.flush()?;
        Ok(())
    }
    pub fn paste(text: &str, keep: bool, service: &crate::Service) -> super::Delivery {
        let keyboard = if crate::keys::wayland() {
            crate::wayland::Keyboard::open(service).ok()
        } else {
            None
        };
        if keyboard.is_none() && !access(false) {
            return super::Delivery {
                copied: keep && super::write(&service.clipboard, text),
                ..Default::default()
            };
        }
        let mut guard = service.clipboard.lock().unwrap();
        if crate::wl_clipboard::available()
            && let Some(keyboard) = keyboard
        {
            return crate::wl_clipboard::paste(keyboard, text, keep);
        }
        let Ok(board) = super::get(&mut guard) else {
            return Default::default();
        };
        let mut saved = None;
        if !keep {
            let before = owner().ok();
            if before.is_none() && !crate::keys::wayland() {
                return Default::default();
            }
            if before != Some(0) || crate::keys::wayland() {
                // Preserve supported formats. Don't replace opaque clipboard content.
                saved = if let Ok(files) = board.get().file_list()
                    && !files.is_empty()
                {
                    Some(Saved::Files(files))
                } else if let Ok(html) = board.get().html() {
                    Some(Saved::Html(html, board.get_text().ok()))
                } else if let Ok(old) = board.get_text() {
                    Some(Saved::Text(old))
                } else if let Ok(image) = board.get_image() {
                    Some(Saved::Image(image))
                } else if before == Some(0) {
                    None
                } else {
                    return Default::default();
                };
            }
            if owner().ok() != before {
                return Default::default();
            }
        }
        if board.set_text(text.to_owned()).is_err() {
            return Default::default();
        }
        let stamp = owner().ok();
        let sent = if let Some(keyboard) = keyboard {
            // Let the compositor propagate ownership across the XWayland bridge.
            std::thread::sleep(std::time::Duration::from_millis(55));
            board.get_text().is_ok_and(|s| s == text) && keyboard.paste()
        } else {
            inject().is_ok()
        };
        let mut restore_failed = false;
        if !keep {
            std::thread::sleep(std::time::Duration::from_millis(450));
            if owner().ok() == stamp && board.get_text().is_ok_and(|s| s == text) {
                restore_failed = match saved {
                    None => board.clear(),
                    Some(Saved::Files(files)) => board.set().file_list(&files),
                    Some(Saved::Html(html, alt)) => board.set_html(html, alt),
                    Some(Saved::Text(old)) => board.set_text(old),
                    Some(Saved::Image(image)) => board.set_image(image),
                }
                .is_err();
            }
        }
        super::Delivery {
            sent,
            copied: keep,
            restore_failed,
        }
    }
    enum Saved {
        Text(String),
        Html(String, Option<String>),
        Files(Vec<std::path::PathBuf>),
        Image(arboard::ImageData<'static>),
    }
}
pub use native::{access, microphone, paste};
pub fn get(
    slot: &mut Option<arboard::Clipboard>,
) -> Result<&mut arboard::Clipboard, arboard::Error> {
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new()?);
    }
    Ok(slot.as_mut().unwrap())
}
pub fn write(clipboard: &Clipboard, text: &str) -> bool {
    let mut guard = clipboard.lock().unwrap();
    #[cfg(target_os = "linux")]
    if crate::wl_clipboard::available() {
        return crate::wl_clipboard::copy(text);
    }
    get(&mut guard)
        .and_then(|b| b.set_text(text.to_owned()))
        .is_ok()
}
#[cfg(not(target_os = "macos"))]
pub fn mic_state() -> &'static str {
    "system"
}
