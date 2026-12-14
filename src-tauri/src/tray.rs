// Tray + notifications. Uses tray-icon (StatusNotifierItem) and notify-rust.

use notify_rust::Notification;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;

pub struct PauseHotkeysMenuItem(pub MenuItem<tauri::Wry>);

pub fn pause_menu_label(paused: bool) -> &'static str {
    if paused {
        "Resume Hotkeys"
    } else {
        "Pause Hotkeys"
    }
}

pub fn sync_hotkeys_paused(app: &tauri::AppHandle, paused: bool) {
    if let Some(item) = app.try_state::<PauseHotkeysMenuItem>() {
        let _ = item.0.set_text(pause_menu_label(paused));
    }
}

pub fn setup(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let paused = crate::settings::load().hotkeys_paused;
    let capture_item = MenuItem::with_id(app, "capture", "Capture Screen", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let music_item = MenuItem::with_id(app, "music", "Music", true, None::<&str>)?;
    let pause_item = MenuItem::with_id(
        app,
        "pause_hotkeys",
        pause_menu_label(paused),
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&capture_item, &settings_item, &music_item, &pause_item, &quit_item],
    )?;

    app.manage(PauseHotkeysMenuItem(pause_item));

    let png = include_bytes!("../../static/icons/icon.png").as_slice();
    let decoded = image::load_from_memory(png)
        .map_err(|e| format!("tray icon decode: {e}"))?
        .into_rgba8();
    let (w, h) = decoded.dimensions();
    let icon = tauri::image::Image::new_owned(decoded.into_raw(), w, h);

    TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .icon(icon)
        .build(app)?;

    let handle = app.handle().clone();
    app.on_menu_event(move |_app, event: MenuEvent| match event.id.as_ref() {
        "capture" => {
            crate::hotkey::spawn_overlay_toggle(handle.clone());
        }
        "settings" => {
            if let Some(w) = handle.get_webview_window("settings") {
                let _ = w.show();
            }
        }
        "music" => {
            if let Some(w) = handle.get_webview_window("music") {
                let _ = w.show();
            }
        }
        "pause_hotkeys" => {
            let next_paused = !crate::settings::load().hotkeys_paused;
            if let Err(e) = crate::hotkey::apply_hotkeys_paused(&handle, next_paused) {
                eprintln!("zeroflow: pause hotkeys failed: {e}");
            }
        }
        "quit" => handle.exit(0),
        _ => {}
    });

    Ok(())
}

#[tauri::command]
pub fn show_toast(message: String, is_error: bool) -> Result<(), String> {
    let mut n = Notification::new();
    n.summary("ZeroFlow")
        .body(&message)
        .icon(if is_error { "dialog-error" } else { "dialog-information" });
    if let Err(e) = n.show() {
        return Err(e.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pause_menu_label;

    #[test]
    fn pause_menu_label_reflects_state() {
        assert_eq!(pause_menu_label(false), "Pause Hotkeys");
        assert_eq!(pause_menu_label(true), "Resume Hotkeys");
    }
}
