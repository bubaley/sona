use crate::{Service, platform};
use std::{thread, time::Duration};

#[derive(Default)]
pub struct Delivery {
    pub sent: bool,
    pub copied: bool,
    pub restore_failed: bool,
}

impl Delivery {
    fn message(&self, keep: bool) -> &'static str {
        if self.restore_failed {
            return "Не удалось восстановить буфер обмена";
        }
        match (self.sent, self.copied) {
            (true, true) => "Текст скопирован",
            (true, false) if keep => "Не удалось скопировать · Текст в истории",
            (true, false) => "Вставка отправлена",
            (false, true) if cfg!(target_os = "macos") => "Текст скопирован · ⌘V",
            (false, true) => "Текст скопирован · Ctrl+V",
            (false, false) => "Нет вставки · Текст в истории",
        }
    }
}

impl Service {
    pub fn deliver(&self, text: &str, shortcut: bool, keep: bool) -> &'static str {
        if !shortcut {
            return if !keep {
                "Текст в истории"
            } else if self.copy(text).is_ok() {
                "Текст скопирован"
            } else {
                "Не удалось скопировать · Текст в истории"
            };
        }
        // Give the shortcut modifiers time to come up. The current caret is
        // the destination even if the user moved it during the dictation.
        thread::sleep(Duration::from_millis(140));
        platform::paste(text, keep, &self.clipboard).message(keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_retained_copy_is_announced() {
        for sent in [true, false] {
            for copied in [true, false] {
                let result = Delivery {
                    sent,
                    copied,
                    restore_failed: false,
                };
                assert_eq!(
                    result.message(copied).starts_with("Текст скопирован"),
                    copied
                );
            }
        }
    }
}
