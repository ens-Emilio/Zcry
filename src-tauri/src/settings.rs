use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

fn default_translation_target_language() -> String {
    String::from("en")
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

/// ZeroFlow settings, stored as JSON under $XDG_CONFIG_HOME/zeroflow/settings.json.
/// Mirrors CircleFlow's AppSettings record.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub search_provider_id: String,
    pub hidden_search_provider_ids: Vec<String>,
    pub text_search_engine_id: String,
    pub text_search_in_built_in_browser: bool,
    pub hotkey_gesture: String,
    pub ignore_hotkey_in_fullscreen: bool,
    pub ui_sounds: bool,
    pub scan_qr_codes: bool,
    pub overlay_zoom: bool,
    pub browser_data_cleanup_days: u32,
    pub save_music_history: bool,
    pub music_history_retention_days: u32,
    pub max_long_side_px: u32,
    pub padding_px: u32,
    pub hide_delay_milliseconds: u32,
    pub lasso_min_diagonal_px: u32,
    pub ocr_language_tag: String,
    pub app_language_tag: String,
    pub onboarding_completed: bool,
    pub target_lang: String,
    #[serde(default = "default_translation_target_language")]
    pub translation_target_language: String,
    #[serde(default = "default_true")]
    pub overlay_pen_enabled: bool,
    #[serde(default = "default_false")]
    pub hotkeys_paused: bool,
    #[serde(default = "default_false")]
    pub use_google_lens_ocr: bool,
    #[serde(default = "default_true")]
    pub use_system_accent: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_provider_id: "googlelens".into(),
            hidden_search_provider_ids: vec!["yandeximages".into()],
            text_search_engine_id: "matchimagesearch".into(),
            text_search_in_built_in_browser: false,
            // Upstream default Ctrl+Alt+Space is grabbed by Paseo on the target desktop.
            hotkey_gesture: "Ctrl+Alt+Z".into(),
            ignore_hotkey_in_fullscreen: true,
            ui_sounds: true,
            scan_qr_codes: true,
            overlay_zoom: true,
            browser_data_cleanup_days: 28,
            save_music_history: true,
            music_history_retention_days: 28,
            max_long_side_px: 1600,
            padding_px: 8,
            hide_delay_milliseconds: 60,
            lasso_min_diagonal_px: 12,
            ocr_language_tag: String::new(),
            app_language_tag: String::new(),
            onboarding_completed: false,
            target_lang: String::from("pt-BR"),
            translation_target_language: default_translation_target_language(),
            overlay_pen_enabled: default_true(),
            hotkeys_paused: default_false(),
            use_google_lens_ocr: default_false(),
            use_system_accent: default_true(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load() -> Settings {
    match fs::read_to_string(settings_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save(settings: &Settings) -> std::io::Result<()> {
    fs::create_dir_all(config_dir())?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| std::io::Error::other(e))?;
    // shortcut: no atomic write yet, swap for tempfile+rename if settings grow
    fs::write(settings_path(), text)
}

pub(crate) fn resolve_translation_target_language(
    explicit: Option<&str>,
    settings: &Settings,
) -> String {
    if let Some(lang) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return lang.to_string();
    }
    let configured = settings.translation_target_language.trim();
    if !configured.is_empty() {
        return configured.to_string();
    }
    let legacy = settings.target_lang.trim();
    if !legacy.is_empty() {
        return legacy.to_string();
    }
    default_translation_target_language()
}

#[cfg(test)]
mod tests {
    use super::{resolve_translation_target_language, Settings};

    #[test]
    fn frontend_camel_case_settings_deserialize() {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "searchProviderId": "pinterest",
            "hiddenSearchProviderIds": ["yandeximages"],
            "textSearchEngineId": "google",
            "hotkeyGesture": "Ctrl+Alt+Z",
            "hideDelayMilliseconds": 150,
            "onboardingCompleted": true,
            "targetLang": "en",
            "translationTargetLanguage": "ja",
            "overlayPenEnabled": false,
            "hotkeysPaused": true,
            "useGoogleLensOcr": true,
            "useSystemAccent": false
        })).unwrap();
        assert_eq!(settings.search_provider_id, "pinterest");
        assert_eq!(settings.hotkey_gesture, "Ctrl+Alt+Z");
        assert_eq!(settings.hide_delay_milliseconds, 150);
        assert!(settings.onboarding_completed);
        assert_eq!(settings.target_lang, "en");
        assert_eq!(settings.translation_target_language, "ja");
        assert!(!settings.overlay_pen_enabled);
        assert!(settings.hotkeys_paused);
        assert!(settings.use_google_lens_ocr);
        assert!(!settings.use_system_accent);
    }

    #[test]
    fn defaults_match_v011_specification() {
        let settings = Settings::default();
        assert_eq!(settings.translation_target_language, "en");
        assert!(settings.overlay_pen_enabled);
        assert!(!settings.hotkeys_paused);
        assert!(!settings.use_google_lens_ocr);
        assert!(settings.use_system_accent);
    }

    #[test]
    fn old_v010_json_deserializes_with_new_field_defaults() {
        let legacy_json = r#"{
            "searchProviderId": "tracemoe",
            "textSearchEngineId": "duckduckgo",
            "hotkeyGesture": "Ctrl+Alt+Z",
            "uiSounds": false,
            "targetLang": "pt-BR"
        }"#;
        let settings: Settings = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(settings.search_provider_id, "tracemoe");
        assert_eq!(settings.text_search_engine_id, "duckduckgo");
        assert!(!settings.ui_sounds);
        assert_eq!(settings.translation_target_language, "en");
        assert!(settings.overlay_pen_enabled);
        assert!(!settings.hotkeys_paused);
        assert!(!settings.use_google_lens_ocr);
        assert!(settings.use_system_accent);
    }

    #[test]
    fn translation_target_language_prefers_explicit_then_settings() {
        let mut settings = Settings::default();
        settings.translation_target_language = "fr".into();
        assert_eq!(resolve_translation_target_language(Some("es"), &settings), "es");
        assert_eq!(resolve_translation_target_language(Some("  "), &settings), "fr");
        assert_eq!(resolve_translation_target_language(None, &settings), "fr");
    }
}
