use tauri::{AppHandle, Manager, PhysicalPosition};
pub type Target = isize;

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
        fn sona_paste(pid: i32) -> bool;
    }
    pub fn access(prompt: bool) -> bool {
        unsafe { sona_access(prompt) }
    }
    pub fn target() -> isize {
        unsafe { sona_target() as isize }
    }
    pub fn paste(pid: isize) -> bool {
        unsafe { sona_paste(pid as i32) }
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
    pub fn paste(hwnd: isize) -> bool {
        if hwnd == 0 || target() != hwnd {
            return false;
        }
        let key = |vk, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let keys = [
            key(VK_CONTROL, 0),
            key(VK_V, 0),
            key(VK_V, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        unsafe { SendInput(4, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 4 }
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
    pub fn paste(win: isize) -> bool {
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
        inject(win).is_ok()
    }
}
pub use native::{access, microphone, paste, target};
