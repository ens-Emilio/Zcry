use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Write};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfTextItem {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfPageInput {
    pub image_base64: String,
    #[serde(default)]
    pub words: Vec<PdfTextItem>,
}

struct PdfBuilder {
    objects: Vec<Vec<u8>>,
}

impl PdfBuilder {
    fn new() -> Self {
        Self {
            objects: Vec::new(),
        }
    }

    fn alloc_obj(&mut self, body: Vec<u8>) -> usize {
        self.objects.push(body);
        self.objects.len()
    }

    fn reserve_obj(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }

    fn set_obj(&mut self, id: usize, body: Vec<u8>) {
        self.objects[id - 1] = body;
    }

    fn build(self, catalog_id: usize) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

        let mut offsets = Vec::with_capacity(self.objects.len());
        for (idx, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            let id = idx + 1;
            let _ = write!(out, "{id} 0 obj\n");
            out.extend_from_slice(body);
            if !body.ends_with(b"\n") {
                out.push(b'\n');
            }
            out.extend_from_slice(b"endobj\n");
        }

        let xref_offset = out.len();
        let total_objs = self.objects.len() + 1;
        let _ = write!(out, "xref\n0 {total_objs}\n");
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            let _ = write!(out, "{offset:010} 00000 n \n");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {total_objs} /Root {catalog_id} 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        );
        out
    }
}

fn parse_jpeg_info(jpeg_bytes: &[u8]) -> Result<(u32, u32, &'static str), String> {
    if jpeg_bytes.len() < 4 || jpeg_bytes[0] != 0xFF || jpeg_bytes[1] != 0xD8 {
        return Err("invalid JPEG bytes: missing SOI marker".to_string());
    }
    let reader = ImageReader::with_format(Cursor::new(jpeg_bytes), ImageFormat::Jpeg);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("invalid JPEG dimensions: {e}"))?;
    if w == 0 || h == 0 {
        return Err("JPEG dimensions must be positive".to_string());
    }

    // Inspect SOF marker for component count (1 = grayscale, 3 = RGB/YCbCr, 4 = CMYK).
    let mut color_space = "/DeviceRGB";
    let mut i = 2usize;
    while i + 3 < jpeg_bytes.len() {
        if jpeg_bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = jpeg_bytes[i + 1];
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x00 || (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        if i + 4 >= jpeg_bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([jpeg_bytes[i + 2], jpeg_bytes[i + 3]]) as usize;
        if seg_len < 2 || i + 2 + seg_len > jpeg_bytes.len() {
            break;
        }
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
            && seg_len >= 8
        {
            let components = jpeg_bytes[i + 9];
            color_space = match components {
                1 => "/DeviceGray",
                4 => "/DeviceCMYK",
                _ => "/DeviceRGB",
            };
            break;
        }
        i += 2 + seg_len;
    }

    Ok((w, h, color_space))
}

fn resolve_page_size(page_size: &str, img_w: u32, img_h: u32, margin_pt: f64) -> Result<(f64, f64), String> {
    let norm = page_size.trim().to_ascii_lowercase();
    let m = margin_pt.max(0.0);
    match norm.as_str() {
        "" | "fit" | "auto" => Ok((img_w as f64 + 2.0 * m, img_h as f64 + 2.0 * m)),
        "a4" => Ok((595.28, 841.89)),
        "a4-landscape" => Ok((841.89, 595.28)),
        "letter" => Ok((612.0, 792.0)),
        "letter-landscape" => Ok((792.0, 612.0)),
        other => {
            if let Some((w_str, h_str)) = other.split_once('x') {
                let pw = w_str
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("invalid page size: {page_size}"))?;
                let ph = h_str
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("invalid page size: {page_size}"))?;
                if pw > 0.0 && ph > 0.0 {
                    return Ok((pw, ph));
                }
            }
            Err(format!("unsupported page size: {page_size}"))
        }
    }
}

fn fit_rect_in_page(
    img_w: u32,
    img_h: u32,
    page_w: f64,
    page_h: f64,
    margin_pt: f64,
) -> (f64, f64, f64, f64) {
    let m = margin_pt.max(0.0);
    let avail_w = (page_w - 2.0 * m).max(1.0);
    let avail_h = (page_h - 2.0 * m).max(1.0);
    let scale = (avail_w / img_w as f64).min(avail_h / img_h as f64);
    let draw_w = img_w as f64 * scale;
    let draw_h = img_h as f64 * scale;
    let draw_x = (page_w - draw_w) * 0.5;
    let draw_y = (page_h - draw_h) * 0.5;
    (draw_x, draw_y, draw_w, draw_h)
}

fn escape_pdf_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\r' | '\n' => out.push(' '),
            c if (0x20..=0x7E).contains(&(c as u32)) => out.push(c),
            c if (0xA0..=0xFF).contains(&(c as u32)) => {
                let code = c as u32;
                out.push_str(&format!("\\{code:03o}"));
            }
            _ => out.push('?'),
        }
    }
    out
}

fn make_image_object(jpeg_bytes: &[u8], w: u32, h: u32, color_space: &str) -> Vec<u8> {
    let mut obj = format!(
        "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {color_space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpeg_bytes.len()
    )
    .into_bytes();
    obj.extend_from_slice(jpeg_bytes);
    obj.extend_from_slice(b"\nendstream");
    obj
}

fn make_stream_object(stream: &[u8]) -> Vec<u8> {
    let mut obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
    obj.extend_from_slice(stream);
    obj.extend_from_slice(b"\nendstream");
    obj
}

fn build_image_page_stream(
    img_w: u32,
    img_h: u32,
    draw_x: f64,
    draw_y: f64,
    draw_w: f64,
    draw_h: f64,
    words: &[PdfTextItem],
) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "q\n{draw_w:.3} 0 0 {draw_h:.3} {draw_x:.3} {draw_y:.3} cm\n/Im1 Do\nQ"
    );

    if !words.is_empty() {
        let sx = draw_w / img_w as f64;
        let sy = draw_h / img_h as f64;
        for item in words {
            if item.text.trim().is_empty() {
                continue;
            }
            let font_size = (item.height * sy).max(4.0);
            let pdf_x = draw_x + item.x * sx;
            let pdf_y = draw_y + draw_h - (item.y + item.height) * sy;
            let escaped = escape_pdf_text(&item.text);
            let _ = writeln!(
                s,
                "BT\n/F1 {font_size:.2} Tf\n3 Tr\n1 0 0 1 {pdf_x:.2} {pdf_y:.2} Tm\n({escaped}) Tj\nET"
            );
        }
    }

    s.into_bytes()
}

fn wrap_text_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn decode_image_to_jpeg_bytes(image_base64: &str) -> Result<Vec<u8>, String> {
    let trimmed = image_base64.trim();
    let payload = trimmed
        .split_once(",")
        .filter(|(prefix, _)| prefix.starts_with("data:") && prefix.contains(";base64"))
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let raw = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("base64 decode: {e}"))?;

    if raw.len() >= 2 && raw[0] == 0xFF && raw[1] == 0xD8 {
        return Ok(raw);
    }

    let img = image::load_from_memory(&raw).map_err(|e| format!("decode image: {e}"))?;
    let rgb = img.to_rgb8();
    let mut jpeg = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, 92);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("encode jpeg for pdf: {e}"))?;
    Ok(jpeg)
}

/// 018: Exports a single JPEG image into a PDF 1.4 document with configurable page size and margin.
pub fn export_image_pdf(
    jpeg_bytes: &[u8],
    page_size: &str,
    margin_pt: f64,
) -> Result<Vec<u8>, String> {
    let (img_w, img_h, color_space) = parse_jpeg_info(jpeg_bytes)?;
    let (page_w, page_h) = resolve_page_size(page_size, img_w, img_h, margin_pt)?;
    let (draw_x, draw_y, draw_w, draw_h) =
        fit_rect_in_page(img_w, img_h, page_w, page_h, margin_pt);

    let mut pdf = PdfBuilder::new();
    let catalog_id = pdf.reserve_obj();
    let pages_id = pdf.reserve_obj();
    let img_id = pdf.alloc_obj(make_image_object(jpeg_bytes, img_w, img_h, color_space));
    let stream_bytes = build_image_page_stream(img_w, img_h, draw_x, draw_y, draw_w, draw_h, &[]);
    let content_id = pdf.alloc_obj(make_stream_object(&stream_bytes));
    let page_id = pdf.alloc_obj(
        format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /XObject << /Im1 {img_id} 0 R >> >> /Contents {content_id} 0 R >>"
        )
        .into_bytes(),
    );

    pdf.set_obj(
        pages_id,
        format!("<< /Type /Pages /Kids [{page_id} 0 R] /Count 1 >>").into_bytes(),
    );
    pdf.set_obj(
        catalog_id,
        format!("<< /Type /Catalog /Pages {pages_id} 0 R >>").into_bytes(),
    );

    Ok(pdf.build(catalog_id))
}

/// 030: Exports a searchable PDF 1.4 document with an invisible OCR text layer (`3 Tr`).
pub fn export_searchable_pdf(
    jpeg_bytes: &[u8],
    words: Vec<PdfTextItem>,
) -> Result<Vec<u8>, String> {
    export_multipage_pdf(vec![(jpeg_bytes.to_vec(), words)])
}

/// 040: Exports a PDF 1.4 document containing the captured image plus parallel original/translated segments.
pub fn export_bilingual_pdf(
    jpeg_bytes: &[u8],
    segments: Vec<(String, String)>,
) -> Result<Vec<u8>, String> {
    let (img_w, img_h, color_space) = parse_jpeg_info(jpeg_bytes)?;
    let (page_w, page_h) = (595.28, 841.89); // A4
    let margin = 36.0;
    let (draw_x, draw_y, draw_w, draw_h) = fit_rect_in_page(img_w, img_h, page_w, page_h, margin);

    let mut pdf = PdfBuilder::new();
    let catalog_id = pdf.reserve_obj();
    let pages_id = pdf.reserve_obj();
    let font_id = pdf.alloc_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    let img_id = pdf.alloc_obj(make_image_object(jpeg_bytes, img_w, img_h, color_space));

    let img_stream = build_image_page_stream(img_w, img_h, draw_x, draw_y, draw_w, draw_h, &[]);
    let img_content_id = pdf.alloc_obj(make_stream_object(&img_stream));
    let mut page_ids = Vec::new();
    page_ids.push(
        pdf.alloc_obj(
            format!(
                "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /XObject << /Im1 {img_id} 0 R >> >> /Contents {img_content_id} 0 R >>"
            )
            .into_bytes(),
        ),
    );

    if !segments.is_empty() {
        use std::fmt::Write as _;
        let line_height = 14.0;
        let col_gap = 20.0;
        let col_w = (page_w - 2.0 * margin - col_gap) * 0.5;
        let right_x = margin + col_w + col_gap;
        let max_chars = 38usize;
        let mut cursor_y = page_h - margin - 20.0;
        let mut stream = String::new();
        let _ = writeln!(
            stream,
            "BT\n/F1 12 Tf\n0 Tr\n1 0 0 1 {margin:.2} {cursor_y:.2} Tm\n(Original) Tj\n1 0 0 1 {right_x:.2} {cursor_y:.2} Tm\n(Translation) Tj\nET"
        );
        cursor_y -= 22.0;

        for (orig, trans) in &segments {
            let orig_lines = wrap_text_lines(orig, max_chars);
            let trans_lines = wrap_text_lines(trans, max_chars);
            let row_lines = orig_lines.len().max(trans_lines.len()).max(1);
            let needed_h = row_lines as f64 * line_height + 10.0;

            if cursor_y - needed_h < margin {
                let cid = pdf.alloc_obj(make_stream_object(stream.as_bytes()));
                page_ids.push(
                    pdf.alloc_obj(
                        format!(
                            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 {font_id} 0 R >> >> /Contents {cid} 0 R >>"
                        )
                        .into_bytes(),
                    ),
                );
                stream.clear();
                cursor_y = page_h - margin - 20.0;
            }

            for idx in 0..row_lines {
                let y = cursor_y - (idx as f64) * line_height;
                if let Some(line) = orig_lines.get(idx) {
                    let esc = escape_pdf_text(line);
                    let _ = writeln!(
                        stream,
                        "BT\n/F1 10 Tf\n0 Tr\n1 0 0 1 {margin:.2} {y:.2} Tm\n({esc}) Tj\nET"
                    );
                }
                if let Some(line) = trans_lines.get(idx) {
                    let esc = escape_pdf_text(line);
                    let _ = writeln!(
                        stream,
                        "BT\n/F1 10 Tf\n0 Tr\n1 0 0 1 {right_x:.2} {y:.2} Tm\n({esc}) Tj\nET"
                    );
                }
            }
            cursor_y -= needed_h;
        }

        if !stream.is_empty() {
            let cid = pdf.alloc_obj(make_stream_object(stream.as_bytes()));
            page_ids.push(
                pdf.alloc_obj(
                    format!(
                        "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 {font_id} 0 R >> >> /Contents {cid} 0 R >>"
                    )
                    .into_bytes(),
                ),
            );
        }
    }

    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    pdf.set_obj(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            page_ids.len()
        )
        .into_bytes(),
    );
    pdf.set_obj(
        catalog_id,
        format!("<< /Type /Catalog /Pages {pages_id} 0 R >>").into_bytes(),
    );

    Ok(pdf.build(catalog_id))
}

/// 100: Exports multiple pages of JPEG images with optional searchable invisible OCR text (`3 Tr`).
pub fn export_multipage_pdf(pages: Vec<(Vec<u8>, Vec<PdfTextItem>)>) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("at least one page is required".to_string());
    }

    let mut pdf = PdfBuilder::new();
    let catalog_id = pdf.reserve_obj();
    let pages_id = pdf.reserve_obj();
    let font_id = pdf.alloc_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );

    let mut page_ids = Vec::with_capacity(pages.len());
    for (jpeg_bytes, words) in pages {
        let (img_w, img_h, color_space) = parse_jpeg_info(&jpeg_bytes)?;
        let page_w = img_w as f64;
        let page_h = img_h as f64;
        let img_id = pdf.alloc_obj(make_image_object(&jpeg_bytes, img_w, img_h, color_space));
        let stream = build_image_page_stream(img_w, img_h, 0.0, 0.0, page_w, page_h, &words);
        let content_id = pdf.alloc_obj(make_stream_object(&stream));
        let page_id = pdf.alloc_obj(
            format!(
                "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /Font << /F1 {font_id} 0 R >> /XObject << /Im1 {img_id} 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
        page_ids.push(page_id);
    }

    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    pdf.set_obj(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            page_ids.len()
        )
        .into_bytes(),
    );
    pdf.set_obj(
        catalog_id,
        format!("<< /Type /Catalog /Pages {pages_id} 0 R >>").into_bytes(),
    );

    Ok(pdf.build(catalog_id))
}

#[tauri::command]
pub fn export_image_pdf_cmd(
    image_base64: String,
    page_size: String,
    margin_pt: f64,
) -> Result<String, String> {
    let jpeg = decode_image_to_jpeg_bytes(&image_base64)?;
    let pdf = export_image_pdf(&jpeg, &page_size, margin_pt)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&pdf))
}

#[tauri::command]
pub fn export_searchable_pdf_cmd(
    image_base64: String,
    words: Vec<PdfTextItem>,
) -> Result<String, String> {
    let jpeg = decode_image_to_jpeg_bytes(&image_base64)?;
    let pdf = export_searchable_pdf(&jpeg, words)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&pdf))
}

#[tauri::command]
pub fn export_bilingual_pdf_cmd(
    image_base64: String,
    segments: Vec<(String, String)>,
) -> Result<String, String> {
    let jpeg = decode_image_to_jpeg_bytes(&image_base64)?;
    let pdf = export_bilingual_pdf(&jpeg, segments)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&pdf))
}

#[tauri::command]
pub fn export_multipage_pdf_cmd(pages: Vec<PdfPageInput>) -> Result<String, String> {
    let mut resolved = Vec::with_capacity(pages.len());
    for page in pages {
        let jpeg = decode_image_to_jpeg_bytes(&page.image_base64)?;
        resolved.push((jpeg, page.words));
    }
    let pdf = export_multipage_pdf(resolved)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&pdf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn make_test_jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbImage::new(w, h);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgb([(x % 255) as u8, (y % 255) as u8, 128]);
        }
        let mut buf = Vec::new();
        JpegEncoder::new_with_quality(&mut buf, 85)
            .encode_image(&img)
            .unwrap();
        buf
    }

    fn assert_valid_pdf_structure(pdf: &[u8]) {
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(pdf);
        assert!(text.contains("xref\n"));
        assert!(text.contains("trailer\n"));
        assert!(text.contains("/Type /Catalog"));
        assert!(text.contains("/Type /Pages"));
        assert!(text.contains("/DCTDecode"));
    }

    #[test]
    fn export_image_pdf_builds_valid_pdf_for_a4_and_fit() {
        let jpeg = make_test_jpeg(160, 120);
        let a4_pdf = export_image_pdf(&jpeg, "A4", 24.0).unwrap();
        assert_valid_pdf_structure(&a4_pdf);
        let a4_str = String::from_utf8_lossy(&a4_pdf);
        assert!(a4_str.contains("/MediaBox [0 0 595.28 841.89]"));
        assert!(a4_str.contains("/Width 160 /Height 120"));

        let fit_pdf = export_image_pdf(&jpeg, "fit", 10.0).unwrap();
        let fit_str = String::from_utf8_lossy(&fit_pdf);
        assert!(fit_str.contains("/MediaBox [0 0 180.00 140.00]"));

        let err = export_image_pdf(b"not-a-jpeg", "A4", 0.0).unwrap_err();
        assert!(err.contains("SOI"));
    }

    #[test]
    fn export_searchable_pdf_emits_invisible_text_layer() {
        let jpeg = make_test_jpeg(200, 100);
        let words = vec![
            PdfTextItem {
                text: "Hello (PDF)".to_string(),
                x: 10.0,
                y: 20.0,
                width: 60.0,
                height: 16.0,
            },
            PdfTextItem {
                text: "World".to_string(),
                x: 80.0,
                y: 20.0,
                width: 45.0,
                height: 16.0,
            },
        ];

        let pdf = export_searchable_pdf(&jpeg, words).unwrap();
        assert_valid_pdf_structure(&pdf);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("3 Tr"));
        assert!(text.contains("(Hello \\(PDF\\)) Tj"));
        assert!(text.contains("(World) Tj"));
        assert!(text.contains("/BaseFont /Helvetica"));
    }

    #[test]
    fn export_bilingual_pdf_renders_image_and_translated_segments() {
        let jpeg = make_test_jpeg(100, 80);
        let segments = vec![
            ("Bom dia".to_string(), "Good morning".to_string()),
            ("Obrigado".to_string(), "Thank you".to_string()),
        ];

        let pdf = export_bilingual_pdf(&jpeg, segments).unwrap();
        assert_valid_pdf_structure(&pdf);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2"));
        assert!(text.contains("(Original) Tj"));
        assert!(text.contains("(Translation) Tj"));
        assert!(text.contains("(Bom dia) Tj"));
        assert!(text.contains("(Good morning) Tj"));
    }

    #[test]
    fn export_multipage_pdf_supports_multiple_pages_and_rejects_empty() {
        let p1 = make_test_jpeg(120, 90);
        let p2 = make_test_jpeg(80, 140);
        let pdf = export_multipage_pdf(vec![
            (
                p1,
                vec![PdfTextItem {
                    text: "PageOne".into(),
                    x: 5.0,
                    y: 5.0,
                    width: 40.0,
                    height: 12.0,
                }],
            ),
            (
                p2,
                vec![PdfTextItem {
                    text: "PageTwo".into(),
                    x: 5.0,
                    y: 5.0,
                    width: 40.0,
                    height: 12.0,
                }],
            ),
        ])
        .unwrap();

        assert_valid_pdf_structure(&pdf);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2"));
        assert!(text.contains("(PageOne) Tj"));
        assert!(text.contains("(PageTwo) Tj"));

        let err = export_multipage_pdf(vec![]).unwrap_err();
        assert!(err.contains("at least one page"));
    }

    #[test]
    fn cmd_wrappers_accept_png_and_jpeg_base64() {
        let jpeg = make_test_jpeg(32, 24);
        let jpeg_b64 = base64::engine::general_purpose::STANDARD.encode(&jpeg);
        let pdf_b64 = export_image_pdf_cmd(jpeg_b64, "letter".into(), 12.0).unwrap();
        let pdf_bytes = base64::engine::general_purpose::STANDARD
            .decode(pdf_b64)
            .unwrap();
        assert_valid_pdf_structure(&pdf_bytes);

        let png_img = image::RgbaImage::from_pixel(24, 16, image::Rgba([20, 80, 140, 255]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(png_img)
            .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();
        let png_b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);

        let searchable = export_searchable_pdf_cmd(
            png_b64.clone(),
            vec![PdfTextItem {
                text: "OCR".into(),
                x: 2.0,
                y: 2.0,
                width: 12.0,
                height: 8.0,
            }],
        )
        .unwrap();
        assert_valid_pdf_structure(
            &base64::engine::general_purpose::STANDARD
                .decode(searchable)
                .unwrap(),
        );

        let bilingual = export_bilingual_pdf_cmd(
            png_b64.clone(),
            vec![("Oi".into(), "Hi".into())],
        )
        .unwrap();
        assert_valid_pdf_structure(
            &base64::engine::general_purpose::STANDARD
                .decode(bilingual)
                .unwrap(),
        );

        let multi = export_multipage_pdf_cmd(vec![PdfPageInput {
            image_base64: png_b64,
            words: vec![],
        }])
        .unwrap();
        assert_valid_pdf_structure(
            &base64::engine::general_purpose::STANDARD
                .decode(multi)
                .unwrap(),
        );
    }

    #[test]
    fn xref_offsets_point_to_actual_objects() {
        let jpeg = make_test_jpeg(40, 30);
        let pdf = export_image_pdf(&jpeg, "A4", 10.0).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        let xref_start = text.find("xref\n").unwrap();
        let xref_section = &text[xref_start..];
        let mut checked = 0;
        for line in xref_section.lines().skip(3) {
            if line.starts_with("trailer") {
                break;
            }
            let offset: usize = line[..10].parse().unwrap();
            checked += 1;
            let obj_prefix = format!("{checked} 0 obj\n");
            assert_eq!(
                &pdf[offset..offset + obj_prefix.len()],
                obj_prefix.as_bytes()
            );
        }
        assert!(checked >= 5);
    }
}
