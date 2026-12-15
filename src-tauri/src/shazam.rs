// Shazam music recognition - detached + guards so it never wedges the compositor.
// Port of reference/CTS/MusicRecognition/* (SongRec).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::music::audio as music_audio;
use crate::music::client as music_client;
use crate::music::fingerprint::ShazamSignatureGenerator;
use crate::music::ShazamLocation;
use crate::music_history::{push_history, MusicHistoryEntry};

static MUSIC_CANCELLED: AtomicBool = AtomicBool::new(false);

async fn wait_for_cancellation() {
    while !MUSIC_CANCELLED.load(Ordering::Relaxed) {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub shazam_url: Option<String>,
    pub apple_music_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct RecognitionResult {
    pub track: Option<ShazamTrack>,
    pub timestamp: u64,
}

async fn match_samples_with_shazam(
    full: &[f32],
    cancellable: bool,
) -> Result<serde_json::Value, String> {
    if music_audio::rms(full) < 0.0001 {
        return Ok(serde_json::json!({
            "status": "no_audio",
            "error": "silence (is music playing on the monitor?)"
        }));
    }

    let mut had_usable = false;
    for secs in [4u32, 8, 12] {
        let need = (secs as usize) * 16000;
        let samples: Vec<f32> = if full.len() >= need {
            full[full.len() - need..].to_vec()
        } else {
            full.to_vec()
        };
        let rms = music_audio::rms(&samples);
        eprintln!(
            "zeroflow: music attempt {secs}s rms={rms:.4} samples={}",
            samples.len()
        );
        if rms < 0.0001 {
            continue;
        }
        if cancellable && MUSIC_CANCELLED.load(Ordering::Relaxed) {
            return Err("music recognition cancelled".into());
        }
        let sig = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            tokio::task::spawn_blocking({
                let samples = samples.clone();
                move || ShazamSignatureGenerator::generate(&samples)
            }),
        )
        .await
        .map_err(|_| "fingerprint timed out (10s)".to_string())?
        .map_err(|e| e.to_string())?;
        if cancellable && MUSIC_CANCELLED.load(Ordering::Relaxed) {
            return Err("music recognition cancelled".into());
        }
        eprintln!(
            "zeroflow: music fingerprint peaks={} duration_ms={}",
            sig.peak_count(),
            sig.duration_ms()
        );
        if sig.peak_count() == 0 {
            continue;
        }
        had_usable = true;
        let loc = ShazamLocation::sao_paulo();
        let rec = if cancellable {
            match tokio::select! {
                _ = wait_for_cancellation() => return Err("music recognition cancelled".into()),
                result = tokio::time::timeout(std::time::Duration::from_secs(8), music_client::recognize(&sig, &loc)) => result,
            } {
                Ok(r) => r,
                Err(_) => {
                    eprintln!("zeroflow: music shazam network timeout at {secs}s");
                    if secs == 12 {
                        return Ok(serde_json::json!({
                            "status": "service_error",
                            "error": "Shazam network timeout"
                        }));
                    } else {
                        continue;
                    }
                }
            }
        } else {
            match tokio::time::timeout(
                std::time::Duration::from_secs(8),
                music_client::recognize(&sig, &loc),
            )
            .await
            {
                Ok(r) => r,
                Err(_) => {
                    if secs == 12 {
                        return Ok(serde_json::json!({
                            "status": "service_error",
                            "error": "Shazam network timeout"
                        }));
                    } else {
                        continue;
                    }
                }
            }
        };
        match rec {
            Ok(Some(rec)) => {
                eprintln!("zeroflow: music matched {} - {}", rec.title, rec.artist);
                if crate::settings::load().save_music_history {
                    push_history(MusicHistoryEntry {
                        title: rec.title.clone(),
                        artist: rec.artist.clone(),
                        album: rec.album.clone(),
                        cover_url: rec.cover_art_url.clone(),
                        shazam_url: rec.share_url.clone(),
                        timestamp: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs(),
                        favorite: false,
                        tags: Vec::new(),
                    });
                }
                let track = ShazamTrack {
                    title: rec.title.clone(),
                    artist: rec.artist.clone(),
                    album: rec.album.clone(),
                    cover_url: rec.cover_art_url.clone(),
                    shazam_url: rec.share_url.clone(),
                    apple_music_url: None,
                };
                return Ok(serde_json::json!({
                    "status": "matched",
                    "track": track,
                    "recognition": rec
                }));
            }
            Ok(None) => {
                eprintln!("zeroflow: music no match at {secs}s, trying longer capture");
                continue;
            }
            Err(e) if e.contains("rate-limited") => {
                return Ok(serde_json::json!({ "status": "rate_limited", "error": e }));
            }
            Err(e) => {
                eprintln!("zeroflow: music shazam error at {secs}s: {e}");
                if secs == 12 {
                    return Ok(serde_json::json!({ "status": "service_error", "error": e }));
                }
                continue;
            }
        }
    }

    if !had_usable {
        return Ok(serde_json::json!({
            "status": "no_audio",
            "error": "silence (is music playing on the monitor?)"
        }));
    }
    Ok(serde_json::json!({
        "status": "no_match",
        "error": "no Shazam match - try louder / closer to speaker"
    }))
}

#[tauri::command]
pub fn list_audio_sources() -> Result<Vec<music_audio::AudioSource>, String> {
    music_audio::list_audio_sources()
}

#[tauri::command]
pub async fn recognize_music_file(file_path: String) -> Result<serde_json::Value, String> {
    let trimmed = file_path.trim().to_string();
    if trimmed.is_empty() {
        return Err("audio file path cannot be empty".into());
    }
    let samples = tokio::task::spawn_blocking(move || {
        music_audio::decode_audio_file_to_mono_16k(&PathBuf::from(trimmed))
    })
    .await
    .map_err(|e| e.to_string())??;

    // Limit to a 12s excerpt when matching a full track file.
    let max_samples = 12 * 16000;
    let slice = if samples.len() > max_samples {
        &samples[..max_samples]
    } else {
        &samples
    };
    match_samples_with_shazam(slice, false).await
}

#[tauri::command]
pub async fn start_music_recognition(app: tauri::AppHandle) -> Result<(), String> {
    MUSIC_CANCELLED.store(false, Ordering::Relaxed);
    let preferred_source = crate::settings::load().preferred_audio_source;
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        use tauri::Emitter;
        let inner = async {
            let full = tokio::task::spawn_blocking(move || {
                music_audio::capture_monitor_from(
                    preferred_source.as_deref(),
                    12,
                    &MUSIC_CANCELLED,
                )
            })
            .await
            .map_err(|e| e.to_string())??;
            eprintln!(
                "zeroflow: music capture 12s samples={} rms={:.4}",
                full.len(),
                music_audio::rms(&full)
            );
            match_samples_with_shazam(&full, true).await
        };
        let res: Result<serde_json::Value, String> =
            match tokio::time::timeout(std::time::Duration::from_secs(35), inner).await {
                Ok(r) => r,
                Err(_) => Err("music overall timeout (35s) - try again".into()),
            };
        let payload = match res {
            Ok(v) => v,
            Err(e) if e == "music recognition cancelled" => {
                serde_json::json!({ "status": "cancelled" })
            }
            Err(e) => serde_json::json!({ "status": "service_error", "error": e }),
        };
        eprintln!("zeroflow: music done -> {}", payload);
        let _ = app2.emit("zeroflow://music-result", payload);
    });
    Ok(())
}

#[tauri::command]
pub async fn stop_music_recognition() -> Result<(), String> {
    MUSIC_CANCELLED.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn recognize_music_file_rejects_empty_and_missing_paths() {
        assert!(recognize_music_file("  ".into()).await.is_err());
        assert!(recognize_music_file("/nonexistent/zeroflow_missing_audio.wav".into())
            .await
            .is_err());
    }

    #[tokio::test]
    async fn recognize_music_file_reports_no_audio_for_silent_wav() {
        let mut wav = Vec::with_capacity(44 + 32000);
        let data_len = 32000u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&32000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.resize(44 + data_len as usize, 0);

        let path = std::env::temp_dir().join(format!("zeroflow_silent_{}.wav", std::process::id()));
        std::fs::write(&path, &wav).unwrap();
        let res = recognize_music_file(path.to_string_lossy().into_owned())
            .await
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res.get("status").and_then(|v| v.as_str()), Some("no_audio"));
    }
}
