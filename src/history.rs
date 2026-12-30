use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub created: u64,
    pub filename: Option<String>,
    pub lang: String,
    pub seconds: f64,
    pub text: String,
    pub error: Option<String>,
}

impl Entry {
    pub fn new(lang: String, filename: Option<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            created: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            filename,
            lang,
            seconds: 0.,
            text: String::new(),
            error: None,
        }
    }
    pub fn audio(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.wav", self.id))
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(dir.join(format!("{}.json", self.id)))?;
        Ok(())
    }
    pub fn read(dir: &Path, id: Uuid) -> Result<Self> {
        let item: Self = serde_json::from_slice(&fs::read(dir.join(format!("{id}.json")))?)?;
        ensure!(item.id == id, "Неверная запись");
        Ok(item)
    }
    pub fn list(dir: &Path) -> Result<Vec<Self>> {
        let mut items = Vec::new();
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_none_or(|s| s != "json") {
                continue;
            }
            if let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse().ok())
                && let Ok(item) = Self::read(dir, id)
            {
                items.push(item)
            }
        }
        items.sort_by_key(|x| std::cmp::Reverse(x.created));
        Ok(items)
    }
    pub fn delete(&self, dir: &Path) -> Result<()> {
        let path = self.audio(dir);
        if path.exists() {
            fs::remove_file(path)?;
        }
        fs::remove_file(dir.join(format!("{}.json", self.id)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_keeps_failed_items_and_never_touches_source() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let original = root.join("voice.wav");
        fs::write(&original, b"original")?;
        let mut first = Entry::new("ru".into(), Some("voice.wav".into()));
        first.created = 1;
        first.error = Some("Не удалось разобрать речь".into());
        fs::write(first.audio(root), b"audio")?;
        first.save(root)?;
        let second = Entry::new("ru".into(), None);
        second.save(root)?;
        let list = Entry::list(root)?;
        assert_eq!(list.len(), 2);
        assert!(list[1].error.is_some());
        assert_eq!(list[0].id, second.id);
        first.text = "Готово".into();
        first.error = None;
        first.save(root)?;
        assert_eq!(Entry::read(root, first.id)?.text, "Готово");
        first.delete(root)?;
        assert!(!first.audio(root).exists());
        assert_eq!(Entry::list(root)?.len(), 1);
        assert_eq!(fs::read(&original)?, b"original");
        Ok(())
    }
}
