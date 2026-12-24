//! Closed IPC commands and state for the multisource local audio engine.
//!
//! All calls pass through `validate_tauri_caller` so only the local `studio`
//! window main frame may invoke them.

use crate::{
    audio_engine::AudioEngine,
    commands::{parse_request_body, validate_tauri_caller},
    local_library::{HistoryEntry, ImportSummaryDto, LocalLibrary, ResumeSnapshot},
    lyrics::LyricsDto,
    platform::{MediaAction, WindowsMediaControls},
    provider::{
        CapabilitiesMapDto, PlaybackStateDto, PlaybackStatus, ProviderCapabilities, ProviderId,
        RepeatMode, UnifiedTrackDto,
    },
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResponseDto {
    pub summary: ImportSummaryDto,
    pub tracks: Vec<UnifiedTrackDto>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalLibraryInput {
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TrackRefInput {
    pub track_ref: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LoadLocalInput {
    pub track_ref: String,
    #[serde(default)]
    pub queue_refs: Option<Vec<String>>,
    #[serde(default)]
    pub start_ms: Option<u64>,
    #[serde(default)]
    pub autoplay: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetQueueInput {
    pub queue_refs: Vec<String>,
    #[serde(default)]
    pub active_index: Option<usize>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerControlInput {
    pub action: String,
    #[serde(default)]
    pub value: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OkResponse {
    pub ok: bool,
}

struct LocalAudioData {
    library: LocalLibrary,
    active_provider: Option<ProviderId>,
    current_track: Option<UnifiedTrackDto>,
    queue_refs: Vec<String>,
    queue_index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    last_ended_seq: u64,
    media_controls: Option<WindowsMediaControls>,
}

#[derive(Clone)]
pub struct LocalAudioState {
    engine: AudioEngine,
    data: Arc<Mutex<LocalAudioData>>,
}

impl Default for LocalAudioState {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalAudioState {
    pub fn new() -> Self {
        let library = LocalLibrary::load_default();
        let resume = library.resume_snapshot().clone();
        let engine = AudioEngine::new();
        engine.set_volume(resume.volume);
        engine.set_muted(resume.muted);

        let mut lib_for_init = library;
        let current_track = resume
            .last_track_ref
            .as_deref()
            .and_then(|r| lib_for_init.get_dto(r));
        let active_provider = current_track.as_ref().map(|_| ProviderId::Local);

        Self {
            engine,
            data: Arc::new(Mutex::new(LocalAudioData {
                library: lib_for_init,
                active_provider,
                current_track,
                queue_refs: resume.queue_refs,
                queue_index: resume.queue_index,
                shuffle: resume.shuffle,
                repeat: resume.repeat,
                last_ended_seq: 0,
                media_controls: None,
            })),
        }
    }

    pub fn attach_media_controls(&self, hwnd_raw: isize) {
        let state = self.clone();
        let handler = Arc::new(move |action: MediaAction| match action {
            MediaAction::Play => state.apply_control("play", None),
            MediaAction::Pause => state.apply_control("pause", None),
            MediaAction::Next => state.apply_control("next", None),
            MediaAction::Previous => state.apply_control("previous", None),
        });
        if let Some(controls) = WindowsMediaControls::attach(hwnd_raw, handler) {
            if let Ok(mut data) = self.data.lock() {
                if let Some(track) = &data.current_track {
                    controls.update_metadata(&track.title, &track.artist, &track.album);
                }
                controls.update_status(self.engine.status());
                data.media_controls = Some(controls);
            }
        }
    }

    pub fn save_resume(&self) {
        let pos = self.engine.position_ms();
        let vol = self.engine.volume();
        let muted = self.engine.is_muted();
        if let Ok(mut data) = self.data.lock() {
            let snapshot = ResumeSnapshot {
                last_track_ref: data.current_track.as_ref().map(|t| t.track_ref.clone()),
                position_ms: pos,
                volume: vol,
                muted,
                shuffle: data.shuffle,
                repeat: data.repeat,
                queue_refs: data.queue_refs.clone(),
                queue_index: data.queue_index,
            };
            data.library.update_resume(snapshot);
        }
    }

    pub fn shutdown(&self) {
        self.save_resume();
        self.engine.shutdown();
        if let Ok(mut data) = self.data.lock() {
            data.media_controls = None;
        }
    }

    pub fn active_provider(&self) -> Option<ProviderId> {
        self.data.lock().ok().and_then(|d| d.active_provider)
    }

    pub fn activate_youtube_music(&self) {
        self.engine.pause();
        if let Ok(mut data) = self.data.lock() {
            data.active_provider = Some(ProviderId::YoutubeMusic);
        }
    }

    fn load_track_internal(
        &self,
        track_ref: &str,
        queue_refs: Option<Vec<String>>,
        start_ms: u64,
        autoplay: bool,
    ) -> Result<(), &'static str> {
        let (path, dto) = {
            let mut data = self.data.lock().map_err(|_| "internal")?;
            let path = data.library.get_path(track_ref).ok_or("unavailable")?;
            let dto = data.library.get_dto(track_ref).ok_or("unavailable")?;
            if let Some(new_queue) = queue_refs {
                data.queue_refs = new_queue;
            } else if !data.queue_refs.iter().any(|r| r == track_ref) {
                data.queue_refs.push(track_ref.to_string());
            }
            data.queue_index = data.queue_refs.iter().position(|r| r == track_ref);
            data.active_provider = Some(ProviderId::Local);
            data.current_track = Some(dto.clone());
            if autoplay {
                data.library.record_play(track_ref);
            }
            if let Some(mc) = &data.media_controls {
                mc.update_metadata(&dto.title, &dto.artist, &dto.album);
                mc.update_status(if autoplay {
                    PlaybackStatus::Playing
                } else {
                    PlaybackStatus::Paused
                });
            }
            (path, dto)
        };
        self.engine.load(path, start_ms, autoplay);
        let _ = dto;
        self.save_resume();
        Ok(())
    }

    fn pick_next_index(
        queue_len: usize,
        current: Option<usize>,
        shuffle: bool,
        repeat: RepeatMode,
        forward: bool,
    ) -> Option<usize> {
        if queue_len == 0 {
            return None;
        }
        if repeat == RepeatMode::One && forward {
            return current.or(Some(0));
        }
        if shuffle && queue_len > 1 {
            let mut rand_byte = [0u8; 4];
            if getrandom::fill(&mut rand_byte).is_ok() {
                let raw = u32::from_le_bytes(rand_byte) as usize;
                let cur = current.unwrap_or(0);
                let next = (cur + 1 + (raw % (queue_len - 1))) % queue_len;
                return Some(next);
            }
        }
        match (current, forward) {
            (Some(idx), true) if idx + 1 < queue_len => Some(idx + 1),
            (Some(_), true) if repeat == RepeatMode::All => Some(0),
            (None, true) => Some(0),
            (Some(idx), false) if idx > 0 => Some(idx - 1),
            (Some(_), false) if repeat == RepeatMode::All => Some(queue_len - 1),
            (None, false) => Some(queue_len - 1),
            _ => None,
        }
    }

    fn step_track(&self, forward: bool, from_eof: bool) {
        let next_ref = {
            let Ok(data) = self.data.lock() else {
                return;
            };
            let repeat = if from_eof {
                data.repeat
            } else if data.repeat == RepeatMode::One {
                RepeatMode::All
            } else {
                data.repeat
            };
            let idx = Self::pick_next_index(
                data.queue_refs.len(),
                data.queue_index,
                data.shuffle,
                repeat,
                forward,
            );
            idx.and_then(|i| data.queue_refs.get(i).cloned())
        };
        if let Some(track_ref) = next_ref {
            let _ = self.load_track_internal(&track_ref, None, 0, true);
        }
    }

    fn apply_control(&self, action: &str, value: Option<f64>) {
        match action {
            "play" => {
                if self.engine.status() == PlaybackStatus::Stopped {
                    let resume_info = self.data.lock().ok().and_then(|data| {
                        data.current_track.as_ref().map(|t| {
                            (
                                t.track_ref.clone(),
                                data.library.resume_snapshot().position_ms,
                            )
                        })
                    });
                    if let Some((track_ref, pos)) = resume_info {
                        let _ = self.load_track_internal(&track_ref, None, pos, true);
                        return;
                    }
                }
                self.engine.play();
            }
            "pause" => {
                self.engine.pause();
                self.save_resume();
            }
            "toggle" => match self.engine.status() {
                PlaybackStatus::Playing => {
                    self.engine.pause();
                    self.save_resume();
                }
                PlaybackStatus::Paused => self.engine.play(),
                PlaybackStatus::Stopped => self.apply_control("play", None),
                PlaybackStatus::Loading => {}
            },
            "stop" => {
                self.engine.stop();
                self.save_resume();
            }
            "next" => self.step_track(true, false),
            "previous" => {
                if self.engine.position_ms() > 3_000 {
                    self.engine.seek(0);
                } else {
                    self.step_track(false, false);
                }
            }
            "seek" => {
                if let Some(ms) = value {
                    if ms.is_finite() && ms >= 0.0 {
                        let duration = self.engine.duration_ms();
                        let clamped =
                            (ms as u64).min(if duration > 0 { duration } else { u64::MAX });
                        self.engine.seek(clamped);
                    }
                }
            }
            "volume" => {
                if let Some(v) = value {
                    if v.is_finite() {
                        self.engine.set_volume(v as f32);
                        self.save_resume();
                    }
                }
            }
            "mute" => {
                let next_muted = match value {
                    Some(v) => v > 0.5,
                    None => !self.engine.is_muted(),
                };
                self.engine.set_muted(next_muted);
                self.save_resume();
            }
            "shuffle" => {
                if let Ok(mut data) = self.data.lock() {
                    data.shuffle = !data.shuffle;
                }
                self.save_resume();
            }
            "repeat" => {
                if let Ok(mut data) = self.data.lock() {
                    data.repeat = data.repeat.cycle();
                }
                self.save_resume();
            }
            _ => {}
        }
    }

    pub fn snapshot(&self) -> PlaybackStateDto {
        let ended_seq = self.engine.ended_seq();
        let should_advance = {
            if let Ok(mut data) = self.data.lock() {
                if ended_seq != data.last_ended_seq {
                    data.last_ended_seq = ended_seq;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if should_advance {
            self.step_track(true, true);
        }

        let status = self.engine.status();
        let position_ms = self.engine.position_ms();
        let engine_duration = self.engine.duration_ms();
        let volume = self.engine.volume();
        let muted = self.engine.is_muted();

        let Ok(data) = self.data.lock() else {
            return PlaybackStateDto {
                status: PlaybackStatus::Stopped,
                active_provider: None,
                current_track: None,
                position_ms: 0,
                duration_ms: 0,
                volume,
                muted,
                shuffle: false,
                repeat: RepeatMode::Off,
                queue_index: None,
                queue_len: 0,
                ended_seq,
                ended_track_id: None,
                ended_cause: None,
                capabilities: ProviderCapabilities::NONE,
            };
        };

        if let Some(mc) = &data.media_controls {
            mc.update_status(status);
        }

        let capabilities = match data.active_provider {
            Some(ProviderId::Local) => ProviderCapabilities::LOCAL,
            Some(ProviderId::YoutubeMusic) => ProviderCapabilities::YOUTUBE_MUSIC,
            None => ProviderCapabilities::NONE,
        };
        let duration_ms = if engine_duration > 0 {
            engine_duration
        } else {
            data.current_track
                .as_ref()
                .map(|t| t.duration_ms)
                .unwrap_or(0)
        };

        PlaybackStateDto {
            status,
            active_provider: data.active_provider,
            current_track: data.current_track.clone(),
            position_ms,
            duration_ms,
            volume,
            muted,
            shuffle: data.shuffle,
            repeat: data.repeat,
            queue_index: data.queue_index,
            queue_len: data.queue_refs.len(),
            ended_seq,
            ended_track_id: None,
            ended_cause: None,
            capabilities,
        }
    }
}

#[tauri::command]
pub fn provider_capabilities(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
) -> Result<CapabilitiesMapDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    Ok(CapabilitiesMapDto::default())
}

#[tauri::command]
pub async fn local_import_files(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<ImportResponseDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let picked = rfd::FileDialog::new()
            .add_filter("Audio", crate::local_library::SUPPORTED_AUDIO_EXTENSIONS)
            .pick_files()
            .unwrap_or_default();
        let mut data = state.data.lock().map_err(|_| "internal")?;
        let summary = if picked.is_empty() {
            ImportSummaryDto {
                added: 0,
                updated: 0,
                skipped: 0,
                total: data.library.search(None).len(),
            }
        } else {
            data.library.import_paths(&picked)
        };
        let tracks = data.library.search(None);
        Ok(ImportResponseDto { summary, tracks })
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn local_import_folder(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<ImportResponseDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let picked = rfd::FileDialog::new().pick_folder();
        let mut data = state.data.lock().map_err(|_| "internal")?;
        let summary = match picked {
            Some(folder) => data.library.import_paths(&[folder]),
            None => ImportSummaryDto {
                added: 0,
                updated: 0,
                skipped: 0,
                total: data.library.search(None).len(),
            },
        };
        let tracks = data.library.search(None);
        Ok(ImportResponseDto { summary, tracks })
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub fn local_library(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<Vec<UnifiedTrackDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: LocalLibraryInput = parse_request_body(&request)?;
    let mut data = state.data.lock().map_err(|_| "internal")?;
    Ok(data.library.search(input.query.as_deref()))
}

#[tauri::command]
pub fn local_remove_track(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<OkResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: TrackRefInput = parse_request_body(&request)?;
    let mut data = state.data.lock().map_err(|_| "internal")?;
    let ok = data.library.remove_track(&input.track_ref);
    if data
        .current_track
        .as_ref()
        .is_some_and(|t| t.track_ref == input.track_ref)
    {
        state.engine.stop();
        data.current_track = None;
        data.active_provider = None;
    }
    Ok(OkResponse { ok })
}

#[tauri::command]
pub fn local_history(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<Vec<HistoryEntry>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let data = state.data.lock().map_err(|_| "internal")?;
    Ok(data.library.history().to_vec())
}

#[tauri::command]
pub fn local_lyrics(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<Option<LyricsDto>, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: TrackRefInput = parse_request_body(&request)?;
    let data = state.data.lock().map_err(|_| "internal")?;
    Ok(data.library.load_lyrics(&input.track_ref))
}

#[tauri::command]
pub fn player_state(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<PlaybackStateDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    if state.active_provider() == Some(ProviderId::YoutubeMusic) {
        if let Some(snap) = ytm.playback_snapshot(&app) {
            return Ok(snap);
        }
        return Ok(PlaybackStateDto {
            status: PlaybackStatus::Loading,
            active_provider: Some(ProviderId::YoutubeMusic),
            current_track: None,
            position_ms: 0,
            duration_ms: 0,
            volume: 1.0,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            queue_index: None,
            queue_len: 0,
            ended_seq: 0,
            ended_track_id: None,
            ended_cause: None,
            capabilities: ProviderCapabilities::YOUTUBE_MUSIC,
        });
    }
    Ok(state.snapshot())
}

#[tauri::command]
pub fn player_control(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<PlaybackStateDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: PlayerControlInput = parse_request_body(&request)?;
    if state.active_provider() == Some(ProviderId::YoutubeMusic) {
        if !ytm.send_command(&app, &input.action, input.value) {
            return Err("player");
        }
        if let Some(snap) = ytm.playback_snapshot(&app) {
            return Ok(snap);
        }
        return Ok(PlaybackStateDto {
            status: PlaybackStatus::Loading,
            active_provider: Some(ProviderId::YoutubeMusic),
            current_track: None,
            position_ms: 0,
            duration_ms: 0,
            volume: 1.0,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            queue_index: None,
            queue_len: 0,
            ended_seq: 0,
            ended_track_id: None,
            ended_cause: None,
            capabilities: ProviderCapabilities::YOUTUBE_MUSIC,
        });
    }
    state.apply_control(&input.action, input.value);
    Ok(state.snapshot())
}

#[tauri::command]
pub fn player_load_local(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
    ytm: tauri::State<'_, crate::ytm_session::YtmSession>,
) -> Result<PlaybackStateDto, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: LoadLocalInput = parse_request_body(&request)?;
    ytm.pause_if_open(&app);
    let autoplay = input.autoplay.unwrap_or(true);
    let start_ms = input.start_ms.unwrap_or(0);
    state.load_track_internal(&input.track_ref, input.queue_refs, start_ms, autoplay)?;
    Ok(state.snapshot())
}

#[tauri::command]
pub fn player_set_queue(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<OkResponse, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let input: SetQueueInput = parse_request_body(&request)?;
    if let Ok(mut data) = state.data.lock() {
        data.queue_refs = input.queue_refs;
        data.queue_index = input.active_index;
    }
    state.save_resume();
    Ok(OkResponse { ok: true })
}

#[tauri::command]
pub fn player_resume_state(
    webview: tauri::Webview,
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, LocalAudioState>,
) -> Result<ResumeSnapshot, &'static str> {
    validate_tauri_caller(&webview, &request)?;
    let data = state.data.lock().map_err(|_| "internal")?;
    Ok(data.library.resume_snapshot().clone())
}
