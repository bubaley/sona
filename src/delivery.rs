use crate::platform;
use serde::{Deserialize, Serialize};
use std::{thread, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardMode {
    Always,
    #[default]
    OnFailure,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Insertion {
    Unavailable,
    Sent,
    Confirmed,
}

impl ClipboardMode {
    fn copy(self, result: Insertion) -> bool {
        match self {
            Self::Always => true,
            Self::OnFailure => result != Insertion::Confirmed,
            Self::Never => false,
        }
    }

    pub fn deliver(
        self,
        text: &str,
        target: Option<platform::Target>,
        copy: impl Fn(&str) -> anyhow::Result<()>,
    ) -> &'static str {
        // Windows and X11 cannot confirm acceptance. Prefer their native paste
        // shortcut when the user already wants a clipboard copy in that case.
        let via_clipboard = !cfg!(target_os = "macos") && self != Self::Never;
        let mut copied = via_clipboard && copy(text).is_ok();
        let result = if let Some(target) = target {
            thread::sleep(Duration::from_millis(140));
            platform::insert(target, text, copied)
        } else {
            Insertion::Unavailable
        };
        if !via_clipboard && self.copy(result) {
            copied = copy(text).is_ok();
        }
        match (result, copied) {
            (Insertion::Confirmed, true) => "Вставлено и скопировано",
            (Insertion::Confirmed, false) if self == Self::Always => {
                "Вставлено · Не удалось скопировать"
            }
            (Insertion::Confirmed, false) => "Текст вставлен",
            (Insertion::Sent, true) => "Текст скопирован · Проверьте вставку",
            (Insertion::Sent, false) => "Проверьте вставку · Текст в истории",
            (Insertion::Unavailable, true) if cfg!(target_os = "macos") => "Текст скопирован · ⌘V",
            (Insertion::Unavailable, true) => "Текст скопирован · Ctrl+V",
            (Insertion::Unavailable, false) if self != Self::Never => {
                "Не удалось скопировать · Текст в истории"
            }
            _ => "Текст в истории",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_policy() {
        for result in [
            Insertion::Confirmed,
            Insertion::Sent,
            Insertion::Unavailable,
        ] {
            assert!(ClipboardMode::Always.copy(result));
            assert_eq!(
                ClipboardMode::OnFailure.copy(result),
                result != Insertion::Confirmed
            );
            assert!(!ClipboardMode::Never.copy(result));
        }
        assert_eq!(
            ClipboardMode::Never.deliver("hello", None, |_| panic!()),
            "Текст в истории"
        );
    }
}
