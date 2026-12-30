use crate::delivery::Insertion;
use tauri::{AppHandle, Manager, PhysicalPosition};
#[cfg(not(target_os = "macos"))]
pub type Target = isize;
#[cfg(target_os = "macos")]
pub use native::{Target, mic_state, open_privacy};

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
        fn sona_target() -> i32;
        fn sona_focused(pid: i32) -> usize;
        fn sona_release(element: usize);
        fn sona_insert(pid: i32, original: usize, bytes: *const u8, len: usize) -> i32;
        fn sona_mic_state() -> i32;
        fn sona_open_privacy(mic: bool);
    }
    pub fn access(prompt: bool) -> bool {
        unsafe { sona_access(prompt) }
    }
    pub struct Target {
        pid: i32,
        element: usize,
    }
    impl Drop for Target {
        fn drop(&mut self) {
            unsafe { sona_release(self.element) }
        }
    }
    pub fn target() -> Target {
        let pid = unsafe { sona_target() };
        Target {
            pid,
            element: unsafe { sona_focused(pid) },
        }
    }
    pub fn insert(target: Target, text: &str, _: bool) -> super::Insertion {
        use super::Insertion::*;
        match unsafe { sona_insert(target.pid, target.element, text.as_ptr(), text.len()) } {
            2 => Confirmed,
            1 => Sent,
            _ => Unavailable,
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
    use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
    pub fn target() -> isize {
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == std::process::id() {
                0
            } else {
                hwnd as isize
            }
        }
    }
    pub fn access(_: bool) -> bool {
        true
    }
    pub fn microphone() -> bool {
        true
    }
    pub fn insert(hwnd: isize, text: &str, clipboard: bool) -> super::Insertion {
        use super::Insertion::*;
        if hwnd == 0 || target() != hwnd {
            return Unavailable;
        }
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
        let keys = if clipboard {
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
        if unsafe {
            SendInput(
                keys.len() as u32,
                keys.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        } > 0
        {
            Sent
        } else {
            Unavailable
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
    pub fn target() -> isize {
        if !access(false) {
            return 0;
        }
        x11rb::connect(None)
            .ok()
            .and_then(|(c, _)| Some(c.get_input_focus().ok()?.reply().ok()?.focus as isize))
            .unwrap_or(0)
    }
    pub fn insert(win: isize, _: &str, clipboard: bool) -> super::Insertion {
        fn inject(win: isize) -> anyhow::Result<()> {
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
            anyhow::ensure!(
                win > 1 && c.get_input_focus()?.reply()?.focus as isize == win,
                "Focus changed"
            );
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
        if clipboard && access(false) && inject(win).is_ok() {
            super::Insertion::Sent
        } else {
            super::Insertion::Unavailable
        }
    }
}
pub use native::{access, insert, microphone, target};

#[cfg(not(target_os = "macos"))]
pub fn mic_state() -> &'static str {
    "system"
}
