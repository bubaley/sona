//! Use the Wayland selection, even when Sona's HUD runs through XWayland.
//! wl-copy serves the selection after Sona loses focus. The verification
//! reader is a separate Wayland client, never the clipboard owner's cache.
use crate::{delivery::Delivery, wayland::Keyboard};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::Duration,
};

pub fn available() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        && ["wl-copy", "wl-paste", "timeout"]
            .iter()
            .all(|bin| gtk::glib::find_program_in_path(bin).is_some())
}

fn run(name: &str, args: &[&str], input: Option<&[u8]>) -> Option<Vec<u8>> {
    // Limit unresponsive clipboard owners. Keep dictated text out of argv.
    let mut child = Command::new("timeout")
        .args(["-k", "1", "3", name])
        .args(args)
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if input.is_some() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stderr(if args == ["--list-types"] {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .ok()?;
    let wrote = input.is_none_or(|bytes| child.stdin.take().unwrap().write_all(bytes).is_ok());
    let mut data = Vec::new();
    const LIMIT: u64 = 16 * 1024 * 1024;
    let read = child
        .stdout
        .take()
        .is_none_or(|out| out.take(LIMIT + 1).read_to_end(&mut data).is_ok());
    let result = child.wait_with_output().ok()?;
    if args == ["--list-types"] && result.stderr.starts_with(b"No selection") {
        return Some(Vec::new());
    }
    (wrote && read && data.len() as u64 <= LIMIT && result.status.success()).then_some(data)
}

fn read() -> Option<Vec<u8>> {
    run("wl-paste", &["--no-newline", "--type", "text"], None)
}

fn set(bytes: &[u8]) -> bool {
    run(
        "wl-copy",
        &["--type", "text/plain;charset=utf-8"],
        Some(bytes),
    )
    .is_some()
}

pub fn copy(text: &str) -> bool {
    set(text.as_bytes()) && read().as_deref() == Some(text.as_bytes())
}

enum Previous {
    Empty,
    Text(Vec<u8>),
}

impl Previous {
    fn capture() -> Option<Self> {
        let types = String::from_utf8(run("wl-paste", &["--list-types"], None)?).ok()?;
        if types.is_empty() {
            return Some(Self::Empty);
        }
        // A plain-text round trip would throw away files, markup or images.
        if types.lines().any(|mime| {
            mime.starts_with("image/")
                || matches!(
                    mime,
                    "text/html" | "text/uri-list" | "x-special/gnome-copied-files" | "text/rtf"
                )
        }) {
            return None;
        }
        read().map(Self::Text)
    }

    fn restore(self) -> bool {
        match self {
            Self::Empty => run("wl-copy", &["--clear"], None).is_some(),
            Self::Text(bytes) => set(&bytes),
        }
    }
}

pub fn paste(keyboard: Keyboard, text: &str, keep: bool) -> Delivery {
    let saved = if keep {
        None
    } else {
        let Some(old) = Previous::capture() else {
            return Delivery::default();
        };
        Some(old)
    };
    if !set(text.as_bytes()) {
        return Delivery::default();
    }
    let verified = read().as_deref() == Some(text.as_bytes());
    // On GNOME the clipboard helper may briefly need a focused surface.
    // Wait for the previous input to regain focus before synthesizing Ctrl+V.
    std::thread::sleep(Duration::from_millis(90));
    let sent = verified && keyboard.paste();
    let mut restore_failed = false;
    if let Some(old) = saved {
        // Give the receiving process time to request the selection.
        std::thread::sleep(Duration::from_millis(450));
        restore_failed = match read() {
            Some(current) if current == text.as_bytes() => !old.restore(),
            Some(_) => false, // Another application replaced the clipboard.
            None => true,
        };
    }
    Delivery {
        sent,
        copied: keep && verified,
        restore_failed,
    }
}
