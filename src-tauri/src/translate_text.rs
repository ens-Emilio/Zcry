// LibreTranslate text translation: translates OCR'd text, free and
// self-hostable. Endpoint configurable via settings/LIBRETRANSLATE_URL.
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::translation_store::{
    apply_glossary, detect_active_app_name, load_app_rules, load_glossary, lookup_tm,
    lookup_tm_in, resolve_app_target_lang, save_tm, save_tm_in, GlossaryEntry, TmEntry,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslatedSegment {
    pub original: String,
    pub translated: String,
    pub glossary_applied: bool,
    pub from_memory: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineTranslationStatus {
    pub available: bool,
    pub provider: Option<String>,
    pub libretranslate_local_reachable: bool,
    pub libretranslate_url: String,
    pub argos_translate_available: bool,
    pub trans_cli_available: bool,
    pub details: String,
}

pub fn resolve_source_lang(source_lang: Option<&str>) -> String {
    match source_lang.map(str::trim).filter(|s| !s.is_empty()) {
        Some(lang) => lang.to_string(),
        None => "auto".to_string(),
    }
}

const DEFAULT_LOCAL_LIBRETRANSLATE_URL: &str = "http://127.0.0.1:5000/translate";
const DEFAULT_REMOTE_LIBRETRANSLATE_URL: &str = "https://libretranslate.com/translate";

fn configured_libretranslate_url() -> Option<String> {
    std::env::var("LIBRETRANSLATE_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn build_local_libretranslate_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(500))
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn resolve_effective_target_lang(target_lang: Option<&str>) -> String {
    if let Some(explicit) = target_lang.map(str::trim).filter(|s| !s.is_empty()) {
        return explicit.to_string();
    }
    let rules = load_app_rules();
    if !rules.is_empty() {
        let app = detect_active_app_name();
        if let Some(rule_lang) = resolve_app_target_lang(app.as_deref(), &rules) {
            return rule_lang;
        }
    }
    let settings = crate::settings::load();
    crate::settings::resolve_translation_target_language(None, &settings)
}

async fn call_libretranslate(
    client: &reqwest::Client,
    endpoint: &str,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String, String> {
    let resp = client
        .post(endpoint)
        .json(&json!({
            "q": text,
            "source": source,
            "target": target,
            "format": "text",
        }))
        .send()
        .await
        .map_err(|e| format!("LibreTranslate request failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!(
            "LibreTranslate returned {}: {}",
            status,
            &body[..body.len().min(200)]
        ));
    }

    let parsed: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("bad LibreTranslate response: {e}"))?;
    parsed
        .get("translatedText")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "LibreTranslate response missing translatedText".to_string())
}

fn build_argos_args(source: &str, target: &str) -> Option<Vec<String>> {
    if source.eq_ignore_ascii_case("auto") {
        return None;
    }
    Some(vec![
        "--from".to_string(),
        source.to_string(),
        "--to".to_string(),
        target.to_string(),
    ])
}

fn build_trans_args(source: &str, target: &str, text: &str) -> Vec<String> {
    let pair = if source.eq_ignore_ascii_case("auto") {
        format!(":{target}")
    } else {
        format!("{source}:{target}")
    };
    vec![
        "-b".to_string(),
        "-no-ansi".to_string(),
        pair,
        "--".to_string(),
        text.to_string(),
    ]
}

async fn run_cli_translator(
    bin: PathBuf,
    args: Vec<String>,
    stdin_text: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if stdin_text.is_some() {
            cmd.stdin(Stdio::piped());
        } else {
            cmd.stdin(Stdio::null());
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to start {}: {e}", bin.display()))?;

        if let Some(input) = stdin_text {
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(input.as_bytes())
                    .map_err(|e| format!("failed writing stdin to {}: {e}", bin.display()))?;
            }
        }

        let output = child
            .wait_with_output()
            .map_err(|e| format!("failed waiting for {}: {e}", bin.display()))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!(
                "{} exited with {}: {}",
                bin.display(),
                output.status,
                err
            ));
        }

        let translated = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if translated.is_empty() {
            return Err(format!("{} produced empty output", bin.display()));
        }
        Ok(translated)
    })
    .await
    .map_err(|e| format!("translator task panicked: {e}"))?
}

async fn call_argos_if_available(
    bin: Option<&Path>,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String, String> {
    let Some(bin) = bin else {
        return Err("argos-translate not installed".into());
    };
    let Some(args) = build_argos_args(source, target) else {
        return Err("argos-translate requires explicit source language".into());
    };
    run_cli_translator(bin.to_path_buf(), args, Some(text.to_string())).await
}

async fn call_trans_if_available(
    bin: Option<&Path>,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String, String> {
    let Some(bin) = bin else {
        return Err("trans CLI not installed".into());
    };
    let args = build_trans_args(source, target, text);
    run_cli_translator(bin.to_path_buf(), args, None).await
}

#[allow(clippy::too_many_arguments)]
async fn execute_translation_with_backends(
    client: &reqwest::Client,
    local_client: &reqwest::Client,
    configured_url: Option<&str>,
    local_url: &str,
    remote_url: &str,
    argos_bin: Option<&Path>,
    trans_bin: Option<&Path>,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String, String> {
    if let Some(url) = configured_url {
        return call_libretranslate(client, url, text, source, target).await;
    }

    let local_err = match call_libretranslate(local_client, local_url, text, source, target).await
    {
        Ok(translated) => return Ok(translated),
        Err(e) => e,
    };

    if let Ok(translated) = call_argos_if_available(argos_bin, text, source, target).await {
        return Ok(translated);
    }

    if let Ok(translated) = call_trans_if_available(trans_bin, text, source, target).await {
        return Ok(translated);
    }

    call_libretranslate(client, remote_url, text, source, target)
        .await
        .map_err(|remote_err| format!("{remote_err} (local fallback failed: {local_err})"))
}

#[tauri::command]
pub async fn translate_text(
    text: String,
    source_lang: Option<String>,
    target_lang: Option<String>,
) -> Result<serde_json::Value, String> {
    let text_trim = text.trim().to_string();
    if text_trim.is_empty() {
        return Err("nothing to translate".into());
    }
    let source = resolve_source_lang(source_lang.as_deref());
    let target = resolve_effective_target_lang(target_lang.as_deref());
    let glossary = load_glossary();

    if let Some(tm_hit) = lookup_tm(text_trim.clone(), source.clone(), target.clone()) {
        let (final_text, glossary_applied) =
            apply_glossary(&tm_hit.target_text, &glossary, &source, &target);
        return Ok(json!({
            "translatedText": final_text,
            "sourceLang": source,
            "targetLang": target,
            "glossaryApplied": glossary_applied,
            "fromMemory": true,
        }));
    }

    let configured_url = configured_libretranslate_url();
    let argos_bin = find_cli_in_path("argos-translate");
    let trans_bin = find_cli_in_path("trans");
    let client = reqwest::Client::new();
    let local_client = build_local_libretranslate_client();
    let (prepared, pre_applied) = apply_glossary(&text_trim, &glossary, &source, &target);
    let mt_out = execute_translation_with_backends(
        &client,
        &local_client,
        configured_url.as_deref(),
        DEFAULT_LOCAL_LIBRETRANSLATE_URL,
        DEFAULT_REMOTE_LIBRETRANSLATE_URL,
        argos_bin.as_deref(),
        trans_bin.as_deref(),
        &prepared,
        &source,
        &target,
    )
    .await?;
    let (final_text, post_applied) = apply_glossary(&mt_out, &glossary, &source, &target);
    let glossary_applied = pre_applied || post_applied;

    let _ = save_tm(TmEntry {
        source_text: text_trim,
        target_text: final_text.clone(),
        source_lang: source.clone(),
        target_lang: target.clone(),
    });

    Ok(json!({
        "translatedText": final_text,
        "sourceLang": source,
        "targetLang": target,
        "glossaryApplied": glossary_applied,
        "fromMemory": false,
    }))
}

pub async fn translate_segments_with<F, Fut>(
    segments: Vec<String>,
    source_lang: &str,
    target_lang: &str,
    glossary: &[GlossaryEntry],
    tm_path: Option<&Path>,
    mut translator: F,
) -> Result<Vec<TranslatedSegment>, String>
where
    F: FnMut(String, String, String) -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let mut results = Vec::with_capacity(segments.len());

    for original in segments {
        let trimmed = original.trim();
        if trimmed.is_empty() {
            results.push(TranslatedSegment {
                original,
                translated: String::new(),
                glossary_applied: false,
                from_memory: false,
            });
            continue;
        }

        let tm_hit = match tm_path {
            Some(path) => lookup_tm_in(path, trimmed, source_lang, target_lang),
            None => lookup_tm(
                trimmed.to_string(),
                source_lang.to_string(),
                target_lang.to_string(),
            ),
        };
        if let Some(hit) = tm_hit {
            let (final_text, glossary_applied) =
                apply_glossary(&hit.target_text, glossary, source_lang, target_lang);
            results.push(TranslatedSegment {
                original,
                translated: final_text,
                glossary_applied,
                from_memory: true,
            });
            continue;
        }

        let (prepared, pre_applied) = apply_glossary(trimmed, glossary, source_lang, target_lang);
        let mt_out = translator(
            prepared,
            source_lang.to_string(),
            target_lang.to_string(),
        )
        .await?;
        let (final_text, post_applied) =
            apply_glossary(&mt_out, glossary, source_lang, target_lang);
        let glossary_applied = pre_applied || post_applied;

        let entry = TmEntry {
            source_text: trimmed.to_string(),
            target_text: final_text.clone(),
            source_lang: source_lang.to_string(),
            target_lang: target_lang.to_string(),
        };
        match tm_path {
            Some(path) => {
                let _ = save_tm_in(path, entry);
            }
            None => {
                let _ = save_tm(entry);
            }
        }

        results.push(TranslatedSegment {
            original,
            translated: final_text,
            glossary_applied,
            from_memory: false,
        });
    }

    Ok(results)
}

#[tauri::command]
pub async fn translate_segments(
    segments: Vec<String>,
    source_lang: Option<String>,
    target_lang: Option<String>,
) -> Result<Vec<TranslatedSegment>, String> {
    let source = resolve_source_lang(source_lang.as_deref());
    let target = resolve_effective_target_lang(target_lang.as_deref());
    let glossary = load_glossary();
    let configured_url = configured_libretranslate_url();
    let argos_bin = find_cli_in_path("argos-translate");
    let trans_bin = find_cli_in_path("trans");
    let client = reqwest::Client::new();
    let local_client = build_local_libretranslate_client();

    translate_segments_with(segments, &source, &target, &glossary, None, |q, s, t| {
        let client = &client;
        let local_client = &local_client;
        let configured_url = configured_url.as_deref();
        let argos_bin = argos_bin.as_deref();
        let trans_bin = trans_bin.as_deref();
        async move {
            execute_translation_with_backends(
                client,
                local_client,
                configured_url,
                DEFAULT_LOCAL_LIBRETRANSLATE_URL,
                DEFAULT_REMOTE_LIBRETRANSLATE_URL,
                argos_bin,
                trans_bin,
                &q,
                &s,
                &t,
            )
            .await
        }
    })
    .await
}

pub fn is_local_endpoint(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .unwrap_or(&lower);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0")
}

fn languages_probe_url(translate_url: &str) -> String {
    let trimmed = translate_url.trim().trim_end_matches('/');
    if let Some(prefix) = trimmed.strip_suffix("/translate") {
        format!("{prefix}/languages")
    } else {
        format!("{trimmed}/languages")
    }
}

fn find_cli_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|dir| dir.join(binary))
        .find(|candidate| candidate.is_file())
}

fn cli_in_path(binary: &str) -> bool {
    find_cli_in_path(binary).is_some()
}

pub fn evaluate_offline_status(
    local_lt_reachable: bool,
    lt_url: String,
    argos_available: bool,
    trans_available: bool,
) -> OfflineTranslationStatus {
    let provider = if local_lt_reachable {
        Some("libretranslate-local".to_string())
    } else if argos_available {
        Some("argos-translate".to_string())
    } else if trans_available {
        Some("trans".to_string())
    } else {
        None
    };

    let available = provider.is_some();
    let details = match provider.as_deref() {
        Some("libretranslate-local") => {
            format!("Local LibreTranslate reachable at {lt_url}")
        }
        Some("argos-translate") => "Offline argos-translate CLI is available".to_string(),
        Some("trans") => "translate-shell (trans) CLI is available".to_string(),
        _ => "No offline translation engine detected (start local LibreTranslate on 127.0.0.1:5000 or install argos-translate / trans)".to_string(),
    };

    OfflineTranslationStatus {
        available,
        provider,
        libretranslate_local_reachable: local_lt_reachable,
        libretranslate_url: lt_url,
        argos_translate_available: argos_available,
        trans_cli_available: trans_available,
        details,
    }
}

#[tauri::command]
pub async fn check_offline_translation_status() -> OfflineTranslationStatus {
    let configured = std::env::var("LIBRETRANSLATE_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let local_url = match configured {
        Some(ref u) if is_local_endpoint(u) => u.clone(),
        _ => "http://127.0.0.1:5000/translate".to_string(),
    };

    let probe_url = languages_probe_url(&local_url);
    let local_lt_reachable = match reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
    {
        Ok(client) => client
            .get(&probe_url)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false),
        Err(_) => false,
    };

    let argos_available = cli_in_path("argos-translate");
    let trans_available = cli_in_path("trans");

    evaluate_offline_status(local_lt_reachable, local_url, argos_available, trans_available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_tm_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("zeroflow_translate_{name}_{nanos}.json"))
    }

    #[test]
    fn source_lang_defaults_to_auto_and_honors_manual_override() {
        assert_eq!(resolve_source_lang(None), "auto");
        assert_eq!(resolve_source_lang(Some("")), "auto");
        assert_eq!(resolve_source_lang(Some("   ")), "auto");
        assert_eq!(resolve_source_lang(Some(" ja ")), "ja");
    }

    #[tokio::test]
    async fn translate_segments_aligns_applies_glossary_and_uses_tm() {
        let tm_path = temp_tm_path("segments");
        let glossary = vec![GlossaryEntry {
            source: "ZeroFlow".into(),
            target: "ZF".into(),
            lang_pair: "en->pt".into(),
        }];
        let calls = Arc::new(AtomicUsize::new(0));

        let segments = vec![
            "Use ZeroFlow now".to_string(),
            "   ".to_string(),
            "Hello".to_string(),
        ];

        let calls_ref = calls.clone();
        let first = translate_segments_with(
            segments.clone(),
            "en",
            "pt",
            &glossary,
            Some(&tm_path),
            move |q, src, dst| {
                let c = calls_ref.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(src, "en");
                    assert_eq!(dst, "pt");
                    Ok(format!("PT:{q}"))
                }
            },
        )
        .await
        .unwrap();

        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(first.len(), 3);
        assert_eq!(first[0].original, "Use ZeroFlow now");
        assert_eq!(first[0].translated, "PT:Use ZF now");
        assert!(first[0].glossary_applied);
        assert!(!first[0].from_memory);

        assert_eq!(first[1].translated, "");
        assert!(!first[1].from_memory);

        assert_eq!(first[2].translated, "PT:Hello");
        assert!(!first[2].glossary_applied);
        assert!(!first[2].from_memory);

        // Second pass hits TM and does not invoke translator again.
        let calls_ref2 = calls.clone();
        let second = translate_segments_with(
            vec!["Use ZeroFlow now".to_string()],
            "en",
            "pt",
            &glossary,
            Some(&tm_path),
            move |_, _, _| {
                let c = calls_ref2.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    Ok("should-not-run".into())
                }
            },
        )
        .await
        .unwrap();

        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(second[0].translated, "PT:Use ZF now");
        assert!(second[0].from_memory);

        let _ = std::fs::remove_file(&tm_path);
    }

    #[test]
    fn offline_status_evaluates_local_and_cli_providers() {
        assert!(is_local_endpoint("http://127.0.0.1:5000/translate"));
        assert!(is_local_endpoint("http://localhost:5000/translate"));
        assert!(is_local_endpoint("http://[::1]:5000/translate"));
        assert!(!is_local_endpoint("https://libretranslate.com/translate"));
        assert_eq!(
            languages_probe_url("http://127.0.0.1:5000/translate"),
            "http://127.0.0.1:5000/languages"
        );

        let lt = evaluate_offline_status(true, "http://127.0.0.1:5000/translate".into(), false, false);
        assert!(lt.available);
        assert_eq!(lt.provider.as_deref(), Some("libretranslate-local"));

        let argos = evaluate_offline_status(false, "http://127.0.0.1:5000/translate".into(), true, true);
        assert!(argos.available);
        assert_eq!(argos.provider.as_deref(), Some("argos-translate"));

        let trans = evaluate_offline_status(false, "http://127.0.0.1:5000/translate".into(), false, true);
        assert!(trans.available);
        assert_eq!(trans.provider.as_deref(), Some("trans"));

        let none = evaluate_offline_status(false, "http://127.0.0.1:5000/translate".into(), false, false);
        assert!(!none.available);
        assert_eq!(none.provider, None);
    }

    #[test]
    fn cli_arg_builders_handle_auto_and_explicit_languages() {
        assert_eq!(build_argos_args("auto", "pt"), None);
        assert_eq!(
            build_argos_args("en", "pt"),
            Some(vec![
                "--from".to_string(),
                "en".to_string(),
                "--to".to_string(),
                "pt".to_string(),
            ])
        );
        assert_eq!(
            build_trans_args("auto", "pt", "Hello"),
            vec!["-b", "-no-ansi", ":pt", "--", "Hello"]
        );
        assert_eq!(
            build_trans_args("en", "pt", "Hello"),
            vec!["-b", "-no-ansi", "en:pt", "--", "Hello"]
        );
    }

    fn spawn_mock_lt_server(reply_text: &'static str) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let body = format!(r#"{{"translatedText":"{reply_text}"}}"#);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}/translate"), handle)
    }

    fn unused_local_translate_url() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        format!("http://{addr}/translate")
    }

    #[cfg(unix)]
    fn write_mock_script(name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("zeroflow_mock_{name}_{nanos}.sh"));
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).unwrap();
        path
    }

    #[tokio::test]
    async fn offline_execution_prefers_explicit_then_local_then_cli_then_remote() {
        let client = reqwest::Client::new();
        let local_client = build_local_libretranslate_client();

        // 1. Explicit LIBRETRANSLATE_URL bypasses local/CLI/remote fallback.
        let (explicit_url, explicit_srv) = spawn_mock_lt_server("from-explicit");
        let dead_local = unused_local_translate_url();
        let (remote_url, _remote_srv_unused) = spawn_mock_lt_server("from-remote");
        let out_explicit = execute_translation_with_backends(
            &client,
            &local_client,
            Some(&explicit_url),
            &dead_local,
            &remote_url,
            None,
            None,
            "Hello",
            "en",
            "pt",
        )
        .await
        .unwrap();
        assert_eq!(out_explicit, "from-explicit");
        explicit_srv.join().unwrap();

        // 2. Unset LIBRETRANSLATE_URL uses local LibreTranslate when reachable.
        let (local_url, local_srv) = spawn_mock_lt_server("from-local");
        let out_local = execute_translation_with_backends(
            &client,
            &local_client,
            None,
            &local_url,
            &remote_url,
            None,
            None,
            "Hello",
            "en",
            "pt",
        )
        .await
        .unwrap();
        assert_eq!(out_local, "from-local");
        local_srv.join().unwrap();

        // 3. Unreachable local falls back to remote when no CLIs are present.
        let out_remote = execute_translation_with_backends(
            &client,
            &local_client,
            None,
            &dead_local,
            &remote_url,
            None,
            None,
            "Hello",
            "en",
            "pt",
        )
        .await
        .unwrap();
        assert_eq!(out_remote, "from-remote");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn offline_execution_runs_argos_and_trans_clis_before_remote() {
        let client = reqwest::Client::new();
        let local_client = build_local_libretranslate_client();
        let dead_local = unused_local_translate_url();
        let dead_remote = unused_local_translate_url();

        let argos_script = write_mock_script(
            "argos",
            "input=$(cat)\necho \"ARGOS($*):$input\"",
        );
        let trans_script = write_mock_script(
            "trans",
            "echo \"TRANS($*)\"",
        );

        // Explicit source language invokes argos-translate before trans/remote.
        let out_argos = execute_translation_with_backends(
            &client,
            &local_client,
            None,
            &dead_local,
            &dead_remote,
            Some(&argos_script),
            Some(&trans_script),
            "Hello",
            "en",
            "pt",
        )
        .await
        .unwrap();
        assert_eq!(out_argos, "ARGOS(--from en --to pt):Hello");

        // Auto source skips argos-translate and invokes trans CLI with :target.
        let out_trans = execute_translation_with_backends(
            &client,
            &local_client,
            None,
            &dead_local,
            &dead_remote,
            Some(&argos_script),
            Some(&trans_script),
            "Bonjour",
            "auto",
            "en",
        )
        .await
        .unwrap();
        assert_eq!(out_trans, "TRANS(-b -no-ansi :en -- Bonjour)");

        let _ = std::fs::remove_file(&argos_script);
        let _ = std::fs::remove_file(&trans_script);
    }
}
