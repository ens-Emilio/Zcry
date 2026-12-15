// OCR via Tesseract (leptess). Port of reference/CTS/TextRecognition/*.
// The original uses Windows.Media.Ocr; here we wrap Tesseract and produce the
// same OcrDocument shape: words with bounding boxes, so the TS hit-tester
// (OcrTextHitTester port) works unchanged.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

fn default_confidence() -> f32 {
    100.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default = "default_confidence")]
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrDocument {
    pub words: Vec<OcrWord>,
    pub language_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrLanguageCatalog {
    pub installed: Vec<String>,
    pub search_dirs: Vec<String>,
    pub install_guidance: String,
}

pub fn normalize_ocr_lang_tag(lang_tag: &str) -> String {
    let trimmed = lang_tag.trim();
    if trimmed.is_empty() {
        "eng".to_string()
    } else {
        trimmed.to_string()
    }
}

#[tauri::command]
pub async fn ocr(png_base64: String, lang_tag: String) -> Result<OcrDocument, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.trim())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let use_lens = crate::settings::load().use_google_lens_ocr;
    ocr_with_providers(
        use_lens,
        || crate::providers::lens_ocr(&bytes, &lang_tag),
        || tokio::task::block_in_place(|| run_ocr_bytes(&bytes, &lang_tag)),
    )
    .await
}

async fn ocr_with_providers<FLens, FutLens, FTess>(
    use_lens: bool,
    lens_fn: FLens,
    tesseract_fn: FTess,
) -> Result<OcrDocument, String>
where
    FLens: FnOnce() -> FutLens,
    FutLens: std::future::Future<Output = Result<OcrDocument, String>>,
    FTess: FnOnce() -> Result<OcrDocument, String>,
{
    if use_lens {
        match lens_fn().await {
            Ok(doc) if !doc.words.is_empty() => return Ok(doc),
            Ok(_) => eprintln!("zeroflow: Google Lens OCR returned empty, falling back to Tesseract"),
            Err(e) => eprintln!("zeroflow: Google Lens OCR failed ({e}), falling back to Tesseract"),
        }
    }
    tesseract_fn()
}

pub fn parse_tesseract_tsv(tsv: &str) -> Vec<OcrWord> {
    let mut words = Vec::new();
    for (idx, line) in tsv.lines().enumerate() {
        if idx == 0 && line.starts_with("level\t") {
            continue;
        }
        let cols: Vec<&str> = line.splitn(12, '\t').collect();
        if cols.len() < 12 || cols[0].trim() != "5" {
            continue;
        }
        let text = cols[11].trim();
        if text.is_empty() {
            continue;
        }
        let (Ok(x), Ok(y), Ok(width), Ok(height)) = (
            cols[6].trim().parse::<f64>(),
            cols[7].trim().parse::<f64>(),
            cols[8].trim().parse::<f64>(),
            cols[9].trim().parse::<f64>(),
        ) else {
            continue;
        };
        if width <= 0.0 || height < 1.0 {
            continue;
        }
        let confidence = cols[10]
            .trim()
            .parse::<f32>()
            .map(|c| c.clamp(0.0, 100.0))
            .unwrap_or(0.0);
        words.push(OcrWord {
            text: text.to_string(),
            x,
            y,
            width,
            height,
            confidence,
        });
    }
    words
}

fn run_ocr_bytes(bytes: &[u8], lang_tag: &str) -> Result<OcrDocument, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("decode image: {e}"))?;
    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;

    let lang = normalize_ocr_lang_tag(lang_tag);

    let mut api = leptess::LepTess::new(None, &lang).map_err(|e| {
        format!(
            "tesseract init ({lang}): {e} - {}",
            missing_language_guidance(&lang)
        )
    })?;
    api.set_image_from_mem(&png)
        .map_err(|e| format!("tesseract set image: {e}"))?;
    // Screenshot crops are small: single block, no OSD.
    let _ = api.set_variable(leptess::Variable::TesseditPagesegMode, "6");
    // Assume ~150 dpi so Tesseract skips its tiny-image heuristics.
    api.set_fallback_source_resolution(150);

    let tsv = api
        .get_tsv_text(0)
        .map_err(|e| format!("tesseract tsv: {e}"))?;
    eprintln!("zeroflow: ocr tsv[:400] {}", &tsv[..tsv.len().min(400)]);
    let words = parse_tesseract_tsv(&tsv);
    if words.is_empty() {
        eprintln!("zeroflow: ocr tsv yielded 0 words, checking plain text");
        if let Ok(full) = api.get_utf8_text() {
            eprintln!("zeroflow: ocr plain text: {:?}", &full[..full.len().min(80)]);
        }
    }
    eprintln!("zeroflow: ocr {} words (lang {lang})", words.len());
    Ok(OcrDocument { words, language_tag: lang })
}

pub fn default_tessdata_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(prefix) = std::env::var_os("TESSDATA_PREFIX") {
        if !prefix.is_empty() {
            let p = PathBuf::from(prefix);
            dirs.push(p.join("tessdata"));
            dirs.push(p);
        }
    }
    if let Ok(entries) = fs::read_dir("/usr/share/tesseract-ocr") {
        for entry in entries.flatten() {
            let candidate = entry.path().join("tessdata");
            if candidate.is_dir() {
                dirs.push(candidate);
            }
        }
    }
    dirs.push(PathBuf::from("/usr/share/tessdata"));
    dirs
}

pub fn scan_tessdata_dirs(dirs: &[PathBuf]) -> Vec<String> {
    let mut langs = BTreeSet::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("traineddata") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    // osd is orientation/script detection data, not a text OCR language.
                    if !stem.is_empty() && stem != "osd" {
                        langs.insert(stem.to_string());
                    }
                }
            }
        }
    }
    langs.into_iter().collect()
}

pub fn missing_language_guidance(lang: &str) -> String {
    let code = if lang.trim().is_empty() { "<lang>" } else { lang.trim() };
    format!(
        "Install Tesseract language data for '{code}': Debian/Ubuntu `sudo apt install tesseract-ocr-{code}`, Arch `sudo pacman -S tesseract-data-{code}`, Fedora `sudo dnf install tesseract-langpack-{code}`, or place {code}.traineddata in /usr/share/tessdata or $TESSDATA_PREFIX."
    )
}

#[tauri::command]
pub fn list_ocr_languages() -> OcrLanguageCatalog {
    let dirs = default_tessdata_dirs();
    let existing_dirs: Vec<PathBuf> = dirs.into_iter().filter(|d| d.is_dir()).collect();
    let installed = scan_tessdata_dirs(&existing_dirs);
    let search_dirs = existing_dirs
        .iter()
        .map(|d| d.to_string_lossy().to_string())
        .collect();
    OcrLanguageCatalog {
        installed,
        search_dirs,
        install_guidance: missing_language_guidance("<lang>"),
    }
}

fn median_word_height(words: &[OcrWord]) -> f64 {
    if words.is_empty() {
        return 14.0;
    }
    let mut heights: Vec<f64> = words
        .iter()
        .map(|w| w.height)
        .filter(|h| *h > 0.0)
        .collect();
    if heights.is_empty() {
        return 14.0;
    }
    heights.sort_by(|a, b| a.total_cmp(b));
    heights[heights.len() / 2]
}

fn group_words_into_lines(words: &[OcrWord]) -> Vec<Vec<&OcrWord>> {
    if words.is_empty() {
        return Vec::new();
    }
    let row_tol = (median_word_height(words) * 0.55).max(4.0);
    let mut sorted: Vec<&OcrWord> = words.iter().collect();
    sorted.sort_by(|a, b| {
        let cy_a = a.y + a.height * 0.5;
        let cy_b = b.y + b.height * 0.5;
        cy_a.total_cmp(&cy_b).then_with(|| a.x.total_cmp(&b.x))
    });

    let mut lines: Vec<(f64, Vec<&OcrWord>)> = Vec::new();
    for word in sorted {
        let cy = word.y + word.height * 0.5;
        if let Some((avg_cy, row)) = lines.last_mut() {
            if (cy - *avg_cy).abs() <= row_tol {
                let n = row.len() as f64;
                *avg_cy = (*avg_cy * n + cy) / (n + 1.0);
                row.push(word);
                continue;
            }
        }
        lines.push((cy, vec![word]));
    }

    for (_, row) in &mut lines {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    lines.into_iter().map(|(_, row)| row).collect()
}

#[derive(Debug, Clone)]
struct CellChunk {
    x_start: f64,
    x_end: f64,
    text: String,
}

pub fn extract_table_from_words(words: &[OcrWord]) -> Vec<Vec<String>> {
    if words.is_empty() {
        return Vec::new();
    }
    let median_h = median_word_height(words);
    let space_gap = (median_h * 0.85).max(8.0);
    let lines = group_words_into_lines(words);

    let mut row_chunks: Vec<Vec<CellChunk>> = Vec::with_capacity(lines.len());
    for line in lines {
        let mut chunks: Vec<CellChunk> = Vec::new();
        for word in line {
            let text = word.text.trim();
            if text.is_empty() {
                continue;
            }
            let x_start = word.x;
            let x_end = word.x + word.width.max(0.0);
            if let Some(prev) = chunks.last_mut() {
                if x_start - prev.x_end <= space_gap {
                    prev.x_end = prev.x_end.max(x_end);
                    prev.text.push(' ');
                    prev.text.push_str(text);
                    continue;
                }
            }
            chunks.push(CellChunk {
                x_start,
                x_end,
                text: text.to_string(),
            });
        }
        if !chunks.is_empty() {
            row_chunks.push(chunks);
        }
    }

    if row_chunks.is_empty() {
        return Vec::new();
    }

    // Build column intervals from all chunks sorted by x_start so sparse rows align.
    let mut all_chunks: Vec<&CellChunk> = row_chunks.iter().flatten().collect();
    all_chunks.sort_by(|a, b| a.x_start.total_cmp(&b.x_start));

    let col_snap_tol = (median_h * 1.1).max(12.0);
    let mut col_ranges: Vec<(f64, f64)> = Vec::new();
    for chunk in all_chunks {
        let mut assigned = None;
        for (idx, (c_start, c_end)) in col_ranges.iter().enumerate() {
            let overlaps = chunk.x_start <= *c_end + 2.0 && chunk.x_end >= *c_start - 2.0;
            let near_start = (chunk.x_start - *c_start).abs() <= col_snap_tol;
            if overlaps || near_start {
                assigned = Some(idx);
                break;
            }
        }
        if let Some(idx) = assigned {
            col_ranges[idx].0 = col_ranges[idx].0.min(chunk.x_start);
            col_ranges[idx].1 = col_ranges[idx].1.max(chunk.x_end);
        } else {
            col_ranges.push((chunk.x_start, chunk.x_end));
        }
    }
    col_ranges.sort_by(|a, b| a.0.total_cmp(&b.0));

    let num_cols = col_ranges.len();
    let mut table = Vec::with_capacity(row_chunks.len());

    for chunks in row_chunks {
        let mut row = vec![String::new(); num_cols];
        for chunk in chunks {
            let mut best_col = 0usize;
            let mut best_dist = f64::MAX;
            for (idx, (c_start, c_end)) in col_ranges.iter().enumerate() {
                let overlaps = chunk.x_start <= *c_end + 2.0 && chunk.x_end >= *c_start - 2.0;
                let dist = if overlaps {
                    0.0
                } else {
                    (chunk.x_start - *c_start).abs()
                };
                if dist < best_dist {
                    best_dist = dist;
                    best_col = idx;
                }
            }
            while best_col < num_cols && !row[best_col].is_empty() {
                best_col += 1;
            }
            if best_col >= num_cols {
                row.push(chunk.text);
            } else {
                row[best_col] = chunk.text;
            }
        }
        table.push(row);
    }

    let max_cols = table.iter().map(Vec::len).max().unwrap_or(0);
    for row in &mut table {
        row.resize(max_cols, String::new());
    }
    table
}

fn quote_rfc4180_field(field: &str, delimiter: char) -> String {
    let needs_quotes = field.contains(delimiter)
        || field.contains('"')
        || field.contains('\n')
        || field.contains('\r');
    if !needs_quotes {
        return field.to_string();
    }
    let escaped = field.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

pub fn export_table_delimited(rows: &[Vec<String>], delimiter: char) -> String {
    let sep = delimiter.to_string();
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| quote_rfc4180_field(cell, delimiter))
                .collect::<Vec<_>>()
                .join(&sep)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[tauri::command]
pub fn extract_table_delimited(words: Vec<OcrWord>, delimiter: Option<String>) -> String {
    let delim = delimiter
        .as_deref()
        .and_then(|d| d.chars().next())
        .unwrap_or(',');
    let rows = extract_table_from_words(&words);
    export_table_delimited(&rows, delim)
}

fn estimate_char_width(words: &[OcrWord], fallback_h: f64) -> f64 {
    let mut widths: Vec<f64> = words
        .iter()
        .filter_map(|w| {
            let count = w.text.trim().chars().count();
            if count > 0 && w.width > 0.0 {
                Some(w.width / count as f64)
            } else {
                None
            }
        })
        .collect();
    if widths.is_empty() {
        return (fallback_h * 0.55).max(6.0);
    }
    widths.sort_by(|a, b| a.total_cmp(b));
    widths[widths.len() / 2].max(3.0)
}

#[tauri::command]
pub fn format_code_preserving_indent(words: Vec<OcrWord>) -> String {
    if words.is_empty() {
        return String::new();
    }
    let median_h = median_word_height(&words);
    let char_w = estimate_char_width(&words, median_h);
    let lines = group_words_into_lines(&words);

    let min_x = lines
        .iter()
        .filter_map(|line| line.first().map(|w| w.x))
        .fold(f64::INFINITY, f64::min);
    let base_x = if min_x.is_finite() { min_x } else { 0.0 };

    let mut out_lines = Vec::with_capacity(lines.len());
    for line in lines {
        let Some(first) = line.first() else {
            continue;
        };
        let indent_px = (first.x - base_x).max(0.0);
        let indent_spaces = (indent_px / char_w).round() as usize;

        let mut buf = " ".repeat(indent_spaces);
        let mut prev_end = first.x;
        for (idx, word) in line.iter().enumerate() {
            let text = word.text.trim();
            if text.is_empty() {
                continue;
            }
            if idx > 0 {
                let gap = (word.x - prev_end).max(0.0);
                let spaces = if gap <= char_w * 1.8 {
                    1
                } else {
                    ((gap / char_w).round() as usize).max(1)
                };
                buf.push_str(&" ".repeat(spaces));
            }
            buf.push_str(text);
            prev_end = word.x + word.width.max(0.0);
        }
        out_lines.push(buf);
    }
    out_lines.join("\n")
}

pub fn reorder_items<T: Clone>(items: &[T], order: &[usize]) -> Vec<T> {
    let mut used = vec![false; items.len()];
    let mut out = Vec::with_capacity(items.len());
    for &idx in order {
        if idx < items.len() && !used[idx] {
            used[idx] = true;
            out.push(items[idx].clone());
        }
    }
    for (idx, item) in items.iter().enumerate() {
        if !used[idx] {
            out.push(item.clone());
        }
    }
    out
}

#[tauri::command]
pub fn reorder_ocr_blocks(blocks: Vec<OcrWord>, order: Vec<usize>) -> Vec<OcrWord> {
    reorder_items(&blocks, &order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn w(text: &str, x: f64, y: f64, width: f64, height: f64) -> OcrWord {
        OcrWord {
            text: text.into(),
            x,
            y,
            width,
            height,
            confidence: 95.0,
        }
    }

    fn sample_doc(tag: &str, text: &str) -> OcrDocument {
        OcrDocument {
            words: vec![w(text, 1.0, 2.0, 10.0, 5.0)],
            language_tag: tag.into(),
        }
    }

    #[tokio::test]
    async fn disabled_lens_uses_tesseract_directly() {
        let doc = ocr_with_providers(
            false,
            || async { panic!("lens should not be invoked when disabled") },
            || Ok(sample_doc("eng", "local")),
        )
        .await
        .unwrap();
        assert_eq!(doc.language_tag, "eng");
        assert_eq!(doc.words[0].text, "local");
    }

    #[tokio::test]
    async fn enabled_lens_returns_lens_words_when_non_empty() {
        let doc = ocr_with_providers(
            true,
            || async { Ok(sample_doc("lens", "cloud")) },
            || panic!("tesseract fallback should not run when lens succeeds"),
        )
        .await
        .unwrap();
        assert_eq!(doc.language_tag, "lens");
        assert_eq!(doc.words[0].text, "cloud");
    }

    #[tokio::test]
    async fn enabled_lens_falls_back_to_tesseract_on_error_or_empty() {
        let on_err = ocr_with_providers(
            true,
            || async { Err("network down".into()) },
            || Ok(sample_doc("eng", "fallback-err")),
        )
        .await
        .unwrap();
        assert_eq!(on_err.words[0].text, "fallback-err");

        let on_empty = ocr_with_providers(
            true,
            || async {
                Ok(OcrDocument {
                    words: vec![],
                    language_tag: "lens".into(),
                })
            },
            || Ok(sample_doc("eng", "fallback-empty")),
        )
        .await
        .unwrap();
        assert_eq!(on_empty.words[0].text, "fallback-empty");
    }

    #[test]
    fn normalizes_per_capture_lang_tag() {
        assert_eq!(normalize_ocr_lang_tag(""), "eng");
        assert_eq!(normalize_ocr_lang_tag("   "), "eng");
        assert_eq!(normalize_ocr_lang_tag(" jpn+eng "), "jpn+eng");
    }

    #[test]
    fn scans_tessdata_dirs_and_skips_osd() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("zeroflow_tessdata_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("eng.traineddata"), b"").unwrap();
        fs::write(dir.join("por.traineddata"), b"").unwrap();
        fs::write(dir.join("osd.traineddata"), b"").unwrap();
        fs::write(dir.join("pdf.ttf"), b"").unwrap();

        let langs = scan_tessdata_dirs(&[dir.clone()]);
        assert_eq!(langs, vec!["eng", "por"]);
        assert!(missing_language_guidance("jpn").contains("jpn.traineddata"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_tesseract_tsv_with_confidence() {
        let tsv = "\
level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext
4\t1\t1\t1\t1\t0\t10\t20\t200\t20\t-1\t
5\t1\t1\t1\t1\t1\t10\t20\t50\t18\t92.5\tHello
5\t1\t1\t1\t1\t2\t68\t20\t55\t18\t84\tWorld
5\t1\t1\t1\t1\t3\t130\t20\t10\t18\t-1\t
";
        let words = parse_tesseract_tsv(tsv);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello");
        assert_eq!(words[0].x, 10.0);
        assert_eq!(words[0].y, 20.0);
        assert!((words[0].confidence - 92.5).abs() < 0.01);
        assert_eq!(words[1].text, "World");
        assert!((words[1].confidence - 84.0).abs() < 0.01);
    }

    #[test]
    fn extracts_table_and_exports_rfc4180() {
        let words = vec![
            w("Name", 10.0, 10.0, 40.0, 14.0),
            w("Age", 140.0, 10.0, 30.0, 14.0),
            w("Note", 240.0, 10.0, 40.0, 14.0),
            w("Alice", 10.0, 35.0, 42.0, 14.0),
            w("30", 140.0, 35.0, 18.0, 14.0),
            w("Says", 240.0, 35.0, 35.0, 14.0),
            w("\"hi,\"", 280.0, 35.0, 32.0, 14.0),
            w("Bob", 10.0, 60.0, 30.0, 14.0),
            w("Remote", 240.0, 60.0, 55.0, 14.0),
        ];

        let table = extract_table_from_words(&words);
        assert_eq!(
            table,
            vec![
                vec!["Name", "Age", "Note"],
                vec!["Alice", "30", "Says \"hi,\""],
                vec!["Bob", "", "Remote"],
            ]
        );

        let csv = export_table_delimited(&table, ',');
        assert_eq!(
            csv,
            "Name,Age,Note\nAlice,30,\"Says \"\"hi,\"\"\"\nBob,,Remote"
        );
        let tsv = export_table_delimited(&table, '\t');
        assert_eq!(
            tsv,
            "Name\tAge\tNote\nAlice\t30\t\"Says \"\"hi,\"\"\"\nBob\t\tRemote"
        );
    }

    #[test]
    fn formats_code_preserving_indentation() {
        // Monospace char width = 10px: 20px indent -> 2 spaces, 40px -> 4 spaces.
        let words = vec![
            w("fn", 20.0, 10.0, 20.0, 14.0),
            w("main()", 50.0, 10.0, 60.0, 14.0),
            w("{", 120.0, 10.0, 10.0, 14.0),
            w("let", 60.0, 30.0, 30.0, 14.0),
            w("x", 100.0, 30.0, 10.0, 14.0),
            w("=", 120.0, 30.0, 10.0, 14.0),
            w("1;", 140.0, 30.0, 20.0, 14.0),
            w("}", 20.0, 50.0, 10.0, 14.0),
        ];
        let code = format_code_preserving_indent(words);
        assert_eq!(code, "fn main() {\n    let x = 1;\n}");
    }

    #[test]
    fn reorders_ocr_blocks_safely() {
        let blocks = vec![
            w("first", 0.0, 0.0, 10.0, 10.0),
            w("second", 0.0, 20.0, 10.0, 10.0),
            w("third", 0.0, 40.0, 10.0, 10.0),
        ];
        // Duplicate index 1 and out-of-bounds 99 are ignored; missing 0 is appended.
        let reordered = reorder_ocr_blocks(blocks, vec![2, 1, 1, 99]);
        let texts: Vec<&str> = reordered.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, vec!["third", "second", "first"]);
    }
}
