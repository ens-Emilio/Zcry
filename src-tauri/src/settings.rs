use std::collections::HashMap;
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

fn default_library_retention_days() -> u32 {
    30
}

fn default_library_max_mb() -> u32 {
    500
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_active_profile() -> String {
    String::from("default")
}

fn default_filename_template() -> String {
    String::from("{date}_{time}_{width}x{height}_{counter}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickAction {
    pub id: String,
    pub label: String,
    pub shortcut: String,
    pub action: String,
    pub enabled: bool,
}

impl Default for QuickAction {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            shortcut: String::new(),
            action: String::new(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CaptureRecipe {
    pub id: String,
    pub name: String,
    pub steps: Vec<String>,
    #[serde(default)]
    pub shortcut: String,
    pub profile: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for CaptureRecipe {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            steps: Vec::new(),
            shortcut: String::new(),
            profile: None,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsProfile {
    pub name: String,
    pub search_provider_id: Option<String>,
    pub text_search_engine_id: Option<String>,
    pub ocr_language_tag: Option<String>,
    pub translation_target_language: Option<String>,
    pub quick_actions: Vec<QuickAction>,
    pub recipes: Vec<CaptureRecipe>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomSearchEngine {
    pub id: String,
    pub name: String,
    pub url_template: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct NamedFolder {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedProfile {
    pub version: u32,
    pub profile: SettingsProfile,
    #[serde(default)]
    pub custom_search_engines: Vec<CustomSearchEngine>,
    #[serde(default)]
    pub toolbar_order: Vec<String>,
    #[serde(default)]
    pub blocked_providers: Vec<String>,
    #[serde(default)]
    pub confirm_providers: Vec<String>,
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
    #[serde(default = "default_false")]
    pub library_enabled: bool,
    #[serde(default)]
    pub library_path: String,
    #[serde(default = "default_library_retention_days")]
    pub library_retention_days: u32,
    #[serde(default = "default_library_max_mb")]
    pub library_max_mb: u32,
    #[serde(default = "default_false")]
    pub high_contrast: bool,
    #[serde(default = "default_false")]
    pub reduced_motion: bool,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub toolbar_order: Vec<String>,
    #[serde(default)]
    pub quick_actions: Vec<QuickAction>,
    #[serde(default)]
    pub recipes: Vec<CaptureRecipe>,
    #[serde(default = "default_active_profile")]
    pub active_profile: String,
    #[serde(default)]
    pub profiles: Vec<SettingsProfile>,
    #[serde(default)]
    pub custom_search_engines: Vec<CustomSearchEngine>,
    #[serde(default)]
    pub self_hosted_visual_url: String,
    #[serde(default)]
    pub blocked_providers: Vec<String>,
    #[serde(default)]
    pub confirm_providers: Vec<String>,
    #[serde(default)]
    pub named_folders: Vec<NamedFolder>,
    #[serde(default = "default_false")]
    pub autostart_enabled: bool,
    #[serde(default)]
    pub preferred_audio_source: Option<String>,
    #[serde(default = "default_filename_template")]
    pub filename_template: String,
    #[serde(default)]
    pub per_app_languages: HashMap<String, String>,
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
            library_enabled: default_false(),
            library_path: String::new(),
            library_retention_days: default_library_retention_days(),
            library_max_mb: default_library_max_mb(),
            high_contrast: default_false(),
            reduced_motion: default_false(),
            ui_scale: default_ui_scale(),
            toolbar_order: Vec::new(),
            quick_actions: Vec::new(),
            recipes: Vec::new(),
            active_profile: default_active_profile(),
            profiles: Vec::new(),
            custom_search_engines: Vec::new(),
            self_hosted_visual_url: String::new(),
            blocked_providers: Vec::new(),
            confirm_providers: Vec::new(),
            named_folders: Vec::new(),
            autostart_enabled: default_false(),
            preferred_audio_source: None,
            filename_template: default_filename_template(),
            per_app_languages: HashMap::new(),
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
    let text = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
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

fn sanitize_url_credentials(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.to_string();
    };
    let (authority_and_path, query_and_frag) = match rest.split_once('?') {
        Some((before, q)) => (before, Some(q)),
        None => (rest, None),
    };
    let (authority, path) = match authority_and_path.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (authority_and_path, None),
    };
    let clean_authority = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);

    let mut rebuilt = format!("{scheme}://{clean_authority}");
    if let Some(p) = path {
        rebuilt.push('/');
        rebuilt.push_str(p);
    }
    if let Some(qf) = query_and_frag {
        let (query, frag) = match qf.split_once('#') {
            Some((q, f)) => (q, Some(f)),
            None => (qf, None),
        };
        let filtered_params: Vec<&str> = query
            .split('&')
            .filter(|pair| {
                let key = pair
                    .split_once('=')
                    .map(|(k, _)| k)
                    .unwrap_or(pair)
                    .to_ascii_lowercase();
                !matches!(
                    key.as_str(),
                    "token" | "api_key" | "apikey" | "secret" | "password" | "auth" | "key"
                )
            })
            .filter(|p| !p.is_empty())
            .collect();
        if !filtered_params.is_empty() {
            rebuilt.push('?');
            rebuilt.push_str(&filtered_params.join("&"));
        }
        if let Some(f) = frag {
            rebuilt.push('#');
            rebuilt.push_str(f);
        }
    }
    rebuilt
}

fn sanitize_engines(engines: &[CustomSearchEngine]) -> Vec<CustomSearchEngine> {
    engines
        .iter()
        .map(|e| CustomSearchEngine {
            id: e.id.clone(),
            name: e.name.clone(),
            url_template: sanitize_url_credentials(&e.url_template),
        })
        .collect()
}

pub fn export_profile_json_from(
    settings: &Settings,
    profile_name: &str,
) -> Result<String, String> {
    let target = profile_name.trim();
    if target.is_empty() {
        return Err("profile name cannot be empty".into());
    }

    let profile = if let Some(found) = settings
        .profiles
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(target))
    {
        found.clone()
    } else if target.eq_ignore_ascii_case(&settings.active_profile)
        || target.eq_ignore_ascii_case("default")
    {
        SettingsProfile {
            name: target.to_string(),
            search_provider_id: Some(settings.search_provider_id.clone()),
            text_search_engine_id: Some(settings.text_search_engine_id.clone()),
            ocr_language_tag: Some(settings.ocr_language_tag.clone()),
            translation_target_language: Some(settings.translation_target_language.clone()),
            quick_actions: settings.quick_actions.clone(),
            recipes: settings
                .recipes
                .iter()
                .filter(|r| {
                    r.profile
                        .as_deref()
                        .map(|p| p.eq_ignore_ascii_case(target))
                        .unwrap_or(true)
                })
                .cloned()
                .collect(),
        }
    } else {
        return Err(format!("profile not found: {target}"));
    };

    let envelope = ExportedProfile {
        version: 1,
        profile,
        custom_search_engines: sanitize_engines(&settings.custom_search_engines),
        toolbar_order: settings.toolbar_order.clone(),
        blocked_providers: settings.blocked_providers.clone(),
        confirm_providers: settings.confirm_providers.clone(),
    };
    serde_json::to_string_pretty(&envelope).map_err(|e| format!("serialize profile: {e}"))
}

pub fn import_profile_into(
    settings: &mut Settings,
    json: &str,
) -> Result<SettingsProfile, String> {
    let mut envelope: ExportedProfile =
        serde_json::from_str(json).map_err(|e| format!("invalid profile JSON: {e}"))?;
    if envelope.version != 1 {
        return Err(format!("unsupported profile version: {}", envelope.version));
    }
    let name = envelope.profile.name.trim().to_string();
    if name.is_empty() {
        return Err("imported profile name cannot be empty".into());
    }
    envelope.profile.name = name.clone();

    if let Some(existing) = settings
        .profiles
        .iter_mut()
        .find(|p| p.name.eq_ignore_ascii_case(&name))
    {
        *existing = envelope.profile.clone();
    } else {
        settings.profiles.push(envelope.profile.clone());
    }

    for engine in sanitize_engines(&envelope.custom_search_engines) {
        if let Some(existing) = settings
            .custom_search_engines
            .iter_mut()
            .find(|e| e.id == engine.id)
        {
            *existing = engine;
        } else {
            settings.custom_search_engines.push(engine);
        }
    }
    if !envelope.toolbar_order.is_empty() {
        settings.toolbar_order = envelope.toolbar_order;
    }
    for provider in envelope.blocked_providers {
        if !settings.blocked_providers.contains(&provider) {
            settings.blocked_providers.push(provider);
        }
    }
    for provider in envelope.confirm_providers {
        if !settings.confirm_providers.contains(&provider) {
            settings.confirm_providers.push(provider);
        }
    }

    Ok(envelope.profile)
}

#[tauri::command]
pub fn export_profile_json(profile_name: String) -> Result<String, String> {
    let settings = load();
    export_profile_json_from(&settings, &profile_name)
}

#[tauri::command]
pub fn import_profile_json(json: String) -> Result<SettingsProfile, String> {
    let mut settings = load();
    let imported = import_profile_into(&mut settings, &json)?;
    save(&settings).map_err(|e| e.to_string())?;
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::{
        export_profile_json_from, import_profile_into, resolve_translation_target_language,
        CaptureRecipe, CustomSearchEngine, QuickAction, Settings, SettingsProfile,
    };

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
        }))
        .unwrap();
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
        assert!(!settings.library_enabled);
        assert_eq!(settings.library_retention_days, 30);
        assert_eq!(settings.library_max_mb, 500);
        assert!(!settings.high_contrast);
        assert!(!settings.reduced_motion);
        assert!((settings.ui_scale - 1.0).abs() < f32::EPSILON);
        assert_eq!(settings.active_profile, "default");
        assert!(!settings.autostart_enabled);
        assert_eq!(
            settings.filename_template,
            "{date}_{time}_{width}x{height}_{counter}"
        );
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
        assert!(!settings.library_enabled);
        assert_eq!(settings.library_retention_days, 30);
        assert_eq!(settings.active_profile, "default");
        assert!(settings.per_app_languages.is_empty());
    }

    #[test]
    fn translation_target_language_prefers_explicit_then_settings() {
        let mut settings = Settings::default();
        settings.translation_target_language = "fr".into();
        assert_eq!(
            resolve_translation_target_language(Some("es"), &settings),
            "es"
        );
        assert_eq!(
            resolve_translation_target_language(Some("  "), &settings),
            "fr"
        );
        assert_eq!(
            resolve_translation_target_language(None, &settings),
            "fr"
        );
    }

    #[test]
    fn new_settings_fields_round_trip_in_camel_case() {
        let val = serde_json::json!({
            "libraryEnabled": true,
            "libraryPath": "/home/user/Pictures/ZeroFlow",
            "libraryRetentionDays": 90,
            "libraryMaxMb": 1024,
            "highContrast": true,
            "reducedMotion": true,
            "uiScale": 1.25,
            "toolbarOrder": ["ocr", "translate", "qr"],
            "quickActions": [{
                "id": "qa1",
                "label": "Copy OCR",
                "shortcut": "Ctrl+Shift+O",
                "action": "ocr-copy",
                "enabled": true
            }],
            "recipes": [{
                "id": "r1",
                "name": "Study Note",
                "steps": ["capture", "ocr", "copy"],
                "profile": "study"
            }],
            "activeProfile": "study",
            "selfHostedVisualUrl": "https://lens.local/upload",
            "blockedProviders": ["yandeximages"],
            "confirmProviders": ["googlelens"],
            "namedFolders": [{ "id": "f1", "name": "Notes", "path": "/tmp/notes" }],
            "autostartEnabled": true,
            "preferredAudioSource": "alsa_output.hdmi.monitor",
            "filenameTemplate": "{date}_{counter}",
            "perAppLanguages": { "firefox": "pt-BR", "kitty": "en" }
        });
        let settings: Settings = serde_json::from_value(val).unwrap();
        assert!(settings.library_enabled);
        assert_eq!(settings.library_path, "/home/user/Pictures/ZeroFlow");
        assert_eq!(settings.library_retention_days, 90);
        assert_eq!(settings.library_max_mb, 1024);
        assert!(settings.high_contrast);
        assert!(settings.reduced_motion);
        assert!((settings.ui_scale - 1.25).abs() < 1e-6);
        assert_eq!(settings.toolbar_order, vec!["ocr", "translate", "qr"]);
        assert_eq!(settings.quick_actions.len(), 1);
        assert_eq!(settings.recipes.len(), 1);
        assert_eq!(settings.active_profile, "study");
        assert_eq!(settings.self_hosted_visual_url, "https://lens.local/upload");
        assert_eq!(settings.blocked_providers, vec!["yandeximages"]);
        assert_eq!(settings.confirm_providers, vec!["googlelens"]);
        assert_eq!(settings.named_folders.len(), 1);
        assert!(settings.autostart_enabled);
        assert_eq!(
            settings.preferred_audio_source.as_deref(),
            Some("alsa_output.hdmi.monitor")
        );
        assert_eq!(settings.filename_template, "{date}_{counter}");
        assert_eq!(
            settings.per_app_languages.get("firefox").map(String::as_str),
            Some("pt-BR")
        );
    }

    #[test]
    fn export_and_import_profile_strip_credentials_and_preserve_data() {
        let mut src = Settings::default();
        src.profiles.push(SettingsProfile {
            name: "work".into(),
            search_provider_id: Some("bing".into()),
            text_search_engine_id: Some("kagi".into()),
            ocr_language_tag: Some("eng".into()),
            translation_target_language: Some("pt-BR".into()),
            quick_actions: vec![QuickAction {
                id: "copy".into(),
                label: "Copy".into(),
                shortcut: "Ctrl+C".into(),
                action: "copy-image".into(),
                enabled: true,
            }],
            recipes: Vec::new(),
        });
        src.custom_search_engines.push(CustomSearchEngine {
            id: "kagi".into(),
            name: "Kagi".into(),
            url_template: "https://user:secret@kagi.com/search?q={query}&token=supersecret".into(),
        });
        src.toolbar_order = vec!["ocr".into(), "search".into()];
        src.blocked_providers = vec!["yandeximages".into()];
        src.confirm_providers = vec!["googlelens".into()];

        let exported = export_profile_json_from(&src, "work").unwrap();
        assert!(!exported.contains("supersecret"));
        assert!(!exported.contains("user:secret"));
        assert!(exported.contains("https://kagi.com/search?q={query}"));

        // Simulate external JSON containing stray credential fields.
        let mut raw: serde_json::Value = serde_json::from_str(&exported).unwrap();
        raw["apiKey"] = serde_json::json!("should-be-dropped");
        raw["token"] = serde_json::json!("should-also-be-dropped");

        let mut dst = Settings::default();
        let imported = import_profile_into(&mut dst, &raw.to_string()).unwrap();
        assert_eq!(imported.name, "work");
        assert_eq!(dst.profiles.len(), 1);
        assert_eq!(dst.profiles[0].search_provider_id.as_deref(), Some("bing"));
        assert_eq!(dst.custom_search_engines.len(), 1);
        assert_eq!(
            dst.custom_search_engines[0].url_template,
            "https://kagi.com/search?q={query}"
        );
        assert_eq!(dst.toolbar_order, vec!["ocr", "search"]);
        assert!(export_profile_json_from(&src, "missing").is_err());
    }

    #[test]
    fn capture_recipe_preserves_shortcut_and_enabled_across_round_trip() {
        let mut src = Settings::default();
        src.profiles.push(SettingsProfile {
            name: "study".into(),
            recipes: vec![
                CaptureRecipe {
                    id: "r1".into(),
                    name: "Study Note".into(),
                    steps: vec!["capture_region".into(), "ocr".into()],
                    shortcut: "Ctrl+Shift+1".into(),
                    profile: Some("study".into()),
                    enabled: false,
                },
            ],
            ..SettingsProfile::default()
        });

        let exported = export_profile_json_from(&src, "study").unwrap();
        let mut dst = Settings::default();
        let imported = import_profile_into(&mut dst, &exported).unwrap();
        assert_eq!(imported.recipes.len(), 1);
        assert_eq!(imported.recipes[0].shortcut, "Ctrl+Shift+1");
        assert!(!imported.recipes[0].enabled);

        let omitted: CaptureRecipe = serde_json::from_value(serde_json::json!({
            "id": "r2",
            "name": "Legacy",
            "steps": ["ocr"]
        }))
        .unwrap();
        assert_eq!(omitted.shortcut, "");
        assert!(omitted.enabled);
    }
}
