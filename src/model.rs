use anyhow::{Context, Result, anyhow, ensure};
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tinyasr::{Files, Models};

const BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
const ASSETS: [(&str, u64, &str); 3] = [
    (
        "en-ru-uk.tzf.gz",
        33400935,
        "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
    ),
    (
        "silero_vad.onnx.gz",
        1936861,
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    ),
    (
        "tinypar.tpar.gz",
        714826,
        "cc84c450dd4e4fd84932e09f1e4154cced22ce2026a2e949d26ceeca072a4d50",
    ),
];

fn unpack(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    GzDecoder::new(fs::File::open(path)?).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn prepare(dir: &Path, mut progress: impl FnMut(u8)) -> Result<Models> {
    fs::create_dir_all(dir)?;
    let total: u64 = ASSETS.iter().map(|a| a.1).sum();
    let mut done = 0;
    let mut previous = 0;
    for (name, size, hash) in ASSETS {
        let path = dir.join(name);
        let valid = path.metadata().is_ok_and(|m| m.len() == size)
            && format!("{:x}", Sha256::digest(fs::read(&path)?)) == hash;
        if !valid {
            let client = Client::builder()
                .connect_timeout(Duration::from_secs(20))
                .timeout(Duration::from_secs(600))
                .build()?;
            let mut response = client
                .get(format!("{BASE}/{name}"))
                .send()
                .context("Нет связи с Hugging Face")?
                .error_for_status()?;
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            let mut part = 0;
            let mut digest = Sha256::new();
            let mut buffer = [0; 65536];
            loop {
                let n = response.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                part += n as u64;
                ensure!(part <= size, "Лишние данные в {name}");
                file.write_all(&buffer[..n])?;
                digest.update(&buffer[..n]);
                let value = ((done + part) * 100 / total) as u8;
                if value != previous {
                    progress(value);
                    previous = value;
                }
            }
            ensure!(
                part == size && format!("{:x}", digest.finalize()) == hash,
                "Файл {name} повреждён"
            );
            file.as_file().sync_all()?;
            file.persist(path)?;
        }
        done += size;
    }
    progress(100);
    let load = |i: usize| unpack(&dir.join(ASSETS[i].0));
    let mut models = Models::load(Files {
        asr: &load(0)?,
        vad: &load(1)?,
    })
    .map_err(|e| anyhow!(e))?;
    models.set_para(Some(&load(2)?)).map_err(|e| anyhow!(e))?;
    models.set_threads(std::thread::available_parallelism().map_or(2, |n| n.get().min(4)));
    Ok(models)
}
