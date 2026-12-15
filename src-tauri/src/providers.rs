// Visual search providers: trace.moe, Yandex, Pinterest, Google Lens.
// Ports of reference/CTS/Search/*Provider.cs.
pub async fn search_tracemoe_inner(jpeg_base64: String) -> Result<serde_json::Value, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("base64 decode: {e}"))?;

    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("image.jpg")
        .mime_str("image/jpeg")
        .map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new().part("image", part);

    let resp = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("trace.moe client: {e}"))?
        .post("https://api.trace.moe/search")
        .header("trace.moe-api-key", std::env::var("TRACE_MOE_API_KEY").unwrap_or_default())
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("trace.moe request: {e}"))?;

    let status = resp.status();
    let raw = resp
        .text()
        .await
        .map_err(|e| format!("trace.moe read body: {e}"))?;
    eprintln!("zeroflow: trace.moe HTTP {status}, body[:400] {}", &raw[..raw.len().min(400)]);
    let value: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("trace.moe response not JSON: {e}"))?;
    eprintln!("zeroflow: trace.moe HTTP {status}");
    // Best match summary for debugging until the result UI exists.
    if let Some(docs) = value.get("result").and_then(|r| r.as_array()) {
        if let Some(best) = docs.first() {
            let sim = best.get("similarity").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let name = best
                .get("filename")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let anilist = best
                .get("anilist")
                .and_then(|a| a.as_u64())
                .map(|i| i.to_string())
                .unwrap_or_default();
            eprintln!("zeroflow: best match {name} ({:.0}%) anilist {anilist}", sim * 100.0);
        } else {
            eprintln!("zeroflow: trace.moe no match");
        }
    } else {
        eprintln!("zeroflow: trace.moe unexpected body: {value}");
    }
    if !status.is_success() {
        return Err(format!("trace.moe HTTP {status}"));
    }
    Ok(value)
}

/// Yandex Images - requires session cookies + upload flow. Port of YandexImagesProvider.cs.
pub(crate) async fn search_yandex(
    jpeg_base64: String,
    open_browser: bool,
) -> Result<serde_json::Value, String> {
    use base64::Engine;
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("invalid base64: {e}"))?;
    let url = upload_to_host(&jpeg).await?;
    let search = format!(
        "https://yandex.com/images/search?rpt=imageview&url={}",
        urlencoding::encode(&url)
    );
    if open_browser {
        let _ = crate::hotkey::open_url(search.clone());
    }
    Ok(serde_json::json!({ "url": search }))
}

/// Pinterest - HTTP flow. Port of PinterestProvider.cs.
pub(crate) async fn search_pinterest(
    jpeg_base64: String,
    open_browser: bool,
) -> Result<serde_json::Value, String> {
    use base64::Engine;
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("invalid base64: {e}"))?;
    let url = upload_to_host(&jpeg).await?;
    let search = format!(
        "https://www.pinterest.com/visual-search/?image_url={}",
        urlencoding::encode(&url)
    );
    if open_browser {
        let _ = crate::hotkey::open_url(search.clone());
    }
    Ok(serde_json::json!({ "url": search }))
}

/// Uploads bytes to a temporary anonymous image host and returns the public URL.
/// Primary: litterbox.catbox.moe (1h expiry); fallback: 0x0.st.
async fn upload_to_host(jpeg: &[u8]) -> Result<String, String> {
    match upload_to_litterbox(jpeg).await {
        Ok(url) => Ok(url),
        Err(lb_err) => {
            eprintln!("zcry: litterbox upload failed ({lb_err}), falling back to 0x0.st");
            upload_to_0x0(jpeg)
                .await
                .map_err(|ox_err| format!("litterbox: {lb_err}; 0x0.st: {ox_err}"))
        }
    }
}

async fn upload_to_litterbox(jpeg: &[u8]) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("upload client: {e}"))?;
    let part = reqwest::multipart::Part::bytes(jpeg.to_vec())
        .mime_str("image/jpeg")
        .map_err(|e| format!("mime: {e}"))?
        .file_name("zcry.jpg");
    let form = reqwest::multipart::Form::new()
        .text("reqtype", "fileupload")
        .text("time", "1h")
        .part("fileToUpload", part);
    let resp = client
        .post("https://litterbox.catbox.moe/resources/internals/api.php")
        .header("User-Agent", "Zcry/0.1.1 (https://github.com/ens-Emilio/Zcry)")
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("request: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let url = resp.text().await.map_err(|e| format!("read: {e}"))?;
    let url = url.trim().to_string();
    if !url.starts_with("https://") {
        return Err(format!("unexpected body: {}", &url[..url.len().min(100)]));
    }
    Ok(url)
}

async fn upload_to_0x0(jpeg: &[u8]) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("upload client: {e}"))?;
    let part = reqwest::multipart::Part::bytes(jpeg.to_vec())
        .mime_str("image/jpeg")
        .map_err(|e| format!("mime: {e}"))?
        .file_name("upload.jpg");
    let form = reqwest::multipart::Form::new().part("file", part);
    let resp = client
        .post("https://0x0.st")
        .header("User-Agent", "Zcry/0.1.1 (https://github.com/ens-Emilio/Zcry)")
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("request: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let url = resp.text().await.map_err(|e| format!("read: {e}"))?;
    let url = url.trim().to_string();
    if !url.starts_with("https://") {
        return Err(format!("unexpected body: {}", &url[..url.len().min(100)]));
    }
    Ok(url)
}

/// Google Lens - opens via uploadbyurl so the user's browser handles Lens with its own session,
/// falling back to direct v3/upload if temporary hosting fails.
pub(crate) async fn open_lens(
    jpeg_base64: String,
    open_browser: bool,
) -> Result<serde_json::Value, String> {
    use base64::Engine;
    eprintln!("zeroflow: open_lens invoked, {} b64 chars", jpeg_base64.len());
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(jpeg_base64.trim())
        .map_err(|e| format!("invalid base64: {e}"))?;

    if let Ok(image_url) = upload_to_host(&jpeg).await {
        let lens_url = format!(
            "https://lens.google.com/uploadbyurl?url={}",
            urlencoding::encode(&image_url)
        );
        eprintln!("zeroflow: lens uploadbyurl -> {lens_url}");
        if open_browser {
            let _ = crate::hotkey::open_url(lens_url.clone());
        }
        return Ok(serde_json::json!({ "url": lens_url }));
    }

    let client = build_lens_client(reqwest::redirect::Policy::none())?;
    let warmup_cookies = fetch_lens_warmup_cookies(&client).await;

    // Fallback: direct v3/upload.
    let resp = post_lens_upload(&client, &warmup_cookies, jpeg).await?;

    eprintln!("zeroflow: lens upload status {}", resp.status());

    // Lens answers with a redirect to the results page.
    if let Some(url) = extract_redirect_url(&resp) {
        eprintln!("zeroflow: lens results url: {}", url);
        if open_browser {
            let _ = crate::hotkey::open_url(url.clone());
        }
        return Ok(serde_json::json!({ "url": url }));
    }

    let body_text = match resp.text().await {
        Ok(t) => t,
        Err(e) => return Err(format!("failed to read response: {e}")),
    };
    eprintln!("zeroflow: lens body[:300]: {}", &body_text[..body_text.len().min(300)]);

    use scraper::{Html, Selector};
    let document = Html::parse_document(&body_text);
    let link_sel = Selector::parse("a[href]").map_err(|e| format!("bad selector: {e}"))?;
    for link in document.select(&link_sel) {
        if let Some(href) = link.value().attr("href") {
            if href.starts_with("https://lens.google.com/search")
                || href.contains("udm=26")
                || href.contains("tbm=isch")
            {
                if open_browser {
                    let _ = crate::hotkey::open_url(href.to_string());
                }
                return Ok(serde_json::json!({ "url": href }));
            }
        }
    }

    Err("Google Lens did not return a results page".into())
}

const LENS_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";

pub(crate) fn jpeg_quality_for_dimensions(width: u32, height: u32) -> u8 {
    let pixels = (width as u64) * (height as u64);
    if pixels >= 6_000_000 { 80 } else { 90 }
}

pub(crate) fn encode_jpeg_for_lens(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let quality = jpeg_quality_for_dimensions(img.width(), img.height());
    let rgb = img.to_rgb8();
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("encode jpeg: {e}"))?;
    Ok(out)
}

fn build_lens_client(redirect: reqwest::redirect::Policy) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(LENS_USER_AGENT)
        .timeout(std::time::Duration::from_secs(10))
        .redirect(redirect)
        .build()
        .map_err(|e| format!("client build: {e}"))
}

async fn fetch_lens_warmup_cookies(client: &reqwest::Client) -> String {
    match client.get("https://lens.google.com/").send().await {
        Ok(r) => r
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(|s| s.split(';').next().unwrap_or("").to_string())
            .collect::<Vec<_>>()
            .join("; "),
        Err(_) => String::new(),
    }
}

async fn post_lens_upload(
    client: &reqwest::Client,
    warmup_cookies: &str,
    jpeg: Vec<u8>,
) -> Result<reqwest::Response, String> {
    let form = reqwest::multipart::Form::new().part(
        "encoded_image",
        reqwest::multipart::Part::bytes(jpeg)
            .mime_str("image/jpeg")
            .map_err(|e| format!("mime: {e}"))?
            .file_name("upload.jpg"),
    );

    client
        .post("https://lens.google.com/v3/upload")
        .header("Cookie", warmup_cookies)
        .header("Origin", "https://lens.google.com")
        .header("Referer", "https://lens.google.com/")
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Lens request failed: {e}"))
}

fn extract_redirect_url(resp: &reqwest::Response) -> Option<String> {
    let loc = resp.headers().get("location")?.to_str().ok()?;
    if loc.starts_with('/') {
        Some(format!("https://lens.google.com{loc}"))
    } else {
        Some(loc.to_string())
    }
}

pub(crate) async fn lens_ocr(
    image_bytes: &[u8],
    lang_tag: &str,
) -> Result<crate::ocr::OcrDocument, String> {
    let img = image::load_from_memory(image_bytes)
        .map_err(|e| format!("decode image for Lens OCR: {e}"))?;
    let (img_w, img_h) = (img.width() as f64, img.height() as f64);
    let jpeg = encode_jpeg_for_lens(&img)?;

    let client = build_lens_client(reqwest::redirect::Policy::none())?;
    let warmup_cookies = fetch_lens_warmup_cookies(&client).await;
    let resp = post_lens_upload(&client, &warmup_cookies, jpeg).await?;

    let html = if let Some(url) = extract_redirect_url(&resp) {
        let follow = client
            .get(&url)
            .header("Cookie", &warmup_cookies)
            .header("Referer", "https://lens.google.com/")
            .send()
            .await
            .map_err(|e| format!("Lens results fetch failed: {e}"))?;
        if !follow.status().is_success() {
            return Err(format!("Lens results returned {}", follow.status()));
        }
        follow
            .text()
            .await
            .map_err(|e| format!("Lens results read failed: {e}"))?
    } else if resp.status().is_success() {
        resp.text()
            .await
            .map_err(|e| format!("Lens response read failed: {e}"))?
    } else {
        return Err(format!("Lens upload returned {}", resp.status()));
    };

    let words = parse_lens_ocr_response(&html, img_w, img_h);
    let language_tag = if lang_tag.trim().is_empty() {
        "lens".to_string()
    } else {
        lang_tag.trim().to_string()
    };
    Ok(crate::ocr::OcrDocument { words, language_tag })
}

pub(crate) fn parse_lens_ocr_response(
    html: &str,
    img_w: f64,
    img_h: f64,
) -> Vec<crate::ocr::OcrWord> {
    let mut words = Vec::new();
    for data in extract_af_init_data_values(html) {
        collect_lens_words(&data, img_w, img_h, &mut words);
    }
    words
}

fn extract_af_init_data_values(html: &str) -> Vec<serde_json::Value> {
    let mut values = Vec::new();
    let mut search_from = 0;
    while let Some(rel) = html[search_from..].find("AF_initDataCallback(") {
        let start = search_from + rel;
        let rest = &html[start..];
        let Some(data_rel) = rest.find("data:") else {
            search_from = start + "AF_initDataCallback(".len();
            continue;
        };
        let after_data = rest[data_rel + 5..].trim_start();
        if let Some(json_str) = extract_balanced_json_array(after_data) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
                values.push(val);
            }
        }
        search_from = start + "AF_initDataCallback(".len();
    }
    values
}

fn extract_balanced_json_array(input: &str) -> Option<&str> {
    if !input.starts_with('[') {
        return None;
    }
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in input.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '[' => depth += 1,
            ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&input[..=idx]);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_lens_words(
    value: &serde_json::Value,
    img_w: f64,
    img_h: f64,
    out: &mut Vec<crate::ocr::OcrWord>,
) {
    let Some(arr) = value.as_array() else {
        return;
    };
    if arr.len() >= 2 {
        if let (Some(text), Some(bbox)) = (arr[0].as_str(), arr[1].as_array()) {
            let trimmed = text.trim();
            if !trimmed.is_empty()
                && !trimmed.starts_with("http://")
                && !trimmed.starts_with("https://")
                && bbox.len() == 4
            {
                if let (Some(cx), Some(cy), Some(w), Some(h)) = (
                    bbox[0].as_f64(),
                    bbox[1].as_f64(),
                    bbox[2].as_f64(),
                    bbox[3].as_f64(),
                ) {
                    if (0.0..=1.0).contains(&cx)
                        && (0.0..=1.0).contains(&cy)
                        && w > 0.0
                        && w <= 1.0
                        && h > 0.0
                        && h <= 1.0
                    {
                        let px_w = (w * img_w).max(1.0);
                        let px_h = (h * img_h).max(1.0);
                        let px_x = ((cx - w * 0.5) * img_w).clamp(0.0, img_w);
                        let px_y = ((cy - h * 0.5) * img_h).clamp(0.0, img_h);
                        out.push(crate::ocr::OcrWord {
                            text: trimmed.to_string(),
                            x: px_x,
                            y: px_y,
                            width: px_w,
                            height: px_h,
                            confidence: 100.0,
                        });
                        return;
                    }
                }
            }
        }
    }
    for item in arr {
        collect_lens_words(item, img_w, img_h, out);
    }
}

#[cfg(test)]
mod tests {
    use super::{encode_jpeg_for_lens, jpeg_quality_for_dimensions, parse_lens_ocr_response};

    #[test]
    fn jpeg_quality_matches_6mp_threshold() {
        assert_eq!(jpeg_quality_for_dimensions(1920, 1080), 90);
        assert_eq!(jpeg_quality_for_dimensions(2999, 2000), 90);
        assert_eq!(jpeg_quality_for_dimensions(3000, 2000), 80);
        assert_eq!(jpeg_quality_for_dimensions(3840, 2160), 80);
    }

    #[test]
    fn encode_jpeg_for_lens_produces_valid_jpeg() {
        let img = image::DynamicImage::new_rgb8(32, 32);
        let bytes = encode_jpeg_for_lens(&img).expect("jpeg encode");
        assert!(bytes.starts_with(&[0xFF, 0xD8]));
    }

    #[test]
    fn parse_lens_ocr_response_extracts_words_and_boxes() {
        let html = r#"<script>AF_initDataCallback({key: 'ds:1', hash: '1', data:[[["Hello",[0.5,0.25,0.2,0.1]],["world",[0.5,0.75,0.2,0.1]]]]});</script>"#;
        let words = parse_lens_ocr_response(html, 1000.0, 500.0);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello");
        assert!((words[0].x - 400.0).abs() < 1e-6);
        assert!((words[0].y - 100.0).abs() < 1e-6);
        assert!((words[0].width - 200.0).abs() < 1e-6);
        assert!((words[0].height - 50.0).abs() < 1e-6);
        assert_eq!(words[1].text, "world");
    }

    #[test]
    fn parse_lens_ocr_response_returns_empty_on_unrecognized_html() {
        let words = parse_lens_ocr_response("<html><body>consent</body></html>", 800.0, 600.0);
        assert!(words.is_empty());
    }
}
