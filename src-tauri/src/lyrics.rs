//! Synchronized LRC and plain lyrics parsing and sidecar lookup.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const MAX_LYRICS_BYTES: u64 = 512 * 1024;
const MAX_LYRIC_LINES: usize = 2000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLineDto {
    pub time_ms: Option<u64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsDto {
    /// `"lrc"` for timestamped lyrics, `"plain"` for unsynchronized text.
    pub format: String,
    /// `"sidecar"` for a sibling `.lrc` file, `"embedded"` for audio tags.
    pub source: String,
    pub lines: Vec<LyricLineDto>,
}

/// Parses an LRC document into chronologically sorted lines.
/// Falls back to plain text lines if no valid `[mm:ss]` timestamp is present.
pub fn parse_lrc(raw: &str, source: &str) -> Option<LyricsDto> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut offset_ms: i64 = 0;
    let mut timed: Vec<(u64, String)> = Vec::new();
    let mut plain: Vec<String> = Vec::new();

    for line in trimmed.lines().take(MAX_LYRIC_LINES) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(tag_offset) = parse_offset_tag(line) {
            offset_ms = tag_offset;
            continue;
        }
        if is_metadata_tag(line) {
            continue;
        }

        let (timestamps, text) = split_leading_timestamps(line);
        if timestamps.is_empty() {
            plain.push(line.to_string());
        } else {
            let clean_text = text.trim().to_string();
            for ts in timestamps {
                timed.push((ts, clean_text.clone()));
            }
        }
    }

    if !timed.is_empty() {
        let lines = timed
            .into_iter()
            .map(|(ts, text)| {
                let adjusted = (ts as i64 - offset_ms).max(0) as u64;
                (adjusted, text)
            })
            .collect::<Vec<_>>();
        let mut sorted = lines;
        sorted.sort_by_key(|(ts, _)| *ts);
        return Some(LyricsDto {
            format: "lrc".to_string(),
            source: source.to_string(),
            lines: sorted
                .into_iter()
                .map(|(ts, text)| LyricLineDto {
                    time_ms: Some(ts),
                    text,
                })
                .collect(),
        });
    }

    if plain.is_empty() {
        return None;
    }

    Some(LyricsDto {
        format: "plain".to_string(),
        source: source.to_string(),
        lines: plain
            .into_iter()
            .map(|text| LyricLineDto {
                time_ms: None,
                text,
            })
            .collect(),
    })
}

/// Looks for a sibling `.lrc` file next to `audio_path` (case-insensitive extension).
pub fn find_sidecar_lrc(audio_path: &Path) -> Option<LyricsDto> {
    let exact = audio_path.with_extension("lrc");
    if let Some(lyrics) = read_lrc_file(&exact) {
        return Some(lyrics);
    }

    let parent = audio_path.parent()?;
    let stem = audio_path.file_stem()?.to_str()?;
    let entries = fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext_ok = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"));
        let stem_ok = path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case(stem));
        if ext_ok && stem_ok {
            return read_lrc_file(&path);
        }
    }
    None
}

pub fn has_sidecar_lrc(audio_path: &Path) -> bool {
    if audio_path.with_extension("lrc").is_file() {
        return true;
    }
    let Some(parent) = audio_path.parent() else {
        return false;
    };
    let Some(stem) = audio_path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"))
            && path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(stem))
    })
}

fn read_lrc_file(path: &Path) -> Option<LyricsDto> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_LYRICS_BYTES {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    parse_lrc(&content, "sidecar")
}

fn is_metadata_tag(line: &str) -> bool {
    let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return false;
    };
    let Some((key, _)) = inner.split_once(':') else {
        return false;
    };
    matches!(
        key.to_ascii_lowercase().as_str(),
        "ti" | "ar" | "al" | "au" | "by" | "length" | "re" | "ve"
    )
}

fn parse_offset_tag(line: &str) -> Option<i64> {
    let inner = line.strip_prefix('[').and_then(|s| s.strip_suffix(']'))?;
    let (key, val) = inner.split_once(':')?;
    if !key.eq_ignore_ascii_case("offset") {
        return None;
    }
    val.trim().parse::<i64>().ok()
}

fn split_leading_timestamps(mut rest: &str) -> (Vec<u64>, &str) {
    let mut timestamps = Vec::new();
    while let Some(after_open) = rest.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            break;
        };
        let token = &after_open[..close_idx];
        let Some(ms) = parse_timestamp_ms(token) else {
            break;
        };
        timestamps.push(ms);
        rest = &after_open[close_idx + 1..];
    }
    (timestamps, rest)
}

fn parse_timestamp_ms(token: &str) -> Option<u64> {
    let (min_str, sec_part) = token.split_once(':')?;
    let minutes: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_ms) = match sec_part.split_once('.') {
        Some((s, f)) => {
            let digits = f.trim();
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let ms = match digits.len() {
                1 => digits.parse::<u64>().ok()? * 100,
                2 => digits.parse::<u64>().ok()? * 10,
                _ => digits[..3].parse::<u64>().ok()?,
            };
            (s, ms)
        }
        None => (sec_part, 0),
    };
    let seconds: u64 = sec_str.trim().parse().ok()?;
    if seconds >= 60 {
        return None;
    }
    Some(minutes.saturating_mul(60_000) + seconds.saturating_mul(1_000) + frac_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sorted_lrc_with_multi_timestamps_and_offset() {
        let raw = "\
[ti:Test Song]
[ar:RMusic]
[offset:500]
[00:12.50]Deuxième ligne
[00:05.00][00:20.125]Refrain
[00:01.00]Intro
";
        let lyrics = parse_lrc(raw, "sidecar").expect("lrc should parse");
        assert_eq!(lyrics.format, "lrc");
        assert_eq!(lyrics.source, "sidecar");
        assert_eq!(lyrics.lines.len(), 4);
        assert_eq!(lyrics.lines[0].time_ms, Some(500));
        assert_eq!(lyrics.lines[0].text, "Intro");
        assert_eq!(lyrics.lines[1].time_ms, Some(4500));
        assert_eq!(lyrics.lines[1].text, "Refrain");
        assert_eq!(lyrics.lines[2].time_ms, Some(12000));
        assert_eq!(lyrics.lines[2].text, "Deuxième ligne");
        assert_eq!(lyrics.lines[3].time_ms, Some(19625));
        assert_eq!(lyrics.lines[3].text, "Refrain");
    }

    #[test]
    fn falls_back_to_plain_text_lyrics() {
        let raw = "Premier vers\nDeuxième vers\n";
        let lyrics = parse_lrc(raw, "embedded").expect("plain lyrics should parse");
        assert_eq!(lyrics.format, "plain");
        assert_eq!(lyrics.source, "embedded");
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].time_ms, None);
    }

    #[test]
    fn rejects_empty_input() {
        assert!(parse_lrc("   \n\t ", "embedded").is_none());
    }
}
