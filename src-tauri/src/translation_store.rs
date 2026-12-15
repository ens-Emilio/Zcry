use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

const MAX_TM_ENTRIES: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub source: String,
    pub target: String,
    pub lang_pair: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TmEntry {
    pub source_text: String,
    pub target_text: String,
    pub source_lang: String,
    pub target_lang: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppLanguageRule {
    pub app_name: String,
    pub target_lang: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranslatedOverlayBlock {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub original_text: String,
    pub translated_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub is_edited: bool,
}

pub fn data_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("zeroflow");
        }
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
}

fn glossary_path() -> PathBuf {
    data_dir().join("glossary.json")
}

fn tm_path() -> PathBuf {
    data_dir().join("translation_memory.json")
}

fn app_rules_path() -> PathBuf {
    data_dir().join("app_language_rules.json")
}

fn overlay_blocks_path() -> PathBuf {
    data_dir().join("overlay_blocks.json")
}

fn read_json_vec<T: for<'de> Deserialize<'de>>(path: &Path) -> Vec<T> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn write_json_vec<T: Serialize>(path: &Path, items: &[T]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create data dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| format!("serialize json: {e}"))?;
    fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
}

#[tauri::command]
pub fn load_glossary() -> Vec<GlossaryEntry> {
    load_glossary_from(&glossary_path())
}

pub fn load_glossary_from(path: &Path) -> Vec<GlossaryEntry> {
    read_json_vec(path)
}

#[tauri::command]
pub fn save_glossary(entries: Vec<GlossaryEntry>) -> Result<(), String> {
    save_glossary_to(&glossary_path(), &entries)
}

pub fn save_glossary_to(path: &Path, entries: &[GlossaryEntry]) -> Result<(), String> {
    write_json_vec(path, entries)
}

fn parse_lang_pair(lang_pair: &str) -> Option<(String, String)> {
    let trimmed = lang_pair.trim();
    if trimmed.is_empty() || trimmed == "*" || trimmed.eq_ignore_ascii_case("any") {
        return None;
    }
    for sep in ["->", "=>", ":", "/", "|"] {
        if let Some((src, dst)) = trimmed.split_once(sep) {
            return Some((src.trim().to_ascii_lowercase(), dst.trim().to_ascii_lowercase()));
        }
    }
    if let Some((src, dst)) = trimmed.split_once('-') {
        if !dst.contains('-') {
            return Some((src.trim().to_ascii_lowercase(), dst.trim().to_ascii_lowercase()));
        }
    }
    None
}

fn lang_pair_matches(entry_pair: &str, source_lang: &str, target_lang: &str) -> bool {
    let trimmed = entry_pair.trim();
    if trimmed.is_empty() || trimmed == "*" || trimmed.eq_ignore_ascii_case("any") {
        return true;
    }
    let req_src = source_lang.trim().to_ascii_lowercase();
    let req_dst = target_lang.trim().to_ascii_lowercase();
    let Some((pair_src, pair_dst)) = parse_lang_pair(trimmed) else {
        return trimmed.eq_ignore_ascii_case(&req_dst);
    };

    let dst_matches = pair_dst == "*" || pair_dst == req_dst;
    if !dst_matches {
        return false;
    }
    pair_src == "*"
        || pair_src == "auto"
        || req_src.is_empty()
        || req_src == "auto"
        || pair_src == req_src
}

fn has_word_boundaries(text: &str, start: usize, end: usize, term: &str) -> bool {
    let starts_alnum = term.chars().next().is_some_and(|c| c.is_alphanumeric());
    let ends_alnum = term.chars().last().is_some_and(|c| c.is_alphanumeric());

    if starts_alnum {
        if let Some(prev) = text[..start].chars().next_back() {
            if prev.is_alphanumeric() {
                return false;
            }
        }
    }
    if ends_alnum {
        if let Some(next) = text[end..].chars().next() {
            if next.is_alphanumeric() {
                return false;
            }
        }
    }
    true
}

pub fn apply_glossary(
    text: &str,
    entries: &[GlossaryEntry],
    source_lang: &str,
    target_lang: &str,
) -> (String, bool) {
    if text.is_empty() || entries.is_empty() {
        return (text.to_string(), false);
    }

    let mut applicable: Vec<&GlossaryEntry> = entries
        .iter()
        .filter(|e| !e.source.trim().is_empty() && lang_pair_matches(&e.lang_pair, source_lang, target_lang))
        .collect();
    if applicable.is_empty() {
        return (text.to_string(), false);
    }

    // Match longest phrases first so multi-word terms take precedence over sub-terms.
    applicable.sort_by(|a, b| b.source.len().cmp(&a.source.len()));

    let mut out = String::with_capacity(text.len());
    let mut applied = false;
    let mut i = 0;

    while i < text.len() {
        let rest = &text[i..];
        let mut matched: Option<(usize, &str)> = None;

        for entry in &applicable {
            let src = entry.source.trim();
            // Case-insensitive prefix check at char boundary.
            if let Some(candidate) = rest.get(..src.len()) {
                if candidate.eq_ignore_ascii_case(src)
                    && has_word_boundaries(text, i, i + src.len(), src)
                {
                    matched = Some((src.len(), entry.target.as_str()));
                    break;
                }
            } else {
                // Handle multi-byte Unicode where lower/upper byte length can differ.
                let src_chars: Vec<char> = src.chars().collect();
                let mut byte_len = 0usize;
                let mut rest_chars = rest.chars();
                let mut all_match = true;
                for sc in &src_chars {
                    match rest_chars.next() {
                        Some(rc) if rc.to_lowercase().eq(sc.to_lowercase()) => {
                            byte_len += rc.len_utf8();
                        }
                        _ => {
                            all_match = false;
                            break;
                        }
                    }
                }
                if all_match
                    && byte_len > 0
                    && has_word_boundaries(text, i, i + byte_len, src)
                {
                    matched = Some((byte_len, entry.target.as_str()));
                    break;
                }
            }
        }

        if let Some((len, replacement)) = matched {
            out.push_str(replacement);
            i += len;
            applied = true;
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, applied)
}

#[tauri::command]
pub fn lookup_tm(source_text: String, source_lang: String, target_lang: String) -> Option<TmEntry> {
    lookup_tm_in(&tm_path(), &source_text, &source_lang, &target_lang)
}

pub fn lookup_tm_in(
    path: &Path,
    source_text: &str,
    source_lang: &str,
    target_lang: &str,
) -> Option<TmEntry> {
    let query = source_text.trim();
    if query.is_empty() {
        return None;
    }
    let req_src = source_lang.trim();
    let req_dst = target_lang.trim();
    let entries: Vec<TmEntry> = read_json_vec(path);

    entries.into_iter().find(|entry| {
        if entry.source_text.trim() != query {
            return false;
        }
        if !entry.target_lang.trim().eq_ignore_ascii_case(req_dst) {
            return false;
        }
        req_src.is_empty()
            || req_src.eq_ignore_ascii_case("auto")
            || entry.source_lang.trim().eq_ignore_ascii_case("auto")
            || entry.source_lang.trim().eq_ignore_ascii_case(req_src)
    })
}

#[tauri::command]
pub fn save_tm(entry: TmEntry) -> Result<(), String> {
    save_tm_in(&tm_path(), entry)
}

pub fn save_tm_in(path: &Path, entry: TmEntry) -> Result<(), String> {
    let src_text = entry.source_text.trim().to_string();
    let dst_text = entry.target_text.trim().to_string();
    if src_text.is_empty() || dst_text.is_empty() {
        return Ok(());
    }
    let normalized = TmEntry {
        source_text: src_text,
        target_text: dst_text,
        source_lang: if entry.source_lang.trim().is_empty() {
            "auto".to_string()
        } else {
            entry.source_lang.trim().to_string()
        },
        target_lang: entry.target_lang.trim().to_string(),
    };

    let mut entries: Vec<TmEntry> = read_json_vec(path);
    entries.retain(|existing| {
        !(existing.source_text.trim() == normalized.source_text
            && existing
                .source_lang
                .trim()
                .eq_ignore_ascii_case(&normalized.source_lang)
            && existing
                .target_lang
                .trim()
                .eq_ignore_ascii_case(&normalized.target_lang))
    });
    entries.insert(0, normalized);
    entries.truncate(MAX_TM_ENTRIES);
    write_json_vec(path, &entries)
}

fn run_command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn parse_hyprctl_active_window(json_str: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(json_str).ok()?;
    for key in ["class", "initialClass", "title"] {
        if let Some(s) = val.get(key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn parse_sway_tree_focused_app(json_str: &str) -> Option<String> {
    fn find_focused(node: &serde_json::Value) -> Option<String> {
        if node.get("focused").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(app_id) = node.get("app_id").and_then(|v| v.as_str()) {
                if !app_id.trim().is_empty() {
                    return Some(app_id.trim().to_string());
                }
            }
            if let Some(class) = node
                .get("window_properties")
                .and_then(|p| p.get("class"))
                .and_then(|v| v.as_str())
            {
                if !class.trim().is_empty() {
                    return Some(class.trim().to_string());
                }
            }
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node.get(key).and_then(|v| v.as_array()) {
                for child in children {
                    if let Some(found) = find_focused(child) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    let root: serde_json::Value = serde_json::from_str(json_str).ok()?;
    find_focused(&root)
}

pub fn parse_xprop_wm_class(stdout: &str) -> Option<String> {
    let (_, rhs) = stdout.split_once('=')?;
    let mut quoted = Vec::new();
    let mut in_quotes = false;
    let mut current = String::new();
    for ch in rhs.chars() {
        if ch == '"' {
            if in_quotes {
                if !current.trim().is_empty() {
                    quoted.push(current.trim().to_string());
                }
                current.clear();
            }
            in_quotes = !in_quotes;
        } else if in_quotes {
            current.push(ch);
        }
    }
    // X11 WM_CLASS has ["instance", "Class"]; prefer the Class name.
    quoted.pop()
}

fn parse_xprop_active_window_id(stdout: &str) -> Option<String> {
    let token = stdout.split_whitespace().last()?;
    if token.starts_with("0x") && token != "0x0" {
        Some(token.to_string())
    } else {
        None
    }
}

#[tauri::command]
pub fn detect_active_app_name() -> Option<String> {
    if let Ok(override_app) = std::env::var("ZEROFLOW_ACTIVE_APP") {
        let trimmed = override_app.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Some(out) = run_command_stdout("hyprctl", &["activewindow", "-j"]) {
            if let Some(app) = parse_hyprctl_active_window(&out) {
                return Some(app);
            }
        }
    }

    if std::env::var_os("SWAYSOCK").is_some() {
        if let Some(out) = run_command_stdout("swaymsg", &["-t", "get_tree"]) {
            if let Some(app) = parse_sway_tree_focused_app(&out) {
                return Some(app);
            }
        }
    }

    if std::env::var_os("DISPLAY").is_some() {
        if let Some(class) = run_command_stdout("xdotool", &["getactivewindow", "getwindowclassname"]) {
            return Some(class);
        }
        if let Some(active_out) = run_command_stdout("xprop", &["-root", "_NET_ACTIVE_WINDOW"]) {
            if let Some(win_id) = parse_xprop_active_window_id(&active_out) {
                if let Some(wm_class) = run_command_stdout("xprop", &["-id", &win_id, "WM_CLASS"]) {
                    if let Some(app) = parse_xprop_wm_class(&wm_class) {
                        return Some(app);
                    }
                }
            }
        }
    }

    None
}

#[tauri::command]
pub fn load_app_rules() -> Vec<AppLanguageRule> {
    load_app_rules_from(&app_rules_path())
}

pub fn load_app_rules_from(path: &Path) -> Vec<AppLanguageRule> {
    read_json_vec(path)
}

#[tauri::command]
pub fn save_app_rules(rules: Vec<AppLanguageRule>) -> Result<(), String> {
    save_app_rules_to(&app_rules_path(), &rules)
}

pub fn save_app_rules_to(path: &Path, rules: &[AppLanguageRule]) -> Result<(), String> {
    write_json_vec(path, rules)
}

pub fn resolve_app_target_lang(
    app_name: Option<&str>,
    rules: &[AppLanguageRule],
) -> Option<String> {
    let app = app_name?.trim();
    if app.is_empty() || rules.is_empty() {
        return None;
    }
    let app_lower = app.to_ascii_lowercase();

    if let Some(exact) = rules.iter().find(|r| {
        !r.target_lang.trim().is_empty() && r.app_name.trim().eq_ignore_ascii_case(&app_lower)
    }) {
        return Some(exact.target_lang.trim().to_string());
    }

    rules
        .iter()
        .find(|r| {
            let pattern = r.app_name.trim().to_ascii_lowercase();
            !pattern.is_empty()
                && !r.target_lang.trim().is_empty()
                && (app_lower.contains(&pattern) || pattern.contains(&app_lower))
        })
        .map(|r| r.target_lang.trim().to_string())
}

#[cfg(test)]
pub fn update_translated_block(
    blocks: &mut [TranslatedOverlayBlock],
    id: &str,
    new_translated_text: String,
) -> bool {
    let Some(block) = blocks.iter_mut().find(|b| b.id == id) else {
        return false;
    };
    block.translated_text = new_translated_text;
    block.is_edited = true;
    true
}

#[cfg(test)]
pub fn serialize_overlay_blocks(blocks: &[TranslatedOverlayBlock]) -> Result<String, String> {
    serde_json::to_string_pretty(blocks).map_err(|e| format!("serialize overlay blocks: {e}"))
}

#[cfg(test)]
pub fn deserialize_overlay_blocks(json: &str) -> Result<Vec<TranslatedOverlayBlock>, String> {
    serde_json::from_str(json).map_err(|e| format!("deserialize overlay blocks: {e}"))
}

#[tauri::command]
pub fn load_overlay_blocks() -> Vec<TranslatedOverlayBlock> {
    load_overlay_blocks_from(&overlay_blocks_path())
}

pub fn load_overlay_blocks_from(path: &Path) -> Vec<TranslatedOverlayBlock> {
    read_json_vec(path)
}

#[tauri::command]
pub fn save_overlay_blocks(blocks: Vec<TranslatedOverlayBlock>) -> Result<(), String> {
    save_overlay_blocks_to(&overlay_blocks_path(), &blocks)
}

pub fn save_overlay_blocks_to(path: &Path, blocks: &[TranslatedOverlayBlock]) -> Result<(), String> {
    write_json_vec(path, blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("zeroflow_test_{name}_{nanos}.json"))
    }

    #[test]
    fn glossary_persistence_and_application() {
        let path = temp_file("glossary");
        let entries = vec![
            GlossaryEntry {
                source: "API".into(),
                target: "Interface".into(),
                lang_pair: "en->pt-BR".into(),
            },
            GlossaryEntry {
                source: "ZeroFlow".into(),
                target: "ZeroFlow".into(),
                lang_pair: "*".into(),
            },
            GlossaryEntry {
                source: "window".into(),
                target: "janela".into(),
                lang_pair: "en->es".into(),
            },
        ];

        save_glossary_to(&path, &entries).unwrap();
        let loaded = load_glossary_from(&path);
        assert_eq!(loaded, entries);
        let _ = fs::remove_file(&path);

        // Word-boundary check: "API" replaces standalone "API" but not inside "capital".
        let (out, applied) = apply_glossary("ZeroFlow capital API key", &loaded, "en", "pt-BR");
        assert!(applied);
        assert_eq!(out, "ZeroFlow capital Interface key");

        // Unmatched lang pair ("en->es") must not trigger on "pt-BR".
        let (out2, applied2) = apply_glossary("close the window", &loaded, "en", "pt-BR");
        assert!(!applied2);
        assert_eq!(out2, "close the window");
    }

    #[test]
    fn glossary_prefers_longest_match_without_re_replacing() {
        let entries = vec![
            GlossaryEntry {
                source: "cloud".into(),
                target: "nuvem".into(),
                lang_pair: "en->pt".into(),
            },
            GlossaryEntry {
                source: "cloud storage".into(),
                target: "armazenamento em nuvem".into(),
                lang_pair: "en->pt".into(),
            },
        ];
        let (out, applied) = apply_glossary("Use cloud storage daily", &entries, "auto", "pt");
        assert!(applied);
        assert_eq!(out, "Use armazenamento em nuvem daily");
    }

    #[test]
    fn tm_persistence_lookup_and_deduplication() {
        let path = temp_file("tm");
        save_tm_in(
            &path,
            TmEntry {
                source_text: "Hello world".into(),
                target_text: "Olá mundo".into(),
                source_lang: "en".into(),
                target_lang: "pt-BR".into(),
            },
        )
        .unwrap();

        let hit = lookup_tm_in(&path, "  Hello world  ", "auto", "pt-br").unwrap();
        assert_eq!(hit.target_text, "Olá mundo");

        // Updating same key overwrites instead of duplicating.
        save_tm_in(
            &path,
            TmEntry {
                source_text: "Hello world".into(),
                target_text: "Oi mundo".into(),
                source_lang: "en".into(),
                target_lang: "pt-BR".into(),
            },
        )
        .unwrap();
        let all: Vec<TmEntry> = read_json_vec(&path);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].target_text, "Oi mundo");

        assert!(lookup_tm_in(&path, "Hello world", "en", "ja").is_none());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn active_app_parsers_and_rule_resolution() {
        assert_eq!(
            parse_hyprctl_active_window(r#"{"class":"firefox","title":"Docs"}"#).as_deref(),
            Some("firefox")
        );
        assert_eq!(
            parse_sway_tree_focused_app(
                r#"{"focused":false,"nodes":[{"focused":true,"app_id":"Alacritty"}]}"#
            )
            .as_deref(),
            Some("Alacritty")
        );
        assert_eq!(
            parse_xprop_wm_class(r#"WM_CLASS(STRING) = "Navigator", "Firefox""#).as_deref(),
            Some("Firefox")
        );

        let rules = vec![
            AppLanguageRule {
                app_name: "firefox".into(),
                target_lang: "pt-BR".into(),
            },
            AppLanguageRule {
                app_name: "code".into(),
                target_lang: "en".into(),
            },
        ];
        assert_eq!(
            resolve_app_target_lang(Some("org.mozilla.firefox"), &rules).as_deref(),
            Some("pt-BR")
        );
        assert_eq!(
            resolve_app_target_lang(Some("Code"), &rules).as_deref(),
            Some("en")
        );
        assert_eq!(resolve_app_target_lang(Some("gimp"), &rules), None);
    }

    #[test]
    fn overlay_blocks_serialize_and_update() {
        let path = temp_file("overlay");
        let mut blocks = vec![
            TranslatedOverlayBlock {
                id: "b1".into(),
                x: 10.0,
                y: 20.0,
                width: 100.0,
                height: 24.0,
                original_text: "Hello".into(),
                translated_text: "Olá".into(),
                source_lang: "en".into(),
                target_lang: "pt".into(),
                is_edited: false,
            },
            TranslatedOverlayBlock {
                id: "b2".into(),
                x: 10.0,
                y: 50.0,
                width: 80.0,
                height: 24.0,
                original_text: "World".into(),
                translated_text: "Mundo".into(),
                source_lang: "en".into(),
                target_lang: "pt".into(),
                is_edited: false,
            },
        ];

        assert!(update_translated_block(&mut blocks, "b2", "Planeta".into()));
        assert!(!update_translated_block(&mut blocks, "missing", "X".into()));
        assert!(blocks[1].is_edited);
        assert_eq!(blocks[1].translated_text, "Planeta");

        let json = serialize_overlay_blocks(&blocks).unwrap();
        let parsed = deserialize_overlay_blocks(&json).unwrap();
        assert_eq!(parsed, blocks);

        save_overlay_blocks_to(&path, &blocks).unwrap();
        assert_eq!(load_overlay_blocks_from(&path), blocks);
        let _ = fs::remove_file(&path);
    }
}
