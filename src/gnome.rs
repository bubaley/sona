//! GNOME without the GlobalShortcuts portal: manage one named custom
//! command, only on explicit Save. Never replace another application's entry.
use crate::Response;
use gtk::gio::{Settings, SettingsSchemaSource, prelude::*};

const MEDIA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const CUSTOM: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const LIST: &str = "custom-keybindings";
const SLOT: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/sona-dictation/";
const NAME: &str = "Sona · Dictation";
const FAILED: &str = "Не удалось сохранить сочетание в GNOME";

pub fn desktop() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|s| s.split(':').any(|p| p.eq_ignore_ascii_case("gnome")))
}
fn settings() -> Option<(Settings, Settings)> {
    if !desktop() {
        return None;
    }
    let source = SettingsSchemaSource::default()?;
    source.lookup(MEDIA, true)?;
    source.lookup(CUSTOM, true)?;
    Some((Settings::new(MEDIA), Settings::with_path(CUSTOM, SLOT)))
}
pub fn supported() -> bool {
    settings().is_some()
}
pub fn open_keyboard() -> bool {
    if !supported() {
        return false;
    }
    std::process::Command::new("gnome-control-center")
        .arg("keyboard")
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .is_ok()
}
pub fn command() -> Option<String> {
    let path = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok())?;
    if !path.is_absolute() {
        return None;
    }
    Some(format!(
        "{} --toggle",
        gtk::glib::shell_quote(path).to_str()?
    ))
}
fn accelerator(key: &str) -> String {
    key.split('+')
        .map(|s| match s {
            "Ctrl" => "<Control>".into(),
            "Super" => "<Super>".into(),
            "Alt" => "<Alt>".into(),
            "Shift" => "<Shift>".into(),
            "Space" => "space".into(),
            "Enter" => "Return".into(),
            "Backquote" => "grave".into(),
            "BracketLeft" => "bracketleft".into(),
            "BracketRight" => "bracketright".into(),
            "Semicolon" => "semicolon".into(),
            "Quote" => "apostrophe".into(),
            "Backslash" => "backslash".into(),
            "Equal" => "equal".into(),
            "Slash" => "slash".into(),
            "Period" => "period".into(),
            "Comma" => "comma".into(),
            "Minus" => "minus".into(),
            _ if s.starts_with("Key") => s[3..].to_ascii_lowercase(),
            _ if s.starts_with("Numpad") => format!("KP_{}", &s[6..]),
            _ => s
                .trim_start_matches("Arrow")
                .trim_start_matches("Digit")
                .to_string(),
        })
        .collect()
}
pub fn registered(key: &str) -> bool {
    let Some((media, custom)) = settings() else {
        return false;
    };
    media.strv(LIST).iter().any(|s| s.as_str() == SLOT)
        && custom.string("name") == NAME
        && Some(custom.string("command").as_str()) == command().as_deref()
        && custom.string("binding") == accelerator(key)
}

pub fn register(key: &str) -> Response<()> {
    let (media, custom) = settings().ok_or(FAILED)?;
    let command = command().ok_or(FAILED)?;
    let binding = accelerator(key);
    let mut list = media
        .strv(LIST)
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let present = list.iter().any(|s| s == SLOT);
    if (present || !custom.string("command").is_empty()) && custom.string("name") != NAME {
        return Err(FAILED.into());
    }
    let target = gtk::accelerator_parse(&binding);
    if target.0 == 0
        || list.iter().filter(|s| s.as_str() != SLOT).any(|s| {
            let item = Settings::with_path(CUSTOM, s);
            gtk::accelerator_parse(&item.string("binding")) == target
        })
    {
        return Err("Сочетание занято или недоступно. Выберите другое.".into());
    }
    if !present && !media.is_writable(LIST) {
        return Err(FAILED.into());
    }
    custom.delay();
    for (name, value) in [("name", NAME), ("command", &command), ("binding", &binding)] {
        custom.set_string(name, value).map_err(|_| FAILED)?;
    }
    custom.apply();
    if !present {
        list.push(SLOT.into());
        media.set_strv(LIST, list).map_err(|_| FAILED)?;
    }
    Ok(())
}
