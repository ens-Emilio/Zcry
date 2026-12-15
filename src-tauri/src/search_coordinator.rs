use crate::providers;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchProvider {
    TraceMoe,
    GoogleLens,
    YandexImages,
    Pinterest,
}

impl SearchProvider {
    /// Search page used by "match image search" text queries.
    /// Port of reference/CTS/Search/TextSearchUrlBuilder.cs Template().
    pub(crate) fn text_search_template(self) -> &'static str {
        match self {
            SearchProvider::TraceMoe => "https://anilist.co/search/anime?search=%s",
            SearchProvider::GoogleLens => "https://www.google.com/search?q=%s",
            SearchProvider::YandexImages => "https://yandex.com/search/?text=%s",
            // Pinterest search sits behind a login wall, so it falls back to Google.
            SearchProvider::Pinterest => "https://www.google.com/search?q=%s",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VisualSearchOptions {
    pub context_text: Option<String>,
    pub self_hosted_url: Option<String>,
    pub blocked_providers: Vec<String>,
    pub confirm_providers: Vec<String>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharingDisclosure {
    pub action_id: String,
    pub destination_host: String,
    pub data_type: String,
    pub intermediaries: Vec<String>,
    pub local_only: bool,
    pub summary: String,
}

pub(crate) fn parse_provider_id(id: &str) -> Result<SearchProvider, String> {
    match id.trim().to_ascii_lowercase().as_str() {
        "tracemoe" | "trace.moe" | "trace_moe" => Ok(SearchProvider::TraceMoe),
        "googlelens" | "google-lens" | "google_lens" | "lens" => Ok(SearchProvider::GoogleLens),
        "yandeximages" | "yandex-images" | "yandex_images" | "yandex" => Ok(SearchProvider::YandexImages),
        "pinterest" => Ok(SearchProvider::Pinterest),
        other => Err(format!("unknown visual search provider: {other}")),
    }
}

pub fn canonical_provider_id(id: &str) -> String {
    match id.trim().to_ascii_lowercase().as_str() {
        "tracemoe" | "trace.moe" | "trace_moe" => "tracemoe".into(),
        "googlelens" | "google-lens" | "google_lens" | "lens" => "googlelens".into(),
        "yandeximages" | "yandex-images" | "yandex_images" | "yandex" => "yandeximages".into(),
        "pinterest" => "pinterest".into(),
        "selfhosted" | "self-hosted" | "self_hosted" | "custom" => "selfhosted".into(),
        other => other.to_string(),
    }
}

pub fn check_provider_policy(provider_id: &str, options: &VisualSearchOptions) -> Result<(), String> {
    let canonical = canonical_provider_id(provider_id);
    if options
        .blocked_providers
        .iter()
        .any(|p| canonical_provider_id(p) == canonical)
    {
        return Err(format!("provider '{canonical}' is blocked by policy"));
    }
    if options
        .confirm_providers
        .iter()
        .any(|p| canonical_provider_id(p) == canonical)
        && !options.confirmed
    {
        return Err(format!(
            "provider '{canonical}' requires explicit confirmation before sending data"
        ));
    }
    Ok(())
}

pub fn supports_visual_context(provider_id: &str) -> bool {
    matches!(
        canonical_provider_id(provider_id).as_str(),
        "googlelens" | "yandeximages" | "selfhosted"
    )
}

pub fn should_open_browser_in_provider(provider_id: &str, context_text: Option<&str>) -> bool {
    let has_context = context_text.map(str::trim).is_some_and(|s| !s.is_empty());
    // When context is present on a compatible provider, return contextUrl for
    // the frontend to open once instead of opening the un-contextualized tab first.
    !(has_context && supports_visual_context(provider_id))
}

pub fn append_context_to_result_url(
    provider_id: &str,
    url: &str,
    context_text: Option<&str>,
) -> String {
    let Some(ctx) = context_text.map(str::trim).filter(|s| !s.is_empty()) else {
        return url.to_string();
    };
    let param = match canonical_provider_id(provider_id).as_str() {
        "googlelens" => "q",
        "yandeximages" => "text",
        _ => return url.to_string(),
    };
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}{param}={}", urlencoding::encode(ctx))
}

#[tauri::command]
pub fn get_sharing_disclosure(action_id: String) -> Result<SharingDisclosure, String> {
    let key = canonical_provider_id(&action_id);
    let disclosure = match key.as_str() {
        "googlelens" => SharingDisclosure {
            action_id: key,
            destination_host: "lens.google.com".into(),
            data_type: "cropped JPEG image (optional context text)".into(),
            intermediaries: vec!["litterbox.catbox.moe".into(), "0x0.st".into()],
            local_only: false,
            summary: "Uploads crop to temporary anonymous host (litterbox.catbox.moe, fallback 0x0.st) and opens lens.google.com.".into(),
        },
        "yandeximages" => SharingDisclosure {
            action_id: key,
            destination_host: "yandex.com".into(),
            data_type: "cropped JPEG image (optional context text)".into(),
            intermediaries: vec!["litterbox.catbox.moe".into(), "0x0.st".into()],
            local_only: false,
            summary: "Uploads crop to temporary anonymous host (litterbox.catbox.moe, fallback 0x0.st) and opens yandex.com/images.".into(),
        },
        "pinterest" => SharingDisclosure {
            action_id: key,
            destination_host: "www.pinterest.com".into(),
            data_type: "cropped JPEG image".into(),
            intermediaries: vec!["litterbox.catbox.moe".into(), "0x0.st".into()],
            local_only: false,
            summary: "Uploads crop to temporary anonymous host (litterbox.catbox.moe, fallback 0x0.st) and opens pinterest.com visual search.".into(),
        },
        "tracemoe" => SharingDisclosure {
            action_id: key,
            destination_host: "api.trace.moe".into(),
            data_type: "cropped JPEG image".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Posts cropped JPEG directly to api.trace.moe without temporary hosting intermediaries.".into(),
        },
        "selfhosted" => SharingDisclosure {
            action_id: key,
            destination_host: "configured self-hosted URL".into(),
            data_type: "cropped JPEG image (optional context text)".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Posts cropped JPEG and optional context directly to your configured self-hosted visual search endpoint.".into(),
        },
        "translate_image" => SharingDisclosure {
            action_id: key,
            destination_host: "translate.google.com".into(),
            data_type: "cropped PNG image + target language".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Sends cropped PNG image and target language to translate.google.com.".into(),
        },
        "translate_text" => SharingDisclosure {
            action_id: key,
            destination_host: "libretranslate.com".into(),
            data_type: "recognized text + target language".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Sends text and target language to LibreTranslate (or LIBRETRANSLATE_URL).".into(),
        },
        "music" | "shazam" => SharingDisclosure {
            action_id: key,
            destination_host: "amp.shazam.com".into(),
            data_type: "audio fingerprint hash + simulated coordinates".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Sends compact acoustic fingerprint hash (never raw audio) to amp.shazam.com.".into(),
        },
        "google" | "ai_mode" => SharingDisclosure {
            action_id: key,
            destination_host: "www.google.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on www.google.com.".into(),
        },
        "bing" => SharingDisclosure {
            action_id: key,
            destination_host: "www.bing.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on www.bing.com.".into(),
        },
        "duckduckgo" => SharingDisclosure {
            action_id: key,
            destination_host: "duckduckgo.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on duckduckgo.com.".into(),
        },
        "kagi" => SharingDisclosure {
            action_id: key,
            destination_host: "kagi.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on kagi.com.".into(),
        },
        "qwant" => SharingDisclosure {
            action_id: key,
            destination_host: "www.qwant.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on www.qwant.com.".into(),
        },
        "startpage" => SharingDisclosure {
            action_id: key,
            destination_host: "www.startpage.com".into(),
            data_type: "search query text".into(),
            intermediaries: Vec::new(),
            local_only: false,
            summary: "Opens search query text in browser on www.startpage.com.".into(),
        },
        "ocr" | "qr" | "library" => SharingDisclosure {
            action_id: key,
            destination_host: "local".into(),
            data_type: "cropped image (on-device only)".into(),
            intermediaries: Vec::new(),
            local_only: true,
            summary: "Processed strictly on-device with no network transmission.".into(),
        },
        other => return Err(format!("unknown action for sharing disclosure: {other}")),
    };
    Ok(disclosure)
}

fn validate_self_hosted_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err("self-hosted URL must use http:// or https://".into());
    }
    let after_scheme = trimmed.split_once("://").map(|(_, r)| r).unwrap_or("");
    let host = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err("self-hosted URL must include a valid host".into());
    }
    Ok(trimmed.to_string())
}

pub fn parse_self_hosted_response(status: u16, body: &str) -> Result<Value, String> {
    if !(200..300).contains(&status) {
        return Err(format!("self-hosted HTTP {status}: {}", body.trim()));
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("self-hosted visual search returned an empty response".into());
    }

    if let Ok(mut json) = serde_json::from_str::<Value>(trimmed) {
        let extracted = json
            .get("url")
            .and_then(Value::as_str)
            .or_else(|| json.get("resultUrl").and_then(Value::as_str))
            .or_else(|| json.get("result_url").and_then(Value::as_str))
            .or_else(|| {
                json.get("results")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(|first| first.get("url").and_then(Value::as_str))
            })
            .map(str::trim)
            .map(str::to_string);

        if let Some(link) = extracted {
            if !link.starts_with("http://") && !link.starts_with("https://") {
                return Err("self-hosted result link must use http:// or https://".into());
            }
            if let Some(obj) = json.as_object_mut() {
                obj.entry("url").or_insert_with(|| Value::String(link));
            }
            return Ok(json);
        }

        if json
            .get("results")
            .and_then(Value::as_array)
            .is_some_and(|arr| !arr.is_empty())
        {
            return Ok(json);
        }

        return Err("self-hosted response JSON must contain a result url or non-empty results".into());
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(serde_json::json!({ "url": trimmed }));
    }

    Err("self-hosted response must be JSON with url/results or an http(s) URL".into())
}

pub async fn search_self_hosted(
    endpoint_url: &str,
    jpeg_base64: &str,
    context_text: Option<&str>,
) -> Result<Value, String> {
    let endpoint = validate_self_hosted_url(endpoint_url)?;
    let b64 = jpeg_base64
        .trim()
        .split_once(";base64,")
        .map(|(_, data)| data)
        .unwrap_or(jpeg_base64.trim());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("invalid base64: {e}"))?;

    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("image.jpg")
        .mime_str("image/jpeg")
        .map_err(|e| e.to_string())?;
    let mut form = reqwest::multipart::Form::new().part("image", part);
    if let Some(ctx) = context_text.map(str::trim).filter(|s| !s.is_empty()) {
        form = form.text("context", ctx.to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("self-hosted client: {e}"))?;
    let resp = client
        .post(&endpoint)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("self-hosted request failed: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("self-hosted read body: {e}"))?;
    parse_self_hosted_response(status, &body)
}

fn retryable(provider: SearchProvider, error: &str) -> bool {
    // Only trace.moe performs a repeatable search request; other providers upload
    // the image or launch a browser flow, so a retry can duplicate side effects.
    if provider != SearchProvider::TraceMoe {
        return false;
    }
    let lower = error.to_ascii_lowercase();
    lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("request failed")
        || lower.contains("request:")
        || lower.contains("upload failed")
        || lower.split_whitespace().any(|word| {
            word.trim_matches(|c: char| !c.is_ascii_digit())
                .parse::<u16>()
                .map(|status| status == 408 || status == 429 || (500..=599).contains(&status))
                .unwrap_or(false)
        })
}

async fn run_provider_with_open(
    provider: SearchProvider,
    jpeg_base64: String,
    open_browser: bool,
) -> Result<Value, String> {
    match provider {
        SearchProvider::TraceMoe => providers::search_tracemoe_inner(jpeg_base64).await,
        SearchProvider::GoogleLens => providers::open_lens(jpeg_base64, open_browser).await,
        SearchProvider::YandexImages => {
            providers::search_yandex(jpeg_base64, open_browser).await
        }
        SearchProvider::Pinterest => {
            providers::search_pinterest(jpeg_base64, open_browser).await
        }
    }
}

async fn search_visual_inner(
    provider_id: String,
    jpeg_base64: String,
    open_browser: bool,
) -> Result<Value, String> {
    let provider = parse_provider_id(&provider_id)?;
    let first_error = match run_provider_with_open(provider, jpeg_base64.clone(), open_browser).await
    {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };

    if !retryable(provider, &first_error) {
        return Err(first_error);
    }

    run_provider_with_open(provider, jpeg_base64, open_browser)
        .await
        .map_err(|second_error| format!("{first_error}; retry failed: {second_error}"))
}

/// Routes one visual search through the selected provider and retries one transient failure.
#[tauri::command]
pub async fn search_visual(
    provider_id: String,
    jpeg_base64: String,
) -> Result<Value, String> {
    search_visual_inner(provider_id, jpeg_base64, true).await
}

fn finalize_visual_search_result(
    provider_id: &str,
    result: &mut Value,
    context_text: Option<&str>,
) {
    if let Some(ctx) = context_text.map(str::trim).filter(|s| !s.is_empty()) {
        if supports_visual_context(provider_id) {
            if let Some(url) = result.get("url").and_then(Value::as_str).map(str::to_string) {
                let context_url = append_context_to_result_url(provider_id, &url, Some(ctx));
                if let Some(obj) = result.as_object_mut() {
                    obj.insert("contextText".into(), Value::String(ctx.to_string()));
                    obj.insert("contextUrl".into(), Value::String(context_url));
                }
            }
        }
    }
}

async fn search_visual_with_options_using<F, Fut>(
    provider_id: String,
    jpeg_base64: String,
    options: VisualSearchOptions,
    runner: F,
) -> Result<Value, String>
where
    F: FnOnce(String, String, bool) -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    check_provider_policy(&provider_id, &options)?;

    if canonical_provider_id(&provider_id) == "selfhosted" {
        let endpoint = options
            .self_hosted_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "self-hosted visual search requires a configured URL".to_string())?;
        return search_self_hosted(endpoint, &jpeg_base64, options.context_text.as_deref()).await;
    }

    let open_in_provider =
        should_open_browser_in_provider(&provider_id, options.context_text.as_deref());
    let mut result = runner(provider_id.clone(), jpeg_base64, open_in_provider).await?;
    finalize_visual_search_result(&provider_id, &mut result, options.context_text.as_deref());
    Ok(result)
}

#[tauri::command]
pub async fn search_visual_with_options(
    provider_id: String,
    jpeg_base64: String,
    options: VisualSearchOptions,
) -> Result<Value, String> {
    search_visual_with_options_using(provider_id, jpeg_base64, options, search_visual_inner).await
}

#[cfg(test)]
mod tests {
    use super::{
        append_context_to_result_url, canonical_provider_id, check_provider_policy,
        get_sharing_disclosure, parse_provider_id, parse_self_hosted_response, retryable,
        search_self_hosted, search_visual_with_options, search_visual_with_options_using,
        should_open_browser_in_provider, supports_visual_context, SearchProvider,
        VisualSearchOptions,
    };
    use base64::Engine;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn provider_ids_route_to_existing_flows() {
        assert_eq!(parse_provider_id("tracemoe"), Ok(SearchProvider::TraceMoe));
        assert_eq!(parse_provider_id("googlelens"), Ok(SearchProvider::GoogleLens));
        assert_eq!(parse_provider_id("yandeximages"), Ok(SearchProvider::YandexImages));
        assert_eq!(parse_provider_id("pinterest"), Ok(SearchProvider::Pinterest));
        assert!(parse_provider_id("not-a-provider").is_err());
    }

    #[test]
    fn retry_policy_avoids_repeating_upload_and_browser_flows() {
        assert!(retryable(SearchProvider::TraceMoe, "HTTP 429 Too Many Requests"));
        assert!(retryable(SearchProvider::TraceMoe, "request failed: timed out"));
        assert!(!retryable(SearchProvider::GoogleLens, "request failed: timed out"));
        assert!(!retryable(SearchProvider::YandexImages, "upload failed: connection reset"));
        assert!(!retryable(SearchProvider::Pinterest, "HTTP 503"));
        assert!(!retryable(SearchProvider::TraceMoe, "invalid base64: invalid byte"));
    }

    #[test]
    fn policy_enforces_blocked_and_confirm_providers_across_aliases() {
        let blocked_opts = VisualSearchOptions {
            blocked_providers: vec!["google-lens".into()],
            confirmed: true,
            ..Default::default()
        };
        let err = check_provider_policy("lens", &blocked_opts).unwrap_err();
        assert!(err.contains("blocked"));

        let confirm_opts = VisualSearchOptions {
            confirm_providers: vec!["yandex".into()],
            confirmed: false,
            ..Default::default()
        };
        let err = check_provider_policy("yandeximages", &confirm_opts).unwrap_err();
        assert!(err.contains("confirmation"));

        let confirmed_opts = VisualSearchOptions {
            confirm_providers: vec!["yandex".into()],
            confirmed: true,
            ..Default::default()
        };
        assert!(check_provider_policy("yandeximages", &confirmed_opts).is_ok());
        assert_eq!(canonical_provider_id("self-hosted"), "selfhosted");
    }

    #[test]
    fn sharing_disclosure_reports_destination_data_and_intermediaries() {
        let yandex = get_sharing_disclosure("yandeximages".into()).unwrap();
        assert_eq!(yandex.destination_host, "yandex.com");
        assert!(!yandex.local_only);
        assert!(yandex.intermediaries.contains(&"litterbox.catbox.moe".to_string()));
        assert!(yandex.intermediaries.contains(&"0x0.st".to_string()));
        assert!(yandex.data_type.contains("JPEG"));

        let tracemoe = get_sharing_disclosure("tracemoe".into()).unwrap();
        assert_eq!(tracemoe.destination_host, "api.trace.moe");
        assert!(tracemoe.intermediaries.is_empty());

        let ocr = get_sharing_disclosure("ocr".into()).unwrap();
        assert!(ocr.local_only);
        assert!(ocr.intermediaries.is_empty());

        assert!(get_sharing_disclosure("nonexistent".into()).is_err());
    }

    #[test]
    fn visual_context_applies_to_compatible_providers() {
        assert!(supports_visual_context("googlelens"));
        assert!(supports_visual_context("yandeximages"));
        assert!(supports_visual_context("selfhosted"));
        assert!(!supports_visual_context("tracemoe"));

        let url = append_context_to_result_url(
            "googlelens",
            "https://lens.google.com/uploadbyurl?url=https%3A%2F%2F0x0.st%2Fa.jpg",
            Some("japanese porcelain vase"),
        );
        assert!(url.ends_with("&q=japanese%20porcelain%20vase"));

        let yandex = append_context_to_result_url(
            "yandeximages",
            "https://yandex.com/images/search?rpt=imageview&url=x",
            Some("vintage lamp"),
        );
        assert!(yandex.ends_with("&text=vintage%20lamp"));

        let tracemoe = append_context_to_result_url("tracemoe", "https://trace.moe/", Some("ignored"));
        assert_eq!(tracemoe, "https://trace.moe/");
    }

    #[test]
    fn self_hosted_response_parser_handles_json_and_plain_urls() {
        let v1 = parse_self_hosted_response(200, r#"{"resultUrl":"https://search.local/r/42"}"#).unwrap();
        assert_eq!(v1["url"], "https://search.local/r/42");

        let v2 = parse_self_hosted_response(
            200,
            r#"{"results":[{"url":"https://search.local/item/1","score":0.95}]}"#,
        )
        .unwrap();
        assert_eq!(v2["url"], "https://search.local/item/1");

        let v3 = parse_self_hosted_response(200, "https://search.local/direct").unwrap();
        assert_eq!(v3["url"], "https://search.local/direct");

        assert!(parse_self_hosted_response(502, "bad gateway").is_err());
        assert!(parse_self_hosted_response(200, r#"{"url":"file:///etc/passwd"}"#).is_err());
    }

    #[tokio::test]
    async fn self_hosted_posts_multipart_image_and_context_to_configured_url() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = stream.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf);
                if let Some(header_end) = text.find("\r\n\r\n") {
                    let headers = &text[..header_end];
                    let content_len = headers
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    if buf.len() >= header_end + 4 + content_len {
                        break;
                    }
                }
            }
            let req_text = String::from_utf8_lossy(&buf).to_string();
            let body = r#"{"url":"http://127.0.0.1/results/abc"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
            req_text
        });

        let fake_b64 = base64::engine::general_purpose::STANDARD.encode(b"\xff\xd8\xff\xe0jpeg");
        let opts = VisualSearchOptions {
            context_text: Some("mechanical keyboard".into()),
            self_hosted_url: Some(format!("http://{addr}/visual")),
            confirm_providers: vec!["selfhosted".into()],
            confirmed: true,
            ..Default::default()
        };
        let res = search_visual_with_options("selfhosted".into(), fake_b64.clone(), opts)
            .await
            .unwrap();
        assert_eq!(res["url"], "http://127.0.0.1/results/abc");

        let captured_req = server.join().unwrap();
        assert!(captured_req.starts_with("POST /visual HTTP/1.1"));
        assert!(captured_req.contains("name=\"image\""));
        assert!(captured_req.contains("name=\"context\""));
        assert!(captured_req.contains("mechanical keyboard"));

        assert!(search_self_hosted("ftp://invalid", &fake_b64, None)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn visual_search_with_context_avoids_opening_browser_twice() {
        assert!(!should_open_browser_in_provider("googlelens", Some("porcelain vase")));
        assert!(!should_open_browser_in_provider("yandeximages", Some("vintage lamp")));
        assert!(should_open_browser_in_provider("googlelens", Some("   ")));
        assert!(should_open_browser_in_provider("googlelens", None));
        assert!(should_open_browser_in_provider("pinterest", Some("ignored")));
        assert!(should_open_browser_in_provider("tracemoe", Some("ignored")));

        let opened_in_provider = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = opened_in_provider.clone();
        let res = search_visual_with_options_using(
            "googlelens".into(),
            "ZmFrZQ==".into(),
            VisualSearchOptions {
                context_text: Some("japanese porcelain".into()),
                ..Default::default()
            },
            move |_, _, open_browser| async move {
                flag.store(open_browser, std::sync::atomic::Ordering::SeqCst);
                Ok(serde_json::json!({
                    "url": "https://lens.google.com/uploadbyurl?url=https%3A%2F%2F0x0.st%2Fa.jpg"
                }))
            },
        )
        .await
        .unwrap();

        assert!(!opened_in_provider.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(res["contextText"], "japanese porcelain");
        assert_eq!(
            res["contextUrl"],
            "https://lens.google.com/uploadbyurl?url=https%3A%2F%2F0x0.st%2Fa.jpg&q=japanese%20porcelain"
        );

        let opened_no_ctx = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag2 = opened_no_ctx.clone();
        let res_no_ctx = search_visual_with_options_using(
            "yandeximages".into(),
            "ZmFrZQ==".into(),
            VisualSearchOptions::default(),
            move |_, _, open_browser| async move {
                flag2.store(open_browser, std::sync::atomic::Ordering::SeqCst);
                Ok(serde_json::json!({
                    "url": "https://yandex.com/images/search?rpt=imageview&url=x"
                }))
            },
        )
        .await
        .unwrap();

        assert!(opened_no_ctx.load(std::sync::atomic::Ordering::SeqCst));
        assert!(res_no_ctx.get("contextUrl").is_none());
    }
}
