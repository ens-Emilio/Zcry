// Minimal hotkey: X11 via x11rb; Wayland via global-shortcuts-portal (ashpd).
// Tauri ships a global-shortcut plugin that does exactly this (plugin chooses backend).
// We'll just wire the command; the plugin provides the registration.
// In KDE Wayland, KGlobalAccel is used instead; the plugin may fall back silently.
// shortcut: plugin registration via setup() in lib.rs; fallback native KGlobalAccel later.

use std::str::FromStr;
use std::sync::Mutex;
use std::time::Instant;

use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::capture;

static LAST_TOGGLE: Mutex<Option<Instant>> = Mutex::new(None);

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
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let current = crate::settings::load();
    if current.hotkeys_paused {
        return Ok(());
    }

    let shortcut = parse_shortcut(&current.hotkey_gesture)?;
    let handle = app.clone();
    gs.on_shortcut(shortcut, move |_app, _sc, event| {
        if event.state == ShortcutState::Pressed {
            {
                let mut guard = LAST_TOGGLE.lock().unwrap();
                if let Some(t) = *guard {
                    if t.elapsed().as_millis() < 400 {
                        return;
                    }
                }
                *guard = Some(Instant::now());
            }
            spawn_overlay_toggle(handle.clone());
        }
    })
    .map_err(|e| format!("register shortcut: {e}"))
}

pub fn apply_hotkeys_paused(app: &tauri::AppHandle, paused: bool) -> Result<(), String> {
    let mut current = crate::settings::load();
    current.hotkeys_paused = paused;
    crate::settings::save(&current).map_err(|e| e.to_string())?;

    if paused {
        app.global_shortcut()
            .unregister_all()
            .map_err(|e| format!("unregister shortcut: {e}"))?;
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

fn spawn_overlay_toggle(handle: tauri::AppHandle) {
    // Spawn async: grab the frame BEFORE showing the overlay so
    // the screenshot does not contain the overlay itself.
    tauri::async_runtime::spawn(async move {
        // Hide path: destroy the window (close) instead of hide;
        // on this stack hide() leaves a dead handle that makes
        // get_webview_window return None on later toggles.
        if let Some(overlay) = handle.get_webview_window("overlay") {
            if overlay.is_visible().unwrap_or(false) {
                let _ = overlay.close();
                let _ = handle.emit("toggle-overlay", String::new());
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
            let _ = handle.emit("toggle-overlay", url);
        }
        if let Err(e) = overlay {
            eprintln!("zeroflow: overlay create ERR: {e}");
        }
    });
}

/// Copies a JPEG (base64) to the system clipboard via wl-copy (Wayland).
#[tauri::command]
pub fn copy_image(jpeg_base64: String) -> Result<bool, String> {
    use base64::Engine;
    use std::io::Write;
    use std::process::{Command, Stdio};
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let child = Command::new("wl-copy")
        .arg("-t")
        .arg("image/jpeg")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("wl-copy spawn: {e} (is wl-clipboard installed?)"))?;
    {
        let mut stdin = child.stdin.unwrap();
        stdin.write_all(&bytes).map_err(|e| format!("wl-copy write: {e}"))?;
    }
    Ok(true)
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

#[tauri::command]
pub fn open_settings(window: tauri::Window) {
    if let Some(settings) = window.get_webview_window("settings") {
        let _ = settings.show();
        let _ = settings.set_focus();
    }
}

#[tauri::command]
pub fn open_music(window: tauri::Window) {
    if let Some(music) = window.get_webview_window("music") {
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
            let _ = overlay.emit("overlay-frame", data_url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_shortcut;
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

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
}
