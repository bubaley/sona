use crate::{Response, Shared, gesture::Gesture, shortcut};
use std::sync::{Mutex, atomic::Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn default_key() -> &'static str {
    if cfg!(target_os = "linux") {
        "Ctrl+Alt+Space"
    } else {
        "Alt+Shift+Space"
    }
}

pub fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland")))
}

#[derive(Default)]
pub struct Keys {
    gesture: Mutex<Gesture>,
    pub label: Mutex<String>,
    #[cfg(target_os = "linux")]
    configure: Mutex<Option<tokio::sync::mpsc::Sender<()>>>,
    pub editing: std::sync::atomic::AtomicBool,
    pub gnome: std::sync::atomic::AtomicBool,
    last_command: Mutex<Option<Instant>>,
}

// GNOME custom shortcuts can launch --toggle repeatedly while held. A burst
// is one tap, never a sequence of starts, stops and focus changes.
pub fn external_toggle(app: &AppHandle) {
    let state = app.state::<Shared>();
    let now = Instant::now();
    let last = state.keys.last_command.lock().unwrap().replace(now);
    if last.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(750))
        && !state.keys.editing.load(Ordering::Relaxed)
    {
        shortcut(app);
    }
}

fn parse(value: &str) -> Response<Shortcut> {
    let key = value
        .parse::<Shortcut>()
        .map_err(|_| "Недопустимое сочетание")?;
    if key.mods.is_empty() || value.len() > 64 {
        return Err("Добавьте клавишу-модификатор".into());
    }
    Ok(key)
}

fn event(app: &AppHandle, pressed: bool) {
    event_at(app, pressed, Instant::now());
}

fn event_at(app: &AppHandle, pressed: bool, at: Instant) {
    let state = app.state::<Shared>();
    if pressed && state.keys.editing.load(Ordering::Relaxed) {
        // The global binding consumes this combination before the webview sees it.
        let _ = app.emit_to("main", "shortcut-preview", ());
        return;
    }
    let epoch = state
        .keys
        .gesture
        .lock()
        .unwrap()
        .update(pressed, at, || shortcut(app));
    if let Some(epoch) = epoch {
        state.release(app, epoch);
    }
}

fn report(app: &AppHandle, label: &str, active: bool) {
    let state = app.state::<Shared>();
    state.shortcut.store(active, Ordering::Relaxed);
    *state.keys.label.lock().unwrap() = label.to_owned();
    state.health(app);
    let _ = app.emit(
        "shortcut-status",
        (active, label, state.keys.gnome.load(Ordering::Relaxed)),
    );
}

#[tauri::command]
pub fn edit_shortcut(app: AppHandle, editing: bool) -> Response<()> {
    let state = app.state::<Shared>();
    #[cfg(target_os = "linux")]
    if wayland() && editing && !state.keys.gnome.load(Ordering::Relaxed) {
        if let Some(send) = state.keys.configure.lock().unwrap().as_ref()
            && send.try_send(()).is_ok()
        {
            return Ok(());
        }
        let key = state.prefs.lock().unwrap().hotkey.clone();
        return replace(&app, &key, None);
    }
    state.keys.editing.store(editing, Ordering::Relaxed);
    Ok(())
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<Shared>();
    let key = state.prefs.lock().unwrap().hotkey.clone();
    if !wayland() {
        app.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, ev| event(app, ev.state == ShortcutState::Pressed))
                .build(),
        )?;
    }
    if replace(app, &key, None).is_err() {
        report(app, "", false);
    }
    Ok(())
}

pub fn replace(app: &AppHandle, value: &str, previous: Option<&str>) -> Response<()> {
    let key = parse(value)?;
    let state = app.state::<Shared>();
    if matches!(
        state.status.lock().unwrap().phase,
        "recording" | "starting" | "finishing" | "updating"
    ) {
        return Err("Сначала завершите запись".into());
    }
    #[cfg(target_os = "linux")]
    if wayland() {
        if previous.is_none() && crate::gnome::registered(value) {
            state.keys.gnome.store(true, Ordering::Relaxed);
            report(app, "", true);
            return Ok(());
        }
        if previous.is_some() && state.keys.gnome.load(Ordering::Relaxed) {
            crate::gnome::register(value)?;
            report(app, "", true);
            return Ok(());
        }
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        state.keys.configure.lock().unwrap().replace(tx);
        report(app, "", false);
        let app = app.clone();
        let value = value.to_owned();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = portal(&app, &value, rx).await {
                eprintln!("GlobalShortcuts: {e}");
            }
            app.state::<Shared>()
                .keys
                .gnome
                .store(crate::gnome::supported(), Ordering::Relaxed);
            report(&app, "", false);
        });
        return Ok(());
    }
    let old = previous
        .and_then(|s| parse(s).ok())
        .filter(|_| state.shortcut.load(Ordering::Relaxed));
    if Some(key) == old {
        return Ok(());
    }
    let manager = app.global_shortcut();
    // Reserve the new combination first. A conflict must leave the working one intact.
    manager
        .register(key)
        .map_err(|_| "Сочетание занято или недоступно. Выберите другое.")?;
    if let Some(old) = old
        && manager.unregister(old).is_err()
    {
        let _ = manager.unregister(key);
        return Err("Не удалось заменить сочетание".into());
    }
    *state.keys.gesture.lock().unwrap() = Gesture::default();
    report(app, value, true);
    Ok(())
}

#[cfg(target_os = "linux")]
async fn portal(
    app: &AppHandle,
    value: &str,
    mut configure: tokio::sync::mpsc::Receiver<()>,
) -> anyhow::Result<()> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;
    let proxy = GlobalShortcuts::new().await?;
    let session = proxy.create_session(Default::default()).await?;
    let path = serde_json::to_value(&session)?;
    let mut presses = proxy.receive_activated().await?;
    let mut releases = proxy.receive_deactivated().await?;
    let mut changed = proxy.receive_shortcuts_changed().await?;
    let mut closed = session.receive_closed().await?;
    let trigger = portal_key(value);
    let id = "dictate";
    let name = if app.state::<Shared>().prefs.lock().unwrap().ui_language() == "en" {
        "Dictate with Sona"
    } else {
        "Диктовка в Sona"
    };
    let binding = NewShortcut::new(id, name).preferred_trigger(trigger.as_str());
    let bound = proxy
        .bind_shortcuts(&session, &[binding], None, Default::default())
        .await?
        .response()?;
    let show = |keys: &[ashpd::desktop::global_shortcuts::Shortcut]| {
        let label = keys
            .iter()
            .find(|k| k.id() == id)
            .map_or("", |k| k.trigger_description());
        report(app, label, !label.is_empty());
    };
    show(bound.shortcuts());
    // Some compositors synthesize release/press pairs for key repeat. Give a
    // matching press a brief chance to cancel the spurious release.
    let mut release: Option<Instant> = None;
    loop {
        tokio::select! {
            Some(e)=presses.next()=>if path==e.session_handle().as_str() && e.shortcut_id()==id{release=None;event(app,true)},
            Some(e)=releases.next()=>if path==e.session_handle().as_str() && e.shortcut_id()==id{
                release.get_or_insert_with(Instant::now);
            },
            _=async { tokio::time::sleep_until((release.unwrap()+Duration::from_millis(55)).into()).await },if release.is_some()=>{
                event_at(app, false, release.take().unwrap());
            },
            Some(e)=changed.next()=>if path==e.session_handle().as_str(){show(e.shortcuts())},
            req=configure.recv()=>{
                if req.is_none(){let _=session.close().await; break;}
                if proxy.configure_shortcuts(&session,None,Default::default()).await.is_err() && !crate::gnome::open_keyboard() {
                        let _=app.emit("notice","Измените сочетание в системных настройках клавиатуры");
                }
            },
            _=closed.next()=>break,
        }
    }
    Ok(())
}

#[cfg(any(test, target_os = "linux"))]
fn portal_key(value: &str) -> String {
    value
        .split('+')
        .map(|s| match s {
            "Ctrl" => "CTRL".into(),
            "Shift" => "SHIFT".into(),
            "Super" => "LOGO".into(),
            "Alt" => "ALT".into(),
            "Space" => "space".into(),
            _ if s.starts_with("Key") => s[3..].to_ascii_lowercase(),
            _ => s.trim_start_matches("Digit").to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_combinations() {
        for value in [
            default_key(),
            "Ctrl+Shift+KeyD",
            "Super+Alt+Digit1",
            "Ctrl+F9",
        ] {
            assert!(parse(value).is_ok(), "{value}");
        }
        for value in ["KeyA", "Shift", "Ctrl+Alt", "Ctrl+Space+KeyA", ""] {
            assert!(parse(value).is_err(), "{value}");
        }
        assert_eq!(portal_key("Ctrl+Alt+Space"), "CTRL+ALT+space");
        assert_eq!(portal_key("Super+Shift+KeyR"), "LOGO+SHIFT+r");
    }
}
