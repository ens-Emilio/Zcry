use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicHistoryEntry {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub shazam_url: Option<String>,
    pub timestamp: u64,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
}

fn history_path() -> PathBuf {
    config_dir().join("music_history.json")
}

pub fn load_history() -> Vec<MusicHistoryEntry> {
    load_history_from(&history_path())
}

fn load_history_from(path: &Path) -> Vec<MusicHistoryEntry> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_history_to(path: &Path, list: &[MusicHistoryEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

pub fn push_history(entry: MusicHistoryEntry) {
    let mut list = load_history();
    list.insert(0, entry);
    let retention_days = crate::settings::load().music_history_retention_days as u64;
    if retention_days > 0 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cutoff = now.saturating_sub(retention_days * 86400);
        list.retain(|e| e.timestamp >= cutoff);
    }
    list.truncate(100);
    let _ = save_history_to(&history_path(), &list);
}

#[tauri::command]
pub fn get_music_history() -> Vec<MusicHistoryEntry> {
    load_history()
}

#[tauri::command]
pub fn clear_music_history() -> Result<(), String> {
    let p = history_path();
    if p.exists() {
        fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn toggle_favorite_in_list(
    list: &mut [MusicHistoryEntry],
    timestamp: u64,
) -> Result<bool, String> {
    let Some(entry) = list.iter_mut().find(|e| e.timestamp == timestamp) else {
        return Err(format!("music history entry not found for timestamp {timestamp}"));
    };
    entry.favorite = !entry.favorite;
    Ok(entry.favorite)
}

#[tauri::command]
pub fn toggle_music_favorite(timestamp: u64) -> Result<Vec<MusicHistoryEntry>, String> {
    let path = history_path();
    let mut list = load_history_from(&path);
    toggle_favorite_in_list(&mut list, timestamp)?;
    save_history_to(&path, &list)?;
    Ok(list)
}

pub fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn set_tags_in_list(
    list: &mut [MusicHistoryEntry],
    timestamp: u64,
    tags: Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(entry) = list.iter_mut().find(|e| e.timestamp == timestamp) else {
        return Err(format!("music history entry not found for timestamp {timestamp}"));
    };
    let normalized = normalize_tags(tags);
    entry.tags = normalized.clone();
    Ok(normalized)
}

#[tauri::command]
pub fn set_music_tags(
    timestamp: u64,
    tags: Vec<String>,
) -> Result<Vec<MusicHistoryEntry>, String> {
    let path = history_path();
    let mut list = load_history_from(&path);
    set_tags_in_list(&mut list, timestamp, tags)?;
    save_history_to(&path, &list)?;
    Ok(list)
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub fn format_music_history(
    entries: &[MusicHistoryEntry],
    format: &str,
) -> Result<String, String> {
    match format.trim().to_ascii_lowercase().as_str() {
        "csv" => {
            let mut out = String::from("title,artist,album,shazam_url,cover_url,timestamp,favorite,tags\n");
            for entry in entries {
                let row = [
                    csv_escape(&entry.title),
                    csv_escape(&entry.artist),
                    csv_escape(entry.album.as_deref().unwrap_or("")),
                    csv_escape(entry.shazam_url.as_deref().unwrap_or("")),
                    csv_escape(entry.cover_url.as_deref().unwrap_or("")),
                    entry.timestamp.to_string(),
                    entry.favorite.to_string(),
                    csv_escape(&entry.tags.join(";")),
                ]
                .join(",");
                out.push_str(&row);
                out.push('\n');
            }
            Ok(out)
        }
        "m3u" | "m3u8" => {
            let mut out = String::from("#EXTM3U\n");
            for entry in entries {
                let Some(url) = entry
                    .shazam_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
                else {
                    continue;
                };
                out.push_str(&format!("#EXTINF:-1,{} - {}\n{}\n", entry.artist, entry.title, url));
            }
            Ok(out)
        }
        other => Err(format!("unsupported export format: {other}")),
    }
}

#[tauri::command]
pub fn export_music_history(format: String) -> Result<String, String> {
    let list = load_history();
    format_music_history(&list, &format)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entries() -> Vec<MusicHistoryEntry> {
        vec![
            MusicHistoryEntry {
                title: "Neon, Dreams".into(),
                artist: "Synth \"Wave\"".into(),
                album: Some("Night Drive".into()),
                cover_url: Some("https://cdn.example.com/cover1.jpg".into()),
                shazam_url: Some("https://www.shazam.com/track/123".into()),
                timestamp: 1_700_000_001,
                favorite: true,
                tags: vec!["chill".into(), "retro".into()],
            },
            MusicHistoryEntry {
                title: "Offline Hum".into(),
                artist: "Unknown".into(),
                album: None,
                cover_url: None,
                shazam_url: None,
                timestamp: 1_700_000_002,
                favorite: false,
                tags: Vec::new(),
            },
        ]
    }

    #[test]
    fn legacy_json_without_favorite_and_tags_deserializes() {
        let legacy = r#"[{
            "title": "Blue Monday",
            "artist": "New Order",
            "album": null,
            "cover_url": null,
            "shazam_url": "https://www.shazam.com/track/1",
            "timestamp": 1700000000
        }]"#;
        let parsed: Vec<MusicHistoryEntry> = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(!parsed[0].favorite);
        assert!(parsed[0].tags.is_empty());
    }

    #[test]
    fn toggle_favorite_and_set_tags_update_matching_entry() {
        let mut list = sample_entries();
        assert!(!toggle_favorite_in_list(&mut list, 1_700_000_001).unwrap());
        assert!(toggle_favorite_in_list(&mut list, 1_700_000_002).unwrap());
        assert!(toggle_favorite_in_list(&mut list, 999).is_err());

        let saved_tags = set_tags_in_list(
            &mut list,
            1_700_000_002,
            vec!["  focus ".into(), "Focus".into(), "".into(), "electronic".into()],
        )
        .unwrap();
        assert_eq!(saved_tags, vec!["focus", "electronic"]);
        assert_eq!(list[1].tags, vec!["focus", "electronic"]);
        assert!(set_tags_in_list(&mut list, 999, vec!["a".into()]).is_err());
    }

    #[test]
    fn export_csv_escapes_commas_and_quotes() {
        let entries = sample_entries();
        let csv = format_music_history(&entries, "csv").unwrap();
        assert!(csv.starts_with("title,artist,album,shazam_url,cover_url,timestamp,favorite,tags\n"));
        assert!(csv.contains("\"Neon, Dreams\",\"Synth \"\"Wave\"\"\",Night Drive"));
        assert!(csv.contains("chill;retro"));
    }

    #[test]
    fn export_m3u_skips_entries_without_urls() {
        let entries = sample_entries();
        let m3u = format_music_history(&entries, "M3U").unwrap();
        assert!(m3u.starts_with("#EXTM3U\n"));
        assert!(m3u.contains("#EXTINF:-1,Synth \"Wave\" - Neon, Dreams\nhttps://www.shazam.com/track/123\n"));
        assert!(!m3u.contains("Offline Hum"));
    }

    #[test]
    fn export_rejects_unknown_format() {
        assert!(format_music_history(&[], "xlsx").is_err());
    }
}
