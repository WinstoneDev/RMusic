//! Pure-Rust background audio playback engine.
//!
//! Uses `symphonia` 0.6 (+ `symphonia-opus` for RFC 6716/7845 Opus decoding)
//! and `cpal` 0.18 for cross-platform real-time audio output.

use crate::provider::PlaybackStatus;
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
        io::MediaSourceStream,
        meta::MetadataOptions,
        units::{Time, Timestamp},
    },
    default,
};

const MAX_RING_SAMPLES: usize = 48_000 * 4;

enum EngineCommand {
    Load {
        path: PathBuf,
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
        self.set_status(PlaybackStatus::Loading);
        let _ = self.tx.send(EngineCommand::Load {
            path,
            start_ms,
            autoplay,
        });
    }

    pub fn play(&self) {
        let _ = self.tx.send(EngineCommand::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(EngineCommand::Pause);
    }

    pub fn stop(&self) {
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
}

fn build_codec_registry() -> CodecRegistry {
    let mut registry = CodecRegistry::new();
    default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
    registry
}

fn open_decoder(path: &PathBuf) -> Result<ActiveDecoder, String> {
    let file = File::open(path).map_err(|_| "Fichier audio inaccessible.".to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(&ext.to_ascii_lowercase());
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

fn decode_step(active: &mut ActiveDecoder, shared: &EngineShared) -> bool {
    let queued = shared.pcm.lock().map(|q| q.len()).unwrap_or(0);
    if queued > MAX_RING_SAMPLES / 2 {
        return false;
    }

    let packet = match active.format.next_packet() {
        Ok(Some(pkt)) => pkt,
        Ok(None) => return true,
        Err(SymphoniaError::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
            return true;
        }
        Err(_) => return true,
    };

    if packet.track_id != active.track_id {
        return false;
    }

    if let Some(tb) = active.time_base {
        if let Some(t) = tb.calc_time(packet.pts) {
            let ms = (t.as_secs_f64().max(0.0) * 1000.0) as u64;
            shared.position_ms.store(ms, Ordering::Relaxed);
        }
    }

    let decoded = match active.decoder.decode(&packet) {
        Ok(buf) => buf,
        Err(SymphoniaError::DecodeError(_)) => return false,
        Err(_) => return true,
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
        return false;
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
    false
}

fn audio_worker(rx: mpsc::Receiver<EngineCommand>, shared: Arc<EngineShared>) {
    let mut _stream = start_output_stream(shared.clone());
    let mut active: Option<ActiveDecoder> = None;
    let mut playing = false;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                EngineCommand::Load {
                    path,
                    start_ms,
                    autoplay,
                } => {
                    clear_pcm(&shared);
                    set_shared_error(&shared, None);
                    match open_decoder(&path) {
                        Ok(mut dec) => {
                            shared.duration_ms.store(dec.duration_ms, Ordering::Relaxed);
                            shared.position_ms.store(0, Ordering::Relaxed);
                            if start_ms > 0 {
                                seek_decoder(&mut dec, start_ms, &shared);
                            }
                            active = Some(dec);
                            playing = autoplay;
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
                    clear_pcm(&shared);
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
                let eof = decode_step(dec, &shared);
                if eof {
                    let buffered = shared.pcm.lock().map(|q| q.len()).unwrap_or(0);
                    if buffered == 0 {
                        playing = false;
                        active = None;
                        set_shared_status(&shared, PlaybackStatus::Stopped);
                        shared.ended_seq.fetch_add(1, Ordering::Release);
                    } else {
                        thread::sleep(Duration::from_millis(12));
                    }
                } else {
                    thread::sleep(Duration::from_millis(6));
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
