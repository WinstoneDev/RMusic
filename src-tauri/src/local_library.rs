//! Persistent local music library, metadata & cover extraction, history, and resume state.
//!
//! Raw filesystem paths stay strictly inside Rust. Studio only receives opaque
//! `track_ref` identifiers (`loc_<hex>`).

use crate::{
    lyrics::{self, LyricsDto},
    provider::{ProviderId, RepeatMode, UnifiedTrackDto},
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use lofty::{
    file::{AudioFile, TaggedFileExt},
    picture::Picture,
    probe::Probe,
    tag::{Accessor, ItemKey},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SUPPORTED_AUDIO_EXTENSIONS: &[&str] =
    &["mp3", "flac", "m4a", "aac", "wav", "ogg", "opus"];
const MAX_IMPORT_FILES: usize = 5_000;
const MAX_SCAN_DEPTH: usize = 12;
const MAX_HISTORY_ITEMS: usize = 200;
const MAX_COVER_BYTES: usize = 160 * 1024;
const MAX_COVER_CACHE: usize = 200;
const MAX_TEXT_CHARS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalTrackRecord {
    pub track_ref: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub format: String,
    pub has_cover: bool,
    pub has_lyrics: bool,
    pub added_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub track_ref: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub played_at: u64,
    pub provider: ProviderId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeSnapshot {
    pub last_track_ref: Option<String>,
    pub position_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub queue_refs: Vec<String>,
    pub queue_index: Option<usize>,
}

impl Default for ResumeSnapshot {
    fn default() -> Self {
        Self {
            last_track_ref: None,
            position_ms: 0,
            volume: 0.72,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            queue_refs: Vec::new(),
            queue_index: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedStore {
    version: u32,
    tracks: Vec<LocalTrackRecord>,
    history: Vec<HistoryEntry>,
    resume: ResumeSnapshot,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummaryDto {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub total: usize,
}

pub struct LocalLibrary {
    storage_path: Option<PathBuf>,
    tracks: Vec<LocalTrackRecord>,
    by_ref: HashMap<String, usize>,
    by_path: HashMap<String, usize>,
    history: Vec<HistoryEntry>,
    resume: ResumeSnapshot,
    cover_cache: HashMap<String, Option<String>>,
}

impl Default for LocalLibrary {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl LocalLibrary {
    pub fn in_memory() -> Self {
        Self {
            storage_path: None,
            tracks: Vec::new(),
            by_ref: HashMap::new(),
            by_path: HashMap::new(),
            history: Vec::new(),
            resume: ResumeSnapshot::default(),
            cover_cache: HashMap::new(),
        }
    }

    pub fn load_default() -> Self {
        let Some(path) = default_library_path() else {
            return Self::in_memory();
        };
        Self::load_from(path)
    }

    pub fn load_from(path: PathBuf) -> Self {
        let mut lib = Self {
            storage_path: Some(path.clone()),
            ..Self::in_memory()
        };
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(store) = serde_json::from_slice::<PersistedStore>(&bytes) {
                lib.tracks = store.tracks;
                lib.history = store.history;
                lib.resume = store.resume;
                lib.rebuild_indexes();
            }
        }
        lib
    }

    fn rebuild_indexes(&mut self) {
        self.by_ref.clear();
        self.by_path.clear();
        for (idx, track) in self.tracks.iter().enumerate() {
            self.by_ref.insert(track.track_ref.clone(), idx);
            self.by_path.insert(track.path.clone(), idx);
        }
    }

    pub fn save(&self) -> Result<(), &'static str> {
        let Some(path) = &self.storage_path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|_| "internal")?;
        }
        let store = PersistedStore {
            version: 1,
            tracks: self.tracks.clone(),
            history: self.history.clone(),
            resume: self.resume.clone(),
        };
        let bytes = serde_json::to_vec(&store).map_err(|_| "internal")?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, bytes).map_err(|_| "internal")?;
        fs::rename(&tmp, path).map_err(|_| "internal")?;
        Ok(())
    }

    pub fn import_paths(&mut self, inputs: &[PathBuf]) -> ImportSummaryDto {
        let mut files = Vec::new();
        let mut seen_dirs = HashSet::new();
        for input in inputs {
            if files.len() >= MAX_IMPORT_FILES {
                break;
            }
            if input.is_file() {
                if is_supported_audio(input) {
                    files.push(input.clone());
                }
            } else if input.is_dir() {
                collect_audio_files(input, 0, &mut seen_dirs, &mut files);
            }
        }

        let mut added = 0;
        let mut updated = 0;
        let mut skipped = 0;
        for file in files {
            match self.upsert_file(&file) {
                UpsertOutcome::Added => added += 1,
                UpsertOutcome::Updated => updated += 1,
                UpsertOutcome::Skipped => skipped += 1,
            }
        }
        let _ = self.save();
        ImportSummaryDto {
            added,
            updated,
            skipped,
            total: self.tracks.len(),
        }
    }

    fn upsert_file(&mut self, path: &Path) -> UpsertOutcome {
        if !is_supported_audio(path) {
            return UpsertOutcome::Skipped;
        }
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let path_str = canonical.to_string_lossy().to_string();
        let track_ref = track_ref_for_path(&path_str);
        let Some(record) = extract_track_record(&canonical, &path_str, track_ref) else {
            return UpsertOutcome::Skipped;
        };

        if let Some(&idx) = self.by_path.get(&path_str) {
            self.tracks[idx] = record;
            self.cover_cache.remove(&self.tracks[idx].track_ref);
            UpsertOutcome::Updated
        } else {
            let idx = self.tracks.len();
            self.by_ref.insert(record.track_ref.clone(), idx);
            self.by_path.insert(record.path.clone(), idx);
            self.tracks.push(record);
            UpsertOutcome::Added
        }
    }

    pub fn search(&mut self, query: Option<&str>) -> Vec<UnifiedTrackDto> {
        let needle = query
            .map(|q| q.trim().to_lowercase())
            .filter(|q| !q.is_empty());

        let mut matching: Vec<LocalTrackRecord> = self
            .tracks
            .iter()
            .filter(|t| match &needle {
                None => true,
                Some(q) => {
                    t.title.to_lowercase().contains(q)
                        || t.artist.to_lowercase().contains(q)
                        || t.album.to_lowercase().contains(q)
                }
            })
            .cloned()
            .collect();

        if let Some(q) = &needle {
            matching.sort_by_key(|t| {
                let title_hit = t.title.to_lowercase().contains(q);
                let artist_hit = t.artist.to_lowercase().contains(q);
                if title_hit {
                    0u8
                } else if artist_hit {
                    1u8
                } else {
                    2u8
                }
            });
        }

        matching
            .into_iter()
            .map(|record| self.build_dto(&record))
            .collect()
    }

    pub fn get_record(&self, track_ref: &str) -> Option<&LocalTrackRecord> {
        self.by_ref
            .get(track_ref)
            .and_then(|&idx| self.tracks.get(idx))
    }

    pub fn get_dto(&mut self, track_ref: &str) -> Option<UnifiedTrackDto> {
        let record = self.get_record(track_ref)?.clone();
        Some(self.build_dto(&record))
    }

    pub fn get_path(&self, track_ref: &str) -> Option<PathBuf> {
        let record = self.get_record(track_ref)?;
        let path = PathBuf::from(&record.path);
        path.is_file().then_some(path)
    }

    /// Removes a track reference from the library ONLY. Never deletes the audio file on disk.
    pub fn remove_track(&mut self, track_ref: &str) -> bool {
        let Some(&idx) = self.by_ref.get(track_ref) else {
            return false;
        };
        let removed = self.tracks.remove(idx);
        self.cover_cache.remove(&removed.track_ref);
        self.resume.queue_refs.retain(|r| r != track_ref);
        if self.resume.last_track_ref.as_deref() == Some(track_ref) {
            self.resume.last_track_ref = None;
            self.resume.position_ms = 0;
        }
        self.rebuild_indexes();
        let _ = self.save();
        true
    }

    pub fn record_play(&mut self, track_ref: &str) {
        let Some(track) = self.get_record(track_ref).cloned() else {
            return;
        };
        let entry = HistoryEntry {
            track_ref: track.track_ref,
            title: track.title,
            artist: track.artist,
            album: track.album,
            played_at: unix_now_secs(),
            provider: ProviderId::Local,
        };
        self.history.insert(0, entry);
        if self.history.len() > MAX_HISTORY_ITEMS {
            self.history.truncate(MAX_HISTORY_ITEMS);
        }
        let _ = self.save();
    }

    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    pub fn resume_snapshot(&self) -> &ResumeSnapshot {
        &self.resume
    }

    pub fn update_resume(&mut self, snapshot: ResumeSnapshot) {
        self.resume = snapshot;
        let _ = self.save();
    }

    pub fn load_lyrics(&self, track_ref: &str) -> Option<LyricsDto> {
        let path = self.get_path(track_ref)?;
        if let Some(sidecar) = lyrics::find_sidecar_lrc(&path) {
            return Some(sidecar);
        }
        extract_embedded_lyrics(&path)
    }

    fn build_dto(&mut self, record: &LocalTrackRecord) -> UnifiedTrackDto {
        let available = Path::new(&record.path).is_file();
        let thumbnail = if record.has_cover && available {
            self.cached_cover(&record.track_ref, Path::new(&record.path))
        } else {
            None
        };
        UnifiedTrackDto {
            track_ref: record.track_ref.clone(),
            track_id: Some(format!("loc_{}", record.track_ref)),
            provider: ProviderId::Local,
            title: record.title.clone(),
            artist: record.artist.clone(),
            album: record.album.clone(),
            duration_ms: record.duration_ms,
            thumbnail,
            availability: if available {
                "candidate".to_string()
            } else {
                "unavailable".to_string()
            },
            has_lyrics: record.has_lyrics,
            format: Some(record.format.clone()),
        }
    }

    fn cached_cover(&mut self, track_ref: &str, path: &Path) -> Option<String> {
        if let Some(cached) = self.cover_cache.get(track_ref) {
            return cached.clone();
        }
        if self.cover_cache.len() >= MAX_COVER_CACHE {
            self.cover_cache.clear();
        }
        let data_url = extract_cover_data_url(path);
        self.cover_cache
            .insert(track_ref.to_string(), data_url.clone());
        data_url
    }
}

enum UpsertOutcome {
    Added,
    Updated,
    Skipped,
}

fn default_library_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|dir| dir.join("RMusic").join("library.json"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(PathBuf::from).map(|dir| {
            dir.join("Library")
                .join("Application Support")
                .join("RMusic")
                .join("library.json")
        })
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .map(|dir| dir.join("RMusic").join("library.json"))
    }
}

pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_AUDIO_EXTENSIONS.contains(&lower.as_str())
        })
}

fn collect_audio_files(
    dir: &Path,
    depth: usize,
    seen_dirs: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_IMPORT_FILES {
        return;
    }
    let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !seen_dirs.insert(canonical) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_IMPORT_FILES {
            break;
        }
        let path = entry.path();
        if let Ok(ft) = entry.file_type() {
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                collect_audio_files(&path, depth + 1, seen_dirs, out);
            } else if ft.is_file() && is_supported_audio(&path) {
                out.push(path);
            }
        }
    }
}

pub fn track_ref_for_path(path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(20);
    hex.push_str("loc_");
    for byte in &digest[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn truncate_text(raw: &str) -> String {
    raw.trim().chars().take(MAX_TEXT_CHARS).collect()
}

fn extract_track_record(
    path: &Path,
    path_str: &str,
    track_ref: String,
) -> Option<LocalTrackRecord> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Titre sans nom");
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("audio")
        .to_ascii_uppercase();

    let mut title = truncate_text(stem);
    let mut artist = "Artiste inconnu".to_string();
    let mut album = String::new();
    let mut duration_ms = 0u64;
    let mut has_cover = false;
    let mut has_embedded_lyrics = false;

    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                let clean = truncate_text(&t);
                if !clean.is_empty() {
                    title = clean;
                }
            }
            if let Some(a) = tag.artist() {
                let clean = truncate_text(&a);
                if !clean.is_empty() {
                    artist = clean;
                }
            }
            if let Some(al) = tag.album() {
                album = truncate_text(&al);
            }
            has_cover = tag.pictures().iter().any(|p| validate_cover(p).is_some());
            has_embedded_lyrics = tag
                .get_string(ItemKey::Lyrics)
                .is_some_and(|s| !s.trim().is_empty());
        }
    }

    let has_lyrics = has_embedded_lyrics || lyrics::has_sidecar_lrc(path);

    Some(LocalTrackRecord {
        track_ref,
        path: path_str.to_string(),
        title,
        artist,
        album,
        duration_ms,
        format,
        has_cover,
        has_lyrics,
        added_at: unix_now_secs(),
    })
}

fn validate_cover(picture: &Picture) -> Option<&'static str> {
    let data = picture.data();
    if data.is_empty() || data.len() > MAX_COVER_BYTES {
        return None;
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn extract_cover_data_url(path: &Path) -> Option<String> {
    let tagged = Probe::open(path).and_then(|p| p.read()).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let picture = tag
        .pictures()
        .iter()
        .find(|p| validate_cover(p).is_some())?;
    let mime = validate_cover(picture)?;
    let encoded = BASE64.encode(picture.data());
    let data_url = format!("data:{mime};base64,{encoded}");
    (data_url.len() <= 240_000).then_some(data_url)
}

fn extract_embedded_lyrics(path: &Path) -> Option<LyricsDto> {
    let tagged = Probe::open(path).and_then(|p| p.read()).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let raw = tag.get_string(ItemKey::Lyrics)?;
    lyrics::parse_lrc(raw, "embedded")
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_all_requested_audio_extensions() {
        for ext in ["mp3", "FLAC", "m4a", "aac", "WAV", "ogg", "opus"] {
            assert!(is_supported_audio(Path::new(&format!("track.{ext}"))));
        }
        assert!(!is_supported_audio(Path::new("video.mp4")));
        assert!(!is_supported_audio(Path::new("notes.txt")));
    }

    #[test]
    fn persists_imports_searches_and_removes_without_deleting_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let audio = dir.path().join("Midnight Demo.wav");
        fs::write(&audio, b"RIFF").expect("dummy wav");
        let store = dir.path().join("library.json");

        let mut lib = LocalLibrary::load_from(store.clone());
        let summary = lib.import_paths(std::slice::from_ref(&audio));
        assert_eq!(summary.added, 1);
        assert_eq!(summary.total, 1);

        let hits = lib.search(Some("midnight"));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].provider, ProviderId::Local);
        assert!(hits[0].track_ref.starts_with("loc_"));

        let track_ref = hits[0].track_ref.clone();
        lib.record_play(&track_ref);
        assert_eq!(lib.history().len(), 1);

        let reloaded = LocalLibrary::load_from(store);
        assert_eq!(reloaded.history().len(), 1);
        assert!(reloaded.get_record(&track_ref).is_some());

        assert!(lib.remove_track(&track_ref));
        assert!(audio.exists(), "removing from library must not delete file");
        assert!(lib.search(None).is_empty());
    }
}
