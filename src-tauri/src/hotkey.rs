// Minimal hotkey: X11 via x11rb; Wayland via global-shortcuts-portal (ashpd).
// Tauri ships a global-shortcut plugin that does exactly this (plugin chooses backend).
// We'll just wire the command; the plugin provides the registration.
// In KDE Wayland, KGlobalAccel is used instead; the plugin may fall back silently.
// shortcut: plugin registration via setup() in lib.rs; fallback native KGlobalAccel later.

use std::str::FromStr;
use std::sync::Mutex;
use std::time::Instant;

use futures_util::StreamExt;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::capture;

static LAST_TOGGLE: Mutex<Option<Instant>> = Mutex::new(None);
static PORTAL_TASK: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);

const TOGGLE_OVERLAY_EVENT: &str = "zeroflow://toggle-overlay";
const OVERLAY_FRAME_EVENT: &str = "zeroflow://overlay-frame";

fn is_wayland_session() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
}

pub fn to_xdg_trigger(gesture: &str) -> String {
    gesture
        .split('+')
        .map(|part| {
            let token = part.trim();
            let compact: String = token
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            match compact.as_str() {
                "ctrl" | "control" => "CTRL".to_string(),
                "alt" => "ALT".to_string(),
                "shift" => "SHIFT".to_string(),
                "super" | "meta" | "win" | "windows" | "logo" => "LOGO".to_string(),
                "printscreen" | "prtsc" | "prtscn" | "print" | "snapshot" => "Print".to_string(),
                "space" => "space".to_string(),
                other if other.len() == 1 => other.to_string(),
                _ => token.to_string(),
            }
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

fn should_debounce_toggle() -> bool {
    let mut guard = LAST_TOGGLE.lock().unwrap();
    if let Some(t) = *guard {
        if t.elapsed().as_millis() < 400 {
            return true;
        }
    }
    *guard = Some(Instant::now());
    false
}

fn stop_wayland_portal_shortcut() {
    if let Some(task) = PORTAL_TASK.lock().unwrap().take() {
        task.abort();
    }
}

fn start_wayland_portal_shortcut(app: tauri::AppHandle, gesture: String) {
    stop_wayland_portal_shortcut();
    let trigger = to_xdg_trigger(&gesture);
    let task = tauri::async_runtime::spawn(async move {
        use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};

        let portal = match GlobalShortcuts::new().await {
            Ok(p) => p,
            Err(e) => {
                eprintln!("zcry: GlobalShortcuts portal unavailable: {e}");
                return;
            }
        };
        let session = match portal.create_session(Default::default()).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("zcry: GlobalShortcuts create_session failed: {e}");
                return;
            }
        };
        let shortcuts = [NewShortcut::new("toggle_overlay", "Toggle Zcry overlay")
            .preferred_trigger(trigger.as_str())];
        match portal
            .bind_shortcuts(&session, &shortcuts, None, Default::default())
            .await
        {
            Ok(req) => {
                if let Err(e) = req.response() {
                    eprintln!("zcry: GlobalShortcuts bind_shortcuts response error: {e}");
                    return;
                }
            }
            Err(e) => {
                eprintln!("zcry: GlobalShortcuts bind_shortcuts failed: {e}");
                return;
            }
        }
        eprintln!("zcry: Wayland GlobalShortcuts bound ({trigger})");

        let mut stream = match portal.receive_activated().await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("zcry: GlobalShortcuts receive_activated failed: {e}");
                return;
            }
        };
        while let Some(activated) = stream.next().await {
            if activated.shortcut_id() != "toggle_overlay" {
                continue;
            }
            if crate::settings::load().hotkeys_paused || should_debounce_toggle() {
                continue;
            }
            spawn_overlay_toggle(app.clone());
        }
        drop(session);
    });
    *PORTAL_TASK.lock().unwrap() = Some(task);
}

pub fn parse_shortcut(gesture: &str) -> Result<Shortcut, String> {
    let trimmed = gesture.trim();
    if trimmed.is_empty() {
        return Err("empty shortcut gesture".into());
    }
    let normalized_tokens: Vec<String> = trimmed
        .split('+')
        .map(|part| {
            let token = part.trim();
            let compact: String = token
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            match compact.as_str() {
                "printscreen" | "prtsc" | "prtscn" | "print" | "snapshot" => {
                    "PrintScreen".to_string()
                }
                "win" | "windows" => "Super".to_string(),
                _ => token.to_string(),
            }
        })
        .collect();

    if normalized_tokens.iter().any(|t| t.is_empty()) {
        return Err(format!("invalid shortcut: {gesture}"));
    }

    let normalized = normalized_tokens.join("+");
    Shortcut::from_str(&normalized).map_err(|e| format!("bad shortcut '{gesture}': {e}"))
}

pub fn register_configured_shortcut(app: &tauri::AppHandle) -> Result<(), String> {
    stop_wayland_portal_shortcut();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let current = crate::settings::load();
    if current.hotkeys_paused {
        return Ok(());
    }

    if is_wayland_session() {
        start_wayland_portal_shortcut(app.clone(), current.hotkey_gesture.clone());
    }

    let shortcut = parse_shortcut(&current.hotkey_gesture)?;
    let handle = app.clone();
    let x11_result = gs
        .on_shortcut(shortcut, move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                if should_debounce_toggle() {
                    return;
                }
                spawn_overlay_toggle(handle.clone());
            }
        })
        .map_err(|e| format!("register shortcut: {e}"));

    if is_wayland_session() {
        if let Err(e) = x11_result {
            eprintln!("zcry: X11 fallback shortcut skipped on Wayland: {e}");
        }
        return Ok(());
    }
    x11_result
}

pub fn apply_hotkeys_paused(app: &tauri::AppHandle, paused: bool) -> Result<(), String> {
    let mut current = crate::settings::load();
    current.hotkeys_paused = paused;
    crate::settings::save(&current).map_err(|e| e.to_string())?;

    if paused {
        stop_wayland_portal_shortcut();
        let _ = app.global_shortcut().unregister_all();
    } else {
        register_configured_shortcut(app)?;
    }

    crate::tray::sync_hotkeys_paused(app, paused);
    let _ = app.emit("zeroflow://hotkeys-paused", paused);
    Ok(())
}

#[tauri::command]
pub fn set_hotkeys_paused(app: tauri::AppHandle, paused: bool) -> Result<(), String> {
    apply_hotkeys_paused(&app, paused)
}

pub fn toggle_overlay_window(app: tauri::AppHandle) {
    spawn_overlay_toggle(app);
}

pub(crate) fn spawn_overlay_toggle(handle: tauri::AppHandle) {
    // Spawn async: grab the frame BEFORE showing the overlay so
    // the screenshot does not contain the overlay itself.
    tauri::async_runtime::spawn(async move {
        // Hide path: destroy the window (close) instead of hide;
        // on this stack hide() leaves a dead handle that makes
        // get_webview_window return None on later toggles.
        if let Some(overlay) = handle.get_webview_window("overlay") {
            if overlay.is_visible().unwrap_or(false) {
                let _ = overlay.close();
                let _ = handle.emit(TOGGLE_OVERLAY_EVENT, String::new());
                return;
            }
        }
        // Clean up any existing overlay webview before creating a new one.
        // Events may arrive in quick succession or HMR may remount the page,
        // leaving a stale webview that would cause "label already exists".
        if let Some(overlay) = handle.get_webview_window("overlay") {
            let _ = overlay.close();
        }

        let url = match capture::grab_frame_inner(false).await {
            Ok(url) => url,
            Err(e) => {
                eprintln!("zeroflow: grab_frame failed: {e}");
                return;
            }
        };
        let overlay = tauri::webview::WebviewWindowBuilder::new(
            &handle,
            "overlay",
            tauri::WebviewUrl::App("/".into()),
        )
        .title("ZeroFlow Overlay")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .fullscreen(true)
        .build();
        if let Ok(w) = &overlay {
            let _ = w.set_focus();
            // Re-assert focus after the first frame: WebKitGTK
            // can lose input focus during initial mapping on KWin.
            let w2 = w.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(150));
                let _ = w2.set_focus();
            });
            let _ = handle.emit(TOGGLE_OVERLAY_EVENT, url);
        }
        if let Err(e) = overlay {
            eprintln!("zeroflow: overlay create ERR: {e}");
        }
    });
}

fn run_clipboard_command(program: &str, args: &[&str], bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program} spawn: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(bytes)
            .map_err(|e| format!("{program} write: {e}"))?;
    }

    let status = child.wait().map_err(|e| format!("{program} wait: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} exited with {status}"))
    }
}

fn detect_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else {
        "image/jpeg"
    }
}

fn copy_image_with_runner<F>(
    wayland_display: Option<&str>,
    bytes: &[u8],
    mut runner: F,
) -> Result<bool, String>
where
    F: FnMut(&str, &[&str], &[u8]) -> Result<(), String>,
{
    let mime = detect_image_mime(bytes);
    let has_wayland = wayland_display.is_some_and(|v| !v.trim().is_empty());
    if has_wayland {
        match runner("wl-copy", &["-t", mime], bytes) {
            Ok(()) => return Ok(true),
            Err(wl_err) => {
                return runner("xclip", &["-selection", "clipboard", "-t", mime], bytes)
                    .map(|()| true)
                    .map_err(|x11_err| format!("clipboard copy failed: {wl_err}; {x11_err}"));
            }
        }
    }
    runner("xclip", &["-selection", "clipboard", "-t", mime], bytes)
        .map(|()| true)
        .map_err(|x11_err| format!("clipboard copy failed: {x11_err}"))
}

/// Copies a JPEG or PNG (base64 or data URL) to the system clipboard via wl-copy (Wayland) or xclip (X11).
#[tauri::command]
pub fn copy_image(jpeg_base64: String) -> Result<bool, String> {
    let bytes = decode_export_base64(&jpeg_base64)?;
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    copy_image_with_runner(wayland_display.as_deref(), &bytes, run_clipboard_command)
}

/// Saves a JPEG to a user-chosen path (native file dialog) and returns the path.
#[tauri::command]
pub async fn save_image(jpeg_base64: String) -> Result<Option<String>, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let Some(path) = rfd::AsyncFileDialog::new()
        .set_file_name("zeroflow-selection.jpg")
        .add_filter("JPEG image", &["jpg", "jpeg"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = path.path().to_path_buf();
    std::fs::write(&path, &bytes).map_err(|e| format!("write {path:?}: {e}"))?;
    Ok(Some(path.display().to_string()))
}

fn decode_export_base64(data_base64: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let trimmed = data_base64.trim();
    let payload = if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("data:") {
        let Some((header, body)) = trimmed.split_once(',') else {
            return Err("invalid data URL: missing comma separator".into());
        };
        if !header.to_ascii_lowercase().ends_with(";base64") {
            return Err("invalid data URL: expected ;base64,".into());
        }
        body.trim()
    } else {
        trimmed
    };
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("base64 decode: {e}"))
}

#[tauri::command]
pub async fn save_export_file(
    data_base64: String,
    default_filename: String,
    filter_name: String,
    extensions: Vec<String>,
) -> Result<Option<String>, String> {
    let bytes = decode_export_base64(&data_base64)?;
    let mut dialog = rfd::AsyncFileDialog::new();
    let trimmed_name = default_filename.trim();
    if !trimmed_name.is_empty() {
        dialog = dialog.set_file_name(trimmed_name);
    }
    let ext_refs: Vec<&str> = extensions
        .iter()
        .map(|s| s.trim().trim_start_matches('.'))
        .filter(|s| !s.is_empty())
        .collect();
    if !ext_refs.is_empty() {
        let name = if filter_name.trim().is_empty() {
            "File"
        } else {
            filter_name.trim()
        };
        dialog = dialog.add_filter(name, &ext_refs);
    }
    let Some(handle) = dialog.save_file().await else {
        return Ok(None);
    };
    let path = handle.path().to_path_buf();
    std::fs::write(&path, &bytes).map_err(|e| format!("write {path:?}: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub fn open_settings(app: tauri::AppHandle) {
    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.show();
        let _ = settings.set_focus();
    }
}

#[tauri::command]
pub fn open_music(app: tauri::AppHandle) {
    if let Some(music) = app.get_webview_window("music") {
        let _ = music.show();
        let _ = music.set_focus();
    }
}

#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

// Shows/hides the overlay window. Shared by hotkey toggle and frontend Esc handling.
#[tauri::command]
pub async fn toggle_overlay(window: tauri::Window) {
    if let Some(overlay) = window.get_webview_window("overlay") {
        if overlay.is_visible().unwrap_or(false) {
            let _ = overlay.hide();
        } else {
            show_overlay(&window).await;
        }
    }
}

#[tauri::command]
pub async fn start_overlay(window: tauri::Window) {
    show_overlay(&window).await;
}

/// Destroys the overlay window. On this stack hide() leaves a dead handle,
/// so closing is the only reliable way out.
#[tauri::command]
pub fn close_overlay(app: tauri::AppHandle) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.close();
    }
}

/// Opens a URL in the default browser (xdg-open, standard on Linux DEs).
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("refusing non-http url".into());
    }
    std::process::Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("xdg-open: {e}"))?;
    Ok(())
}

/// Frontend telemetry: console.log does not reach stdout on WebKitGTK+KWin.
#[tauri::command]
pub fn debug_log(message: String) {
    eprintln!("[zf-fe] {message}");
}

pub async fn show_overlay(window: &tauri::Window) {
    if let Some(overlay) = window.get_webview_window("overlay") {
        // Wayland: only show(); window is maximized via config.
        let _ = overlay.show();
        // Grab screenshot and emit to frontend for backdrop.
        // shortcut: interactive=false skips the picker where possible.
        if let Ok(data_url) = capture::grab_frame(false).await {
            let _ = overlay.emit(OVERLAY_FRAME_EVENT, data_url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        copy_image_with_runner, decode_export_base64, detect_image_mime, parse_shortcut,
        to_xdg_trigger, OVERLAY_FRAME_EVENT, TOGGLE_OVERLAY_EVENT,
    };
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

    #[test]
    fn to_xdg_trigger_formats_wayland_portal_triggers() {
        assert_eq!(to_xdg_trigger("Ctrl+Alt+Z"), "CTRL+ALT+z");
        assert_eq!(to_xdg_trigger("Win+Shift+S"), "LOGO+SHIFT+s");
        assert_eq!(to_xdg_trigger("Print Screen"), "Print");
        assert_eq!(to_xdg_trigger("Ctrl+Alt+Space"), "CTRL+ALT+space");
    }

    #[test]
    fn parse_shortcut_supports_print_screen_variants() {
        let expected = Shortcut::new(None, Code::PrintScreen);
        assert_eq!(parse_shortcut("PrintScreen").unwrap(), expected);
        assert_eq!(parse_shortcut("Print Screen").unwrap(), expected);
        assert_eq!(parse_shortcut("PrtSc").unwrap(), expected);
        assert_eq!(parse_shortcut("PrtScn").unwrap(), expected);

        let expected_ctrl = Shortcut::new(Some(Modifiers::CONTROL), Code::PrintScreen);
        assert_eq!(parse_shortcut("Ctrl+PrintScreen").unwrap(), expected_ctrl);
        assert_eq!(parse_shortcut("Ctrl+Print Screen").unwrap(), expected_ctrl);
    }

    #[test]
    fn parse_shortcut_supports_standard_combos_and_win_alias() {
        assert_eq!(
            parse_shortcut("Ctrl+Alt+Z").unwrap(),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyZ)
        );
        assert_eq!(
            parse_shortcut("Win+Shift+S").unwrap(),
            Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyS)
        );
        assert!(parse_shortcut("").is_err());
        assert!(parse_shortcut("Ctrl+").is_err());
    }

    #[test]
    fn copy_image_uses_wayland_then_falls_back_to_xclip() {
        let mut calls: Vec<String> = Vec::new();
        let ok = copy_image_with_runner(Some("wayland-0"), b"jpg", |prog, args, _| {
            calls.push(format!("{prog} {}", args.join(" ")));
            Ok(())
        })
        .unwrap();
        assert!(ok);
        assert_eq!(calls, vec!["wl-copy -t image/jpeg"]);

        let mut fallback_calls: Vec<String> = Vec::new();
        let ok_fallback =
            copy_image_with_runner(Some("wayland-0"), b"jpg", |prog, args, _| {
                fallback_calls.push(format!("{prog} {}", args.join(" ")));
                if prog == "wl-copy" {
                    Err("wl-copy failed".into())
                } else {
                    Ok(())
                }
            })
            .unwrap();
        assert!(ok_fallback);
        assert_eq!(
            fallback_calls,
            vec![
                "wl-copy -t image/jpeg",
                "xclip -selection clipboard -t image/jpeg"
            ]
        );

        let mut x11_calls: Vec<String> = Vec::new();
        let ok_x11 = copy_image_with_runner(None, b"jpg", |prog, args, _| {
            x11_calls.push(format!("{prog} {}", args.join(" ")));
            Ok(())
        })
        .unwrap();
        assert!(ok_x11);
        assert_eq!(x11_calls, vec!["xclip -selection clipboard -t image/jpeg"]);

        let err = copy_image_with_runner(Some("wayland-0"), b"jpg", |prog, _, _| {
            Err(format!("{prog} unavailable"))
        })
        .unwrap_err();
        assert!(err.contains("wl-copy unavailable"));
        assert!(err.contains("xclip unavailable"));
    }

    #[test]
    fn decode_export_base64_handles_raw_and_data_url_prefixes() {
        assert_eq!(decode_export_base64("  aGVsbG8=  ").unwrap(), b"hello");
        assert_eq!(
            decode_export_base64("data:image/png;base64,aGVsbG8=").unwrap(),
            b"hello"
        );
        assert_eq!(
            decode_export_base64("DATA:application/pdf;base64,d29ybGQ=").unwrap(),
            b"world"
        );
        assert!(decode_export_base64("data:text/plain,hello").is_err());
        assert!(decode_export_base64("not-valid-base64!!!").is_err());
    }

    #[test]
    fn event_names_use_zeroflow_prefix() {
        assert_eq!(TOGGLE_OVERLAY_EVENT, "zeroflow://toggle-overlay");
        assert_eq!(OVERLAY_FRAME_EVENT, "zeroflow://overlay-frame");
    }

    #[test]
    fn copy_image_detects_png_magic_bytes_and_defaults_to_jpeg() {
        let png_bytes = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let jpeg_bytes = [0xFF, 0xD8, 0xFF, 0xE0];

        assert_eq!(detect_image_mime(&png_bytes), "image/png");
        assert_eq!(detect_image_mime(&jpeg_bytes), "image/jpeg");
        assert_eq!(detect_image_mime(&[0x89, 0x50, 0x4E]), "image/jpeg");

        let mut wayland_calls: Vec<String> = Vec::new();
        copy_image_with_runner(Some("wayland-0"), &png_bytes, |prog, args, _| {
            wayland_calls.push(format!("{prog} {}", args.join(" ")));
            Ok(())
        })
        .unwrap();
        assert_eq!(wayland_calls, vec!["wl-copy -t image/png"]);

        let mut fallback_calls: Vec<String> = Vec::new();
        copy_image_with_runner(Some("wayland-0"), &png_bytes, |prog, args, _| {
            fallback_calls.push(format!("{prog} {}", args.join(" ")));
            if prog == "wl-copy" {
                Err("wl-copy failed".into())
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(
            fallback_calls,
            vec![
                "wl-copy -t image/png",
                "xclip -selection clipboard -t image/png"
            ]
        );

        let mut x11_calls: Vec<String> = Vec::new();
        copy_image_with_runner(None, &png_bytes, |prog, args, _| {
            x11_calls.push(format!("{prog} {}", args.join(" ")));
            Ok(())
        })
        .unwrap();
        assert_eq!(x11_calls, vec!["xclip -selection clipboard -t image/png"]);
    }
}
