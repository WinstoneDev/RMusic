//! Pure-Rust background audio playback engine.
//!
//! Uses `symphonia` 0.6 (+ `symphonia-opus` for RFC 6716/7845 Opus decoding)
//! and `cpal` 0.18 for cross-platform real-time audio output.

use crate::{
    provider::PlaybackStatus,
    stream_source::{StreamHandle, StreamSource},
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
    fs::File,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};
use symphonia::{
    core::{
        codecs::{
            audio::{AudioDecoder, AudioDecoderOptions},
            registry::CodecRegistry,
            CodecParameters,
        },
        common::Tier,
        errors::Error as SymphoniaError,
        formats::{probe::Hint, FormatOptions, FormatReader, SeekMode, SeekTo, TrackType},
        io::{MediaSource, MediaSourceStream},
        meta::MetadataOptions,
        units::{Time, Timestamp},
    },
    default,
};

const MAX_RING_SAMPLES: usize = 48_000 * 4;

/// Origine des octets audio à décoder.
enum AudioInput {
    File(PathBuf),
    Stream {
        source: StreamSource,
        handle: StreamHandle,
        extension: &'static str,
    },
}

enum EngineCommand {
    Load {
        input: AudioInput,
        start_ms: u64,
        autoplay: bool,
    },
    Play,
    Pause,
    Stop,
    Seek(u64),
    Shutdown,
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: mpsc::Sender<EngineCommand>,
    shared: Arc<EngineShared>,
}

struct EngineShared {
    status: Mutex<PlaybackStatus>,
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    volume_bits: AtomicU64,
    muted: AtomicBool,
    ended_seq: AtomicU64,
    error: Mutex<Option<String>>,
    /// Flux réseau courant, interrompu dès qu'il est remplacé ou arrêté.
    stream: Mutex<Option<StreamHandle>>,
    /// Silence immédiat en pause, sans perdre les échantillons déjà décodés.
    output_paused: AtomicBool,
    pcm: Mutex<VecDeque<f32>>,
    output_sample_rate: AtomicU64,
    output_channels: AtomicU64,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(EngineShared {
            status: Mutex::new(PlaybackStatus::Stopped),
            position_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            volume_bits: AtomicU64::new((0.72f32).to_bits() as u64),
            muted: AtomicBool::new(false),
            ended_seq: AtomicU64::new(0),
            error: Mutex::new(None),
            stream: Mutex::new(None),
            output_paused: AtomicBool::new(false),
            pcm: Mutex::new(VecDeque::with_capacity(MAX_RING_SAMPLES)),
            output_sample_rate: AtomicU64::new(48_000),
            output_channels: AtomicU64::new(2),
        });

        let worker_shared = shared.clone();
        let _ = thread::Builder::new()
            .name("rmusic-audio".to_string())
            .spawn(move || audio_worker(rx, worker_shared));

        Self { tx, shared }
    }

    pub fn load(&self, path: PathBuf, start_ms: u64, autoplay: bool) {
        self.send_load(AudioInput::File(path), None, start_ms, autoplay);
    }

    /// Joue un flux réseau. `extension` sert d'indice au démultiplexeur.
    pub fn load_stream(
        &self,
        source: StreamSource,
        handle: StreamHandle,
        extension: &'static str,
        start_ms: u64,
        autoplay: bool,
    ) {
        let input = AudioInput::Stream {
            source,
            handle: handle.clone(),
            extension,
        };
        self.send_load(input, Some(handle), start_ms, autoplay);
    }

    fn send_load(
        &self,
        input: AudioInput,
        handle: Option<StreamHandle>,
        start_ms: u64,
        autoplay: bool,
    ) {
        self.replace_stream(handle);
        self.set_status(PlaybackStatus::Loading);
        let _ = self.tx.send(EngineCommand::Load {
            input,
            start_ms,
            autoplay,
        });
    }

    fn replace_stream(&self, next: Option<StreamHandle>) {
        if let Ok(mut current) = self.shared.stream.lock() {
            if let Some(previous) = std::mem::replace(&mut *current, next) {
                previous.cancel();
            }
        }
    }

    pub fn play(&self) {
        self.shared.output_paused.store(false, Ordering::Relaxed);
        let _ = self.tx.send(EngineCommand::Play);
    }

    pub fn pause(&self) {
        self.shared.output_paused.store(true, Ordering::Relaxed);
        let _ = self.tx.send(EngineCommand::Pause);
    }

    pub fn stop(&self) {
        self.replace_stream(None);
        let _ = self.tx.send(EngineCommand::Stop);
    }

    pub fn seek(&self, position_ms: u64) {
        let _ = self.tx.send(EngineCommand::Seek(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        self.shared
            .volume_bits
            .store(clamped.to_bits() as u64, Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.shared.volume_bits.load(Ordering::Relaxed) as u32)
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> PlaybackStatus {
        self.shared
            .status
            .lock()
            .map(|s| *s)
            .unwrap_or(PlaybackStatus::Stopped)
    }

    pub fn position_ms(&self) -> u64 {
        self.shared.position_ms.load(Ordering::Relaxed)
    }

    pub fn duration_ms(&self) -> u64 {
        self.shared.duration_ms.load(Ordering::Relaxed)
    }

    pub fn ended_seq(&self) -> u64 {
        self.shared.ended_seq.load(Ordering::Acquire)
    }

    pub fn last_error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    pub fn shutdown(&self) {
        self.replace_stream(None);
        let _ = self.tx.send(EngineCommand::Shutdown);
    }

    fn set_status(&self, status: PlaybackStatus) {
        if let Ok(mut guard) = self.shared.status.lock() {
            *guard = status;
        }
    }
}

struct ActiveDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    duration_ms: u64,
    time_base: Option<symphonia::core::units::TimeBase>,
    resample_pos: f64,
    pending_frames: Vec<f32>,
    stream: Option<StreamHandle>,
}

enum DecodeStep {
    Continue,
    Ended,
    /// Coupure du flux : ce n'est pas une fin de titre.
    Failed,
}

fn build_codec_registry() -> CodecRegistry {
    let mut registry = CodecRegistry::new();
    default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
    registry
}

fn open_decoder(input: AudioInput) -> Result<ActiveDecoder, String> {
    match input {
        AudioInput::File(path) => {
            let file = File::open(&path).map_err(|_| "Fichier audio inaccessible.".to_string())?;
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            open_source(Box::new(file), extension.as_deref(), None)
        }
        AudioInput::Stream {
            source,
            handle,
            extension,
        } => open_source(Box::new(source), Some(extension), Some(handle.clone()))
            .map_err(|_| stream_error_code(&handle)),
    }
}

fn stream_error_code(handle: &StreamHandle) -> String {
    handle
        .error()
        .map_or("player", |error| error.as_code())
        .to_owned()
}

fn open_source(
    source: Box<dyn MediaSource>,
    extension: Option<&str>,
    stream: Option<StreamHandle>,
) -> Result<ActiveDecoder, String> {
    let mss = MediaSourceStream::new(source, Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = extension {
        hint.with_extension(ext);
    }

    let format = default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| "Format audio non pris en charge.".to_string())?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| "Aucune piste audio détectée.".to_string())?;
    let track_id = track.id;
    let audio_params = match track.codec_params.as_ref() {
        Some(CodecParameters::Audio(params)) => params.clone(),
        _ => return Err("Paramètres audio manquants.".to_string()),
    };
    let sample_rate = audio_params
        .sample_rate
        .ok_or_else(|| "Fréquence d'échantillonnage inconnue.".to_string())?;
    let time_base = track.time_base;
    let duration_ms = match (track.num_frames, time_base) {
        (Some(frames), Some(tb)) => tb
            .calc_time(Timestamp::new(frames as i64))
            .map(|t| (t.as_secs_f64().max(0.0) * 1000.0) as u64)
            .unwrap_or_else(|| frames.saturating_mul(1000) / sample_rate as u64),
        (Some(frames), None) => frames.saturating_mul(1000) / sample_rate as u64,
        _ => 0,
    };

    let registry = build_codec_registry();
    let decoder = registry
        .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
        .map_err(|_| "Décodeur audio indisponible pour ce fichier.".to_string())?;

    Ok(ActiveDecoder {
        format,
        decoder,
        track_id,
        duration_ms,
        time_base,
        resample_pos: 0.0,
        pending_frames: Vec::new(),
        stream,
    })
}

fn start_output_stream(shared: Arc<EngineShared>) -> Option<cpal::Stream> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let config = device.default_output_config().ok()?;
    let channels = config.channels() as usize;
    let sample_rate = config.sample_rate();
    shared
        .output_sample_rate
        .store(sample_rate as u64, Ordering::Relaxed);
    shared
        .output_channels
        .store(channels.max(1) as u64, Ordering::Relaxed);

    let stream_config: cpal::StreamConfig = config.into();
    let pcm_ref = shared.clone();

    let stream = device
        .build_output_stream(
            stream_config,
            move |data: &mut [f32], _| {
                if pcm_ref.output_paused.load(Ordering::Relaxed) {
                    data.fill(0.0);
                    return;
                }
                let muted = pcm_ref.muted.load(Ordering::Relaxed);
                let vol = if muted {
                    0.0
                } else {
                    f32::from_bits(pcm_ref.volume_bits.load(Ordering::Relaxed) as u32)
                };
                if let Ok(mut queue) = pcm_ref.pcm.lock() {
                    for sample in data.iter_mut() {
                        *sample = queue.pop_front().unwrap_or(0.0) * vol;
                    }
                } else {
                    data.fill(0.0);
                }
            },
            |_err| {},
            None,
        )
        .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn set_shared_status(shared: &EngineShared, status: PlaybackStatus) {
    if let Ok(mut guard) = shared.status.lock() {
        *guard = status;
    }
}

fn set_shared_error(shared: &EngineShared, error: Option<String>) {
    if let Ok(mut guard) = shared.error.lock() {
        *guard = error;
    }
}

fn clear_pcm(shared: &EngineShared) {
    if let Ok(mut queue) = shared.pcm.lock() {
        queue.clear();
    }
}

fn seek_decoder(active: &mut ActiveDecoder, ms: u64, shared: &EngineShared) {
    let seconds = (ms / 1000) as i64;
    let nanos = ((ms % 1000) as u32) * 1_000_000;
    let Some(target) = Time::try_new(seconds, nanos) else {
        return;
    };
    if active
        .format
        .seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: target,
                track_id: Some(active.track_id),
            },
        )
        .is_ok()
    {
        active.decoder.reset();
        active.pending_frames.clear();
        active.resample_pos = 0.0;
        clear_pcm(shared);
        shared.position_ms.store(ms, Ordering::Relaxed);
    }
}

fn decode_step(active: &mut ActiveDecoder, shared: &EngineShared) -> DecodeStep {
    let queued = shared.pcm.lock().map(|q| q.len()).unwrap_or(0);
    if queued > MAX_RING_SAMPLES / 2 {
        return DecodeStep::Continue;
    }

    let packet = match active.format.next_packet() {
        Ok(Some(pkt)) => pkt,
        Ok(None) => return DecodeStep::Ended,
        Err(SymphoniaError::IoError(err))
            if active.stream.is_some() && err.kind() != std::io::ErrorKind::UnexpectedEof =>
        {
            return DecodeStep::Failed;
        }
        Err(_) => return DecodeStep::Ended,
    };

    if packet.track_id != active.track_id {
        return DecodeStep::Continue;
    }

    if let Some(tb) = active.time_base {
        if let Some(t) = tb.calc_time(packet.pts) {
            let ms = (t.as_secs_f64().max(0.0) * 1000.0) as u64;
            shared.position_ms.store(ms, Ordering::Relaxed);
        }
    }

    let decoded = match active.decoder.decode(&packet) {
        Ok(buf) => buf,
        Err(SymphoniaError::DecodeError(_)) => return DecodeStep::Continue,
        Err(_) => return DecodeStep::Ended,
    };

    let spec = decoded.spec().clone();
    let mut src = Vec::new();
    decoded.copy_to_vec_interleaved::<f32>(&mut src);
    let src_ch = spec.channels().count().max(1);
    let src_rate = spec.rate() as f64;
    let dst_rate = shared.output_sample_rate.load(Ordering::Relaxed).max(8_000) as f64;
    let dst_ch = shared.output_channels.load(Ordering::Relaxed).max(1) as usize;

    active.pending_frames.extend_from_slice(&src);

    let total_src_frames = active.pending_frames.len() / src_ch;
    if total_src_frames < 2 {
        return DecodeStep::Continue;
    }

    let step = src_rate / dst_rate;
    let mut out = Vec::with_capacity(((total_src_frames as f64 / step) as usize + 4) * dst_ch);
    let mut pos = active.resample_pos;

    while (pos as usize) + 1 < total_src_frames {
        let idx = pos as usize;
        let frac = (pos - idx as f64) as f32;
        for ch in 0..dst_ch {
            let s_ch = ch.min(src_ch - 1);
            let a = active.pending_frames[idx * src_ch + s_ch];
            let b = active.pending_frames[(idx + 1) * src_ch + s_ch];
            out.push(a + (b - a) * frac);
        }
        pos += step;
    }

    let consumed = (pos as usize).min(total_src_frames);
    if consumed > 0 {
        active.pending_frames.drain(..consumed * src_ch);
        pos -= consumed as f64;
    }
    active.resample_pos = pos;

    if let Ok(mut queue) = shared.pcm.lock() {
        queue.extend(out);
    }
    DecodeStep::Continue
}

fn audio_worker(rx: mpsc::Receiver<EngineCommand>, shared: Arc<EngineShared>) {
    let mut _stream = start_output_stream(shared.clone());
    let mut active: Option<ActiveDecoder> = None;
    let mut playing = false;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                EngineCommand::Load {
                    input,
                    start_ms,
                    autoplay,
                } => {
                    clear_pcm(&shared);
                    set_shared_error(&shared, None);
                    // Un flux déjà remplacé ne doit plus modifier l'état affiché.
                    let stream = match &input {
                        AudioInput::Stream { handle, .. } => Some(handle.clone()),
                        AudioInput::File(_) => None,
                    };
                    let opened = open_decoder(input);
                    if stream.is_some_and(|handle| handle.is_canceled()) {
                        active = None;
                        playing = false;
                        continue;
                    }
                    match opened {
                        Ok(mut dec) => {
                            shared.duration_ms.store(dec.duration_ms, Ordering::Relaxed);
                            shared.position_ms.store(0, Ordering::Relaxed);
                            if start_ms > 0 {
                                seek_decoder(&mut dec, start_ms, &shared);
                            }
                            active = Some(dec);
                            playing = autoplay;
                            shared.output_paused.store(!autoplay, Ordering::Relaxed);
                            if autoplay {
                                if _stream.is_none() {
                                    _stream = start_output_stream(shared.clone());
                                }
                                set_shared_status(&shared, PlaybackStatus::Playing);
                            } else {
                                set_shared_status(&shared, PlaybackStatus::Paused);
                            }
                        }
                        Err(msg) => {
                            active = None;
                            playing = false;
                            shared.duration_ms.store(0, Ordering::Relaxed);
                            shared.position_ms.store(0, Ordering::Relaxed);
                            set_shared_error(&shared, Some(msg));
                            set_shared_status(&shared, PlaybackStatus::Stopped);
                        }
                    }
                }
                EngineCommand::Play => {
                    if active.is_some() {
                        if _stream.is_none() {
                            _stream = start_output_stream(shared.clone());
                        }
                        playing = true;
                        set_shared_status(&shared, PlaybackStatus::Playing);
                    }
                }
                EngineCommand::Pause => {
                    playing = false;
                    if active.is_some() {
                        set_shared_status(&shared, PlaybackStatus::Paused);
                    }
                }
                EngineCommand::Stop => {
                    playing = false;
                    active = None;
                    clear_pcm(&shared);
                    shared.position_ms.store(0, Ordering::Relaxed);
                    shared.duration_ms.store(0, Ordering::Relaxed);
                    set_shared_status(&shared, PlaybackStatus::Stopped);
                }
                EngineCommand::Seek(ms) => {
                    if let Some(dec) = active.as_mut() {
                        seek_decoder(dec, ms, &shared);
                    }
                }
                EngineCommand::Shutdown => {
                    clear_pcm(&shared);
                    set_shared_status(&shared, PlaybackStatus::Stopped);
                    return;
                }
            }
        }

        if playing {
            if let Some(dec) = active.as_mut() {
                match decode_step(dec, &shared) {
                    DecodeStep::Continue => thread::sleep(Duration::from_millis(6)),
                    DecodeStep::Ended => {
                        let buffered = shared.pcm.lock().map(|q| q.len()).unwrap_or(0);
                        if buffered == 0 {
                            playing = false;
                            active = None;
                            set_shared_status(&shared, PlaybackStatus::Stopped);
                            shared.ended_seq.fetch_add(1, Ordering::Release);
                        } else {
                            thread::sleep(Duration::from_millis(12));
                        }
                    }
                    DecodeStep::Failed => {
                        let stream = dec.stream.take();
                        playing = false;
                        active = None;
                        // Interrompu volontairement : la commande suivante fixe l'état.
                        if let Some(handle) = stream.filter(|handle| !handle.is_canceled()) {
                            set_shared_error(&shared, Some(stream_error_code(&handle)));
                            set_shared_status(&shared, PlaybackStatus::Stopped);
                        }
                    }
                }
            } else {
                playing = false;
                set_shared_status(&shared, PlaybackStatus::Stopped);
            }
        } else {
            thread::sleep(Duration::from_millis(18));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        innertube::StreamError,
        stream_source::{tests::MemoryFetcher, StreamSource},
    };
    use std::time::Instant;

    /// WAV PCM 16 bits mono, 8 kHz.
    fn wav(seconds: u32) -> Vec<u8> {
        let data_len = seconds * 8_000 * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + data_len).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(8_000u32.to_le_bytes());
        out.extend(16_000u32.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data_len.to_le_bytes());
        out.resize(out.len() + data_len as usize, 0);
        out
    }

    fn wait_until(engine: &AudioEngine, done: impl Fn(&AudioEngine) -> bool) {
        let started = Instant::now();
        while !done(engine) {
            assert!(started.elapsed() < Duration::from_secs(10), "délai dépassé");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn network_stream_plays_pauses_and_seeks() {
        let engine = AudioEngine::new();
        engine.set_muted(true);
        let (source, handle) = StreamSource::new(Arc::new(MemoryFetcher::new(wav(60)))).unwrap();
        engine.load_stream(source, handle, "wav", 0, false);
        wait_until(&engine, |e| e.status() == PlaybackStatus::Paused);
        assert_eq!(engine.duration_ms(), 60_000);
        engine.seek(45_000);
        wait_until(&engine, |e| e.position_ms() == 45_000);
        engine.play();
        wait_until(&engine, |e| e.position_ms() > 45_000);
        assert_eq!(engine.status(), PlaybackStatus::Playing);
        engine.stop();
        wait_until(&engine, |e| e.status() == PlaybackStatus::Stopped);
        assert_eq!((engine.ended_seq(), engine.last_error()), (0, None));
        engine.shutdown();
    }

    #[test]
    fn refused_stream_is_an_error_and_never_a_natural_end() {
        let engine = AudioEngine::new();
        engine.set_muted(true);
        let mut fetcher = MemoryFetcher::new(wav(60));
        fetcher.fail_from = Some((0, StreamError::Blocked));
        let (source, handle) = StreamSource::new(Arc::new(fetcher)).unwrap();
        engine.load_stream(source, handle, "wav", 0, true);
        wait_until(&engine, |e| e.last_error().is_some());
        assert_eq!(engine.last_error().as_deref(), Some("blocked"));
        wait_until(&engine, |e| e.status() == PlaybackStatus::Stopped);
        assert_eq!(engine.ended_seq(), 0);
        engine.shutdown();
    }

    /// Essai réel : `RMUSIC_LIVE_VIDEO=<id> cargo test live_ -- --ignored --nocapture`.
    #[test]
    #[ignore = "contacte YouTube et exige une sortie audio"]
    fn live_track_plays_seeks_and_ends() {
        use crate::innertube::{InnertubeClient, TrackFetcher};
        let id = std::env::var("RMUSIC_LIVE_VIDEO").expect("RMUSIC_LIVE_VIDEO");
        let client = InnertubeClient::new().unwrap();
        let started = Instant::now();
        let stream = client.resolve(&id).unwrap();
        println!("résolu en {:?} : {stream:?}", started.elapsed());
        let extension = stream.extension;
        let fetcher = TrackFetcher::new(client, &id, stream);
        let (source, handle) = StreamSource::new(Arc::new(fetcher)).unwrap();
        let engine = AudioEngine::new();
        engine.set_muted(true);
        engine.load_stream(source, handle, extension, 0, true);
        wait_until(&engine, |e| {
            e.position_ms() > 3_000 || e.last_error().is_some()
        });
        println!("3 s décodées après {:?}", started.elapsed());
        assert_eq!(engine.last_error(), None);
        let duration = engine.duration_ms();
        println!("durée {duration} ms");
        assert!(duration > 30_000);
        engine.pause();
        wait_until(&engine, |e| e.status() == PlaybackStatus::Paused);
        let sought = Instant::now();
        engine.seek(duration - 4_000);
        wait_until(&engine, |e| e.position_ms() == duration - 4_000);
        println!("avance en {:?}", sought.elapsed());
        engine.play();
        wait_until(&engine, |e| e.ended_seq() == 1 || e.last_error().is_some());
        assert_eq!((engine.ended_seq(), engine.last_error()), (1, None));
        engine.shutdown();
    }
}
