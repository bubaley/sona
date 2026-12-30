#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod delivery;
mod updates;
use tauri_plugin_autostart::ManagerExt;
mod gesture;
#[cfg(target_os = "linux")]
mod gnome;
mod history;
mod hud;
use delivery::Action;
mod keys;
mod model;
mod platform;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod wl_clipboard;

use anyhow::{Context, Result, anyhow, ensure};
use history::Entry;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_dialog::DialogExt;

use uuid::Uuid;

// Speech supports Ukrainian as well as the two interface languages.
fn language_defaults(locale: &str) -> (&'static str, &'static str) {
    let tag = locale
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default();
    match tag.to_ascii_lowercase().as_str() {
        "ru" => ("ru", "ru"),
        "uk" => ("en", "uk"),
        _ => ("en", "en"),
    }
}

fn system_languages() -> (&'static str, &'static str) {
    static LANGUAGES: OnceLock<(&str, &str)> = OnceLock::new();
    *LANGUAGES.get_or_init(|| language_defaults(&sys_locale::get_locale().unwrap_or_default()))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    lang: String,
    interface: String,
    hotkey: String,
    copy_after: bool,
    wayland_paste: bool,
    hud_position: hud::Position,
    hud_actions: hud::Actions,
    show_tray: bool,
    onboarded: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            lang: system_languages().1.into(),
            interface: "system".into(),
            hotkey: keys::default_key().into(),
            copy_after: false,
            wayland_paste: false,
            hud_position: Default::default(),
            hud_actions: Default::default(),
            show_tray: true,
            onboarded: false,
        }
    }
}

impl Preferences {
    fn ui_language(&self) -> &str {
        match self.interface.as_str() {
            "system" => system_languages().0,
            other => other,
        }
    }
}

#[derive(Clone, Serialize, Default)]
struct Status {
    phase: &'static str,
    progress: u8,
    message: String,
}
impl Status {
    fn new(phase: &'static str) -> Self {
        Self {
            phase,
            ..Default::default()
        }
    }
}
struct Service {
    root: PathBuf,
    history: PathBuf,
    model: OnceLock<tinyasr::Models>,
    status: Mutex<Status>,
    prefs: Mutex<Preferences>,
    stop: Mutex<Option<Sender<()>>>,
    clipboard: Mutex<Option<arboard::Clipboard>>,
    keys: keys::Keys,
    shortcut: AtomicBool,
    main_ready: AtomicBool,
    hud_ready: AtomicBool,
    health_lock: Mutex<()>,
    epoch: AtomicU64,
    action: Mutex<Action>,
    layout: Mutex<hud::Layout>,
    #[cfg(target_os = "windows")]
    bounds: Mutex<hud::Bounds>,
}

type Shared = Arc<Service>;
type Response<T> = Result<T, String>;
fn message(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

impl Service {
    fn new(root: PathBuf) -> Result<Self> {
        let history = root.join("history");
        fs::create_dir_all(&history)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&history, fs::Permissions::from_mode(0o700))?;
        }
        let prefs = fs::read(root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Ok(Self {
            root,
            history,
            model: OnceLock::new(),
            status: Mutex::new(Status::new("init")),
            prefs: Mutex::new(prefs),
            stop: Mutex::new(None),
            clipboard: Mutex::new(None),
            keys: keys::Keys::default(),
            shortcut: AtomicBool::new(false),
            main_ready: AtomicBool::new(false),
            hud_ready: AtomicBool::new(false),
            health_lock: Mutex::new(()),
            epoch: AtomicU64::new(0),
            action: Default::default(),
            layout: Default::default(),
            #[cfg(target_os = "windows")]
            bounds: Default::default(),
        })
    }
    fn report(&self, app: &AppHandle, status: Status) {
        *self.status.lock().unwrap() = status.clone();
        let _ = app.emit("status", status);
    }
    fn prepare(self: &Shared, app: &AppHandle) {
        {
            let mut s = self.status.lock().unwrap();
            if !matches!(s.phase, "init" | "failed") {
                return;
            }
            *s = Status::new("loading");
            let _ = app.emit("status", s.clone());
        }
        let (this, app) = (self.clone(), app.clone());
        thread::spawn(move || {
            match model::prepare(&this.root.join("models"), |progress| {
                this.report(
                    &app,
                    Status {
                        progress,
                        ..Status::new("loading")
                    },
                );
            }) {
                Ok(models) => {
                    let _ = this.model.set(models);
                    this.report(&app, Status::new("idle"));
                    if std::env::args_os().any(|a| a == "--toggle")
                        && this.epoch.load(Ordering::SeqCst) == 0
                    {
                        keys::external_toggle(&app);
                    }
                }
                Err(err) => this.report(
                    &app,
                    Status {
                        message: message(err),
                        ..Status::new("failed")
                    },
                ),
            }
            this.health(&app);
        });
    }
    // Local readiness information only. No audio, filenames or transcripts.
    fn health(&self, app: &AppHandle) {
        let _lock = self.health_lock.lock().unwrap();
        let data = serde_json::json!({"model":self.model.get().is_some(),"shortcut":self.shortcut.load(Ordering::Relaxed),
            "version":app.package_info().version.to_string(),"pid":std::process::id(),
            "main":self.main_ready.load(Ordering::Relaxed),"hud":self.hud_ready.load(Ordering::Relaxed)});
        let _ = fs::write(self.root.join("status.json"), data.to_string());
    }
    fn copy(&self, text: &str) -> Result<()> {
        ensure!(!text.is_empty(), "Нет текста");
        ensure!(
            platform::write(&self.clipboard, text),
            "Не удалось скопировать в системный буфер обмена"
        );
        Ok(())
    }
    fn stop_recording(&self, app: &AppHandle, status: &mut Status) {
        if let Some(tx) = self.stop.lock().unwrap().take() {
            let _ = tx.send(());
        }
        *status = Status::new("finishing");
        let _ = app.emit("status", status.clone());
    }

    fn release(&self, app: &AppHandle, epoch: u64) {
        self.finish(app, epoch, Action::Auto);
    }

    fn finish(&self, app: &AppHandle, epoch: u64, action: Action) {
        let mut status = self.status.lock().unwrap();
        if self.epoch.load(Ordering::SeqCst) == epoch
            && matches!(status.phase, "recording" | "starting")
        {
            *self.action.lock().unwrap() = action;
            self.stop_recording(app, &mut status);
        }
    }

    fn start(self: &Shared, app: &AppHandle, job: Job) -> Response<Option<u64>> {
        let mic = matches!(job, Job::Dictate { .. });
        let (tx, rx) = mpsc::channel();
        let epoch;
        {
            let mut s = self.status.lock().unwrap();
            if mic && matches!(s.phase, "recording" | "starting") {
                self.stop_recording(app, &mut s);
                return Ok(None);
            }
            if s.phase != "idle" {
                return Err(match s.phase {
                    "failed" | "loading" | "init" => "Модель ещё не готова",
                    _ => "Сначала завершите текущую запись или обработку",
                }
                .into());
            }
            epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
            *s = Status::new(if mic { "starting" } else { "importing" });
            if mic {
                *self.action.lock().unwrap() = Action::Auto;
                #[cfg(target_os = "windows")]
                {
                    *self.bounds.lock().unwrap() = Default::default();
                }
                *self.stop.lock().unwrap() = Some(tx);
            }
            let _ = app.emit("status", s.clone());
        }
        let prefs = self.prefs.lock().unwrap().clone();
        if mic {
            hud::show(app, epoch, &prefs);
        } else if let Some(hud) = app.get_webview_window("hud") {
            platform::hide_hud(&hud);
        }
        let (this, app) = (self.clone(), app.clone());
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                this.run(&app, job, prefs, rx)
            }))
            .unwrap_or_else(|_| Err(anyhow!("Не удалось обработать запись")));
            this.stop.lock().unwrap().take();
            let text = result.unwrap_or_else(message);
            let _ = app.emit("history-changed", ());
            this.report(
                &app,
                Status {
                    message: text,
                    ..Status::new("idle")
                },
            );
            if mic {
                thread::sleep(Duration::from_millis(2100));
                let check = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if this.epoch.load(Ordering::SeqCst) == epoch
                        && let Some(hud) = check.get_webview_window("hud")
                    {
                        platform::hide_hud(&hud);
                    }
                });
            }
        });
        Ok(Some(epoch))
    }
    fn run(
        &self,
        app: &AppHandle,
        job: Job,
        prefs: Preferences,
        stop: Receiver<()>,
    ) -> Result<String> {
        let models = self.model.get().context("Модель недоступна")?;
        let dir = &self.history;
        let mut item = match &job {
            Job::Retry(id) => Entry::read(dir, *id)?,
            Job::Import(path) => Entry::new(
                prefs.lang.clone(),
                path.file_name().map(|s| s.to_string_lossy().into_owned()),
            ),
            Job::Dictate { .. } => Entry::new(prefs.lang.clone(), None),
        };
        let path = item.audio(dir);
        let mic = matches!(job, Job::Dictate { .. });
        let mut live = None;
        if !matches!(job, Job::Retry(_)) {
            let tmp = tempfile::Builder::new()
                .suffix(".wav")
                .tempfile_in(dir)?
                .into_temp_path();
            let result = match &job {
                Job::Import(source) => audio::import(source, &tmp),
                Job::Dictate { .. } => {
                    ensure!(
                        platform::microphone(),
                        "Разрешите Sona доступ к микрофону в настройках системы"
                    );
                    ensure!(stop.try_recv().is_err(), "Запись отменена");
                    audio::capture(
                        models,
                        &prefs.lang,
                        &tmp,
                        &stop,
                        |seconds, level, caption| {
                            if seconds == 0. {
                                let mut status = self.status.lock().unwrap();
                                if status.phase == "starting" {
                                    *status = Status::new("recording");
                                    let _ = app.emit("status", status.clone());
                                }
                            }
                            let _ = app.emit("meter", (seconds, level, caption));
                        },
                    )
                    .map(|recording| {
                        live = Some(recording.transcript);
                        recording.seconds
                    })
                }
                _ => unreachable!(),
            };
            let mut failure = None;
            item.seconds = match result {
                Ok(s) => s,
                Err(err) if mic && tmp.metadata().is_ok_and(|f| f.len() > 44) => {
                    failure = Some(message(err));
                    hound::WavReader::open(&tmp)?.duration() as f64 / 16000.
                }
                Err(e) => return Err(e),
            };
            tmp.persist(&path)?;
            item.error = Some(
                failure
                    .clone()
                    .unwrap_or_else(|| "Распознавание прервалось".to_owned()),
            );
            item.save(dir)?;
            if let Some(err) = failure {
                return Err(anyhow!(err));
            }
        }
        let phase = if mic { "processing" } else { "importing" };
        self.report(app, Status::new(phase));
        match audio::transcribe(models, &prefs.lang, &path, live, |progress| {
            self.report(
                app,
                Status {
                    progress,
                    ..Status::new(phase)
                },
            )
        }) {
            Ok(text) => {
                item.text = text;
                item.lang = prefs.lang;
                item.error = None;
            }
            Err(err) => {
                if item.text.is_empty() {
                    item.error = Some(message(&err));
                    item.save(dir)?;
                }
                return Err(err);
            }
        }
        item.save(dir)?;
        if let Job::Dictate { shortcut } = job {
            let action = *self.action.lock().unwrap();
            let (paste, copy) = action.resolve(shortcut, prefs.copy_after);
            return Ok(self.deliver(&item.text, paste, copy).into());
        }
        Ok("Расшифровка сохранена".into())
    }
}

enum Job {
    Dictate { shortcut: bool },
    Import(PathBuf),
    Retry(Uuid),
}

#[tauri::command]
fn mounted(window: tauri::WebviewWindow, state: State<Shared>) {
    (if window.label() == "main" {
        &state.main_ready
    } else {
        &state.hud_ready
    })
    .store(true, Ordering::Relaxed);
    state.health(window.app_handle());
}

#[tauri::command]
fn snapshot(app: AppHandle, state: State<Shared>) -> serde_json::Value {
    #[cfg(target_os = "linux")]
    let needs_clipboard =
        std::env::var_os("WAYLAND_DISPLAY").is_some() && !wl_clipboard::available();
    #[cfg(not(target_os = "linux"))]
    let needs_clipboard = false;
    serde_json::json!({"layout":state.layout.lock().unwrap().to_owned(),"status":state.status.lock().unwrap().clone(),"settings":state.prefs.lock().unwrap().clone(),
        "version":app.package_info().version.to_string(),"autostart":app.autolaunch().is_enabled().ok(),
        "systemLanguage":system_languages().0,
        "gnome":state.keys.gnome.load(Ordering::Relaxed),
        "needsClipboard":needs_clipboard,"defaultKey":keys::default_key(),"wayland":keys::wayland(),"keyLabel":state.keys.label.lock().unwrap().clone(),
        "tray":app.tray_by_id("sona").is_some(),"mic":platform::mic_state(),
        "shortcut":state.shortcut.load(Ordering::Relaxed),"access":platform::access(false),"platform":std::env::consts::OS,"dir":state.history})
}

struct TrayLabels([MenuItem<tauri::Wry>; 3]);
impl TrayLabels {
    fn localize(&self, interface: &str) {
        let labels = if interface == "en" {
            ["Open Sona", "Start / stop recording", "Quit"]
        } else {
            ["Открыть Sona", "Начать / остановить запись", "Выйти"]
        };
        for (item, label) in self.0.iter().zip(labels) {
            let _ = item.set_text(label);
        }
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<Shared>, settings: Preferences) -> Response<()> {
    if !matches!(settings.lang.as_str(), "ru" | "en" | "uk")
        || !matches!(settings.interface.as_str(), "system" | "ru" | "en")
    {
        return Err("Неизвестный язык".into());
    }
    let prefs = state.prefs.lock().unwrap().clone();
    let mut file = tempfile::NamedTempFile::new_in(&state.root).map_err(message)?;
    serde_json::to_writer(&mut file, &settings).map_err(message)?;
    let tray = app
        .tray_by_id("sona")
        .filter(|_| prefs.show_tray != settings.show_tray);
    if let Some(icon) = &tray {
        icon.set_visible(settings.show_tray).map_err(message)?;
    }
    let remap = prefs.hotkey != settings.hotkey
        || (state.keys.editing.load(Ordering::Relaxed) && !state.shortcut.load(Ordering::Relaxed));
    if remap && let Err(err) = keys::replace(&app, &settings.hotkey, Some(&prefs.hotkey)) {
        if let Some(icon) = tray {
            let _ = icon.set_visible(prefs.show_tray);
        }
        return Err(err);
    }
    if let Err(e) = file.persist(state.root.join("settings.json")) {
        if remap {
            let _ = keys::replace(&app, &prefs.hotkey, Some(&settings.hotkey));
        }
        if let Some(icon) = tray {
            let _ = icon.set_visible(prefs.show_tray);
        }
        return Err(message(e));
    }
    if settings.ui_language() != prefs.ui_language() {
        app.state::<TrayLabels>().localize(settings.ui_language());
        let _ = app.emit("interface", settings.ui_language());
    }
    let mut slot = state.prefs.lock().unwrap();
    #[cfg(target_os = "linux")]
    if !settings.wayland_paste {
        wayland::forget(&state.root);
    }
    *slot = settings;
    Ok(())
}

#[tauri::command]
fn permissions() -> serde_json::Value {
    serde_json::json!({"access":platform::access(false),"mic":platform::mic_state()})
}
#[tauri::command]
async fn request_permission(app: AppHandle, mic: bool) -> Response<()> {
    #[cfg(target_os = "macos")]
    {
        if mic && platform::mic_state() == "ask" {
            tauri::async_runtime::spawn_blocking(platform::microphone)
                .await
                .map_err(message)?;
        } else {
            app.run_on_main_thread(move || {
                if mic || !platform::access(true) {
                    platform::open_privacy(mic);
                }
            })
            .map_err(message)?;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, mic);
    Ok(())
}
#[tauri::command]
fn autostart(app: AppHandle, enabled: bool) -> Response<bool> {
    let launcher = app.autolaunch();
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(message)?;
    launcher.is_enabled().map_err(message)
}
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0)
}
#[tauri::command]
fn download(app: AppHandle, state: State<Shared>) {
    state.prepare(&app);
}
#[tauri::command]
fn stop_dictation(app: AppHandle, state: State<Shared>, epoch: u64, action: Action) {
    state.finish(&app, epoch, action);
}
#[tauri::command]
fn toggle(app: AppHandle, state: State<Shared>) -> Response<()> {
    state
        .start(&app, Job::Dictate { shortcut: false })
        .map(|_| ())
}
#[tauri::command]
fn entries(state: State<Shared>) -> Response<Vec<Entry>> {
    Entry::list(&state.history).map_err(message)
}
#[tauri::command]
async fn copy_text(state: State<'_, Shared>, id: Uuid) -> Response<()> {
    let service = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let item = Entry::read(&service.history, id).map_err(message)?;
        service.copy(&item.text).map_err(message)
    })
    .await
    .map_err(message)?
}
#[tauri::command]
fn remove(state: State<Shared>, id: Uuid) -> Response<()> {
    let s = state.status.lock().unwrap();
    if !matches!(s.phase, "idle" | "failed" | "loading") {
        return Err("Дождитесь окончания обработки".into());
    }
    Entry::read(&state.history, id)
        .and_then(|item| item.delete(&state.history))
        .map_err(message)
}
#[tauri::command]
fn retry(app: AppHandle, state: State<Shared>, id: Uuid) -> Response<()> {
    state.start(&app, Job::Retry(id)).map(|_| ())
}
#[tauri::command]
fn choose(app: AppHandle) {
    let handle = app.clone();
    app.dialog()
        .file()
        .add_filter(
            if app.state::<Shared>().prefs.lock().unwrap().ui_language() == "en" {
                "Audio files"
            } else {
                "Аудиофайлы"
            },
            &[
                "mp3", "wav", "aac", "flac", "m4a", "ogg", "oga", "opus", "mp4", "aiff", "webm",
                "mkv", "caf",
            ],
        )
        .pick_file(move |file| {
            if let Some(file) = file
                && let Ok(path) = file.into_path()
            {
                import(&handle, &path);
            }
        });
}
fn import(app: &AppHandle, path: &Path) {
    if let Err(e) = app
        .state::<Shared>()
        .start(app, Job::Import(path.to_owned()))
    {
        let _ = app.emit("notice", e);
    }
}
fn reveal(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn shortcut(app: &AppHandle) -> Option<u64> {
    match app
        .state::<Shared>()
        .start(app, Job::Dictate { shortcut: true })
    {
        Ok(started) => started,
        Err(err) => {
            let _ = app.emit("notice", err);
            None
        }
    }
}

fn main() {
    // A native Wayland toplevel cannot choose a global position. Prefer
    // XWayland for the non-activating HUD when present. Input still uses portals.
    #[cfg(target_os = "linux")]
    if keys::wayland()
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("GDK_BACKEND").is_none()
    {
        gtk::gdk::set_allowed_backends("x11,wayland");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--toggle") {
                keys::external_toggle(app);
            } else if !args.iter().any(|a| a == "--background") {
                reveal(app);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--background")
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            mounted,
            snapshot,
            save_settings,
            keys::edit_shortcut,
            permissions,
            request_permission,
            autostart,
            quit,
            updates::check_update,
            updates::install_update,
            download,
            toggle,
            stop_dictation,
            hud::hud_bounds,
            entries,
            remove,
            copy_text,
            retry,
            choose
        ])
        .setup(|app| {
            let service = Arc::new(Service::new(app.path().app_local_data_dir()?)?);
            app.manage(service.clone());
            #[cfg(target_os = "linux")]
            platform::prepare_linux(app.handle())?;
            keys::setup(app.handle())?;
            let open = MenuItem::with_id(app, "open", "Открыть Sona", true, None::<&str>)?;
            let record = MenuItem::with_id(
                app,
                "record",
                "Начать / остановить запись",
                true,
                None::<&str>,
            )?;
            let quit = MenuItem::with_id(app, "quit", "Выйти", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &record, &quit])?;
            let labels = TrayLabels([open, record, quit]);
            labels.localize(service.prefs.lock().unwrap().ui_language());
            app.manage(labels);
            let tray = TrayIconBuilder::with_id("sona")
                .icon_templated(tauri::include_image!("icons/tray.png"))
                .tooltip("Sona")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => reveal(app),
                    "record" => {
                        shortcut(app);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app);
            match tray {
                Ok(icon) if !service.prefs.lock().unwrap().show_tray => {
                    icon.set_visible(false)?;
                }
                Err(e) => eprintln!("Tray unavailable: {e}"),
                _ => {}
            }
            if std::env::args_os().any(|arg| arg == "--background" || arg == "--toggle") {
                #[cfg(target_os = "macos")]
                let _ = app
                    .handle()
                    .set_activation_policy(tauri::ActivationPolicy::Accessory);
            } else {
                reveal(app.handle());
            }
            service.prepare(app.handle());
            Ok(())
        })
        .on_window_event(|w, event| {
            if w.label() != "main" {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    w.state::<Shared>()
                        .keys
                        .editing
                        .store(false, Ordering::Relaxed);
                    if w.hide().is_ok() {
                        #[cfg(target_os = "macos")]
                        // Tao's set_dock_visibility ignores hides within a second of a show.
                        let _ = w
                            .app_handle()
                            .set_activation_policy(tauri::ActivationPolicy::Accessory);
                    }
                }
                WindowEvent::DragDrop(event) => {
                    if !matches!(event, DragDropEvent::Over { .. }) {
                        let _ = w.emit("dragging", matches!(event, DragDropEvent::Enter { .. }));
                    }
                    if let DragDropEvent::Drop { paths, .. } = event {
                        if paths.len() == 1 {
                            import(w.app_handle(), &paths[0]);
                        } else {
                            let _ = w.emit("notice", "Добавляйте по одному файлу");
                        }
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("Sona failed to start")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::RunEvent::Reopen { .. }) && !platform::hud_click() {
                reveal(app);
            }
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event
                && code != Some(tauri::RESTART_EXIT_CODE)
                && let Some(state) = app.try_state::<Shared>()
            {
                let phase = state.status.lock().unwrap().phase;
                if matches!(
                    phase,
                    "starting"
                        | "recording"
                        | "finishing"
                        | "processing"
                        | "importing"
                        | "updating"
                ) {
                    api.prevent_exit();
                    reveal(app);
                    let _ = app.emit(
                        "notice",
                        "Перед выходом завершите запись и дождитесь обработки",
                    );
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_defaults_follow_the_os_and_keep_explicit_choices() {
        assert_eq!(language_defaults("ru-RU"), ("ru", "ru"));
        assert_eq!(language_defaults("RU_RU.UTF-8"), ("ru", "ru"));
        assert_eq!(language_defaults("uk-UA"), ("en", "uk"));
        for locale in ["en-GB", "de_DE", "C.UTF-8", ""] {
            assert_eq!(language_defaults(locale), ("en", "en"));
        }
        let fresh = Preferences::default();
        assert_eq!(fresh.ui_language(), system_languages().0);
        assert_eq!(fresh.lang, system_languages().1);
        for language in ["ru", "en"] {
            let saved: Preferences =
                serde_json::from_value(serde_json::json!({"lang":"uk","interface":language}))
                    .unwrap();
            assert_eq!(saved.ui_language(), language);
            assert_eq!(saved.lang, "uk");
        }
    }

    #[test]
    fn retired_follow_setting_keeps_the_rest_of_the_profile() {
        let saved: Preferences = serde_json::from_value(serde_json::json!({
            "hud_position": "follow", "hud_actions": "hover", "lang": "uk",
            "copy_after": true, "onboarded": true
        }))
        .unwrap();
        assert_eq!(saved.hud_position, hud::Position::Cursor);
        assert_eq!(saved.hud_actions, hud::Actions::Hover);
        assert!(saved.copy_after && saved.onboarded);
        assert_eq!(saved.lang, "uk");
        assert_eq!(
            serde_json::to_value(saved).unwrap()["hud_position"],
            "cursor"
        );
    }

    #[test]
    fn old_preferences_keep_language_and_default_to_no_copy() {
        let old: Preferences = serde_json::from_str(r#"{"lang":"uk","auto_paste":false}"#).unwrap();
        assert_eq!(old.lang, "uk");
        assert_eq!(old.hotkey, keys::default_key());
        assert_eq!(old.interface, "system");
        assert!(old.show_tray && !old.onboarded && !old.copy_after);
        let fresh = Preferences::default();
        assert!(!fresh.copy_after);
        assert_eq!(old.hud_position, hud::Position::Bottom);
        assert_eq!(old.hud_actions, hud::Actions::Always);
        assert!(!old.wayland_paste);
        let saved = Preferences {
            copy_after: true,
            ..fresh
        };
        let restored: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(restored.copy_after);
    }
}
