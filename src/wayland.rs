//! A keyboard-only session exists just long enough for one Ctrl+V. A portal
//! restore token may outlive that session. Never send it to the webview.
use crate::Service;
use anyhow::{Result, ensure};
use ashpd::desktop::{
    PersistMode, Session,
    remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
};
use std::{fs, io::Write, path::Path, time::Duration};
use tauri::async_runtime::block_on;
use tokio::time::timeout;

const TOKEN: &str = "keyboard.restore";

pub fn forget(root: &Path) {
    let _ = fs::remove_file(root.join(TOKEN));
}

pub struct Keyboard {
    portal: RemoteDesktop,
    session: Session<RemoteDesktop>,
}

impl Keyboard {
    // All calls run on the dictation worker after the microphone is closed.
    pub fn open(service: &Service) -> Result<Self> {
        let remember = service.prefs.lock().unwrap().wayland_paste;
        // The HUD arrow explicitly requests a one-off paste, even if
        // automatic pasting is off. Never persist that one-off grant.
        if !remember {
            ensure!(
                matches!(*service.action.lock().unwrap(), crate::Action::Insert),
                "Disabled"
            );
        }
        let keyboard = block_on(async {
            let portal = RemoteDesktop::new().await?;
            let session = portal.create_session(Default::default()).await?;
            Ok::<_, anyhow::Error>(Self { portal, session })
        })?;
        block_on(async {
            timeout(Duration::from_secs(60), keyboard.request(service, remember)).await?
        })?;
        Ok(keyboard)
    }

    async fn request(&self, service: &Service, remember: bool) -> Result<()> {
        let root = &service.root;
        let mut options = SelectDevicesOptions::default().set_devices(DeviceType::KEYBOARD);
        if remember && self.portal.version() >= 2 {
            // Single-use token, replaced by Start. A compositor can decline persistence.
            let token = fs::read_to_string(root.join(TOKEN)).ok();
            forget(root);
            options = options
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(token.as_deref());
        }
        self.portal
            .select_devices(&self.session, options)
            .await?
            .response()?;
        let grant = self
            .portal
            .start(&self.session, None, Default::default())
            .await?
            .response()?;
        ensure!(
            grant.devices().contains(DeviceType::KEYBOARD),
            "Keyboard not granted"
        );
        if !remember {
            return Ok(());
        }
        let prefs = service.prefs.lock().unwrap();
        ensure!(prefs.wayland_paste, "Disabled");
        if let Some(token) = grant.restore_token()
            && let Ok(mut file) = tempfile::NamedTempFile::new_in(root)
            && file.write_all(token.as_bytes()).is_ok()
        {
            let _ = file.persist(root.join(TOKEN));
        }
        Ok(())
    }

    pub fn paste(self) -> bool {
        block_on(async {
            use KeyState::{Pressed, Released};
            let keyboard = &self;
            let key = |code, state| async move {
                matches!(
                    timeout(
                        Duration::from_secs(2),
                        keyboard.portal.notify_keyboard_keycode(
                            &keyboard.session,
                            code,
                            state,
                            Default::default()
                        )
                    )
                    .await,
                    Ok(Ok(()))
                )
            };
            let mut ok = key(29, Pressed).await;
            if ok {
                ok = key(47, Pressed).await;
                ok &= key(47, Released).await;
            }
            ok &= key(29, Released).await;
            ok
        })
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        // Also runs on denial, cancellation, timeout or clipboard failure.
        block_on(async {
            let _ = timeout(Duration::from_secs(3), self.session.close()).await;
        });
    }
}
