use std::collections::HashSet;
use std::io::Cursor;

use base64::Engine;
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrContent {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum StructuredQrPreview {
    Url {
        url: String,
        domain: String,
    },
    Wifi {
        ssid: String,
        encryption: String,
        password: Option<String>,
        hidden: bool,
    },
    VCard {
        full_name: Option<String>,
        organization: Option<String>,
        phone: Option<String>,
        email: Option<String>,
        url: Option<String>,
    },
    CalendarEvent {
        summary: Option<String>,
        start: Option<String>,
        end: Option<String>,
        location: Option<String>,
        description: Option<String>,
    },
    PlainText {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedCode {
    pub text: String,
    pub format: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub preview: StructuredQrPreview,
}

fn decode_image_from_base64(png_base64: &str) -> Result<DynamicImage, String> {
    let trimmed = png_base64.trim();
    let payload = trimmed
        .split_once(";base64,")
        .map(|(_, b64)| b64)
        .unwrap_or(trimmed);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("base64 decode: {e}"))?;
    image::load_from_memory(&bytes).map_err(|e| format!("decode image: {e}"))
}

fn bounds_from_points(points: &[rxing::Point]) -> (f64, f64, f64, f64) {
    if points.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in points {
        let px = p.x as f64;
        let py = p.y as f64;
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    (min_x, min_y, (max_x - min_x).max(0.0), (max_y - min_y).max(0.0))
}

fn supported_formats() -> HashSet<rxing::BarcodeFormat> {
    HashSet::from([
        rxing::BarcodeFormat::QR_CODE,
        rxing::BarcodeFormat::EAN_13,
        rxing::BarcodeFormat::EAN_8,
        rxing::BarcodeFormat::UPC_A,
        rxing::BarcodeFormat::UPC_E,
        rxing::BarcodeFormat::CODE_128,
        rxing::BarcodeFormat::CODE_39,
        rxing::BarcodeFormat::ITF,
        rxing::BarcodeFormat::DATA_MATRIX,
        rxing::BarcodeFormat::AZTEC,
        rxing::BarcodeFormat::PDF_417,
    ])
}

fn to_detected_code(result: &rxing::RXingResult) -> DetectedCode {
    let text = result.getText().to_string();
    let format = format!("{:?}", result.getBarcodeFormat());
    let (x, y, width, height) = bounds_from_points(result.getPoints());
    let preview = parse_structured_qr(text.clone());
    DetectedCode {
        text,
        format,
        x,
        y,
        width,
        height,
        preview,
    }
}

fn push_detected_code(
    found: &mut Vec<DetectedCode>,
    seen: &mut HashSet<(String, String)>,
    r: &rxing::RXingResult,
) {
    let code = to_detected_code(r);
    let key = (code.format.clone(), code.text.clone());
    if seen.insert(key) {
        found.push(code);
    }
}

pub fn scan_all_codes_from_image(img: DynamicImage) -> Vec<DetectedCode> {
    use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader};
    use rxing::Reader as _;

    let mut hints = rxing::DecodeHints::default();
    hints.PossibleFormats = Some(supported_formats());
    hints.TryHarder = Some(true);

    let mut found: Vec<DetectedCode> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    let mut multi_reader =
        GenericMultipleBarcodeReader::new(rxing::MultiUseMultiFormatReader::default());
    let source = rxing::BufferedImageLuminanceSource::new(img.clone());
    let mut hybrid_bitmap = rxing::BinaryBitmap::new(rxing::common::HybridBinarizer::new(source));
    if let Ok(results) = multi_reader.decode_multiple_with_hints(&mut hybrid_bitmap, &hints) {
        for r in &results {
            push_detected_code(&mut found, &mut seen, r);
        }
    }

    if found.is_empty() {
        let mut single_reader = rxing::MultiFormatReader::default();
        let source = rxing::BufferedImageLuminanceSource::new(img.clone());
        let mut hybrid_bitmap =
            rxing::BinaryBitmap::new(rxing::common::HybridBinarizer::new(source));
        if let Ok(r) = single_reader.decode_with_hints(&mut hybrid_bitmap, &hints) {
            push_detected_code(&mut found, &mut seen, &r);
        }
    }

    if found.is_empty() {
        let mut single_reader = rxing::MultiFormatReader::default();
        let source = rxing::BufferedImageLuminanceSource::new(img);
        let mut global_bitmap =
            rxing::BinaryBitmap::new(rxing::common::GlobalHistogramBinarizer::new(source));
        if let Ok(r) = single_reader.decode_with_hints(&mut global_bitmap, &hints) {
            push_detected_code(&mut found, &mut seen, &r);
        }
    }

    found
}

pub fn scan_all_codes_sync(png_base64: &str) -> Result<Vec<DetectedCode>, String> {
    let img = decode_image_from_base64(png_base64)?;
    Ok(scan_all_codes_from_image(img))
}

#[tauri::command]
pub async fn scan_qr(png_base64: String) -> Result<Option<QrContent>, String> {
    let img = decode_image_from_base64(&png_base64)?;
    let source = rxing::BufferedImageLuminanceSource::new(img);
    let binarizer = rxing::common::HybridBinarizer::new(source);
    let mut bitmap = rxing::BinaryBitmap::new(binarizer);
    let mut reader = rxing::qrcode::QRCodeReader::new();
    use rxing::Reader as _;
    match reader.decode(&mut bitmap) {
        Ok(result) => {
            let text = result.getText().to_string();
            eprintln!("zeroflow: scan_qr found {text}");
            let (x, y, width, height) = bounds_from_points(result.getPoints());
            Ok(Some(QrContent {
                text,
                x,
                y,
                width,
                height,
            }))
        }
        Err(e) => {
            eprintln!("zeroflow: scan_qr no code: {e:?}");
            Ok(None)
        }
    }
}

#[tauri::command]
pub async fn scan_all_codes(png_base64: String) -> Result<Vec<DetectedCode>, String> {
    scan_all_codes_sync(&png_base64)
}

#[tauri::command]
pub fn generate_qr_png(text: String, size_px: u32) -> Result<String, String> {
    if text.is_empty() {
        return Err("QR content cannot be empty".into());
    }
    if size_px == 0 {
        return Err("size_px must be greater than 0".into());
    }
    let clamped = size_px.min(2048) as i32;
    use rxing::Writer as _;
    let matrix = rxing::MultiFormatWriter::default()
        .encode(&text, &rxing::BarcodeFormat::QR_CODE, clamped, clamped)
        .map_err(|e| format!("qr encode: {e:?}"))?;

    let w = matrix.getWidth();
    let h = matrix.getHeight();
    let mut gray = GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let v = if matrix.get(x, y) { 0 } else { 255 };
            gray.put_pixel(x, y, Luma([v]));
        }
    }

    let mut png_bytes = Vec::new();
    DynamicImage::ImageLuma8(gray)
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| format!("png encode: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(png_bytes))
}

fn unescape_wifi_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn split_wifi_fields(body: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in body.chars() {
        if escaped {
            cur.push('\\');
            cur.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == ';' {
            fields.push(cur);
            cur = String::new();
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        fields.push(cur);
    }
    fields
}

fn parse_wifi(raw: &str) -> Option<StructuredQrPreview> {
    let rest = raw.strip_prefix("WIFI:").or_else(|| raw.strip_prefix("wifi:"))?;
    let mut ssid = String::new();
    let mut encryption = String::from("nopass");
    let mut password: Option<String> = None;
    let mut hidden = false;

    for field in split_wifi_fields(rest) {
        if let Some((key, val)) = field.split_once(':') {
            let val = unescape_wifi_value(val);
            match key.to_ascii_uppercase().as_str() {
                "S" => ssid = val,
                "T" => {
                    if !val.is_empty() {
                        encryption = val;
                    }
                }
                "P" => {
                    if !val.is_empty() {
                        password = Some(val);
                    }
                }
                "H" => {
                    hidden = val.eq_ignore_ascii_case("true") || val == "1";
                }
                _ => {}
            }
        }
    }

    Some(StructuredQrPreview::Wifi {
        ssid,
        encryption,
        password,
        hidden,
    })
}

fn unfold_ical_lines(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalized.lines() {
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn unescape_text_value(raw: &str) -> String {
    raw.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn parse_vcard(raw: &str) -> Option<StructuredQrPreview> {
    let lines = unfold_ical_lines(raw);
    let has_begin = lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCARD"));
    if !has_begin {
        return None;
    }

    let mut full_name: Option<String> = None;
    let mut n_fallback: Option<String> = None;
    let mut organization: Option<String> = None;
    let mut phone: Option<String> = None;
    let mut email: Option<String> = None;
    let mut url: Option<String> = None;

    for line in lines {
        let Some((key_part, val_raw)) = line.split_once(':') else {
            continue;
        };
        let key = key_part
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        let val = unescape_text_value(val_raw.trim());
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "FN" if full_name.is_none() => full_name = Some(val),
            "N" if n_fallback.is_none() => {
                let parts: Vec<&str> = val
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.len() >= 2 {
                    n_fallback = Some(format!("{} {}", parts[1], parts[0]));
                } else if !parts.is_empty() {
                    n_fallback = Some(parts.join(" "));
                }
            }
            "ORG" if organization.is_none() => {
                organization = Some(val.trim_end_matches(';').to_string())
            }
            "TEL" if phone.is_none() => phone = Some(val),
            "EMAIL" if email.is_none() => email = Some(val),
            "URL" if url.is_none() => url = Some(val),
            _ => {}
        }
    }

    Some(StructuredQrPreview::VCard {
        full_name: full_name.or(n_fallback),
        organization,
        phone,
        email,
        url,
    })
}

fn parse_vevent(raw: &str) -> Option<StructuredQrPreview> {
    let lines = unfold_ical_lines(raw);
    let has_begin = lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VEVENT"));
    if !has_begin {
        return None;
    }

    let mut in_event = false;
    let mut summary: Option<String> = None;
    let mut start: Option<String> = None;
    let mut end: Option<String> = None;
    let mut location: Option<String> = None;
    let mut description: Option<String> = None;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            break;
        }
        if !in_event {
            continue;
        }
        let Some((key_part, val_raw)) = line.split_once(':') else {
            continue;
        };
        let key = key_part
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        let val = unescape_text_value(val_raw.trim());
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "SUMMARY" if summary.is_none() => summary = Some(val),
            "DTSTART" if start.is_none() => start = Some(val),
            "DTEND" if end.is_none() => end = Some(val),
            "LOCATION" if location.is_none() => location = Some(val),
            "DESCRIPTION" if description.is_none() => description = Some(val),
            _ => {}
        }
    }

    Some(StructuredQrPreview::CalendarEvent {
        summary,
        start,
        end,
        location,
        description,
    })
}

fn extract_url_domain(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let after_scheme = if lower.starts_with("https://") {
        &raw[8..]
    } else if lower.starts_with("http://") {
        &raw[7..]
    } else {
        return None;
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map(|(h, _)| format!("{h}]"))
            .unwrap_or_else(|| host_port.to_string())
    } else {
        host_port
            .split_once(':')
            .map(|(h, _)| h)
            .unwrap_or(host_port)
            .to_string()
    };
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

#[tauri::command]
pub fn parse_structured_qr(raw: String) -> StructuredQrPreview {
    let trimmed = raw.trim();
    if let Some(wifi) = parse_wifi(trimmed) {
        return wifi;
    }
    if let Some(vcard) = parse_vcard(trimmed) {
        return vcard;
    }
    if let Some(vevent) = parse_vevent(trimmed) {
        return vevent;
    }
    if let Some(domain) = extract_url_domain(trimmed) {
        return StructuredQrPreview::Url {
            url: trimmed.to_string(),
            domain,
        };
    }
    StructuredQrPreview::PlainText {
        text: raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, RgbImage};
    use rxing::Writer as _;

    fn render_barcode_png(contents: &str, format: rxing::BarcodeFormat, w: i32, h: i32) -> String {
        let matrix = rxing::MultiFormatWriter::default()
            .encode(contents, &format, w, h)
            .expect("barcode encode");
        let mw = matrix.getWidth();
        let mh = matrix.getHeight();
        let mut img: RgbImage = ImageBuffer::from_pixel(mw + 24, mh + 24, Rgb([255, 255, 255]));
        for y in 0..mh {
            for x in 0..mw {
                if matrix.get(x, y) {
                    img.put_pixel(x + 12, y + 12, Rgb([0, 0, 0]));
                }
            }
        }
        let mut buf = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(buf)
    }

    #[test]
    fn generate_qr_png_round_trips_through_scan_all_codes() {
        let b64 = generate_qr_png("https://zeroflow.example.org/docs?v=1".into(), 240).unwrap();
        let codes = scan_all_codes_sync(&b64).unwrap();
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].format, "QR_CODE");
        assert_eq!(codes[0].text, "https://zeroflow.example.org/docs?v=1");
        assert_eq!(
            codes[0].preview,
            StructuredQrPreview::Url {
                url: "https://zeroflow.example.org/docs?v=1".into(),
                domain: "zeroflow.example.org".into(),
            }
        );
    }

    #[test]
    fn generate_qr_png_rejects_invalid_inputs() {
        assert!(generate_qr_png(String::new(), 128).is_err());
        assert!(generate_qr_png("hello".into(), 0).is_err());
    }

    #[test]
    fn scan_all_codes_detects_multiple_codes_in_one_frame() {
        let qr1_b64 = generate_qr_png("FIRST-CODE".into(), 180).unwrap();
        let qr2_b64 = generate_qr_png("SECOND-CODE".into(), 180).unwrap();
        let img1 = decode_image_from_base64(&qr1_b64).unwrap().to_rgb8();
        let img2 = decode_image_from_base64(&qr2_b64).unwrap().to_rgb8();

        let mut canvas: RgbImage = ImageBuffer::from_pixel(440, 220, Rgb([255, 255, 255]));
        image::imageops::overlay(&mut canvas, &img1, 16, 20);
        image::imageops::overlay(&mut canvas, &img2, 236, 20);

        let mut buf = Vec::new();
        DynamicImage::ImageRgb8(canvas)
            .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .unwrap();
        let combined_b64 = base64::engine::general_purpose::STANDARD.encode(buf);

        let codes = scan_all_codes_sync(&combined_b64).unwrap();
        let texts: HashSet<String> = codes.into_iter().map(|c| c.text).collect();
        assert!(texts.contains("FIRST-CODE"));
        assert!(texts.contains("SECOND-CODE"));
    }

    #[test]
    fn scan_all_codes_reads_linear_barcodes_ean13_ean8_upca_upce_code128() {
        let cases = [
            (rxing::BarcodeFormat::EAN_13, "4006381333931", "EAN_13"),
            (rxing::BarcodeFormat::EAN_8, "96385074", "EAN_8"),
            (rxing::BarcodeFormat::UPC_A, "036000291452", "UPC_A"),
            (rxing::BarcodeFormat::UPC_E, "01234565", "UPC_E"),
            (rxing::BarcodeFormat::CODE_128, "ZEROFLOW-128", "CODE_128"),
        ];
        for (fmt, payload, expected_fmt) in cases {
            let b64 = render_barcode_png(payload, fmt, 320, 120);
            let codes = scan_all_codes_sync(&b64).unwrap();
            assert!(
                codes
                    .iter()
                    .any(|c| c.format == expected_fmt && c.text == payload),
                "expected {expected_fmt} ({payload}), got {codes:?}"
            );
        }
    }

    #[test]
    fn scan_all_codes_returns_empty_vec_when_no_codes_present() {
        let blank: RgbImage = ImageBuffer::from_pixel(120, 120, Rgb([255, 255, 255]));
        let mut buf = Vec::new();
        DynamicImage::ImageRgb8(blank)
            .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(buf);
        let codes = scan_all_codes_sync(&b64).unwrap();
        assert!(codes.is_empty());
    }

    #[test]
    fn parse_structured_qr_parses_url_wifi_vcard_vevent_and_plain() {
        assert_eq!(
            parse_structured_qr("https://sub.example.com:8443/a/b?x=1".into()),
            StructuredQrPreview::Url {
                url: "https://sub.example.com:8443/a/b?x=1".into(),
                domain: "sub.example.com".into(),
            }
        );

        assert_eq!(
            parse_structured_qr("WIFI:T:WPA;S:My\\;Net;P:s3cr\\:et;H:true;;".into()),
            StructuredQrPreview::Wifi {
                ssid: "My;Net".into(),
                encryption: "WPA".into(),
                password: Some("s3cr:et".into()),
                hidden: true,
            }
        );

        let vcard = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ada Lovelace\r\nORG:Analytical Engine\r\nTEL;TYPE=CELL:+15551234\r\nEMAIL:ada@example.org\r\nURL:https://ada.example.org\r\nEND:VCARD";
        assert_eq!(
            parse_structured_qr(vcard.into()),
            StructuredQrPreview::VCard {
                full_name: Some("Ada Lovelace".into()),
                organization: Some("Analytical Engine".into()),
                phone: Some("+15551234".into()),
                email: Some("ada@example.org".into()),
                url: Some("https://ada.example.org".into()),
            }
        );

        let vevent = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Team Sync\\, Q4\nDTSTART;TZID=UTC:20261220T140000Z\nDTEND:20261220T150000Z\nLOCATION:Room 2B\nDESCRIPTION:Line1\\nLine2\nEND:VEVENT\nEND:VCALENDAR";
        assert_eq!(
            parse_structured_qr(vevent.into()),
            StructuredQrPreview::CalendarEvent {
                summary: Some("Team Sync, Q4".into()),
                start: Some("20261220T140000Z".into()),
                end: Some("20261220T150000Z".into()),
                location: Some("Room 2B".into()),
                description: Some("Line1\nLine2".into()),
            }
        );

        assert_eq!(
            parse_structured_qr("just plain text".into()),
            StructuredQrPreview::PlainText {
                text: "just plain text".into(),
            }
        );
    }
}
