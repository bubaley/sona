use crate::{Response, Shared, Status, message};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

async fn latest(app: &AppHandle) -> Response<Option<Update>> {
    app.updater_builder()
        .timeout(Duration::from_secs(18))
        .build()
        .map_err(message)?
        .check()
        .await
        .map_err(message)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Response<Option<String>> {
    Ok(latest(&app).await?.map(|update| update.version))
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, Shared>,
    version: String,
) -> Response<()> {
    {
        let mut status = state.status.lock().unwrap();
        if status.phase != "idle" {
            return Err("Дождитесь окончания обработки".into());
        }
        *status = Status::new("updating");
        let _ = app.emit("status", status.clone());
    }
    let result = async {
        // Re-check the trusted endpoint. Do not accept asset URLs or signatures from the webview.
        let mut update = latest(&app)
            .await?
            .filter(|update| update.version == version)
            .ok_or("Список обновлений изменился. Проверьте ещё раз")?;
        update.timeout = Some(Duration::from_secs(240));
        let mut total = 0;
        let mut percent = 0;
        update
            .download_and_install(
                |bytes, size| {
                    total += bytes as u64;
                    if let Some(size) = size.filter(|s| *s > 0) {
                        let progress = (100 * total / size).min(100);
                        if progress != percent {
                            percent = progress;
                            let _ = app.emit("update-progress", progress);
                        }
                    }
                },
                || {},
            )
            .await
            .map_err(message)
    }
    .await;
    if let Err(e) = result {
        state.report(&app, Status::new("idle"));
        return Err(e);
    }
    app.restart()
}
