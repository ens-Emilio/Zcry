use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, GrayImage, ImageFormat, Luma, Rgba, RgbaImage};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub color: Option<[u8; 4]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PiiMatch {
    pub kind: String,
    pub value: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodedImage {
    pub data_base64: String,
    pub format: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub fallback_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OcrPreprocessOptions {
    #[serde(default = "default_contrast")]
    pub contrast: f32,
    #[serde(default)]
    pub threshold: Option<u8>,
    #[serde(default)]
    pub auto_otsu: bool,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub deskew: bool,
}

fn default_contrast() -> f32 {
    1.0
}

impl Default for OcrPreprocessOptions {
    fn default() -> Self {
        Self {
            contrast: 1.0,
            threshold: None,
            auto_otsu: false,
            invert: false,
            deskew: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrPreprocessResult {
    pub image_base64: String,
    pub estimated_skew_deg: f64,
    pub applied_threshold: Option<u8>,
}

pub(crate) fn decode_base64_image(input: &str) -> Result<DynamicImage, String> {
    let trimmed = input.trim();
    let payload = trimmed
        .split_once(",")
        .filter(|(prefix, _)| prefix.starts_with("data:") && prefix.contains(";base64"))
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("base64 decode: {e}"))?;
    image::load_from_memory(&bytes).map_err(|e| format!("decode image: {e}"))
}

pub(crate) fn encode_png_base64(img: &DynamicImage) -> Result<String, String> {
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&png))
}

/// 012: Overwrites the given rectangles with solid opaque pixels so original pixel data is discarded.
#[tauri::command]
pub fn apply_opaque_masks(image_base64: String, rects: Vec<RedactionRect>) -> Result<String, String> {
    let img = decode_base64_image(&image_base64)?;
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();

    for rect in rects {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        let fill = Rgba(rect.color.unwrap_or([0, 0, 0, 255]));
        let x0 = rect.x.min(w);
        let y0 = rect.y.min(h);
        let x1 = rect.x.saturating_add(rect.width).min(w);
        let y1 = rect.y.saturating_add(rect.height).min(h);
        for y in y0..y1 {
            for x in x0..x1 {
                rgba.put_pixel(x, y, fill);
            }
        }
    }

    encode_png_base64(&DynamicImage::ImageRgba8(rgba))
}

/// 013: Detects common PII patterns locally using regex (email, cpf, ssn, credit_card, phone).
#[tauri::command]
pub fn detect_pii_patterns(text: String) -> Vec<PiiMatch> {
    static PATTERNS: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            (
                "email",
                Regex::new(r"(?i)\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b").unwrap(),
            ),
            ("cpf", Regex::new(r"\b\d{3}\.\d{3}\.\d{3}-\d{2}\b").unwrap()),
            ("ssn", Regex::new(r"\b\d{3}-\d{2}-\d{4}\b").unwrap()),
            (
                "credit_card",
                Regex::new(r"\b(?:\d{4}[ -]?){3}\d{4}\b|\b\d{4}[ -]?\d{6}[ -]?\d{5}\b").unwrap(),
            ),
            (
                "phone",
                Regex::new(r"(?:\+?\d{1,3}[\s.-]?)?(?:\(\d{2,3}\)|\d{2,3})[\s.-]?\d{4,5}[\s.-]?\d{4}\b")
                    .unwrap(),
            ),
        ]
    });

    let mut candidates = Vec::new();
    for (priority, (kind, re)) in patterns.iter().enumerate() {
        for m in re.find_iter(&text) {
            candidates.push((
                m.start(),
                m.end(),
                priority,
                PiiMatch {
                    kind: (*kind).to_string(),
                    value: m.as_str().to_string(),
                    start: m.start(),
                    end: m.end(),
                },
            ));
        }
    }

    // Prefer earlier starts, then higher-specificity pattern priority, then longer spans.
    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.2.cmp(&b.2))
            .then(b.1.cmp(&a.1))
    });

    let mut accepted: Vec<PiiMatch> = Vec::new();
    for (start, end, _, item) in candidates {
        let overlaps = accepted
            .iter()
            .any(|existing| start < existing.end && end > existing.start);
        if !overlaps {
            accepted.push(item);
        }
    }
    accepted
}

/// 016: Rotates (0/90/180/270) and flips (horizontal/vertical) an image.
#[tauri::command]
pub fn transform_image(
    image_base64: String,
    rotate_deg: i32,
    flip_h: bool,
    flip_v: bool,
) -> Result<String, String> {
    let mut img = decode_base64_image(&image_base64)?;
    let normalized = rotate_deg.rem_euclid(360);
    img = match normalized {
        0 => img,
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => {
            return Err(format!(
                "unsupported rotation angle: {rotate_deg}; expected 0, 90, 180, or 270"
            ))
        }
    };
    if flip_h {
        img = img.fliph();
    }
    if flip_v {
        img = img.flipv();
    }
    encode_png_base64(&img)
}

/// 017: Encodes an image as PNG, JPEG (with quality 1..=100), or WebP.
#[tauri::command]
pub fn encode_image_format(
    image_base64: String,
    format: String,
    quality: Option<u8>,
) -> Result<EncodedImage, String> {
    let img = decode_base64_image(&image_base64)?;
    let (width, height) = (img.width(), img.height());
    let fmt = format.trim().to_ascii_lowercase();

    match fmt.as_str() {
        "png" => {
            let mut buf = Vec::new();
            img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
                .map_err(|e| format!("encode png: {e}"))?;
            Ok(EncodedImage {
                data_base64: base64::engine::general_purpose::STANDARD.encode(&buf),
                format: "png".to_string(),
                mime_type: "image/png".to_string(),
                width,
                height,
                fallback_note: None,
            })
        }
        "jpg" | "jpeg" => {
            let q = quality.unwrap_or(90).clamp(1, 100);
            let rgb = img.to_rgb8();
            let mut buf = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, q);
            encoder
                .encode_image(&rgb)
                .map_err(|e| format!("encode jpeg: {e}"))?;
            Ok(EncodedImage {
                data_base64: base64::engine::general_purpose::STANDARD.encode(&buf),
                format: "jpeg".to_string(),
                mime_type: "image/jpeg".to_string(),
                width,
                height,
                fallback_note: None,
            })
        }
        "webp" => {
            let mut buf = Vec::new();
            img.write_to(&mut Cursor::new(&mut buf), ImageFormat::WebP)
                .map_err(|e| format!("encode webp: {e}"))?;
            Ok(EncodedImage {
                data_base64: base64::engine::general_purpose::STANDARD.encode(&buf),
                format: "webp".to_string(),
                mime_type: "image/webp".to_string(),
                width,
                height,
                fallback_note: None,
            })
        }
        _ => Err(format!("unsupported export format: {format}")),
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

pub fn format_filename_template_at(
    template: &str,
    width: u32,
    height: u32,
    counter: u32,
    unix_secs: u64,
) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);

    let date_str = format!("{year:04}-{month:02}-{day:02}");
    let time_str = format!("{hour:02}-{min:02}-{sec:02}");

    let raw = if template.trim().is_empty() {
        "zeroflow-{date}_{time}"
    } else {
        template.trim()
    };

    let replaced = raw
        .replace("{date}", &date_str)
        .replace("{time}", &time_str)
        .replace("{width}", &width.to_string())
        .replace("{height}", &height.to_string())
        .replace("{counter}", &counter.to_string());

    let sanitized: String = replaced
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            _ => c,
        })
        .collect();

    if sanitized.trim().is_empty() {
        format!("zeroflow-{date_str}_{time_str}")
    } else {
        sanitized
    }
}

/// 019: Formats a filename template supporting {date}, {time}, {width}, {height}, {counter}.
#[tauri::command]
pub fn format_filename_template(template: String, width: u32, height: u32, counter: u32) -> String {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_filename_template_at(&template, width, height, counter, unix_secs)
}

fn otsu_threshold(gray: &GrayImage) -> u8 {
    let mut hist = [0u64; 256];
    for p in gray.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let total = (gray.width() as u64 * gray.height() as u64) as f64;
    if total == 0.0 {
        return 128;
    }

    let mut sum_all = 0.0;
    for (i, &count) in hist.iter().enumerate() {
        sum_all += (i as f64) * (count as f64);
    }

    let mut sum_bg = 0.0;
    let mut weight_bg = 0.0;
    let mut best_var = -1.0;
    let mut best_t = 128u8;

    for (t, &count) in hist.iter().enumerate() {
        weight_bg += count as f64;
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += (t as f64) * (count as f64);
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let between_var = weight_bg * weight_fg * (mean_bg - mean_fg) * (mean_bg - mean_fg);
        if between_var > best_var {
            best_var = between_var;
            best_t = t as u8;
        }
    }
    best_t
}

fn rotate_gray_bilinear(gray: &GrayImage, angle_deg: f64, bg: u8) -> GrayImage {
    let (w, h) = gray.dimensions();
    let mut out = GrayImage::from_pixel(w, h, Luma([bg]));
    if w == 0 || h == 0 {
        return out;
    }

    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let cx = (w as f64 - 1.0) * 0.5;
    let cy = (h as f64 - 1.0) * 0.5;

    for dy in 0..h {
        for dx in 0..w {
            let rx = dx as f64 - cx;
            let ry = dy as f64 - cy;
            let sx = cos_a * rx + sin_a * ry + cx;
            let sy = -sin_a * rx + cos_a * ry + cy;

            if sx < 0.0 || sy < 0.0 || sx >= (w - 1) as f64 || sy >= (h - 1) as f64 {
                continue;
            }
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let fx = sx - x0 as f64;
            let fy = sy - y0 as f64;

            let p00 = gray.get_pixel(x0, y0).0[0] as f64;
            let p10 = gray.get_pixel(x0 + 1, y0).0[0] as f64;
            let p01 = gray.get_pixel(x0, y0 + 1).0[0] as f64;
            let p11 = gray.get_pixel(x0 + 1, y0 + 1).0[0] as f64;

            let top = p00 * (1.0 - fx) + p10 * fx;
            let bot = p01 * (1.0 - fx) + p11 * fx;
            let val = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            out.put_pixel(dx, dy, Luma([val]));
        }
    }
    out
}

pub fn estimate_skew_angle_deg(gray: &GrayImage) -> f64 {
    let (w, h) = gray.dimensions();
    if w < 8 || h < 8 {
        return 0.0;
    }

    let step = ((w.max(h) as f64) / 240.0).ceil().max(1.0) as u32;
    let sw = (w / step).max(1);
    let sh = (h / step).max(1);
    let mut small = GrayImage::new(sw, sh);
    let mut fg_sum = 0u64;
    for y in 0..sh {
        for x in 0..sw {
            let v = gray.get_pixel((x * step).min(w - 1), (y * step).min(h - 1)).0[0];
            let fg = 255u8.saturating_sub(v);
            fg_sum += fg as u64;
            small.put_pixel(x, y, Luma([fg]));
        }
    }
    if fg_sum == 0 {
        return 0.0;
    }

    let mut best_angle = 0.0;
    let mut best_var = -1.0;

    let mut steps = -30;
    while steps <= 30 {
        let angle = (steps as f64) * 0.5;
        let rad = (-angle).to_radians();
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let cx = (sw as f64 - 1.0) * 0.5;
        let cy = (sh as f64 - 1.0) * 0.5;

        let mut row_sums = vec![0.0f64; sh as usize];
        for y in 0..sh {
            for x in 0..sw {
                let v = small.get_pixel(x, y).0[0] as f64;
                if v < 16.0 {
                    continue;
                }
                let ry = -sin_a * (x as f64 - cx) + cos_a * (y as f64 - cy) + cy;
                let dest_y = ry.round() as isize;
                if dest_y >= 0 && dest_y < sh as isize {
                    row_sums[dest_y as usize] += v;
                }
            }
        }

        let mean = row_sums.iter().sum::<f64>() / (sh as f64);
        let var = row_sums
            .iter()
            .map(|r| {
                let d = r - mean;
                d * d
            })
            .sum::<f64>();

        if var > best_var {
            best_var = var;
            best_angle = angle;
        }
        steps += 1;
    }

    best_angle
}

/// 023 & 024: Applies contrast, deskew estimation/rotation, thresholding, and inversion for OCR.
#[tauri::command]
pub fn preprocess_for_ocr(
    image_base64: String,
    options: OcrPreprocessOptions,
) -> Result<OcrPreprocessResult, String> {
    let img = decode_base64_image(&image_base64)?;
    let mut gray = img.to_luma8();

    if (options.contrast - 1.0).abs() > f32::EPSILON {
        let c = options.contrast.max(0.0);
        for p in gray.pixels_mut() {
            let v = ((p.0[0] as f32 - 128.0) * c + 128.0).clamp(0.0, 255.0) as u8;
            p.0[0] = v;
        }
    }

    let estimated_skew_deg = estimate_skew_angle_deg(&gray);
    if options.deskew && estimated_skew_deg.abs() >= 0.5 {
        gray = rotate_gray_bilinear(&gray, -estimated_skew_deg, 255);
    }

    let applied_threshold = if let Some(t) = options.threshold {
        Some(t)
    } else if options.auto_otsu {
        Some(otsu_threshold(&gray))
    } else {
        None
    };

    if let Some(t) = applied_threshold {
        for p in gray.pixels_mut() {
            p.0[0] = if p.0[0] >= t { 255 } else { 0 };
        }
    }

    if options.invert {
        for p in gray.pixels_mut() {
            p.0[0] = 255 - p.0[0];
        }
    }

    let encoded = encode_png_base64(&DynamicImage::ImageLuma8(gray))?;
    Ok(OcrPreprocessResult {
        image_base64: encoded,
        estimated_skew_deg,
        applied_threshold,
    })
}

fn solve_linear_8x8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> Result<[f64; 8], String> {
    for col in 0..8 {
        let mut pivot_row = col;
        let mut max_val = a[col][col].abs();
        for row in (col + 1)..8 {
            let v = a[row][col].abs();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val < 1e-9 {
            return Err("degenerate perspective corners".to_string());
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }

        let pivot = a[col][col];
        for j in col..8 {
            a[col][j] /= pivot;
        }
        b[col] /= pivot;

        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            if factor.abs() < 1e-12 {
                continue;
            }
            for j in col..8 {
                a[row][j] -= factor * a[col][j];
            }
            b[row] -= factor * b[col];
        }
    }
    Ok(b)
}

fn sample_rgba_bilinear(src: &RgbaImage, sx: f64, sy: f64) -> Rgba<u8> {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 || sx < 0.0 || sy < 0.0 || sx > (w - 1) as f64 || sy > (h - 1) as f64 {
        if sx >= -0.5 && sy >= -0.5 && sx <= (w as f64 - 0.5) && sy <= (h as f64 - 0.5) && w > 0 && h > 0 {
            let cx = sx.round().clamp(0.0, (w - 1) as f64) as u32;
            let cy = sy.round().clamp(0.0, (h - 1) as f64) as u32;
            return *src.get_pixel(cx, cy);
        }
        return Rgba([0, 0, 0, 0]);
    }

    let x0 = sx.floor() as u32;
    let y0 = sy.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = sx - x0 as f64;
    let fy = sy - y0 as f64;

    let p00 = src.get_pixel(x0, y0).0;
    let p10 = src.get_pixel(x1, y0).0;
    let p01 = src.get_pixel(x0, y1).0;
    let p11 = src.get_pixel(x1, y1).0;

    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = (p00[c] as f64) * (1.0 - fx) + (p10[c] as f64) * fx;
        let bot = (p01[c] as f64) * (1.0 - fx) + (p11[c] as f64) * fx;
        out[c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
    }
    Rgba(out)
}

/// 099: Warps a 4-corner quadrilateral [top_left, top_right, bottom_right, bottom_left]
/// into an output rectangle of size out_w x out_h using projective homography + bilinear sampling.
#[tauri::command]
pub fn warp_perspective(
    image_base64: String,
    corners: [(f64, f64); 4],
    out_w: u32,
    out_h: u32,
) -> Result<String, String> {
    if out_w == 0 || out_h == 0 {
        return Err("output dimensions must be positive".to_string());
    }
    if out_w > 16_384 || out_h > 16_384 {
        return Err("output dimensions exceed 16384px limit".to_string());
    }

    let img = decode_base64_image(&image_base64)?;
    let src = img.to_rgba8();

    let dst_pts = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut mat = [[0.0f64; 8]; 8];
    let mut rhs = [0.0f64; 8];

    for i in 0..4 {
        let (u, v) = dst_pts[i];
        let (x, y) = corners[i];
        mat[2 * i] = [u, v, 1.0, 0.0, 0.0, 0.0, -u * x, -v * x];
        rhs[2 * i] = x;
        mat[2 * i + 1] = [0.0, 0.0, 0.0, u, v, 1.0, -u * y, -v * y];
        rhs[2 * i + 1] = y;
    }

    let h = solve_linear_8x8(mat, rhs)?;
    let mut out = RgbaImage::new(out_w, out_h);
    let denom_x = (out_w.saturating_sub(1)).max(1) as f64;
    let denom_y = (out_h.saturating_sub(1)).max(1) as f64;

    for dy in 0..out_h {
        let v = if out_h == 1 { 0.0 } else { (dy as f64) / denom_y };
        for dx in 0..out_w {
            let u = if out_w == 1 { 0.0 } else { (dx as f64) / denom_x };
            let w_proj = h[6] * u + h[7] * v + 1.0;
            if w_proj.abs() < 1e-9 {
                continue;
            }
            let sx = (h[0] * u + h[1] * v + h[2]) / w_proj;
            let sy = (h[3] * u + h[4] * v + h[5]) / w_proj;
            out.put_pixel(dx, dy, sample_rgba_bilinear(&src, sx, sy));
        }
    }

    encode_png_base64(&DynamicImage::ImageRgba8(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_png_b64(w: u32, h: u32, color: [u8; 4]) -> String {
        let img = RgbaImage::from_pixel(w, h, Rgba(color));
        encode_png_base64(&DynamicImage::ImageRgba8(img)).unwrap()
    }

    #[test]
    fn opaque_masks_overwrite_pixels_completely() {
        let b64 = make_solid_png_b64(20, 20, [255, 10, 20, 255]);
        let masked_b64 = apply_opaque_masks(
            b64,
            vec![RedactionRect {
                x: 5,
                y: 5,
                width: 10,
                height: 8,
                color: Some([0, 0, 0, 255]),
            }],
        )
        .unwrap();

        let decoded = decode_base64_image(&masked_b64).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0).0, [255, 10, 20, 255]);
        assert_eq!(decoded.get_pixel(7, 7).0, [0, 0, 0, 255]);
        assert_eq!(decoded.get_pixel(14, 12).0, [0, 0, 0, 255]);
        assert_eq!(decoded.get_pixel(15, 13).0, [255, 10, 20, 255]);
    }

    #[test]
    fn detect_pii_patterns_finds_expected_entities() {
        let text = "Contact alice.dev@example.com or +55 (11) 98765-4321; CPF 123.456.789-01, SSN 123-45-6789, Card 4111-1111-1111-1111.";
        let matches = detect_pii_patterns(text.to_string());
        let kinds: Vec<&str> = matches.iter().map(|m| m.kind.as_str()).collect();
        assert!(kinds.contains(&"email"));
        assert!(kinds.contains(&"phone"));
        assert!(kinds.contains(&"cpf"));
        assert!(kinds.contains(&"ssn"));
        assert!(kinds.contains(&"credit_card"));
        assert_eq!(
            matches.iter().find(|m| m.kind == "email").unwrap().value,
            "alice.dev@example.com"
        );
    }

    #[test]
    fn transform_image_rotates_and_flips() {
        let mut img = RgbaImage::new(4, 2);
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        img.put_pixel(3, 1, Rgba([0, 255, 0, 255]));
        let b64 = encode_png_base64(&DynamicImage::ImageRgba8(img)).unwrap();

        let rot90 = transform_image(b64.clone(), 90, false, false).unwrap();
        let d90 = decode_base64_image(&rot90).unwrap().to_rgba8();
        assert_eq!(d90.dimensions(), (2, 4));
        assert_eq!(d90.get_pixel(1, 0).0, [255, 0, 0, 255]);

        let flipped = transform_image(b64.clone(), 0, true, true).unwrap();
        let df = decode_base64_image(&flipped).unwrap().to_rgba8();
        assert_eq!(df.get_pixel(3, 1).0, [255, 0, 0, 255]);

        let err = transform_image(b64, 45, false, false).unwrap_err();
        assert!(err.contains("unsupported rotation"));
    }

    #[test]
    fn encode_image_format_supports_png_jpeg_and_webp_fallback() {
        let b64 = make_solid_png_b64(16, 12, [40, 120, 200, 255]);

        let png = encode_image_format(b64.clone(), "png".into(), None).unwrap();
        assert_eq!(png.format, "png");
        assert_eq!(png.mime_type, "image/png");
        assert_eq!(png.fallback_note, None);

        let jpg = encode_image_format(b64.clone(), "jpeg".into(), Some(80)).unwrap();
        assert_eq!(jpg.format, "jpeg");
        assert_eq!(jpg.mime_type, "image/jpeg");
        assert_eq!((jpg.width, jpg.height), (16, 12));

        let webp = encode_image_format(b64.clone(), "webp".into(), None).unwrap();
        assert_eq!(webp.format, "webp");
        assert_eq!(webp.mime_type, "image/webp");
        assert_eq!(webp.fallback_note, None);
        let webp_bytes = base64::engine::general_purpose::STANDARD
            .decode(&webp.data_base64)
            .unwrap();
        assert!(webp_bytes.len() >= 12);
        assert_eq!(&webp_bytes[0..4], b"RIFF");
        assert_eq!(&webp_bytes[8..12], b"WEBP");

        let bad = encode_image_format(b64, "tiff".into(), None).unwrap_err();
        assert!(bad.contains("unsupported"));
    }

    #[test]
    fn filename_template_formats_placeholders_and_sanitizes() {
        // 2026-01-15 13:04:05 UTC = 1768482245
        let out = format_filename_template_at(
            "shot_{date}_{time}_{width}x{height}_#{counter}.png",
            1920,
            1080,
            7,
            1_768_482_245,
        );
        assert_eq!(out, "shot_2026-01-15_13-04-05_1920x1080_#7.png");

        let sanitized = format_filename_template_at("a/b:c*?.png", 10, 10, 1, 0);
        assert_eq!(sanitized, "a-b-c--.png");
    }

    #[test]
    fn preprocess_for_ocr_binarizes_inverts_and_estimates_skew() {
        let mut gray = GrayImage::from_pixel(120, 60, Luma([240]));
        // Draw dark horizontal line tilted by ~5 degrees
        let rad = 5.0f64.to_radians();
        for x in 15..105 {
            let y = (30.0 + ((x as f64 - 60.0) * rad.tan())).round() as u32;
            for dy in 0..3 {
                gray.put_pixel(x, (y + dy).min(59), Luma([20]));
            }
        }
        let b64 = encode_png_base64(&DynamicImage::ImageLuma8(gray)).unwrap();
        let res = preprocess_for_ocr(
            b64,
            OcrPreprocessOptions {
                contrast: 1.5,
                threshold: None,
                auto_otsu: true,
                invert: true,
                deskew: true,
            },
        )
        .unwrap();

        assert!(res.applied_threshold.is_some());
        assert!(res.estimated_skew_deg.abs() >= 2.0);
        let decoded = decode_base64_image(&res.image_base64).unwrap().to_luma8();
        // Background was light (240), binarized to 255, inverted to 0.
        assert_eq!(decoded.get_pixel(0, 0).0[0], 0);
    }

    #[test]
    fn warp_perspective_rectifies_quad_and_rejects_degenerate() {
        let mut img = RgbaImage::from_pixel(40, 40, Rgba([0, 0, 0, 255]));
        for y in 10..30 {
            for x in 10..30 {
                img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let b64 = encode_png_base64(&DynamicImage::ImageRgba8(img)).unwrap();
        let warped = warp_perspective(
            b64.clone(),
            [(10.0, 10.0), (29.0, 10.0), (29.0, 29.0), (10.0, 29.0)],
            20,
            20,
        )
        .unwrap();
        let out = decode_base64_image(&warped).unwrap().to_rgba8();
        assert_eq!(out.dimensions(), (20, 20));
        assert_eq!(out.get_pixel(10, 10).0, [255, 255, 255, 255]);

        let err = warp_perspective(
            b64,
            [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)],
            10,
            10,
        )
        .unwrap_err();
        assert!(err.contains("degenerate"));
    }

    #[test]
    fn negative_rotation_and_runtime_filename_template() {
        let mut img = RgbaImage::new(4, 2);
        img.put_pixel(0, 0, Rgba([10, 20, 30, 255]));
        let b64 = encode_png_base64(&DynamicImage::ImageRgba8(img)).unwrap();
        let rot_neg90 = transform_image(b64, -90, false, false).unwrap();
        let d = decode_base64_image(&rot_neg90).unwrap().to_rgba8();
        assert_eq!(d.dimensions(), (2, 4));
        assert_eq!(d.get_pixel(0, 3).0, [10, 20, 30, 255]);

        let name = format_filename_template("cap_{width}x{height}_{counter}".into(), 640, 480, 3);
        assert_eq!(name, "cap_640x480_3");
    }
}
