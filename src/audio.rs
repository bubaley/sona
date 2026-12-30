use anyhow::{Context, Result, anyhow, bail, ensure};
use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use hound::{WavReader, WavSpec, WavWriter};
use std::{
    fs::File,
    io::{BufWriter, ErrorKind},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CODEC_TYPE_OPUS, DecoderOptions},
    errors::Error,
    io::MediaSourceStream,
    probe::Hint,
};
use tinyasr::{Event, Models, SAMPLE_RATE, Session, Transcription, Word};

const SR: u32 = SAMPLE_RATE;
type Wav = WavWriter<BufWriter<File>>;

fn writer(path: &Path) -> Result<Wav> {
    Ok(WavWriter::create(
        path,
        WavSpec {
            channels: 1,
            sample_rate: SR,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?)
}

fn write(wav: &mut Wav, samples: &[f32]) -> Result<()> {
    for s in samples {
        wav.write_sample((s.clamp(-1., 1.) * 32767.).round() as i16)?;
    }
    Ok(())
}

// Windowed sinc with a persistent fractional position across input buffers.
struct Resampler {
    rate: u32,
    next: u64,
    input: Vec<f32>,
    kernels: Vec<[f32; 32]>,
}
impl Resampler {
    fn new(rate: u32) -> Result<Self> {
        ensure!(
            (4_000..=384_000).contains(&rate),
            "Неподдерживаемая частота звука"
        );
        let fc = (SR as f32 / rate as f32).min(1.) * 0.94;
        let kernels = (0..128)
            .map(|p| {
                let mut k = std::array::from_fn(|i| {
                    let x = i as f32 - 15. - p as f32 / 128.;
                    let a = std::f32::consts::PI * x;
                    (if a == 0. { fc } else { (fc * a).sin() / a }) * (0.5 + 0.5 * (a / 16.).cos())
                });
                let norm = k.iter().sum::<f32>();
                for v in &mut k {
                    *v /= norm;
                }
                k
            })
            .collect();
        Ok(Self {
            rate,
            next: 0,
            input: vec![0.; 15],
            kernels,
        })
    }
    fn push(&mut self, data: &[f32]) -> Vec<f32> {
        if self.rate == SR {
            return data.to_vec();
        }
        self.input.extend_from_slice(data);
        let mut out = Vec::new();
        let sr = SR as u64;
        while (self.next / sr) as usize + 32 <= self.input.len() {
            let idx = (self.next / sr) as usize;
            let k = &self.kernels[((self.next % sr) * 128 / sr) as usize];
            out.push(
                k.iter()
                    .zip(&self.input[idx..idx + 32])
                    .map(|(a, b)| a * b)
                    .sum(),
            );
            self.next += self.rate as u64;
        }
        let take = (self.next / sr) as usize;
        self.input.drain(..take);
        self.next %= sr;
        out
    }
    fn finish(&mut self) -> Vec<f32> {
        if self.rate == SR {
            vec![]
        } else {
            self.push(&[0.; 16])
        }
    }
}
fn mono(samples: &[f32], channels: usize) -> Vec<f32> {
    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

pub fn import(path: &Path, destination: &Path) -> Result<f64> {
    ensure!(path.is_file(), "Выберите аудиофайл");
    let source = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .format(&hint, source, &Default::default(), &Default::default())
        .context("Не удалось открыть аудиофайл")?
        .format;
    let track = format.default_track().context("Нет звуковой дорожки")?;
    let id = track.id;
    let params = &track.codec_params;
    let mut opus = if params.codec == CODEC_TYPE_OPUS {
        let n = params.channels.context("Нет каналов")?.count();
        ensure!((1..=2).contains(&n), "Opus поддерживается в моно и стерео");
        Some((
            opus_decoder::OpusDecoder::new(48000, n)?,
            vec![0.; 5760 * n],
            n,
        ))
    } else {
        None
    };
    let mut decoder = if opus.is_none() {
        Some(
            symphonia::default::get_codecs()
                .make(params, &DecoderOptions::default())
                .context("Неподдерживаемый аудиокодек")?,
        )
    } else {
        None
    };
    let mut wav = writer(destination)?;
    let mut resampler = None;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != id {
            continue;
        }
        let (samples, rate) = if let Some((decoder, buf, n)) = &mut opus {
            let len = decoder.decode_float(&packet.data, buf, false)?;
            (mono(&buf[..len * *n], *n), 48000)
        } else {
            let audio = decoder.as_mut().unwrap().decode(&packet)?;
            let spec = *audio.spec();
            let mut buf = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
            buf.copy_interleaved_ref(audio);
            (mono(buf.samples(), spec.channels.count()), spec.rate)
        };
        if resampler.is_none() {
            resampler = Some(Resampler::new(rate)?);
        }
        let r = resampler.as_mut().unwrap();
        ensure!(r.rate == rate, "Изменилась частота звука");
        write(&mut wav, &r.push(&samples))?;
    }
    if let Some(mut r) = resampler {
        write(&mut wav, &r.finish())?;
    }
    let duration = wav.duration();
    wav.finalize()?;
    ensure!(duration > 0, "В файле нет звука");
    Ok(duration as f64 / SR as f64)
}

fn append(text: &mut String, words: Vec<Word>) {
    for w in words {
        if !text.is_empty() && !w.join && !w.text.starts_with('\n') && !text.ends_with('\n') {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
}

pub fn transcribe(
    models: &Models,
    lang: &str,
    path: &Path,
    live: Option<String>,
    mut progress: impl FnMut(u8),
) -> Result<String> {
    let mut reader = WavReader::open(path)?;
    let len = reader.duration().max(1) as u64;
    let mut pass =
        Transcription::new(models, lang, tinyasr::DEFAULT_BEAM).map_err(|e| anyhow!(e))?;
    let mut text = String::new();
    let mut iter = reader.samples::<i16>();
    let (mut count, mut percent) = (0, 0);
    loop {
        let samples: Vec<_> = iter
            .by_ref()
            .take(SR as usize * 2)
            .map(|s| s.map(|i| i as f32 / 32768.))
            .collect::<Result<_, _>>()?;
        if samples.is_empty() {
            break;
        }
        pass.push(&samples);
        for words in pass.by_ref() {
            append(&mut text, words);
        }
        count += samples.len() as u64;
        let value = (100 * count / len).min(99) as u8;
        if value != percent {
            progress(value);
            percent = value;
        }
    }
    pass.finish();
    for words in pass {
        append(&mut text, words);
    }
    // TinyASR can return an empty file pass even after a complete live
    // transcription. Never replace committed speech with a blank result.
    select_text(text, len, || match live {
        Some(text) => Ok(text),
        None => replay(models, lang, path),
    })
}

fn select_text(
    file: String,
    samples: u64,
    fallback: impl FnOnce() -> Result<String>,
) -> Result<String> {
    let text = if file.trim().is_empty() {
        fallback()?
    } else {
        file
    };
    if text.trim().is_empty() {
        if samples < SR as u64 {
            bail!("Слишком короткая запись. Попробуйте ещё раз");
        }
        bail!("Не удалось разобрать речь. Аудио в истории");
    }
    Ok(text.trim().to_owned())
}

// Imports and retries have no live session to fall back to. Replay the WAV
// in microphone-sized chunks, keeping memory bounded for long recordings.
fn replay(models: &Models, lang: &str, path: &Path) -> Result<String> {
    let mut reader = WavReader::open(path)?;
    let mut live = Session::new(models, lang, Default::default()).map_err(|e| anyhow!(e))?;
    let mut captions = Captions::default();
    let mut iter = reader.samples::<i16>();
    let mut buffer = Vec::with_capacity(512);
    loop {
        buffer.clear();
        for sample in iter.by_ref().take(512) {
            buffer.push(sample? as f32 / 32768.);
        }
        if buffer.is_empty() {
            break;
        }
        captions.consume(live.push(&buffer));
    }
    Ok(captions.finish(&mut live))
}

#[derive(Default)]
pub struct Captions {
    committed: String,
    partial: String,
}
impl Captions {
    fn consume(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.committed, words);
                    self.partial.clear();
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    append(&mut self.committed, words);
                    self.partial.clear();
                }
                Event::Partial { open, tail } => {
                    self.partial.clear();
                    append(&mut self.partial, open);
                    append(&mut self.partial, tail);
                }
                Event::Eou { .. } => {}
            }
        }
    }

    fn finish(mut self, live: &mut Session<'_>) -> String {
        self.consume(live.finish());
        self.committed
    }

    fn apply(&mut self, events: Vec<Event>) -> String {
        self.consume(events);
        let start = self
            .committed
            .char_indices()
            .rev()
            .nth(255)
            .map_or(0, |(i, _)| i);
        format!("{} {}", &self.committed[start..], self.partial)
            .trim()
            .to_owned()
    }
}

type Chunk = Result<Vec<f32>, String>;
fn stream<T: SizedSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    tx: SyncSender<Chunk>,
    overflow: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let n = usize::from(config.channels);
    let errors = tx.clone();
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            let samples = data
                .chunks_exact(n)
                .map(|c| c.iter().map(|&v| f32::from_sample_(v)).sum::<f32>() / n as f32)
                .collect();
            if tx.try_send(Ok(samples)).is_err() {
                overflow.store(true, Ordering::Relaxed);
            }
        },
        move |err| {
            let _ = errors.try_send(Err(err.to_string()));
        },
        None,
    )?)
}

pub struct Capture {
    pub seconds: f64,
    pub transcript: String,
}

pub fn capture(
    models: &Models,
    lang: &str,
    path: &Path,
    stop: &Receiver<()>,
    mut emit: impl FnMut(f64, f32, &str),
) -> Result<Capture> {
    let device = cpal::default_host()
        .default_input_device()
        .context("Микрофон не найден")?;
    let config = device
        .default_input_config()
        .context("Проверьте доступ к микрофону")?;
    let mut resampler = Resampler::new(config.sample_rate().0)?;
    let mut live = Session::new(models, lang, Default::default()).map_err(|e| anyhow!(e))?;
    let mut captions = Captions::default();
    let (tx, rx) = mpsc::sync_channel(256);
    let overflow = Arc::new(AtomicBool::new(false));
    macro_rules! build {
        ($ty:ty) => {
            stream::<$ty>(&device, &config.config(), tx, overflow.clone())?
        };
    }
    let input = match config.sample_format() {
        SampleFormat::F32 => build!(f32),
        SampleFormat::I16 => build!(i16),
        SampleFormat::U16 => build!(u16),
        SampleFormat::I32 => build!(i32),
        SampleFormat::F64 => build!(f64),
        _ => bail!("Микрофон использует неподдерживаемый формат"),
    };
    let mut wav = writer(path)?;
    input.play().context("Не удалось начать запись")?;
    let mut last = Instant::now();
    let mut last_sound = last;
    let mut last_flush = last;
    let mut peak = 0f32;
    let mut caption = String::new();
    emit(0., 0., "");
    loop {
        if stop.try_recv().is_ok() {
            break;
        }
        ensure!(
            !overflow.load(Ordering::Relaxed),
            "Перегрузка аудиовхода. Сохранена часть записи"
        );
        let chunk = match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(data) => data.map_err(|e| anyhow!("Микрофон отключён: {e}"))?,
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!("Микрофон отключён"),
            Err(_) if last_sound.elapsed().as_secs() >= 6 => {
                bail!("Нет звука. Проверьте доступ к микрофону")
            }
            Err(_) => continue,
        };
        last_sound = Instant::now();
        let pcm = resampler.push(&chunk);
        write(&mut wav, &pcm)?;
        if last_flush.elapsed().as_secs() >= 2 {
            wav.flush()?;
            last_flush = Instant::now();
        }
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
        peak = peak.max((rms * 6.).sqrt().min(1.));
        let events = live.push(&pcm);
        if !events.is_empty() {
            caption = captions.apply(events);
        }
        if last.elapsed().as_millis() >= 38 {
            emit(wav.duration() as f64 / SR as f64, peak, &caption);
            last = Instant::now();
            peak = 0.;
        }
    }
    drop(input);
    for chunk in rx.try_iter().flatten() {
        let pcm = resampler.push(&chunk);
        write(&mut wav, &pcm)?;
        captions.consume(live.push(&pcm));
    }
    let tail = resampler.finish();
    write(&mut wav, &tail)?;
    captions.consume(live.push(&tail));
    let seconds = wav.duration() as f64 / SR as f64;
    wav.finalize()?;
    ensure!(seconds > 0., "Микрофон не передал звук");
    Ok(Capture {
        seconds,
        transcript: captions.finish(&mut live),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resampling_does_not_drift() {
        for rate in [8000, 16000, 22050, 44100, 48000, 96000] {
            let mut r = Resampler::new(rate).unwrap();
            let mut mono = vec![];
            for data in vec![0.4; rate as usize].chunks(157) {
                mono.extend(r.push(data));
            }
            mono.extend(r.finish());
            assert_eq!(mono.len(), 16000);
            assert!(mono[40..15960].iter().all(|v| (v - 0.4).abs() < 0.001));
        }
    }
    #[test]
    #[ignore = "Uses a local test fixture and downloads missing model files"]
    fn actual_speech() -> Result<()> {
        let models = crate::model::prepare(Path::new("models"), |_| {})?;
        let tmp = tempfile::tempdir()?;
        let target = tmp.path().join("normalized.wav");
        for ext in ["wav", "mp3", "m4a", "ogg", "flac"] {
            let path = format!(".cache/voice.{ext}");
            let length = import(Path::new(&path), &target)?;
            ensure!((4.5..5.3).contains(&length), "Unexpected duration {length}");
            let text = transcribe(&models, "ru", &target, None, |_| {})?;
            println!("{ext} {length:.2}s: {text}");
            ensure!(text.to_lowercase().contains("завтра"), "Wrong transcript");
        }
        let mut s = Session::new(&models, "ru", Default::default()).map_err(|e| anyhow!(e))?;
        let mut captions = Captions::default();
        let mut seen = false;
        let pcm = WavReader::open(&target)?
            .samples::<i16>()
            .map(|x| x.unwrap() as f32 / 32768.)
            .collect::<Vec<_>>();
        for chunk in pcm.chunks(1600) {
            let events = s.push(chunk);
            if !events.is_empty() {
                let caption = captions.apply(events);
                if !caption.is_empty() {
                    println!("live: {caption}");
                    seen = true;
                }
            }
        }
        assert!(seen);
        assert!(captions.finish(&mut s).contains("завтра"));
        assert!(replay(&models, "ru", &target)?.contains("завтра"));
        Ok(())
    }

    #[test]
    fn preserve_only_finalized_speech() -> Result<()> {
        let text = "слово ".repeat(120);
        assert_eq!(
            select_text(" ".into(), 64_000, || Ok(text.clone()))?,
            text.trim()
        );
        assert_eq!(
            select_text("Итог".into(), 64_000, || panic!("unnecessary replay"))?,
            "Итог"
        );
        assert!(
            select_text(String::new(), 8_000, || Ok(String::new()))
                .unwrap_err()
                .to_string()
                .contains("короткая")
        );
        assert!(select_text(String::new(), 32_000, || Ok(String::new())).is_err());
        Ok(())
    }
}
