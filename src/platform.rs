use crate::delivery::Delivery;
use tauri::{AppHandle, Manager, PhysicalPosition};
type Clipboard = std::sync::Mutex<Option<arboard::Clipboard>>;
#[cfg(target_os = "macos")]
pub use native::{mic_state, open_privacy};

pub fn show_hud(app: &AppHandle) {
    let Some(w) = app.get_webview_window("hud") else {
        return;
    };
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|pos| app.monitor_from_point(pos.x, pos.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(screen) = monitor {
        let area = screen.work_area();
        let scale = screen.scale_factor();
        let x = area.position.x + (area.size.width as i32 - (360. * scale) as i32) / 2;
        let y = area.position.y + area.size.height as i32 - (152. * scale) as i32;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    // GTK creates the underlying GDK window on first show. Changing the input
    // shape before that can panic in Tao's CursorIgnoreEvents handler.
    #[cfg(target_os = "linux")]
    if w.show().is_err() {
        return;
    }
    let _ = w.set_ignore_cursor_events(true);
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || {
        if let Ok(ptr) = w.ns_window() {
            // The Tauri window owns this NSWindow for the lifetime of the closure.
            unsafe { native::sona_present(ptr) };
        }
    });
    #[cfg(target_os = "windows")]
    let _ = w.show();
}

#[cfg(target_os = "macos")]
mod native {
    unsafe extern "C" {
        pub fn sona_present(window: *mut std::ffi::c_void);
        fn sona_mic() -> bool;
        fn sona_access(prompt: bool) -> bool;
        fn sona_paste(bytes: *const u8, len: usize, keep: bool) -> i32;
        fn sona_mic_state() -> i32;
        fn sona_open_privacy(mic: bool);
    }
    pub fn access(prompt: bool) -> bool {
        unsafe { sona_access(prompt) }
    }
    pub fn paste(text: &str, keep: bool, _: &super::Clipboard) -> super::Delivery {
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
    pub fn paste(text: &str, keep: bool, clipboard: &super::Clipboard) -> super::Delivery {
        let copied = keep && super::write(clipboard, text);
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
        std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some()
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
    pub fn paste(text: &str, keep: bool, clipboard: &super::Clipboard) -> super::Delivery {
        if !access(false) {
            return super::Delivery {
                copied: keep && super::write(clipboard, text),
                ..Default::default()
            };
        }
        let mut guard = clipboard.lock().unwrap();
        let Ok(board) = super::get(&mut guard) else {
            return Default::default();
        };
        let mut saved = None;
        if !keep {
            let Ok(before) = owner() else {
                return Default::default();
            };
            if before != 0 {
                // Preserve supported formats. Don't replace opaque clipboard content.
                saved = Some(
                    if let Ok(files) = board.get().file_list()
                        && !files.is_empty()
                    {
                        Saved::Files(files)
                    } else if let Ok(html) = board.get().html() {
                        Saved::Html(html, board.get_text().ok())
                    } else if let Ok(old) = board.get_text() {
                        Saved::Text(old)
                    } else if let Ok(image) = board.get_image() {
                        Saved::Image(image)
                    } else {
                        return Default::default();
                    },
                );
            }
            if owner().ok() != Some(before) {
                return Default::default();
            }
        }
        if board.set_text(text.to_owned()).is_err() {
            return Default::default();
        }
        let stamp = owner().ok();
        let sent = inject().is_ok();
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
#[cfg(not(target_os = "macos"))]
fn write(clipboard: &Clipboard, text: &str) -> bool {
    get(&mut clipboard.lock().unwrap())
        .and_then(|b| b.set_text(text.to_owned()))
        .is_ok()
}
#[cfg(not(target_os = "macos"))]
pub fn mic_state() -> &'static str {
    "system"
}
