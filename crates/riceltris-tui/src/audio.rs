use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use riceltris_core::sfx::{self, Cue, SAMPLE_RATE};

pub use output::UNAVAILABLE_HINT;

const SCHEDULE_AHEAD: Duration = Duration::from_millis(40);
const CHUNK_SAMPLES: usize = SAMPLE_RATE as usize / 200;
const MAX_SOUND_SECONDS: usize = 10;
const SINC_ZERO_CROSSINGS: usize = 16;

type Samples = Arc<Vec<f32>>;

pub const VOICE_PREFIX: &str = "voice:";

pub struct Audio {
    voice: sfx::Voice,
    mixer: Option<Sender<Samples>>,
    pack: HashMap<(&'static str, Option<u32>), Samples>,
    volume_scaled: HashMap<Cue, Samples>,
    volume: f32,
    played_this_frame: HashSet<Cue>,
}

fn mix(mut out: output::Output, rx: Receiver<Samples>) {
    let mut voices: Vec<(Samples, usize)> = Vec::new();
    let start = Instant::now();
    let mut written: u64 = 0;
    let mut buf = [0f32; CHUNK_SAMPLES];
    loop {
        loop {
            match rx.try_recv() {
                Ok(s) => voices.push((s, 0)),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let written_time = Duration::from_secs_f64(written as f64 / SAMPLE_RATE as f64);
        let ahead = written_time.saturating_sub(start.elapsed());
        if ahead > SCHEDULE_AHEAD {
            std::thread::sleep((ahead - SCHEDULE_AHEAD).min(Duration::from_millis(5)));
            continue;
        }
        if ahead.is_zero() {
            written = (start.elapsed().as_secs_f64() * SAMPLE_RATE as f64) as u64;
        }
        buf.fill(0.0);
        for (samples, pos) in &mut voices {
            let n = (samples.len() - *pos).min(CHUNK_SAMPLES);
            for (o, s) in buf.iter_mut().zip(&samples[*pos..*pos + n]) {
                *o += s;
            }
            *pos += n;
        }
        voices.retain(|(s, p)| *p < s.len());
        if out.write(&sfx::to_s16le(&buf, 1.0)).is_err() {
            return;
        }
        written += CHUNK_SAMPLES as u64;
    }
}

impl Audio {
    pub fn new(volume: f32) -> Self {
        let mut a = Self {
            mixer: None,
            voice: sfx::Voice::default(),
            pack: HashMap::new(),
            volume_scaled: HashMap::new(),
            volume,
            played_this_frame: HashSet::new(),
        };
        if volume > 0.0 {
            a.start();
        }
        a
    }

    fn start(&mut self) {
        if self.mixer.is_some() {
            return;
        }
        let Some(out) = output::Output::open() else { return };
        let (tx, rx) = channel();
        if std::thread::Builder::new().name("audio".into()).spawn(move || mix(out, rx)).is_ok() {
            self.mixer = Some(tx);
        }
    }

    pub fn available(&self) -> bool {
        self.mixer.is_some()
    }

    pub fn set_volume(&mut self, volume: f32) {
        if (volume - self.volume).abs() > f32::EPSILON {
            self.volume_scaled.clear();
        }
        self.volume = volume;
        if volume > 0.0 {
            self.start();
        }
    }

    pub fn load_pack(&mut self, name: &str) -> Result<usize, String> {
        self.pack.clear();
        self.volume_scaled.clear();
        self.voice = sfx::Voice::default();
        if name.is_empty() {
            return Ok(0);
        }
        if let Some(v) = name.strip_prefix(VOICE_PREFIX) {
            self.voice = sfx::Voice::from_name(v).ok_or_else(|| format!("unknown voice {v}"))?;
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

    fn pack_sound(&self, cue: Cue) -> Option<Samples> {
        if let Some(s) = self.pack.get(&(cue.name, Some(cue.variant))).or_else(|| self.pack.get(&(cue.name, None))) {
            return Some(s.clone());
        }
        self.pack
            .iter()
            .filter(|((n, v), _)| *n == cue.name && v.is_some_and(|v| v <= cue.variant))
            .max_by_key(|((_, v), _)| *v)
            .map(|(_, s)| s.clone())
    }

    pub fn new_frame(&mut self) {
        self.played_this_frame.clear();
    }

    pub fn play(&mut self, cue: Cue) {
        if self.volume <= 0.0 || !self.played_this_frame.insert(cue) {
            return;
        }
        let Some(mixer) = &self.mixer else { return };
        let vol = self.volume;
        let samples = match self.volume_scaled.get(&cue) {
            Some(s) => s.clone(),
            None => {
                let src = self.pack_sound(cue).unwrap_or_else(|| Arc::new(sfx::render_voice(self.voice, cue.name, cue.variant)));
                let s: Samples = Arc::new(src.iter().map(|s| s * vol).collect());
                self.volume_scaled.insert(cue, s.clone());
                s
            }
        };
        if mixer.send(samples).is_err() {
            self.mixer = None;
        }
    }
}

pub fn packs_dir() -> Option<PathBuf> {
    crate::settings::path().and_then(|p| p.parent().map(|d| d.join("sounds")))
}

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

pub fn decode(path: &Path) -> Option<Vec<f32>> {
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
    let max_len = rate as usize * MAX_SOUND_SECONDS;
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;
    let mut mono = Vec::new();
    while mono.len() < max_len {
        let Ok(packet) = format.next_packet() else { break };
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(buf) = dec.decode(&packet) else { continue };
        let spec = *buf.spec();
        let ch = spec.channels.count().max(1);
        let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        sb.copy_interleaved_ref(buf);
        mono.extend(sb.samples().chunks(ch).map(|frame| frame.iter().sum::<f32>() / ch as f32));
    }
    mono.truncate(max_len);
    if mono.is_empty() {
        return None;
    }
    Some(resample(&mono, rate, SAMPLE_RATE))
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

fn blackman(t: f64) -> f64 {
    if t.abs() >= 1.0 {
        return 0.0;
    }
    let x = PI * (t + 1.0);
    0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
}

fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let step = from as f64 / to as f64;
    let cutoff = (to as f64 / from as f64).min(1.0);
    let half_width = SINC_ZERO_CROSSINGS as f64 / cutoff;
    let last = input.len() as isize - 1;
    let n = (input.len() as u64 * to as u64 / from as u64) as usize;
    (0..n)
        .map(|i| {
            let center = i as f64 * step;
            let lo = ((center - half_width).ceil() as isize).max(0);
            let hi = ((center + half_width).floor() as isize).min(last);
            (lo..=hi)
                .map(|j| {
                    let x = j as f64 - center;
                    input[j as usize] as f64 * cutoff * sinc(cutoff * x) * blackman(x / half_width)
                })
                .sum::<f64>() as f32
        })
        .collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
mod output {
    use std::io::{self, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::time::Duration;

    use riceltris_core::sfx::SAMPLE_RATE;

    pub const UNAVAILABLE_HINT: &str = "no audio player found (pw-cat / aplay / paplay)";

    const DEVICE_OPEN_GRACE: Duration = Duration::from_millis(60);

    fn players() -> [Vec<String>; 3] {
        let rate = SAMPLE_RATE.to_string();
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        [
            v(&["pw-cat", "--playback", "--raw", "--format", "s16", "--rate", &rate, "--channels", "1", "--latency", "20ms", "-"]),
            v(&["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", &rate, "-c", "1", "--buffer-time=40000", "-"]),
            v(&["paplay", "--raw", "--format=s16le", &format!("--rate={rate}"), "--channels=1", "--latency-msec=30"]),
        ]
    }

    pub struct Output {
        player: Child,
        stdin: ChildStdin,
    }

    impl Output {
        pub fn open() -> Option<Self> {
            players().into_iter().find_map(|cmd| {
                let mut player = Command::new(&cmd[0])
                    .args(&cmd[1..])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()?;
                std::thread::sleep(DEVICE_OPEN_GRACE);
                let opened_device = matches!(player.try_wait(), Ok(None));
                match player.stdin.take() {
                    Some(stdin) if opened_device => Some(Output { player, stdin }),
                    _ => {
                        Output::stop(&mut player);
                        None
                    }
                }
            })
        }

        pub fn write(&mut self, pcm: &[u8]) -> io::Result<()> {
            self.stdin.write_all(pcm)
        }

        fn stop(player: &mut Child) {
            if player.kill().is_ok() {
                player.wait().ok();
            }
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            Output::stop(&mut self.player);
        }
    }
}

#[cfg(target_os = "macos")]
mod output {
    use std::ffi::c_void;
    use std::io;
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use riceltris_core::sfx::SAMPLE_RATE;

    pub const UNAVAILABLE_HINT: &str = "no audio output device";

    const BUFFERS: usize = 16;
    const CHUNK_BYTES: usize = super::CHUNK_SAMPLES * 2;
    const OUTPUT_STALL_TIMEOUT: Duration = Duration::from_secs(1);
    const LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
    const FLAG_SIGNED_INTEGER: u32 = 1 << 2;
    const FLAG_PACKED: u32 = 1 << 3;

    type OsStatus = i32;
    type AudioQueueRef = *mut c_void;
    type AudioQueueBufferRef = *mut AudioQueueBuffer;
    type OutputCallback = extern "C" fn(*mut c_void, AudioQueueRef, AudioQueueBufferRef);

    #[repr(C)]
    struct AudioStreamBasicDescription {
        sample_rate: f64,
        format_id: u32,
        format_flags: u32,
        bytes_per_packet: u32,
        frames_per_packet: u32,
        bytes_per_frame: u32,
        channels_per_frame: u32,
        bits_per_channel: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct AudioQueueBuffer {
        audio_data_bytes_capacity: u32,
        audio_data: *mut c_void,
        audio_data_byte_size: u32,
    }

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioQueueNewOutput(
            format: *const AudioStreamBasicDescription,
            callback: OutputCallback,
            user_data: *mut c_void,
            run_loop: *const c_void,
            run_loop_mode: *const c_void,
            flags: u32,
            queue: *mut AudioQueueRef,
        ) -> OsStatus;
        fn AudioQueueAllocateBuffer(queue: AudioQueueRef, capacity: u32, buffer: *mut AudioQueueBufferRef) -> OsStatus;
        fn AudioQueueEnqueueBuffer(
            queue: AudioQueueRef,
            buffer: AudioQueueBufferRef,
            packet_descriptions: u32,
            descriptions: *const c_void,
        ) -> OsStatus;
        fn AudioQueueStart(queue: AudioQueueRef, start_time: *const c_void) -> OsStatus;
        fn AudioQueueDispose(queue: AudioQueueRef, immediate: u8) -> OsStatus;
    }

    struct FreeBuffer(AudioQueueBufferRef);

    unsafe impl Send for FreeBuffer {}

    extern "C" fn recycle(user_data: *mut c_void, _queue: AudioQueueRef, buffer: AudioQueueBufferRef) {
        let free = unsafe { &*(user_data as *const Sender<FreeBuffer>) };
        free.send(FreeBuffer(buffer)).ok();
    }

    fn check(status: OsStatus) -> io::Result<()> {
        if status == 0 { Ok(()) } else { Err(io::Error::other(format!("AudioQueue error {status}"))) }
    }

    pub struct Output {
        queue: AudioQueueRef,
        recycler: *mut Sender<FreeBuffer>,
        free: Receiver<FreeBuffer>,
        started: bool,
    }

    unsafe impl Send for Output {}

    impl Output {
        pub fn open() -> Option<Self> {
            let format = AudioStreamBasicDescription {
                sample_rate: SAMPLE_RATE as f64,
                format_id: LINEAR_PCM,
                format_flags: FLAG_SIGNED_INTEGER | FLAG_PACKED,
                bytes_per_packet: 2,
                frames_per_packet: 1,
                bytes_per_frame: 2,
                channels_per_frame: 1,
                bits_per_channel: 16,
                reserved: 0,
            };
            let (tx, free) = channel();
            let recycler = Box::into_raw(Box::new(tx));
            let mut queue = null_mut();
            let status =
                unsafe { AudioQueueNewOutput(&format, recycle, recycler.cast(), null(), null(), 0, &mut queue) };
            if check(status).is_err() {
                drop(unsafe { Box::from_raw(recycler) });
                return None;
            }
            let out = Output { queue, recycler, free, started: false };
            for _ in 0..BUFFERS {
                let mut buffer = null_mut();
                check(unsafe { AudioQueueAllocateBuffer(queue, CHUNK_BYTES as u32, &mut buffer) }).ok()?;
                unsafe { &*recycler }.send(FreeBuffer(buffer)).ok()?;
            }
            Some(out)
        }

        pub fn write(&mut self, pcm: &[u8]) -> io::Result<()> {
            let FreeBuffer(buffer) =
                self.free.recv_timeout(OUTPUT_STALL_TIMEOUT).map_err(|_| io::Error::other("audio output stalled"))?;
            unsafe {
                let len = pcm.len().min((*buffer).audio_data_bytes_capacity as usize);
                std::ptr::copy_nonoverlapping(pcm.as_ptr(), (*buffer).audio_data.cast::<u8>(), len);
                (*buffer).audio_data_byte_size = len as u32;
            }
            check(unsafe { AudioQueueEnqueueBuffer(self.queue, buffer, 0, null()) })?;
            if !self.started {
                check(unsafe { AudioQueueStart(self.queue, null()) })?;
                self.started = true;
            }
            Ok(())
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            unsafe {
                AudioQueueDispose(self.queue, 1);
                drop(Box::from_raw(self.recycler));
            }
        }
    }
}

#[cfg(windows)]
mod output {
    use std::io;
    use std::time::{Duration, Instant};

    use riceltris_core::sfx::SAMPLE_RATE;
    use windows_sys::Win32::Media::Audio::{
        CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose,
        waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
    };
    use windows_sys::Win32::Media::MMSYSERR_NOERROR;

    pub const UNAVAILABLE_HINT: &str = "no audio output device";

    const BUFFERS: usize = 16;
    const CHUNK_BYTES: usize = super::CHUNK_SAMPLES * 2;
    const OUTPUT_STALL_TIMEOUT: Duration = Duration::from_secs(1);
    const HEADER_SIZE: u32 = size_of::<WAVEHDR>() as u32;

    #[repr(C, align(8))]
    struct Buffer {
        header: WAVEHDR,
        data: [u8; CHUNK_BYTES],
        queued: bool,
    }

    impl Buffer {
        fn playing(&self) -> bool {
            let flags = unsafe { std::ptr::read_volatile(std::ptr::addr_of!(self.header.dwFlags)) };
            self.queued && flags & WHDR_DONE == 0
        }
    }

    fn check(code: u32) -> io::Result<()> {
        if code == MMSYSERR_NOERROR { Ok(()) } else { Err(io::Error::other(format!("waveOut error {code}"))) }
    }

    pub struct Output {
        device: HWAVEOUT,
        buffers: Box<[Buffer; BUFFERS]>,
        next: usize,
    }

    unsafe impl Send for Output {}

    impl Output {
        pub fn open() -> Option<Self> {
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: SAMPLE_RATE,
                nAvgBytesPerSec: SAMPLE_RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut device = std::ptr::null_mut();
            check(unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) }).ok()?;
            let buffers = Box::new(std::array::from_fn(|_| Buffer {
                header: WAVEHDR::default(),
                data: [0; CHUNK_BYTES],
                queued: false,
            }));
            let mut out = Output { device, buffers, next: 0 };
            for buffer in out.buffers.iter_mut() {
                buffer.header.lpData = buffer.data.as_mut_ptr();
                buffer.header.dwBufferLength = CHUNK_BYTES as u32;
                check(unsafe { waveOutPrepareHeader(device, &mut buffer.header, HEADER_SIZE) }).ok()?;
            }
            Some(out)
        }

        pub fn write(&mut self, pcm: &[u8]) -> io::Result<()> {
            let waiting_since = Instant::now();
            let buffer = &mut self.buffers[self.next];
            while buffer.playing() {
                if waiting_since.elapsed() > OUTPUT_STALL_TIMEOUT {
                    return Err(io::Error::other("audio output stalled"));
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let len = pcm.len().min(CHUNK_BYTES);
            buffer.data[..len].copy_from_slice(&pcm[..len]);
            buffer.header.dwBufferLength = len as u32;
            buffer.header.dwFlags &= !WHDR_DONE;
            check(unsafe { waveOutWrite(self.device, &mut buffer.header, HEADER_SIZE) })?;
            buffer.queued = true;
            self.next = (self.next + 1) % BUFFERS;
            Ok(())
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            unsafe {
                waveOutReset(self.device);
                for buffer in self.buffers.iter_mut() {
                    waveOutUnprepareHeader(self.device, &mut buffer.header, HEADER_SIZE);
                }
                waveOutClose(self.device);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
        let data = riceltris_core::sfx::to_s16le(samples, 1.0);
        let mut out = Vec::with_capacity(44 + data.len());
        out.extend(b"RIFF");
        out.extend((36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn decodes_and_resamples_wav() {
        let p = std::env::temp_dir().join(format!("riceltris-decode-{}.wav", std::process::id()));
        std::fs::write(&p, wav(&vec![0.5; 2205], 22050)).unwrap();
        let s = super::decode(&p).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert!((s.len() as i64 - 4410).abs() <= 2, "{}", s.len());
        assert!((s[100] - 0.5).abs() < 0.01);
    }

    #[test]
    fn resampling_keeps_tones_below_nyquist_and_removes_those_above() {
        let tone = |freq: f64, rate: u32, len: usize| -> Vec<f32> {
            (0..len).map(|i| (std::f64::consts::TAU * freq * i as f64 / rate as f64).sin() as f32 * 0.5).collect()
        };
        let rms = |s: &[f32]| {
            let mid = &s[s.len() / 4..s.len() * 3 / 4];
            (mid.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / mid.len() as f64).sqrt()
        };
        let kept = super::resample(&tone(1000.0, 96_000, 9600), 96_000, 44_100);
        assert!((rms(&kept) - 0.5 / 2f64.sqrt()).abs() < 0.01, "{}", rms(&kept));
        let aliased = super::resample(&tone(30_000.0, 96_000, 9600), 96_000, 44_100);
        assert!(rms(&aliased) < 0.01, "{}", rms(&aliased));
    }
}
