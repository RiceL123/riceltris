//! Sound for the terminal frontend without linking an audio library (which
//! would break the static Linux release builds): samples come from
//! `riceltris_core::sfx`, are mixed on a thread and streamed as raw PCM to
//! whichever system player exists (PipeWire `pw-cat`, ALSA `aplay`,
//! PulseAudio `paplay`). macOS plays each cue with `afplay`. Windows: silent.
//!
//! Sound packs: `~/.config/riceltris/sounds/PACK/` holding audio files (wav,
//! ogg, mp3, flac) named after the sound they replace, TETR.IO PLUS style:
//! `harddrop.ogg`, `clearquad.wav`, `combo_5.mp3`, ... (see
//! `riceltris_core::sfx::cue_for_file`). Sounds a pack lacks stay built in.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use riceltris_core::sfx::{self, Cue, SAMPLE_RATE};

/// Samples queued ahead of real time: enough to ride out scheduling jitter,
/// small enough that sounds feel immediate.
const LEAD: Duration = Duration::from_millis(40);
const CHUNK: usize = SAMPLE_RATE as usize / 200; // 5 ms

#[allow(dead_code)] // `Stream` is unused on macOS/Windows, `Files` off macOS
enum Backend {
    /// Mixer thread streaming to a raw-PCM player.
    Stream(Sender<Arc<Vec<f32>>>),
    /// One `afplay` per cue (macOS), from WAV files written on first use.
    Files(std::path::PathBuf),
    None,
}

pub struct Audio {
    backend: Backend,
    /// Current sound pack: (cue name, variant or any) -> mono samples.
    pack: HashMap<(&'static str, Option<u32>), Arc<Vec<f32>>>,
    cache: HashMap<Cue, Arc<Vec<f32>>>,
    /// 0..=1; 0 mutes.
    pub volume: f32,
    /// Cues already played this frame (instant ARR can emit many moves at once).
    frame: HashSet<Cue>,
}

fn players() -> Vec<Vec<String>> {
    let rate = SAMPLE_RATE.to_string();
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    vec![
        v(&["pw-cat", "--playback", "--raw", "--format", "s16", "--rate", &rate, "--channels", "1", "--latency", "20ms", "-"]),
        v(&["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", &rate, "-c", "1", "--buffer-time=40000", "-"]),
        v(&["paplay", "--raw", "--format=s16le", &format!("--rate={rate}"), "--channels=1", "--latency-msec=30"]),
    ]
}

fn spawn_player() -> Option<Child> {
    for cmd in players() {
        let child = Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { continue };
        // A player that can't open the device exits at once: try the next one.
        std::thread::sleep(Duration::from_millis(60));
        if matches!(child.try_wait(), Ok(None)) {
            return Some(child);
        }
    }
    None
}

fn mixer(mut child: Child, rx: Receiver<Arc<Vec<f32>>>) {
    let Some(mut stdin) = child.stdin.take() else { return };
    let mut voices: Vec<(Arc<Vec<f32>>, usize)> = Vec::new();
    let start = Instant::now();
    let mut written: u64 = 0;
    let mut buf = vec![0f32; CHUNK];
    loop {
        loop {
            match rx.try_recv() {
                Ok(s) => voices.push((s, 0)),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    drop(stdin);
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
            }
        }
        // Stay just ahead of the clock (the pipe would otherwise buffer ~0.7 s).
        let ahead = Duration::from_secs_f64(written as f64 / SAMPLE_RATE as f64).saturating_sub(start.elapsed());
        if ahead > LEAD {
            std::thread::sleep((ahead - LEAD).min(Duration::from_millis(5)));
            continue;
        }
        // After a stall (suspend, debugger), don't try to catch up with silence.
        if ahead.is_zero() {
            written = (start.elapsed().as_secs_f64() * SAMPLE_RATE as f64) as u64;
        }
        buf.iter_mut().for_each(|s| *s = 0.0);
        for (samples, pos) in &mut voices {
            let n = (samples.len() - *pos).min(CHUNK);
            for i in 0..n {
                buf[i] += samples[*pos + i];
            }
            *pos += n;
        }
        voices.retain(|(s, p)| *p < s.len());
        if stdin.write_all(&sfx::to_s16le(&buf, 1.0)).is_err() {
            return; // player died
        }
        written += CHUNK as u64;
    }
}

impl Audio {
    pub fn new(volume: f32) -> Self {
        let mut a =
            Self { backend: Backend::None, pack: HashMap::new(), cache: HashMap::new(), volume, frame: HashSet::new() };
        if volume > 0.0 {
            a.start();
        }
        a
    }

    fn start(&mut self) {
        if !matches!(self.backend, Backend::None) {
            return;
        }
        if cfg!(target_os = "macos") {
            let dir = std::env::temp_dir().join(format!("riceltris-sfx-{}", std::process::id()));
            if std::fs::create_dir_all(&dir).is_ok() {
                self.backend = Backend::Files(dir);
            }
            return;
        }
        if cfg!(windows) {
            return;
        }
        if let Some(child) = spawn_player() {
            let (tx, rx) = channel();
            std::thread::Builder::new().name("audio".into()).spawn(move || mixer(child, rx)).ok();
            self.backend = Backend::Stream(tx);
        }
    }

    /// False when no audio output could be found.
    pub fn available(&self) -> bool {
        !matches!(self.backend, Backend::None)
    }

    pub fn set_volume(&mut self, volume: f32) {
        if (volume - self.volume).abs() > f32::EPSILON {
            self.cache.clear(); // samples are pre-scaled by volume
        }
        self.volume = volume;
        if volume > 0.0 {
            self.start();
        }
    }

    /// Switches to sound pack `name` ("" = built-in). Returns how many files
    /// it replaced, or why it couldn't load.
    pub fn load_pack(&mut self, name: &str) -> Result<usize, String> {
        self.pack.clear();
        self.cache.clear();
        if name.is_empty() {
            return Ok(0);
        }
        let dir = packs_dir().ok_or("no config directory")?.join(name);
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries.flatten() {
            let p = e.path();
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
            let Some((cue, variant)) = sfx::cue_for_file(stem) else { continue };
            if let Some(samples) = decode(&p) {
                self.pack.insert((cue, variant), Arc::new(samples));
            }
        }
        Ok(self.pack.len())
    }

    /// The pack's sound for a cue: exact variant, any-variant file, else the
    /// closest lower variant (e.g. combo_16 for combo 20).
    fn pack_sound(&self, cue: Cue) -> Option<Arc<Vec<f32>>> {
        if let Some(s) = self.pack.get(&(cue.name, Some(cue.variant))).or_else(|| self.pack.get(&(cue.name, None))) {
            return Some(s.clone());
        }
        self.pack
            .iter()
            .filter(|((n, v), _)| *n == cue.name && v.is_some_and(|v| v <= cue.variant))
            .max_by_key(|((_, v), _)| *v)
            .map(|(_, s)| s.clone())
    }

    /// Call once per frame before playing that frame's cues.
    pub fn new_frame(&mut self) {
        self.frame.clear();
    }

    pub fn play(&mut self, cue: Cue) {
        if self.volume <= 0.0 || !self.frame.insert(cue) {
            return;
        }
        let vol = self.volume;
        let samples = match self.cache.get(&cue) {
            Some(s) => s.clone(),
            None => {
                let src = self.pack_sound(cue).unwrap_or_else(|| Arc::new(sfx::render(cue.name, cue.variant)));
                let s: Arc<Vec<f32>> = Arc::new(src.iter().map(|s| s * vol).collect());
                self.cache.insert(cue, s.clone());
                s
            }
        };
        match &self.backend {
            Backend::Stream(tx) => {
                let _ = tx.send(samples);
            }
            Backend::Files(dir) => {
                let path = dir.join(format!("{}-{}-{}.wav", cue.name, cue.variant, (vol * 100.0) as u32));
                if !path.exists() {
                    let _ = std::fs::write(&path, wav(&samples));
                }
                let _ = Command::new("afplay").arg(&path).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            }
            Backend::None => {}
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Backend::Files(dir) = &self.backend {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub fn packs_dir() -> Option<std::path::PathBuf> {
    crate::settings::path().and_then(|p| p.parent().map(|d| d.join("sounds")))
}

/// Sound pack folders (sorted).
pub fn list_packs() -> Vec<String> {
    let Some(dir) = packs_dir() else { return Vec::new() };
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();
    v.sort();
    v
}

/// Decodes an audio file to mono f32 at `SAMPLE_RATE` (None if unreadable).
pub fn decode(path: &std::path::Path) -> Option<Vec<f32>> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .ok()?;
    let mut format = probed.format;
    let track = format.default_track()?;
    let track_id = track.id;
    let rate = track.codec_params.sample_rate?;
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;
    let mut mono = Vec::new();
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(buf) = dec.decode(&packet) else { continue };
        let spec = *buf.spec();
        let ch = spec.channels.count().max(1);
        let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        sb.copy_interleaved_ref(buf);
        for frame in sb.samples().chunks(ch) {
            mono.push(frame.iter().sum::<f32>() / ch as f32);
        }
        if mono.len() > rate as usize * 10 {
            break; // a sound effect, not a song: cap at 10 s
        }
    }
    if mono.is_empty() {
        return None;
    }
    Some(resample(&mono, rate, SAMPLE_RATE))
}

/// Linear resampling (fine for short effects).
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let n = (input.len() as u64 * to as u64 / from as u64) as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * from as f64 / to as f64;
            let j = pos as usize;
            let t = (pos - j as f64) as f32;
            let a = input[j.min(input.len() - 1)];
            let b = input[(j + 1).min(input.len() - 1)];
            a + (b - a) * t
        })
        .collect()
}

/// A mono 16-bit WAV file.
fn wav(samples: &[f32]) -> Vec<u8> {
    let data = sfx::to_s16le(samples, 1.0);
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend(b"RIFF");
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // mono
    out.extend(SAMPLE_RATE.to_le_bytes());
    out.extend((SAMPLE_RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_and_resamples_wav() {
        // A 22050 Hz WAV written by `wav` (which writes SAMPLE_RATE): patch the rate.
        let mut w = super::wav(&vec![0.5; 2205]);
        w[24..28].copy_from_slice(&22050u32.to_le_bytes());
        w[28..32].copy_from_slice(&44100u32.to_le_bytes());
        let p = std::env::temp_dir().join(format!("riceltris-decode-{}.wav", std::process::id()));
        std::fs::write(&p, &w).unwrap();
        let s = super::decode(&p).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert!((s.len() as i64 - 4410).abs() <= 2, "{}", s.len());
        assert!((s[100] - 0.5).abs() < 0.01);
    }

    #[test]
    fn wav_header_is_consistent() {
        let w = super::wav(&[0.0; 100]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 200);
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
    }
}
