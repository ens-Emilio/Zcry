mod capture;
mod hotkey;
mod ocr;
mod providers;
mod search_coordinator;
mod qr;
mod settings;
mod music;
mod music_history;
mod shazam;
mod search_engines;
mod translate_text;
mod google_translate;
mod tray;

use settings::Settings;
use tauri::Manager;

#[tauri::command]
fn get_settings() -> Settings {
    settings::load()
}

#[tauri::command]
fn set_settings(app: tauri::AppHandle, patch: serde_json::Value) -> Result<(), String> {
    let old = settings::load();
    let current = serde_json::to_value(&old).map_err(|e| e.to_string())?;
    let merged = json_merge(&current, patch);
    let new_settings: Settings = serde_json::from_value(merged).map_err(|e| e.to_string())?;
    settings::save(&new_settings).map_err(|e| e.to_string())?;

    if new_settings.hotkeys_paused != old.hotkeys_paused
        || new_settings.hotkey_gesture != old.hotkey_gesture
    {
        hotkey::register_configured_shortcut(&app)?;
        tray::sync_hotkeys_paused(&app, new_settings.hotkeys_paused);
    }
    Ok(())
}

#[tauri::command]
fn ask_ai_text(query: String) -> Result<(), String> {
    let url = search_engines::build_ai_mode_url(&query);
    hotkey::open_url(url)
}

fn json_merge(base: &serde_json::Value, patch: serde_json::Value) -> serde_json::Value {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            let mut out = b.clone();
            for (k, v) in p {
                out.insert(k.clone(), v);
            }
            serde_json::Value::Object(out)
        }
        (_, patch) => patch,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            // Focus the overlay window on a second launch attempt.
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.show();
                let _ = overlay.set_focus();
            }
        }))
        .setup(|app| {
            tray::setup(app)?;
            hotkey::register_configured_shortcut(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_settings,
            hotkey::toggle_overlay,
            hotkey::start_overlay,
            hotkey::close_overlay,
            hotkey::debug_log,
            hotkey::open_url,
            hotkey::copy_image,
            hotkey::save_image,
            hotkey::open_settings,
            hotkey::open_music,
            hotkey::quit_app,
            hotkey::set_hotkeys_paused,
            capture::grab_frame,
            capture::get_pending_frame,
            capture::crop_selection,
            search_coordinator::search_visual,
            ocr::ocr,
            qr::scan_qr,
            search_engines::open_search,
            ask_ai_text,
            shazam::start_music_recognition,
            shazam::stop_music_recognition,
            music_history::get_music_history,
            music_history::clear_music_history,
            translate_text::translate_text,
            google_translate::translate_image,
            tray::show_toast,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZeroFlow");
}
