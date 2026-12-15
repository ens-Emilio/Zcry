use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

static ACTIVE_TTS_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtsBackend {
    SpdSay,
    EspeakNg,
    Espeak,
}

impl TtsBackend {
    pub fn binary_name(self) -> &'static str {
        match self {
            Self::SpdSay => "spd-say",
            Self::EspeakNg => "espeak-ng",
            Self::Espeak => "espeak",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtsVoice {
    pub name: String,
    pub language: String,
    pub gender: String,
    pub backend: String,
}

fn active_child_lock() -> &'static Mutex<Option<Child>> {
    ACTIVE_TTS_CHILD.get_or_init(|| Mutex::new(None))
}

fn command_in_path(binary: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let candidate = dir.join(binary);
        candidate.is_file()
    })
}

pub fn detect_tts_backend() -> Option<TtsBackend> {
    if command_in_path("spd-say") {
        Some(TtsBackend::SpdSay)
    } else if command_in_path("espeak-ng") {
        Some(TtsBackend::EspeakNg)
    } else if command_in_path("espeak") {
        Some(TtsBackend::Espeak)
    } else {
        None
    }
}

pub fn normalize_tts_lang(lang: Option<&str>) -> Option<String> {
    let trimmed = lang?.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return None;
    }
    Some(trimmed.replace('_', "-").to_ascii_lowercase())
}

pub fn build_tts_command_args(
    backend: TtsBackend,
    text: &str,
    lang: Option<&str>,
) -> Vec<String> {
    let mut args = Vec::new();
    let norm_lang = normalize_tts_lang(lang);
    match backend {
        TtsBackend::SpdSay => {
            // --wait keeps the child alive while speaking so stop_speaking() can track/kill it.
            args.push("--wait".to_string());
            if let Some(l) = norm_lang {
                args.push("-l".to_string());
                args.push(l);
            }
            args.push("--".to_string());
            args.push(text.to_string());
        }
        TtsBackend::EspeakNg | TtsBackend::Espeak => {
            if let Some(l) = norm_lang {
                args.push("-v".to_string());
                args.push(l);
            }
            args.push("--".to_string());
            args.push(text.to_string());
        }
    }
    args
}

#[tauri::command]
pub fn speak_text(text: String, lang: Option<String>) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("nothing to speak".to_string());
    }

    stop_speaking()?;

    let backend = detect_tts_backend().ok_or_else(|| {
        "No Linux TTS engine found (install speech-dispatcher 'spd-say' or 'espeak-ng')"
            .to_string()
    })?;

    let args = build_tts_command_args(backend, trimmed, lang.as_deref());
    let child = Command::new(backend.binary_name())
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed to launch {}: {e}", backend.binary_name()))?;

    let mut guard = active_child_lock()
        .lock()
        .map_err(|_| "tts state lock poisoned".to_string())?;
    *guard = Some(child);

    Ok(backend.binary_name().to_string())
}

#[tauri::command]
pub fn stop_speaking() -> Result<(), String> {
    let mut guard = active_child_lock()
        .lock()
        .map_err(|_| "tts state lock poisoned".to_string())?;
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(guard);

    if command_in_path("spd-say") {
        let _ = Command::new("spd-say")
            .arg("-C")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok(())
}

pub fn parse_espeak_voices(output: &str, backend: &str) -> Vec<TtsVoice> {
    let mut voices = Vec::new();
    for (idx, line) in output.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if idx == 0 && trimmed.starts_with("Pty") {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let language = cols[1].to_string();
        let age_gender = cols[2];
        let gender = age_gender
            .split('/')
            .nth(1)
            .unwrap_or(age_gender)
            .to_string();
        let name = cols[3].replace('_', " ");
        voices.push(TtsVoice {
            name,
            language,
            gender,
            backend: backend.to_string(),
        });
    }
    voices
}

pub fn parse_spd_voices(output: &str) -> Vec<TtsVoice> {
    let mut voices = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("NAME")
            || trimmed.starts_with("---")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() >= 2 {
            voices.push(TtsVoice {
                name: cols[0].to_string(),
                language: cols[1].to_string(),
                gender: cols.get(2).copied().unwrap_or("unknown").to_string(),
                backend: "spd-say".to_string(),
            });
        }
    }
    voices
}

#[tauri::command]
pub fn list_tts_voices() -> Result<Vec<TtsVoice>, String> {
    let mut voices = Vec::new();

    if command_in_path("spd-say") {
        if let Ok(out) = Command::new("spd-say")
            .arg("--list-synthesis-voices")
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                voices.extend(parse_spd_voices(&text));
            }
        }
    }

    for backend in ["espeak-ng", "espeak"] {
        if command_in_path(backend) {
            if let Ok(out) = Command::new(backend).arg("--voices").output() {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    voices.extend(parse_espeak_voices(&text, backend));
                    break;
                }
            }
        }
    }

    Ok(voices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_args_built_per_backend() {
        let spd_args = build_tts_command_args(TtsBackend::SpdSay, "-hello", Some("pt_BR"));
        assert_eq!(spd_args, vec!["--wait", "-l", "pt-br", "--", "-hello"]);

        let espeak_args = build_tts_command_args(TtsBackend::EspeakNg, "hello", Some("auto"));
        assert_eq!(espeak_args, vec!["--", "hello"]);

        let espeak_lang = build_tts_command_args(TtsBackend::Espeak, "hola", Some("es"));
        assert_eq!(espeak_lang, vec!["-v", "es", "--", "hola"]);
    }

    #[test]
    fn empty_text_returns_error() {
        let err = speak_text("   ".into(), None).unwrap_err();
        assert!(err.contains("nothing to speak"));
    }

    #[test]
    fn parses_espeak_and_spd_voice_tables() {
        let espeak_sample = "\
Pty Language       Age/Gender VoiceName          File                 Other Languages
 5  af              --/M      Afrikaans          gmw/af
 5  en-us           --/F      English_(America)  gmw/en-US
";
        let voices = parse_espeak_voices(espeak_sample, "espeak-ng");
        assert_eq!(voices.len(), 2);
        assert_eq!(voices[0].language, "af");
        assert_eq!(voices[0].gender, "M");
        assert_eq!(voices[0].name, "Afrikaans");
        assert_eq!(voices[1].language, "en-us");
        assert_eq!(voices[1].gender, "F");
        assert_eq!(voices[1].name, "English (America)");

        let spd_sample = "\
NAME            LANGUAGE        VARIANT
kal_diphone     en-US           male1
";
        let spd = parse_spd_voices(spd_sample);
        assert_eq!(spd.len(), 1);
        assert_eq!(spd[0].name, "kal_diphone");
        assert_eq!(spd[0].language, "en-US");
        assert_eq!(spd[0].gender, "male1");
        assert_eq!(spd[0].backend, "spd-say");
    }

    #[test]
    fn stop_speaking_succeeds_when_idle() {
        assert!(stop_speaking().is_ok());
    }
}
