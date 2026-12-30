//! Optional keyboard-only desktop portal session, opened from Settings.
//! No screen capture, pointer access, restore token or arbitrary key commands.
use ashpd::desktop::{
    Session,
    remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
};
use futures_util::StreamExt;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

struct Keyboard {
    portal: RemoteDesktop,
    session: Session<RemoteDesktop>,
    stop: tokio::sync::Notify,
}
static KEYBOARD: Mutex<Option<Arc<Keyboard>>> = Mutex::new(None);
static REQUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn allowed() -> bool {
    KEYBOARD.lock().unwrap().is_some()
}

pub async fn set_access(app: AppHandle, enabled: bool) -> anyhow::Result<()> {
    let _guard = REQUEST.try_lock()?;
    if !enabled {
        let keyboard = KEYBOARD.lock().unwrap().take();
        if let Some(keyboard) = keyboard {
            keyboard.stop.notify_one();
            keyboard.session.close().await?;
        }
        return Ok(());
    }
    if allowed() {
        return Ok(());
    }
    let portal = RemoteDesktop::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let keyboard = Arc::new(Keyboard {
        portal,
        session,
        stop: Default::default(),
    });
    let approval = async {
        let options = SelectDevicesOptions::default().set_devices(DeviceType::KEYBOARD);
        keyboard
            .portal
            .select_devices(&keyboard.session, options)
            .await?
            .response()?;
        let grant = keyboard
            .portal
            .start(&keyboard.session, None, Default::default())
            .await?
            .response()?;
        anyhow::ensure!(
            grant.devices().contains(DeviceType::KEYBOARD),
            "Keyboard not granted"
        );
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(e) = approval {
        let _ = keyboard.session.close().await;
        return Err(e);
    }
    *KEYBOARD.lock().unwrap() = Some(keyboard.clone());
    tauri::async_runtime::spawn(async move {
        if let Ok(mut closed) = keyboard.session.receive_closed().await {
            tokio::select! {
                _=closed.next()=>(),
                _=keyboard.stop.notified()=>return,
            }
        } else {
            let _ = keyboard.session.close().await;
        }
        if forget(&keyboard) {
            let _ = app.emit("paste-revoked", ());
        }
    });
    Ok(())
}

fn forget(old: &Arc<Keyboard>) -> bool {
    let mut slot = KEYBOARD.lock().unwrap();
    if slot.as_ref().is_some_and(|k| Arc::ptr_eq(k, old)) {
        slot.take();
        true
    } else {
        false
    }
}

// Called on the recording thread only. Linux evdev keycodes work regardless
// of the current text layout. Always release Ctrl, even on a failed V event.
pub fn paste() -> bool {
    let Some(k) = KEYBOARD.lock().unwrap().clone() else {
        return false;
    };
    tauri::async_runtime::block_on(async {
        use KeyState::{Pressed, Released};
        let key = |code, state| {
            k.portal
                .notify_keyboard_keycode(&k.session, code, state, Default::default())
        };
        let ctrl = key(29, Pressed).await;
        let mut ok = ctrl.is_ok();
        if ok {
            ok = key(47, Pressed).await.is_ok();
            ok &= key(47, Released).await.is_ok();
        }
        ok &= key(29, Released).await.is_ok();
        if !ok && forget(&k) {
            k.stop.notify_one();
            let _ = k.session.close().await;
        }
        ok
    })
}
