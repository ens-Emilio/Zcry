// Screen capture for Phase 0: xdg-desktop-portal Screenshot (one-shot).
// shortcut: no persistent PipeWire session yet; portal screenshot works on every
// DE and gives us the frozen-frame backdrop CircleFlow uses. Swap for a persistent
// ScreenCast session if the consent prompt/latency proves annoying.

use base64::Engine;
use image::DynamicImage;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

static LAST_FRAME: Mutex<Option<DynamicImage>> = Mutex::new(None);

/// Takes a full-screen screenshot via the portal and returns it as a PNG data URL.
/// The frame is also cached in memory for crop_selection.
#[tauri::command]
pub async fn grab_frame(interactive: bool) -> Result<String, String> {
    grab_frame_inner(interactive).await
}

pub async fn grab_frame_inner(interactive: bool) -> Result<String, String> {
    let bytes = match grab_via_portal(interactive).await {
        Ok(b) => b,
        Err(portal_err) => {
            eprintln!("zcry: portal screenshot unavailable ({portal_err}), trying CLI fallback");
            grab_via_cli_fallback().await.map_err(|cli_err| {
                format!("{portal_err}; fallback failed: {cli_err}")
            })?
        }
    };

    let img = image::load_from_memory(&bytes).map_err(|e| format!("decode screenshot: {e}"))?;

    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;

    *LAST_FRAME.lock().unwrap() = Some(img);

    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Ok(format!("data:image/png;base64,{b64}"))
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

async fn grab_via_cli_fallback() -> Result<Vec<u8>, String> {
    let tmp_path = std::env::temp_dir().join(format!("zcry-capture-{}.png", uuid::Uuid::new_v4()));
    let path_str = tmp_path.to_string_lossy().to_string();

    let candidates: [(&str, Vec<&str>); 4] = [
        ("spectacle", vec!["-f", "-b", "-n", "-o", &path_str]),
        ("grim", vec![&path_str]),
        ("gnome-screenshot", vec!["-f", &path_str]),
        ("scrot", vec![&path_str]),
    ];

    let mut errors = Vec::new();
    for (bin, args) in candidates {
        let _ = std::fs::remove_file(&tmp_path);
        match tokio::process::Command::new(bin).args(&args).output().await {
            Ok(out) if out.status.success() => {
                if let Ok(bytes) = std::fs::read(&tmp_path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    if !bytes.is_empty() {
                        eprintln!("zcry: captured frame via {bin}");
                        return Ok(bytes);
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

    let _ = std::fs::remove_file(&tmp_path);
    Err(errors.join(" | "))
}

/// Returns the last captured frame as a PNG data URL, if any.
/// Used by the frontend on mount: the window may be shown before the page
/// finished loading and missed the toggle-overlay event.
#[tauri::command]
pub async fn get_pending_frame() -> Result<Option<String>, String> {
    let guard = LAST_FRAME.lock().unwrap();
    match guard.as_ref() {
        Some(img) => {
            let mut png = Vec::new();
            img.to_rgba8()
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .map_err(|e| format!("encode png: {e}"))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
            Ok(Some(format!("data:image/png;base64,{b64}")))
        }
        None => Ok(None),
    }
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

    let src = frame.to_rgba8();
    let (w, h) = src.dimensions();
    let (max_x, max_y) = (max_x.min(w), max_y.min(h));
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
}
