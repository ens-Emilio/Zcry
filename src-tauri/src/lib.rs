mod capture;
mod google_translate;
mod hotkey;
mod image_ops;
mod library;
mod music;
mod music_history;
mod ocr;
mod pdf_export;
mod providers;
mod qr;
mod search_coordinator;
mod search_engines;
mod settings;
mod shazam;
pub mod system_integration;
mod translate_text;
mod translation_store;
mod tray;
mod tts;

use settings::Settings;
use tauri::{Emitter, Manager};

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

pub fn run_cli_ocr(bytes: &[u8], lang_tag: &str) -> Result<ocr::OcrDocument, String> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("tokio runtime: {e}"))?;
    rt.block_on(ocr::ocr(b64, lang_tag.to_string()))
}

fn open_file_in_overlay(app: &tauri::AppHandle, path: &str) -> Result<(), String> {
    use base64::Engine;
    let img = image::open(path).map_err(|e| format!("open image {path}: {e}"))?;
    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;
    let url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );

    crate::capture::set_pending_frame_from_bytes(&png, url.clone())?;

    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.close();
    }
    let overlay = tauri::webview::WebviewWindowBuilder::new(
        app,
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
    .build()
    .map_err(|e| format!("overlay create: {e}"))?;
    let _ = overlay.set_focus();
    let _ = app.emit("zeroflow://toggle-overlay", url);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreAction {
    ToggleOverlay,
    OpenOverlayIfHidden,
    OpenSettings,
    OpenMusic,
    TogglePauseHotkeys,
}

fn core_action_for_dbus_action(action: &str) -> Option<CoreAction> {
    match action {
        "toggle-overlay" => Some(CoreAction::ToggleOverlay),
        "capture-region" | "ocr-selection" | "scan-qr" => Some(CoreAction::OpenOverlayIfHidden),
        "open-settings" => Some(CoreAction::OpenSettings),
        "recognize-music" => Some(CoreAction::OpenMusic),
        "toggle-pause-hotkeys" => Some(CoreAction::TogglePauseHotkeys),
        _ => None,
    }
}

fn execute_core_action(app: &tauri::AppHandle, action: &str) {
    match core_action_for_dbus_action(action) {
        Some(CoreAction::ToggleOverlay) => hotkey::toggle_overlay_window(app.clone()),
        Some(CoreAction::OpenOverlayIfHidden) => {
            let is_visible = app
                .get_webview_window("overlay")
                .and_then(|w| w.is_visible().ok())
                .unwrap_or(false);
            if !is_visible {
                hotkey::toggle_overlay_window(app.clone());
            }
        }
        Some(CoreAction::OpenSettings) => hotkey::open_settings(app.clone()),
        Some(CoreAction::OpenMusic) => hotkey::open_music(app.clone()),
        Some(CoreAction::TogglePauseHotkeys) => {
            let next_paused = !settings::load().hotkeys_paused;
            if let Err(err) = hotkey::apply_hotkeys_paused(app, next_paused) {
                eprintln!("zeroflow: toggle-pause-hotkeys failed: {err}");
            }
        }
        None => {}
    }
}

fn handle_cli_command_in_app(app: &tauri::AppHandle, cmd: system_integration::CliCommand) {
    match cmd {
        system_integration::CliCommand::Capture { delayed_ms } => {
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(ms) = delayed_ms.filter(|&m| m > 0) {
                    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                }
                hotkey::spawn_overlay_toggle(handle);
            });
        }
        system_integration::CliCommand::Action { name } => {
            match system_integration::dispatch_named_action_with_app(app, &name) {
                Ok(result) => execute_core_action(app, &result.action),
                Err(err) => {
                    eprintln!("zeroflow: action '{name}' failed: {err}");
                }
            }
        }
        system_integration::CliCommand::OpenFile { path } => {
            if let Err(err) = open_file_in_overlay(app, &path) {
                eprintln!("zeroflow: {err}");
            }
        }
        system_integration::CliCommand::Help
        | system_integration::CliCommand::Version
        | system_integration::CliCommand::OcrFile { .. } => {}
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    run_with_cli(None);
}

pub fn run_with_cli(initial_cmd: Option<system_integration::CliCommand>) {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.len() > 1 {
                if let Ok(cmd) = system_integration::parse_cli_args(&argv[1..]) {
                    handle_cli_command_in_app(app, cmd);
                    return;
                }
            }
            // Focus the overlay window on a second launch attempt.
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.show();
                let _ = overlay.set_focus();
            }
        }))
        .setup(move |app| {
            tray::setup(app)?;
            hotkey::register_configured_shortcut(app.handle())?;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let _ = system_integration::start_dbus_service(handle).await;
            });
            if let Some(cmd) = initial_cmd {
                handle_cli_command_in_app(app.handle(), cmd);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_settings,
            ask_ai_text,
            hotkey::toggle_overlay,
            hotkey::start_overlay,
            hotkey::close_overlay,
            hotkey::debug_log,
            hotkey::open_url,
            hotkey::copy_image,
            hotkey::save_image,
            hotkey::save_export_file,
            hotkey::open_settings,
            hotkey::open_music,
            hotkey::quit_app,
            hotkey::set_hotkeys_paused,
            capture::grab_frame,
            capture::grab_frame_delayed,
            capture::grab_window_portal,
            capture::get_pending_frame,
            capture::crop_selection,
            capture::get_last_region,
            capture::set_last_region,
            capture::crop_last_region,
            capture::list_monitors,
            capture::get_capture_diagnostics,
            capture::reconnect_capture_backend,
            capture::get_recent_frames,
            capture::select_recent_frame,
            image_ops::apply_opaque_masks,
            image_ops::detect_pii_patterns,
            image_ops::transform_image,
            image_ops::encode_image_format,
            image_ops::format_filename_template,
            image_ops::preprocess_for_ocr,
            image_ops::warp_perspective,
            pdf_export::export_image_pdf_cmd,
            pdf_export::export_searchable_pdf_cmd,
            pdf_export::export_bilingual_pdf_cmd,
            pdf_export::export_multipage_pdf_cmd,
            ocr::ocr,
            ocr::list_ocr_languages,
            ocr::extract_table_delimited,
            ocr::format_code_preserving_indent,
            ocr::reorder_ocr_blocks,
            translate_text::translate_text,
            translate_text::translate_segments,
            translate_text::check_offline_translation_status,
            translation_store::load_glossary,
            translation_store::save_glossary,
            translation_store::lookup_tm,
            translation_store::save_tm,
            translation_store::detect_active_app_name,
            translation_store::load_app_rules,
            translation_store::save_app_rules,
            translation_store::load_overlay_blocks,
            translation_store::save_overlay_blocks,
            tts::speak_text,
            tts::stop_speaking,
            tts::list_tts_voices,
            search_engines::preview_search_url,
            search_engines::open_search_advanced,
            search_engines::open_multi_search,
            search_engines::open_search,
            search_coordinator::get_sharing_disclosure,
            search_coordinator::search_visual,
            search_coordinator::search_visual_with_options,
            library::get_library_settings,
            library::set_library_settings,
            library::save_capture_to_library,
            library::search_library,
            library::tag_library_items,
            library::reorder_collection,
            library::toggle_favorite,
            library::move_to_trash,
            library::restore_from_trash,
            library::apply_retention_policy,
            library::find_similar_captures,
            library::backup_library,
            library::restore_library,
            library::load_library_image,
            library::export_markdown_note,
            library::save_to_named_folder,
            library::check_sync_conflicts,
            library::batch_export_library,
            library::cancel_batch_ocr,
            library::batch_ocr_folder,
            qr::scan_qr,
            qr::scan_all_codes,
            qr::generate_qr_png,
            qr::parse_structured_qr,
            shazam::list_audio_sources,
            shazam::recognize_music_file,
            shazam::start_music_recognition,
            shazam::stop_music_recognition,
            music_history::get_music_history,
            music_history::clear_music_history,
            music_history::toggle_music_favorite,
            music_history::set_music_tags,
            music_history::export_music_history,
            settings::export_profile_json,
            settings::import_profile_json,
            system_integration::set_autostart,
            system_integration::check_shortcut_conflict,
            system_integration::list_dbus_actions,
            system_integration::dispatch_named_action,
            google_translate::translate_image,
            tray::show_toast,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZeroFlow");
}

#[cfg(test)]
mod tests {
    use super::{core_action_for_dbus_action, CoreAction};

    #[test]
    fn dbus_action_names_map_to_expected_core_actions() {
        assert_eq!(
            core_action_for_dbus_action("toggle-overlay"),
            Some(CoreAction::ToggleOverlay)
        );
        assert_eq!(
            core_action_for_dbus_action("open-settings"),
            Some(CoreAction::OpenSettings)
        );
        assert_eq!(
            core_action_for_dbus_action("recognize-music"),
            Some(CoreAction::OpenMusic)
        );
        assert_eq!(
            core_action_for_dbus_action("toggle-pause-hotkeys"),
            Some(CoreAction::TogglePauseHotkeys)
        );
        assert_eq!(
            core_action_for_dbus_action("capture-region"),
            Some(CoreAction::OpenOverlayIfHidden)
        );
        assert_eq!(
            core_action_for_dbus_action("ocr-selection"),
            Some(CoreAction::OpenOverlayIfHidden)
        );
        assert_eq!(
            core_action_for_dbus_action("scan-qr"),
            Some(CoreAction::OpenOverlayIfHidden)
        );
        assert_eq!(core_action_for_dbus_action("unknown"), None);
    }
}
