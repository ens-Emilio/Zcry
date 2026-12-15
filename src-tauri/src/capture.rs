// Screen capture for Phase 0: xdg-desktop-portal Screenshot (one-shot).
// shortcut: no persistent PipeWire session yet; portal screenshot works on every
// DE and gives us the frozen-frame backdrop CircleFlow uses. Swap for a persistent
// ScreenCast session if the consent prompt/latency proves annoying.

use base64::Engine;
use image::DynamicImage;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_FRAME_BUFFER: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale_factor: f64,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureDiagnostics {
    pub backend: String,
    pub session_type: String,
    pub portal_available: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFrameSummary {
    pub id: u64,
    pub timestamp_ms: u64,
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
}

#[derive(Clone)]
struct BufferedFrame {
    summary: RecentFrameSummary,
    image: Option<DynamicImage>,
}

static LAST_FRAME: Mutex<Option<DynamicImage>> = Mutex::new(None);
static LAST_FRAME_DATA_URL: Mutex<Option<String>> = Mutex::new(None);
static LAST_REGION: Mutex<Option<LastRegion>> = Mutex::new(None);
static CAPTURE_DIAGNOSTICS: Mutex<Option<CaptureDiagnostics>> = Mutex::new(None);
static FRAME_BUFFER: Mutex<VecDeque<BufferedFrame>> = Mutex::new(VecDeque::new());
static NEXT_FRAME_ID: AtomicU64 = AtomicU64::new(1);

fn current_session_type() -> String {
    std::env::var("XDG_SESSION_TYPE")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn update_diagnostics(backend: &str, portal_available: bool, last_error: Option<String>) -> CaptureDiagnostics {
    let diag = CaptureDiagnostics {
        backend: backend.to_string(),
        session_type: current_session_type(),
        portal_available,
        last_error,
    };
    *CAPTURE_DIAGNOSTICS.lock().unwrap() = Some(diag.clone());
    diag
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn push_frame_into(
    buffer: &mut VecDeque<BufferedFrame>,
    id: u64,
    timestamp_ms: u64,
    data_url: String,
    source: String,
    image: Option<DynamicImage>,
) {
    let (width, height) = image
        .as_ref()
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));
    if buffer.len() >= MAX_FRAME_BUFFER {
        buffer.pop_front();
    }
    buffer.push_back(BufferedFrame {
        summary: RecentFrameSummary {
            id,
            timestamp_ms,
            source,
            width,
            height,
            data_url,
        },
        image,
    });
}

fn finalize_captured_frame(bytes: Vec<u8>, source: String) -> Result<String, String> {
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let data_url = format!("data:image/png;base64,{b64}");
    *LAST_FRAME_DATA_URL.lock().unwrap() = Some(data_url.clone());

    let frame_id = NEXT_FRAME_ID.fetch_add(1, Ordering::Relaxed);
    {
        let mut buffer = FRAME_BUFFER.lock().unwrap();
        push_frame_into(
            &mut buffer,
            frame_id,
            now_epoch_ms(),
            data_url.clone(),
            source,
            None,
        );
    }

    // Decode in a background blocking task so the overlay opens immediately without waiting
    // on unoptimized debug-mode PNG decoding.
    tokio::task::spawn_blocking(move || {
        match image::load_from_memory(&bytes) {
            Ok(img) => {
                let (w, h) = (img.width(), img.height());
                *LAST_FRAME.lock().unwrap() = Some(img.clone());
                let mut buffer = FRAME_BUFFER.lock().unwrap();
                if let Some(entry) = buffer.iter_mut().find(|f| f.summary.id == frame_id) {
                    entry.summary.width = w;
                    entry.summary.height = h;
                    entry.image = Some(img);
                }
            }
            Err(e) => eprintln!("zcry: background decode screenshot failed: {e}"),
        }
    });

    Ok(data_url)
}

/// Takes a full-screen screenshot via the portal and returns it as a PNG data URL.
/// The frame is also cached in memory for crop_selection.
#[tauri::command]
pub async fn grab_frame(interactive: bool) -> Result<String, String> {
    grab_frame_inner(interactive).await
}

/// Waits delay_ms milliseconds before capturing a frame (for menus/tooltips/transient UI).
#[tauri::command]
pub async fn grab_frame_delayed(delay_ms: u64, interactive: bool) -> Result<String, String> {
    if delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
    }
    grab_frame_inner(interactive).await
}

pub async fn grab_frame_inner(interactive: bool) -> Result<String, String> {
    let (bytes, source) = match grab_via_portal(interactive).await {
        Ok(b) => {
            update_diagnostics("portal", true, None);
            (b, "portal".to_string())
        }
        Err(portal_err) => {
            eprintln!("zcry: portal screenshot unavailable ({portal_err}), trying CLI fallback");
            match grab_via_cli_fallback().await {
                Ok((b, bin)) => {
                    let backend = format!("cli:{bin}");
                    update_diagnostics(&backend, false, Some(portal_err));
                    (b, backend)
                }
                Err(cli_err) => {
                    let combined = format!("{portal_err}; fallback failed: {cli_err}");
                    update_diagnostics("none", false, Some(combined.clone()));
                    return Err(combined);
                }
            }
        }
    };

    finalize_captured_frame(bytes, source)
}

/// Captures a single window using the interactive desktop portal or window-aware CLI tools.
#[tauri::command]
pub async fn grab_window_portal() -> Result<String, String> {
    let (bytes, source) = match grab_via_portal(true).await {
        Ok(b) => {
            update_diagnostics("portal", true, None);
            (b, "window-portal".to_string())
        }
        Err(portal_err) => {
            eprintln!("zcry: portal window capture unavailable ({portal_err}), trying CLI fallback");
            match grab_window_cli_fallback().await {
                Ok((b, bin)) => {
                    let backend = format!("cli:{bin}");
                    update_diagnostics(&backend, false, Some(portal_err));
                    (b, format!("window-{backend}"))
                }
                Err(cli_err) => {
                    let combined = format!("{portal_err}; window fallback failed: {cli_err}");
                    update_diagnostics("none", false, Some(combined.clone()));
                    return Err(combined);
                }
            }
        }
    };

    finalize_captured_frame(bytes, source)
}

async fn grab_via_portal(interactive: bool) -> Result<Vec<u8>, String> {
    let proxy = ashpd::desktop::screenshot::ScreenshotProxy::new()
        .await
        .map_err(|e| format!("portal connect failed: {e}"))?;
    let response = proxy
        .screenshot(
            None,
            ashpd::desktop::screenshot::ScreenshotOptions::default()
                .set_modal(false)
                .set_interactive(interactive),
        )
        .await
        .map_err(|e| format!("portal screenshot failed: {e}"))?
        .response()
        .map_err(|e| format!("portal screenshot failed: {e}"))?;

    let uri = response.uri().to_string();
    let path = uri.strip_prefix("file://").unwrap_or(&uri).to_string();
    std::fs::read(&path).map_err(|e| format!("read screenshot {path}: {e}"))
}

async fn run_cli_candidates(candidates: Vec<(&str, Vec<String>)>, tmp_path: &std::path::Path) -> Result<(Vec<u8>, String), String> {
    let mut errors = Vec::new();
    for (bin, args) in candidates {
        let _ = std::fs::remove_file(tmp_path);
        match tokio::process::Command::new(bin).args(&args).output().await {
            Ok(out) if out.status.success() => {
                if let Ok(bytes) = std::fs::read(tmp_path) {
                    let _ = std::fs::remove_file(tmp_path);
                    if !bytes.is_empty() {
                        eprintln!("zcry: captured frame via {bin}");
                        return Ok((bytes, bin.to_string()));
                    }
                }
                errors.push(format!("{bin}: exited ok but produced no file"));
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                errors.push(format!("{bin}: {} {}", out.status, stderr.trim()));
            }
            Err(e) => {
                errors.push(format!("{bin}: {e}"));
            }
        }
    }

    let _ = std::fs::remove_file(tmp_path);
    Err(errors.join(" | "))
}

async fn grab_via_cli_fallback() -> Result<(Vec<u8>, String), String> {
    let tmp_path = std::env::temp_dir().join(format!("zcry-capture-{}.png", uuid::Uuid::new_v4()));
    let path_str = tmp_path.to_string_lossy().to_string();

    let candidates = vec![
        ("spectacle", vec!["-f".into(), "-b".into(), "-n".into(), "-o".into(), path_str.clone()]),
        ("grim", vec![path_str.clone()]),
        ("gnome-screenshot", vec!["-f".into(), path_str.clone()]),
        ("scrot", vec![path_str]),
    ];

    run_cli_candidates(candidates, &tmp_path).await
}

async fn grab_window_cli_fallback() -> Result<(Vec<u8>, String), String> {
    let tmp_path = std::env::temp_dir().join(format!("zcry-window-{}.png", uuid::Uuid::new_v4()));
    let path_str = tmp_path.to_string_lossy().to_string();

    let candidates = vec![
        ("spectacle", vec!["-a".into(), "-b".into(), "-n".into(), "-o".into(), path_str.clone()]),
        ("gnome-screenshot", vec!["-w".into(), "-f".into(), path_str.clone()]),
        ("scrot", vec!["-u".into(), path_str.clone()]),
        ("grim", vec![path_str]),
    ];

    run_cli_candidates(candidates, &tmp_path).await
}

#[cfg(test)]
pub fn set_pending_frame_data_url(data_url: String) {
    *LAST_FRAME_DATA_URL.lock().unwrap() = Some(data_url);
}

pub fn set_pending_frame_from_bytes(bytes: &[u8], data_url: String) -> Result<(), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("decode image: {e}"))?;
    *LAST_FRAME.lock().unwrap() = Some(img);
    *LAST_FRAME_DATA_URL.lock().unwrap() = Some(data_url);
    Ok(())
}

/// Returns the last captured frame as a PNG data URL, if any.
/// Used by the frontend on mount: the window may be shown before the page
/// finished loading and missed the toggle-overlay event.
#[tauri::command]
pub async fn get_pending_frame() -> Result<Option<String>, String> {
    Ok(LAST_FRAME_DATA_URL.lock().unwrap().clone())
}

fn crop_image_region(frame: &DynamicImage, region: LastRegion) -> Result<String, String> {
    let src = frame.to_rgba8();
    let (w, h) = src.dimensions();
    let min_x = region.x.min(w);
    let min_y = region.y.min(h);
    let max_x = region.x.saturating_add(region.width).min(w);
    let max_y = region.y.saturating_add(region.height).min(h);
    if max_x <= min_x || max_y <= min_y {
        return Err("empty selection".into());
    }

    let mut out = image::RgbaImage::new(max_x - min_x, max_y - min_y);
    for y in min_y..max_y {
        for x in min_x..max_x {
            out.put_pixel(x - min_x, y - min_y, *src.get_pixel(x, y));
        }
    }

    let mut jpeg = Vec::new();
    DynamicImage::ImageRgba8(out)
        .to_rgb8()
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .map_err(|e| format!("encode jpeg: {e}"))?;
    eprintln!(
        "zeroflow: crop_selection frame {w}x{h}, bbox {min_x},{min_y}..{max_x},{max_y}"
    );

    Ok(base64::engine::general_purpose::STANDARD.encode(&jpeg))
}

/// Crops the cached frame to the lasso polygon (keeps pixels inside the polygon),
/// JPEG-encodes, returns base64 (no data: prefix).
#[tauri::command]
pub async fn crop_selection(polygon: Vec<Point>) -> Result<String, String> {
    let guard = LAST_FRAME.lock().unwrap();
    let frame = guard.as_ref().ok_or("no frame grabbed yet")?;

    // Bounding-box crop of the lasso, like the original CircleFlow: the
    // selection is the rect the lasso encloses, not the literal stroke path.
    let xs: Vec<f64> = polygon.iter().map(|p| p.x).collect();
    let ys: Vec<f64> = polygon.iter().map(|p| p.y).collect();
    let (min_x, max_x) = (
        xs.iter().cloned().fold(f64::INFINITY, f64::min).floor().max(0.0) as u32,
        xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max).ceil() as u32,
    );
    let (min_y, max_y) = (
        ys.iter().cloned().fold(f64::INFINITY, f64::min).floor().max(0.0) as u32,
        ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max).ceil() as u32,
    );

    let (w, h) = (frame.width(), frame.height());
    let clamped_min_x = min_x.min(w);
    let clamped_min_y = min_y.min(h);
    let clamped_max_x = max_x.min(w);
    let clamped_max_y = max_y.min(h);
    if clamped_max_x <= clamped_min_x || clamped_max_y <= clamped_min_y {
        return Err("empty selection".into());
    }

    let region = LastRegion {
        x: clamped_min_x,
        y: clamped_min_y,
        width: clamped_max_x - clamped_min_x,
        height: clamped_max_y - clamped_min_y,
    };
    let encoded = crop_image_region(frame, region)?;
    *LAST_REGION.lock().unwrap() = Some(region);
    Ok(encoded)
}

fn data_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("zeroflow");
        }
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
}

fn last_region_path() -> PathBuf {
    data_dir().join("last_region.json")
}

fn load_last_region_from(path: &Path) -> Result<Option<LastRegion>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("read last_region {}: {e}", path.display()))?;
    let parsed: LastRegion = match serde_json::from_str(&raw) {
        Ok(region) => region,
        Err(_) => return Ok(None),
    };
    if parsed.width == 0 || parsed.height == 0 {
        return Ok(None);
    }
    Ok(Some(parsed))
}

fn get_last_region_at(path: &Path) -> Result<Option<LastRegion>, String> {
    if let Some(region) = *LAST_REGION.lock().unwrap() {
        return Ok(Some(region));
    }
    let loaded = load_last_region_from(path)?;
    if let Some(region) = loaded {
        *LAST_REGION.lock().unwrap() = Some(region);
    }
    Ok(loaded)
}

fn set_last_region_at(path: &Path, region: LastRegion) -> Result<(), String> {
    if region.width == 0 || region.height == 0 {
        return Err("region width and height must be positive".into());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create last_region dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&region)
        .map_err(|e| format!("serialize last_region: {e}"))?;
    std::fs::write(path, json)
        .map_err(|e| format!("write last_region {}: {e}", path.display()))?;
    *LAST_REGION.lock().unwrap() = Some(region);
    Ok(())
}

#[tauri::command]
pub fn get_last_region() -> Result<Option<LastRegion>, String> {
    get_last_region_at(&last_region_path())
}

#[tauri::command]
pub fn set_last_region(region: LastRegion) -> Result<(), String> {
    set_last_region_at(&last_region_path(), region)
}

#[tauri::command]
pub async fn crop_last_region() -> Result<String, String> {
    let region = get_last_region()?.ok_or("no last region saved")?;
    let guard = LAST_FRAME.lock().unwrap();
    let frame = guard.as_ref().ok_or("no frame grabbed yet")?;
    crop_image_region(frame, region)
}

pub fn parse_xrandr_output(text: &str) -> Vec<MonitorInfo> {
    let mut monitors = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(status) = parts.next() else { continue };
        if status != "connected" {
            continue;
        }
        let tokens: Vec<&str> = parts.collect();
        let primary = tokens.first().copied() == Some("primary");
        let geom_token = tokens.iter().find(|tok| {
            tok.contains('x') && tok.contains('+') && tok.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        });
        let Some(geom) = geom_token else { continue };
        let mut plus_parts = geom.split('+');
        let Some(dims) = plus_parts.next() else { continue };
        let Some(x_str) = plus_parts.next() else { continue };
        let Some(y_str) = plus_parts.next() else { continue };
        let mut dim_parts = dims.split('x');
        let (Ok(width), Ok(height), Ok(x), Ok(y)) = (
            dim_parts.next().unwrap_or("").parse::<u32>(),
            dim_parts.next().unwrap_or("").parse::<u32>(),
            x_str.parse::<i32>(),
            y_str.parse::<i32>(),
        ) else {
            continue;
        };
        monitors.push(MonitorInfo {
            name: name.to_string(),
            width,
            height,
            x,
            y,
            scale_factor: 1.0,
            primary,
        });
    }
    monitors
}

pub fn parse_hyprctl_monitors(json: &str) -> Vec<MonitorInfo> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let width = item.get("width")?.as_u64()? as u32;
            let height = item.get("height")?.as_u64()? as u32;
            let x = item.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = item.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let scale_factor = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let primary = item.get("focused").and_then(|v| v.as_bool()).unwrap_or(false);
            Some(MonitorInfo {
                name,
                width,
                height,
                x,
                y,
                scale_factor,
                primary,
            })
        })
        .collect()
}

pub fn parse_sway_outputs(json: &str) -> Vec<MonitorInfo> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            if item.get("active").and_then(|v| v.as_bool()) == Some(false) {
                return None;
            }
            let name = item.get("name")?.as_str()?.to_string();
            let rect = item.get("rect")?;
            let width = rect.get("width")?.as_u64()? as u32;
            let height = rect.get("height")?.as_u64()? as u32;
            let x = rect.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = rect.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let scale_factor = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let primary = item.get("focused").and_then(|v| v.as_bool()).unwrap_or(false);
            Some(MonitorInfo {
                name,
                width,
                height,
                x,
                y,
                scale_factor,
                primary,
            })
        })
        .collect()
}

#[tauri::command]
pub async fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    let mut errors = Vec::new();

    if let Ok(out) = tokio::process::Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
        .await
    {
        if out.status.success() {
            let monitors = parse_hyprctl_monitors(&String::from_utf8_lossy(&out.stdout));
            if !monitors.is_empty() {
                return Ok(monitors);
            }
        } else {
            errors.push(format!("hyprctl: {}", out.status));
        }
    }

    if let Ok(out) = tokio::process::Command::new("swaymsg")
        .args(["-t", "get_outputs"])
        .output()
        .await
    {
        if out.status.success() {
            let monitors = parse_sway_outputs(&String::from_utf8_lossy(&out.stdout));
            if !monitors.is_empty() {
                return Ok(monitors);
            }
        } else {
            errors.push(format!("swaymsg: {}", out.status));
        }
    }

    match tokio::process::Command::new("xrandr")
        .arg("--query")
        .output()
        .await
    {
        Ok(out) if out.status.success() => {
            let monitors = parse_xrandr_output(&String::from_utf8_lossy(&out.stdout));
            Ok(monitors)
        }
        Ok(out) => {
            errors.push(format!("xrandr: {}", out.status));
            Err(errors.join(" | "))
        }
        Err(e) => {
            errors.push(format!("xrandr: {e}"));
            Err(errors.join(" | "))
        }
    }
}

#[tauri::command]
pub async fn get_capture_diagnostics() -> Result<CaptureDiagnostics, String> {
    if let Some(mut diag) = CAPTURE_DIAGNOSTICS.lock().unwrap().clone() {
        diag.session_type = current_session_type();
        return Ok(diag);
    }
    reconnect_capture_backend().await
}

#[tauri::command]
pub async fn reconnect_capture_backend() -> Result<CaptureDiagnostics, String> {
    match ashpd::desktop::screenshot::ScreenshotProxy::new().await {
        Ok(_) => Ok(update_diagnostics("portal", true, None)),
        Err(e) => Ok(update_diagnostics(
            "cli-fallback",
            false,
            Some(format!("portal connect failed: {e}")),
        )),
    }
}

#[tauri::command]
pub async fn get_recent_frames() -> Result<Vec<RecentFrameSummary>, String> {
    let buffer = FRAME_BUFFER.lock().unwrap();
    Ok(buffer.iter().rev().map(|f| f.summary.clone()).collect())
}

#[tauri::command]
pub async fn select_recent_frame(id: u64) -> Result<String, String> {
    let (data_url, cached_img) = {
        let buffer = FRAME_BUFFER.lock().unwrap();
        let entry = buffer
            .iter()
            .find(|f| f.summary.id == id)
            .ok_or_else(|| format!("recent frame {id} not found"))?;
        (entry.summary.data_url.clone(), entry.image.clone())
    };

    let decoded = match cached_img {
        Some(img) => img,
        None => {
            let b64 = data_url
                .split_once(",")
                .map(|(_, rest)| rest)
                .unwrap_or(&data_url);
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| format!("decode recent frame base64: {e}"))?;
            let img = image::load_from_memory(&bytes)
                .map_err(|e| format!("decode recent frame image: {e}"))?;
            let mut buffer = FRAME_BUFFER.lock().unwrap();
            if let Some(entry) = buffer.iter_mut().find(|f| f.summary.id == id) {
                entry.summary.width = img.width();
                entry.summary.height = img.height();
                entry.image = Some(img.clone());
            }
            img
        }
    };

    *LAST_FRAME_DATA_URL.lock().unwrap() = Some(data_url.clone());
    *LAST_FRAME.lock().unwrap() = Some(decoded);
    Ok(data_url)
}

#[cfg(test)]
fn point_in_polygon(px: f64, py: f64, polygon: &[Point]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let a = &polygon[i];
        let b = &polygon[j];
        let intersects =
            (a.y > py) != (b.y > py) && px < (b.x - a.x) * (py - a.y) / (b.y - a.y) + a.x;
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    static TEST_STATE_LOCK: Mutex<()> = Mutex::new(());

    struct TempXdgDataHomeGuard {
        prev: Option<std::ffi::OsString>,
        dir: PathBuf,
    }

    impl TempXdgDataHomeGuard {
        fn new(suffix: &str) -> Self {
            let prev = std::env::var_os("XDG_DATA_HOME");
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "zeroflow_capture_test_{suffix}_{}_{}",
                std::process::id(),
                nanos
            ));
            std::fs::create_dir_all(&dir).unwrap();
            std::env::set_var("XDG_DATA_HOME", &dir);
            Self { prev, dir }
        }
    }

    impl Drop for TempXdgDataHomeGuard {
        fn drop(&mut self) {
            if let Some(ref prev) = self.prev {
                std::env::set_var("XDG_DATA_HOME", prev);
            } else {
                std::env::remove_var("XDG_DATA_HOME");
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn make_test_png_bytes(width: u32, height: u32, fill: [u8; 4]) -> (DynamicImage, Vec<u8>, String) {
        let mut img = RgbaImage::new(width, height);
        for p in img.pixels_mut() {
            *p = Rgba(fill);
        }
        let dyn_img = DynamicImage::ImageRgba8(img);
        let mut png = Vec::new();
        dyn_img
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        (dyn_img, png, format!("data:image/png;base64,{b64}"))
    }

    fn make_test_png_data_url(width: u32, height: u32, fill: [u8; 4]) -> (DynamicImage, String) {
        let (dyn_img, _, data_url) = make_test_png_bytes(width, height, fill);
        (dyn_img, data_url)
    }

    #[test]
    fn point_in_polygon_square() {
        let square = [
            Point { x: 0.0, y: 0.0 },
            Point { x: 10.0, y: 0.0 },
            Point { x: 10.0, y: 10.0 },
            Point { x: 0.0, y: 10.0 },
        ];
        assert!(point_in_polygon(5.0, 5.0, &square));
        assert!(!point_in_polygon(15.0, 5.0, &square));
        assert!(!point_in_polygon(0.0, 0.0, &[]));
    }

    #[test]
    fn last_region_roundtrip_and_crop() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        let _xdg = TempXdgDataHomeGuard::new("roundtrip");
        *LAST_REGION.lock().unwrap() = None;
        assert_eq!(get_last_region().unwrap(), None);

        let err = set_last_region(LastRegion {
            x: 1,
            y: 2,
            width: 0,
            height: 10,
        })
        .unwrap_err();
        assert!(err.contains("positive"));

        let region = LastRegion {
            x: 10,
            y: 12,
            width: 24,
            height: 16,
        };
        set_last_region(region).unwrap();
        assert_eq!(get_last_region().unwrap(), Some(region));

        let (frame, _) = make_test_png_data_url(64, 48, [120, 40, 200, 255]);
        *LAST_FRAME.lock().unwrap() = Some(frame);

        let rt = tokio::runtime::Runtime::new().unwrap();
        let cropped_b64 = rt.block_on(crop_last_region()).unwrap();
        let cropped_bytes = base64::engine::general_purpose::STANDARD
            .decode(cropped_b64)
            .unwrap();
        let decoded = image::load_from_memory(&cropped_bytes).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (24, 16));
    }

    #[test]
    fn crop_selection_updates_last_region() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        let (frame, _) = make_test_png_data_url(100, 80, [10, 20, 30, 255]);
        *LAST_FRAME.lock().unwrap() = Some(frame);
        *LAST_REGION.lock().unwrap() = None;

        let rt = tokio::runtime::Runtime::new().unwrap();
        let _ = rt
            .block_on(crop_selection(vec![
                Point { x: 10.2, y: 15.7 },
                Point { x: 40.8, y: 55.1 },
            ]))
            .unwrap();

        assert_eq!(
            get_last_region().unwrap(),
            Some(LastRegion {
                x: 10,
                y: 15,
                width: 31,
                height: 41,
            })
        );
    }

    #[test]
    fn parse_xrandr_output_extracts_monitors() {
        let sample = "\
Screen 0: minimum 320 x 200, current 4480 x 1440, maximum 16384 x 16384
DP-1 connected primary 2560x1440+0+0 (normal left inverted right x axis y axis) 597mm x 336mm
   2560x1440     59.95*+
HDMI-1 connected 1920x1080+2560+180 (normal left inverted right x axis y axis) 527mm x 296mm
   1920x1080     60.00*+
DP-2 disconnected (normal left inverted right x axis y axis)
";
        let monitors = parse_xrandr_output(sample);
        assert_eq!(monitors.len(), 2);
        assert_eq!(monitors[0].name, "DP-1");
        assert!(monitors[0].primary);
        assert_eq!((monitors[0].width, monitors[0].height), (2560, 1440));
        assert_eq!((monitors[0].x, monitors[0].y), (0, 0));

        assert_eq!(monitors[1].name, "HDMI-1");
        assert!(!monitors[1].primary);
        assert_eq!((monitors[1].width, monitors[1].height), (1920, 1080));
        assert_eq!((monitors[1].x, monitors[1].y), (2560, 180));
    }

    #[test]
    fn parse_hyprctl_and_sway_monitors() {
        let hypr_json = r#"[
            {"name":"eDP-1","width":1920,"height":1080,"x":0,"y":0,"scale":1.25,"focused":true},
            {"name":"DP-3","width":2560,"height":1440,"x":1920,"y":0,"scale":1.0,"focused":false}
        ]"#;
        let hypr = parse_hyprctl_monitors(hypr_json);
        assert_eq!(hypr.len(), 2);
        assert_eq!(hypr[0].scale_factor, 1.25);
        assert!(hypr[0].primary);
        assert_eq!(hypr[1].x, 1920);

        let sway_json = r#"[
            {"name":"HDMI-A-1","active":true,"focused":true,"scale":2.0,"rect":{"x":0,"y":0,"width":3840,"height":2160}},
            {"name":"DP-1","active":false,"focused":false,"scale":1.0,"rect":{"x":0,"y":0,"width":1920,"height":1080}}
        ]"#;
        let sway = parse_sway_outputs(sway_json);
        assert_eq!(sway.len(), 1);
        assert_eq!(sway[0].name, "HDMI-A-1");
        assert_eq!(sway[0].scale_factor, 2.0);
    }

    #[test]
    fn frame_buffer_evicts_oldest_after_8_and_selects_frame() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        FRAME_BUFFER.lock().unwrap().clear();

        let (img_1, url_1) = make_test_png_data_url(8, 8, [1, 2, 3, 255]);
        let (img_10, url_10) = make_test_png_data_url(12, 10, [200, 100, 50, 255]);

        {
            let mut buf = FRAME_BUFFER.lock().unwrap();
            for i in 1..=10u64 {
                let (img, url) = if i == 1 {
                    (img_1.clone(), url_1.clone())
                } else if i == 10 {
                    (img_10.clone(), url_10.clone())
                } else {
                    make_test_png_data_url(4, 4, [i as u8, 0, 0, 255])
                };
                push_frame_into(
                    &mut buf,
                    i,
                    1000 + i,
                    url,
                    "portal".to_string(),
                    Some(img),
                );
            }
        }

        let rt = tokio::runtime::Runtime::new().unwrap();
        let recent = rt.block_on(get_recent_frames()).unwrap();
        assert_eq!(recent.len(), MAX_FRAME_BUFFER);
        assert_eq!(recent.first().unwrap().id, 10);
        assert_eq!(recent.last().unwrap().id, 3);
        assert_eq!(recent.first().unwrap().width, 12);

        let selected = rt.block_on(select_recent_frame(10)).unwrap();
        assert_eq!(selected, url_10);
        assert_eq!(
            LAST_FRAME.lock().unwrap().as_ref().map(|f| (f.width(), f.height())),
            Some((12, 10))
        );

        let missing = rt.block_on(select_recent_frame(1)).unwrap_err();
        assert!(missing.contains("not found"));
    }

    #[test]
    fn diagnostics_updates_and_preserves_last_error() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        let d1 = update_diagnostics("cli:grim", false, Some("portal timeout".into()));
        assert_eq!(d1.backend, "cli:grim");
        assert!(!d1.portal_available);
        assert_eq!(d1.last_error.as_deref(), Some("portal timeout"));

        let d2 = update_diagnostics("portal", true, None);
        assert_eq!(d2.backend, "portal");
        assert!(d2.portal_available);
        assert_eq!(d2.last_error, None);
    }

    #[test]
    fn pending_frame_data_url_is_returned_by_get_pending_frame() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        let expected = "data:image/png;base64,ZmFrZQ==".to_string();
        set_pending_frame_data_url(expected.clone());

        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(rt.block_on(get_pending_frame()).unwrap(), Some(expected));
    }

    #[test]
    fn set_pending_frame_from_bytes_populates_frame_and_allows_crop() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        *LAST_FRAME.lock().unwrap() = None;
        *LAST_FRAME_DATA_URL.lock().unwrap() = None;

        let (_, png_bytes, data_url) = make_test_png_bytes(80, 60, [40, 120, 200, 255]);
        set_pending_frame_from_bytes(&png_bytes, data_url.clone()).unwrap();

        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(rt.block_on(get_pending_frame()).unwrap(), Some(data_url.clone()));

        let cropped_b64 = rt
            .block_on(crop_selection(vec![
                Point { x: 5.0, y: 10.0 },
                Point { x: 35.0, y: 30.0 },
            ]))
            .unwrap();
        let cropped_bytes = base64::engine::general_purpose::STANDARD
            .decode(cropped_b64)
            .unwrap();
        let cropped = image::load_from_memory(&cropped_bytes).unwrap();
        assert_eq!((cropped.width(), cropped.height()), (30, 20));

        assert!(set_pending_frame_from_bytes(b"not-an-image", "bad".into()).is_err());
        assert_eq!(rt.block_on(get_pending_frame()).unwrap(), Some(data_url));
    }

    #[test]
    fn last_region_persists_to_xdg_data_home_and_reloads_when_memory_empty() {
        let _guard = TEST_STATE_LOCK.lock().unwrap();
        let xdg = TempXdgDataHomeGuard::new("persist");
        *LAST_REGION.lock().unwrap() = None;
        assert_eq!(get_last_region().unwrap(), None);

        let region = LastRegion {
            x: 15,
            y: 25,
            width: 120,
            height: 90,
        };
        set_last_region(region).unwrap();

        let persisted_file = xdg.dir.join("zeroflow").join("last_region.json");
        assert!(persisted_file.is_file());

        *LAST_REGION.lock().unwrap() = None;
        assert_eq!(get_last_region().unwrap(), Some(region));

        let (frame, _, _) = make_test_png_bytes(200, 150, [10, 20, 30, 255]);
        *LAST_FRAME.lock().unwrap() = Some(frame);
        *LAST_REGION.lock().unwrap() = None;

        let rt = tokio::runtime::Runtime::new().unwrap();
        let cropped_b64 = rt.block_on(crop_last_region()).unwrap();
        let cropped_bytes = base64::engine::general_purpose::STANDARD
            .decode(cropped_b64)
            .unwrap();
        let cropped = image::load_from_memory(&cropped_bytes).unwrap();
        assert_eq!((cropped.width(), cropped.height()), (120, 90));
    }

    #[test]
    fn delayed_sleep_waits_requested_duration() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let started = std::time::Instant::now();
        rt.block_on(async {
            tokio::time::sleep(Duration::from_millis(25)).await;
        });
        assert!(started.elapsed() >= Duration::from_millis(20));
    }
}
