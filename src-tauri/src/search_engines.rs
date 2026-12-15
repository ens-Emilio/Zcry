// Search engine URL builders. Pure functions; no network here.
// Port of reference/CTS/Search/TextSearchEngines.cs + TextSearchUrlBuilder.cs.

use crate::search_coordinator::parse_provider_id;

const QUERY_PLACEHOLDER: &str = "%s";

/// "Match image search" uses the selected visual provider's own search page
/// instead of a dedicated text engine.
pub const MATCH_IMAGE_SEARCH: &str = "matchimagesearch";

fn engine_template(engine: &str) -> Option<&'static str> {
    match engine {
        "google" => Some("https://www.google.com/search?q=%s"),
        "bing" => Some("https://www.bing.com/search?q=%s"),
        "duckduckgo" => Some("https://duckduckgo.com/?q=%s"),
        "kagi" => Some("https://kagi.com/search?q=%s"),
        "qwant" => Some("https://www.qwant.com/?q=%s"),
        "startpage" => Some("https://www.startpage.com/sp/search?q=%s"),
        _ => None,
    }
}

#[cfg(test)]
fn search_url(query: &str, provider: &str, engine: &str) -> Result<String, String> {
    let template = if engine == MATCH_IMAGE_SEARCH {
        parse_provider_id(provider)?.text_search_template()
    } else {
        engine_template(engine).ok_or_else(|| format!("unknown text search engine: {engine}"))?
    };
    Ok(template.replace(QUERY_PLACEHOLDER, &urlencoding::encode(query)))
}

pub fn supports_domain_filter(engine_id: &str) -> bool {
    !matches!(
        engine_id.trim().to_ascii_lowercase().as_str(),
        "anilist" | "tracemoe"
    )
}

fn normalize_domain_filter(raw: &str) -> Result<String, String> {
    let mut domain = raw.trim();
    if domain.len() >= 5 && domain[..5].eq_ignore_ascii_case("site:") {
        domain = domain[5..].trim();
    }
    if let Some(rest) = domain.strip_prefix("https://") {
        domain = rest;
    } else if let Some(rest) = domain.strip_prefix("http://") {
        domain = rest;
    }
    domain = domain.split(['/', '?', '#']).next().unwrap_or(domain).trim();
    if domain.is_empty()
        || domain.chars().any(char::is_whitespace)
        || !domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
    {
        return Err(format!("invalid domain filter: {raw}"));
    }
    Ok(domain.to_ascii_lowercase())
}

fn format_advanced_query(
    engine_id: &str,
    query: &str,
    domain_filter: Option<&str>,
    exact_phrase: bool,
    has_custom_template: bool,
) -> Result<String, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("search query cannot be empty".into());
    }

    let phrase = if exact_phrase {
        if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
            trimmed.to_string()
        } else {
            format!("\"{trimmed}\"")
        }
    } else {
        trimmed.to_string()
    };

    if let Some(raw_domain) = domain_filter.map(str::trim).filter(|s| !s.is_empty()) {
        let domain = normalize_domain_filter(raw_domain)?;
        if has_custom_template || supports_domain_filter(engine_id) {
            return Ok(format!("site:{domain} {phrase}"));
        }
    }

    Ok(phrase)
}

fn resolve_match_image_template(settings: &crate::settings::Settings) -> &'static str {
    parse_provider_id(&settings.search_provider_id)
        .map(|p| p.text_search_template())
        .unwrap_or("https://www.google.com/search?q=%s")
}

fn is_builtin_engine(normalized_engine: &str) -> bool {
    normalized_engine == MATCH_IMAGE_SEARCH
        || normalized_engine == "custom"
        || normalized_engine == "anilist"
        || engine_template(normalized_engine).is_some()
}

fn apply_custom_template(tpl: &str, encoded_query: &str) -> Result<String, String> {
    let lower = tpl.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("custom search template must use http:// or https://".into());
    }
    if tpl.contains("{query}") {
        return Ok(tpl.replace("{query}", encoded_query));
    }
    if tpl.contains(QUERY_PLACEHOLDER) {
        return Ok(tpl.replace(QUERY_PLACEHOLDER, encoded_query));
    }
    Err("custom search template must contain {query}".into())
}

pub fn build_search_url_advanced(
    engine_id: &str,
    query: &str,
    custom_template: Option<&str>,
    domain_filter: Option<&str>,
    exact_phrase: bool,
) -> Result<String, String> {
    let settings = crate::settings::load();
    build_search_url_advanced_with_settings(
        engine_id,
        query,
        custom_template,
        domain_filter,
        exact_phrase,
        &settings,
    )
}

fn build_search_url_advanced_with_settings(
    engine_id: &str,
    query: &str,
    custom_template: Option<&str>,
    domain_filter: Option<&str>,
    exact_phrase: bool,
    settings: &crate::settings::Settings,
) -> Result<String, String> {
    let normalized_engine = engine_id.trim().to_ascii_lowercase();
    let explicit_custom = custom_template.map(str::trim).filter(|s| !s.is_empty());
    let stored_custom = if explicit_custom.is_none() && !is_builtin_engine(&normalized_engine) {
        settings
            .custom_search_engines
            .iter()
            .find(|e| e.id.trim().eq_ignore_ascii_case(&normalized_engine))
            .map(|e| e.url_template.trim())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let custom = explicit_custom.or(stored_custom);

    let domain_engine_id = if normalized_engine == MATCH_IMAGE_SEARCH
        && parse_provider_id(&settings.search_provider_id)
            .is_ok_and(|p| p == crate::search_coordinator::SearchProvider::TraceMoe)
    {
        "tracemoe"
    } else {
        engine_id
    };
    let effective_query = format_advanced_query(
        domain_engine_id,
        query,
        domain_filter,
        exact_phrase,
        custom.is_some(),
    )?;
    let encoded = urlencoding::encode(&effective_query);

    if let Some(tpl) = custom {
        return apply_custom_template(tpl, &encoded);
    }

    if normalized_engine == MATCH_IMAGE_SEARCH {
        let template = resolve_match_image_template(settings);
        return Ok(template.replace(QUERY_PLACEHOLDER, &encoded));
    }
    if normalized_engine == "custom" {
        return Err("custom search engine requires a URL template".into());
    }
    if normalized_engine == "anilist" {
        return Ok(format!(
            "https://anilist.co/search/anime?search={encoded}"
        ));
    }

    let template = engine_template(&normalized_engine)
        .ok_or_else(|| format!("unknown text search engine: {engine_id}"))?;
    Ok(template.replace(QUERY_PLACEHOLDER, &encoded))
}

pub fn build_multi_search_urls(
    engine_ids: &[String],
    query: &str,
    custom_template: Option<&str>,
    domain_filter: Option<&str>,
    exact_phrase: bool,
) -> Result<Vec<String>, String> {
    if engine_ids.is_empty() {
        return Err("select at least one search engine".into());
    }
    let mut seen = Vec::new();
    let mut urls = Vec::new();
    for engine_id in engine_ids {
        let key = engine_id.trim().to_ascii_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let tpl = if engine_id.trim().eq_ignore_ascii_case("custom") {
            custom_template
        } else {
            None
        };
        urls.push(build_search_url_advanced(
            engine_id,
            query,
            tpl,
            domain_filter,
            exact_phrase,
        )?);
    }
    Ok(urls)
}

pub fn build_ai_mode_url(query: &str) -> String {
    format!(
        "https://www.google.com/search?udm=50&q={}",
        urlencoding::encode(query.trim())
    )
}

#[tauri::command]
pub fn preview_search_url(
    engine_id: String,
    query: String,
    custom_template: Option<String>,
    domain_filter: Option<String>,
    exact_phrase: bool,
) -> Result<String, String> {
    build_search_url_advanced(
        &engine_id,
        &query,
        custom_template.as_deref(),
        domain_filter.as_deref(),
        exact_phrase,
    )
}

#[tauri::command]
pub fn open_search_advanced(
    engine_id: String,
    query: String,
    custom_template: Option<String>,
    domain_filter: Option<String>,
    exact_phrase: bool,
) -> Result<String, String> {
    let url = build_search_url_advanced(
        &engine_id,
        &query,
        custom_template.as_deref(),
        domain_filter.as_deref(),
        exact_phrase,
    )?;
    std::process::Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("xdg-open failed: {e}"))?;
    Ok(url)
}

#[tauri::command]
pub fn open_multi_search(
    engine_ids: Vec<String>,
    query: String,
    custom_template: Option<String>,
    domain_filter: Option<String>,
    exact_phrase: bool,
    confirmed: bool,
) -> Result<Vec<String>, String> {
    if !confirmed {
        return Err("explicit confirmation required before opening multiple searches".into());
    }
    let urls = build_multi_search_urls(
        &engine_ids,
        &query,
        custom_template.as_deref(),
        domain_filter.as_deref(),
        exact_phrase,
    )?;
    for url in &urls {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("xdg-open failed: {e}"))?;
    }
    Ok(urls)
}

#[tauri::command]
pub fn open_search(query: String, provider: String, engine: String) -> Result<(), String> {
    let _ = &provider;
    let url = build_search_url_advanced(&engine, &query, None, None, false)?;
    std::process::Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("xdg-open failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        build_ai_mode_url, build_multi_search_urls, build_search_url_advanced,
        build_search_url_advanced_with_settings, open_multi_search, search_url,
        supports_domain_filter, MATCH_IMAGE_SEARCH,
    };
    use crate::settings::{CustomSearchEngine, Settings};

    #[test]
    fn unknown_engine_is_not_silently_routed() {
        assert!(super::search_url("test", "googlelens", "unknown").is_err());
    }

    #[test]
    fn match_image_search_uses_the_selected_provider() {
        assert_eq!(
            search_url("hello world", "googlelens", MATCH_IMAGE_SEARCH).unwrap(),
            "https://www.google.com/search?q=hello%20world"
        );
        assert_eq!(
            search_url("hello world", "tracemoe", MATCH_IMAGE_SEARCH).unwrap(),
            "https://anilist.co/search/anime?search=hello%20world"
        );
        assert_eq!(
            search_url("hello world", "yandeximages", MATCH_IMAGE_SEARCH).unwrap(),
            "https://yandex.com/search/?text=hello%20world"
        );
        assert!(search_url("hello", "not-a-provider", MATCH_IMAGE_SEARCH).is_err());
    }

    #[test]
    fn dedicated_engines_build_their_own_url() {
        assert_eq!(
            search_url("a b", "googlelens", "bing").unwrap(),
            "https://www.bing.com/search?q=a%20b"
        );
    }

    #[test]
    fn build_ai_mode_url_encodes_query_with_udm_50() {
        assert_eq!(
            build_ai_mode_url("  what is rust & tauri?  "),
            "https://www.google.com/search?udm=50&q=what%20is%20rust%20%26%20tauri%3F"
        );
    }

    #[test]
    fn editable_query_trims_and_rejects_empty() {
        assert!(build_search_url_advanced("google", "   ", None, None, false).is_err());
        let url = build_search_url_advanced("google", "  rust tauri  ", None, None, false).unwrap();
        assert_eq!(url, "https://www.google.com/search?q=rust%20tauri");
    }

    #[test]
    fn custom_template_replaces_query_placeholder_and_validates_scheme() {
        let url = build_search_url_advanced(
            "custom",
            "async trait",
            Some("https://search.example.org/?q={query}&lang=en"),
            None,
            false,
        )
        .unwrap();
        assert_eq!(url, "https://search.example.org/?q=async%20trait&lang=en");

        assert!(build_search_url_advanced("custom", "rust", None, None, false).is_err());
        assert!(build_search_url_advanced(
            "custom",
            "rust",
            Some("javascript:alert({query})"),
            None,
            false
        )
        .is_err());
        assert!(build_search_url_advanced(
            "custom",
            "rust",
            Some("https://search.example.org/?q=missing"),
            None,
            false
        )
        .is_err());
    }

    #[test]
    fn domain_filter_applies_site_operator_to_supported_engines() {
        let url = build_search_url_advanced(
            "duckduckgo",
            "borrow checker",
            None,
            Some("https://doc.rust-lang.org/book/"),
            false,
        )
        .unwrap();
        assert_eq!(
            url,
            "https://duckduckgo.com/?q=site%3Adoc.rust-lang.org%20borrow%20checker"
        );

        assert!(!supports_domain_filter("anilist"));
        let anilist = build_search_url_advanced(
            "anilist",
            "frieren",
            None,
            Some("example.com"),
            false,
        )
        .unwrap();
        assert_eq!(anilist, "https://anilist.co/search/anime?search=frieren");

        assert!(
            build_search_url_advanced("google", "rust", None, Some("bad domain"), false).is_err()
        );
    }

    #[test]
    fn exact_phrase_wraps_query_in_quotes_without_double_quoting() {
        let url = build_search_url_advanced(
            "google",
            "zero cost abstractions",
            None,
            Some("site:rust-lang.org"),
            true,
        )
        .unwrap();
        assert_eq!(
            url,
            "https://www.google.com/search?q=site%3Arust-lang.org%20%22zero%20cost%20abstractions%22"
        );

        let already =
            build_search_url_advanced("bing", "\"already quoted\"", None, None, true).unwrap();
        assert_eq!(
            already,
            "https://www.bing.com/search?q=%22already%20quoted%22"
        );
    }

    #[test]
    fn multi_search_requires_confirmation_and_deduplicates_engines() {
        let engines = vec![
            "google".to_string(),
            "duckduckgo".to_string(),
            "GOOGLE".to_string(),
        ];
        assert!(open_multi_search(
            engines.clone(),
            "wayland portal".into(),
            None,
            None,
            false,
            false
        )
        .is_err());

        let urls = build_multi_search_urls(
            &engines,
            "wayland portal",
            None,
            Some("archlinux.org"),
            true,
        )
        .unwrap();
        assert_eq!(urls.len(), 2);
        assert_eq!(
            urls[0],
            "https://www.google.com/search?q=site%3Aarchlinux.org%20%22wayland%20portal%22"
        );
        assert_eq!(
            urls[1],
            "https://duckduckgo.com/?q=site%3Aarchlinux.org%20%22wayland%20portal%22"
        );
        assert!(build_multi_search_urls(&[], "test", None, None, false).is_err());
    }

    #[test]
    fn advanced_search_resolves_matchimagesearch_and_saved_custom_engines() {
        let mut settings = Settings::default();
        settings.search_provider_id = "googlelens".into();
        let google_url = build_search_url_advanced_with_settings(
            MATCH_IMAGE_SEARCH,
            "rust tauri",
            None,
            Some("rust-lang.org"),
            false,
            &settings,
        )
        .unwrap();
        assert_eq!(
            google_url,
            "https://www.google.com/search?q=site%3Arust-lang.org%20rust%20tauri"
        );

        settings.search_provider_id = "tracemoe".into();
        let anilist_url = build_search_url_advanced_with_settings(
            MATCH_IMAGE_SEARCH,
            "frieren",
            None,
            Some("example.com"),
            false,
            &settings,
        )
        .unwrap();
        assert_eq!(
            anilist_url,
            "https://anilist.co/search/anime?search=frieren"
        );

        settings.search_provider_id = "yandeximages".into();
        let yandex_url = build_search_url_advanced_with_settings(
            MATCH_IMAGE_SEARCH,
            "wayland",
            None,
            None,
            true,
            &settings,
        )
        .unwrap();
        assert_eq!(
            yandex_url,
            "https://yandex.com/search/?text=%22wayland%22"
        );

        settings.custom_search_engines.push(CustomSearchEngine {
            id: "mdn".into(),
            name: "MDN".into(),
            url_template: "https://developer.mozilla.org/en-US/search?q={query}".into(),
        });
        let custom_url = build_search_url_advanced_with_settings(
            "mdn",
            "fetch api",
            None,
            Some("developer.mozilla.org"),
            false,
            &settings,
        )
        .unwrap();
        assert_eq!(
            custom_url,
            "https://developer.mozilla.org/en-US/search?q=site%3Adeveloper.mozilla.org%20fetch%20api"
        );

        assert!(build_search_url_advanced_with_settings(
            "unknown-custom",
            "query",
            None,
            None,
            false,
            &settings,
        )
        .is_err());

        let direct = build_search_url_advanced(MATCH_IMAGE_SEARCH, "hello", None, None, false);
        assert!(direct.is_ok());

        assert!(super::open_search("   ".into(), "googlelens".into(), "google".into()).is_err());
        assert!(super::open_search("hello".into(), "googlelens".into(), "unknown".into()).is_err());
    }
}
