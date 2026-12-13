// OCR via Tesseract (leptess). Port of reference/CTS/TextRecognition/*.
// The original uses Windows.Media.Ocr; here we wrap Tesseract and produce the
// same OcrDocument shape: words with bounding boxes, so the TS hit-tester
// (OcrTextHitTester port) works unchanged.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrDocument {
    pub words: Vec<OcrWord>,
    pub language_tag: String,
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

fn run_ocr_bytes(bytes: &[u8], lang_tag: &str) -> Result<OcrDocument, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("decode image: {e}"))?;
    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;

    // Empty lang_tag means Tesseract default (eng).
    let lang = if lang_tag.trim().is_empty() {
        "eng".to_string()
    } else {
        lang_tag.trim().to_string()
    };

    let mut api = leptess::LepTess::new(None, &lang).map_err(|e| {
        format!("tesseract init ({lang}): {e} - install tesseract-ocr and the traineddata for this language")
    })?;
    api.set_image_from_mem(&png)
        .map_err(|e| format!("tesseract set image: {e}"))?;
    // Screenshot crops are small: single block, no OSD.
    let _ = api.set_variable(leptess::Variable::TesseditPagesegMode, "6");
    // Assume ~150 dpi so Tesseract skips its tiny-image heuristics.
    api.set_fallback_source_resolution(150);

    // get_word_str_box_text returns "makebox" format:
    // "text x1 y_bottom x2 y_top 0" per word (y coords bottom-up, origin at bottom-left).
    let tsv = api
        .get_word_str_box_text(0)
        .map_err(|e| format!("tesseract tsv: {e}"))?;
    eprintln!("zeroflow: ocr makebox[:400] {}", &tsv[..tsv.len().min(400)]);
    if tsv.trim().is_empty() {
        eprintln!("zeroflow: ocr tsv empty, falling back to plain text");
        let full = api.get_utf8_text().map_err(|e| format!("tesseract text: {e}"))?;
        eprintln!("zeroflow: ocr plain text: {:?}", &full[..full.len().min(80)]);
    }
    let mut words = Vec::new();
    // Format observed from leptess get_word_str_box_text:
    //   "WordStr x1 y_bottom x2 y_top 0 #<full line text>"
    // (y coords bottom-up, origin bottom-left; text follows a '#' column).
    // CSS coords: origin top-left.
    let img_h = api.get_image_dimensions().map(|(_, h)| h as f64).unwrap_or(1.0);
    for line in tsv.lines() {
        let (coord_part, text) = match line.split_once('#') {
            Some((c, t)) => (c, t.trim()),
            None => continue,
        };
        if text.is_empty() {
            continue;
        }
        let cols: Vec<&str> = coord_part.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let (Ok(x1), Ok(y_bot), Ok(x2), Ok(y_top)) = (
            cols[1].parse::<f64>(),
            cols[2].parse::<f64>(),
            cols[3].parse::<f64>(),
            cols[4].parse::<f64>(),
        ) else {
            continue;
        };
        // makebox y grows upwards: y_top > y_bot. CSS y of the word's top edge.
        let y = img_h - y_top;
        let height = y_top - y_bot;
        if height < 1.0 {
            continue;
        }
        words.push(OcrWord {
            text: text.to_string(),
            x: x1,
            y,
            width: x2 - x1,
            height,
        });
    }
    eprintln!("zeroflow: ocr {} words (lang {lang})", words.len());
    Ok(OcrDocument { words, language_tag: lang })
}

#[cfg(test)]
mod tests {
    use super::{ocr_with_providers, OcrDocument, OcrWord};

    fn sample_doc(tag: &str, text: &str) -> OcrDocument {
        OcrDocument {
            words: vec![OcrWord {
                text: text.into(),
                x: 1.0,
                y: 2.0,
                width: 10.0,
                height: 5.0,
            }],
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
}
