use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutDiagnostic {
    pub gesture: String,
    pub normalized: String,
    pub valid: bool,
    pub has_conflict: bool,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "command")]
pub enum CliCommand {
    OpenFile { path: String },
    Capture { delayed_ms: Option<u64> },
    OcrFile { path: String, lang: Option<String> },
    Action { name: String },
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbusActionInfo {
    pub name: String,
    pub title: String,
    pub description: String,
    pub event_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbusActionResult {
    pub action: String,
    pub event_name: String,
    pub accepted: bool,
    pub message: String,
}

pub fn autostart_desktop_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("zeroflow.desktop")
}

pub fn desktop_entry_content(exec_path: &str) -> String {
    let exec_escaped = if exec_path.contains(' ') {
        format!("\"{exec_path}\"")
    } else {
        exec_path.to_string()
    };
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.0\n\
Name=ZeroFlow\n\
Comment=Circle to Search for Linux\n\
Exec={exec_escaped} --minimized\n\
Icon=zeroflow\n\
Terminal=false\n\
Categories=Utility;\n\
StartupNotify=false\n\
X-GNOME-Autostart-enabled=true\n"
    )
}

pub fn set_autostart_at(path: &Path, exec_path: &str, enabled: bool) -> Result<(), String> {
    if enabled {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create autostart dir: {e}"))?;
        }
        let body = desktop_entry_content(exec_path);
        fs::write(path, body).map_err(|e| format!("write autostart file: {e}"))?;
    } else if path.exists() {
        fs::remove_file(path).map_err(|e| format!("remove autostart file: {e}"))?;
    }
    Ok(())
}

pub fn is_autostart_enabled_at(path: &Path) -> bool {
    path.exists()
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let exec = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "zeroflow".to_string());
    set_autostart_at(&autostart_desktop_path(), &exec, enabled)
}

fn normalize_gesture_tokens(gesture: &str) -> Vec<String> {
    gesture
        .split('+')
        .map(|part| {
            let compact: String = part
                .trim()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            match compact.as_str() {
                "control" => "ctrl".to_string(),
                "win" | "windows" | "meta" | "logo" => "super".to_string(),
                "prtsc" | "prtscn" | "print" | "snapshot" => "printscreen".to_string(),
                "del" => "delete".to_string(),
                other => other.to_string(),
            }
        })
        .filter(|t| !t.is_empty())
        .collect()
}

fn is_modifier_token(token: &str) -> bool {
    matches!(token, "ctrl" | "alt" | "shift" | "super")
}

fn is_function_or_special_key(token: &str) -> bool {
    if token == "printscreen" {
        return true;
    }
    if let Some(rest) = token.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u8>() {
            return (1..=24).contains(&n);
        }
    }
    false
}

fn known_shortcut_conflict(normalized: &str) -> Option<&'static str> {
    match normalized {
        "ctrl+alt+space" => {
            Some("Ctrl+Alt+Space commonly conflicts with input-method switchers (e.g. Paseo)")
        }
        "ctrl+c" | "ctrl+v" | "ctrl+x" | "ctrl+z" | "ctrl+a" | "ctrl+s" | "ctrl+q"
        | "ctrl+w" | "ctrl+t" => {
            Some("Conflicts with standard application editing/window shortcuts")
        }
        "alt+tab" | "alt+f4" | "super+l" | "super+space" | "ctrl+alt+delete"
        | "ctrl+alt+t" => Some("Reserved by most Linux desktop environments and compositors"),
        "printscreen" => {
            Some("Unmodified PrintScreen is often bound by GNOME/KDE screenshot utilities")
        }
        _ => None,
    }
}

#[tauri::command]
pub fn check_shortcut_conflict(gesture: String) -> ShortcutDiagnostic {
    let trimmed = gesture.trim().to_string();
    if let Err(err) = crate::hotkey::parse_shortcut(&trimmed) {
        return ShortcutDiagnostic {
            gesture: trimmed,
            normalized: String::new(),
            valid: false,
            has_conflict: true,
            severity: "error".into(),
            message: err,
        };
    }

    let tokens = normalize_gesture_tokens(&trimmed);
    let mut modifiers: Vec<&str> = Vec::new();
    let mut keys: Vec<&str> = Vec::new();
    for tok in &tokens {
        if is_modifier_token(tok) {
            if !modifiers.contains(&tok.as_str()) {
                modifiers.push(tok.as_str());
            }
        } else {
            keys.push(tok.as_str());
        }
    }
    // Canonical order: ctrl, alt, shift, super, then key(s).
    let mut ordered = Vec::new();
    for m in ["ctrl", "alt", "shift", "super"] {
        if modifiers.contains(&m) {
            ordered.push(m);
        }
    }
    ordered.extend(keys.iter().copied());
    let normalized = ordered.join("+");

    if modifiers.is_empty() && !keys.iter().all(|k| is_function_or_special_key(k)) {
        return ShortcutDiagnostic {
            gesture: trimmed,
            normalized,
            valid: true,
            has_conflict: true,
            severity: "warning".into(),
            message: "Shortcut has no modifier key and would intercept regular typing".into(),
        };
    }

    if let Some(reason) = known_shortcut_conflict(&normalized) {
        return ShortcutDiagnostic {
            gesture: trimmed,
            normalized,
            valid: true,
            has_conflict: true,
            severity: "warning".into(),
            message: reason.into(),
        };
    }

    ShortcutDiagnostic {
        gesture: trimmed,
        normalized,
        valid: true,
        has_conflict: false,
        severity: "ok".into(),
        message: "Shortcut is valid and has no known system conflicts".into(),
    }
}

fn next_arg_value<'a>(
    args: &'a [String],
    index: &mut usize,
    flag: &str,
) -> Result<&'a str, String> {
    let next = *index + 1;
    let val = args
        .get(next)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing value for {flag}"))?;
    *index = next;
    Ok(val)
}

pub fn parse_cli_args(args: &[String]) -> Result<CliCommand, String> {
    if args.is_empty() {
        return Err("no command provided; pass --help for available options".into());
    }

    let first = args[0].trim();
    match first {
        "-h" | "--help" | "help" => Ok(CliCommand::Help),
        "-V" | "--version" | "version" => Ok(CliCommand::Version),
        "--open" | "open" => {
            let mut idx = 0usize;
            let path = next_arg_value(args, &mut idx, first)?.to_string();
            if idx + 1 < args.len() {
                return Err(format!("unexpected extra argument: {}", args[idx + 1]));
            }
            Ok(CliCommand::OpenFile { path })
        }
        arg if arg.starts_with("--open=") => {
            let path = arg.trim_start_matches("--open=").trim();
            if path.is_empty() {
                return Err("missing value for --open=".into());
            }
            if args.len() > 1 {
                return Err(format!("unexpected extra argument: {}", args[1]));
            }
            Ok(CliCommand::OpenFile {
                path: path.to_string(),
            })
        }
        "--capture" | "capture" => {
            let mut delayed_ms: Option<u64> = None;
            let mut idx = 1usize;
            while idx < args.len() {
                let flag = args[idx].trim();
                if flag == "--delay" {
                    let val = next_arg_value(args, &mut idx, "--delay")?;
                    let ms = val
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --delay value: {val}"))?;
                    delayed_ms = Some(ms);
                } else if let Some(val) = flag.strip_prefix("--delay=") {
                    let ms = val
                        .trim()
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --delay value: {val}"))?;
                    delayed_ms = Some(ms);
                } else {
                    return Err(format!("unknown capture option: {flag}"));
                }
                idx += 1;
            }
            Ok(CliCommand::Capture { delayed_ms })
        }
        "--ocr" | "ocr" => {
            if args.len() == 1 {
                return Ok(CliCommand::Action {
                    name: "ocr-selection".into(),
                });
            }
            let mut idx = 0usize;
            let path = next_arg_value(args, &mut idx, first)?.to_string();
            let mut lang: Option<String> = None;
            idx += 1;
            while idx < args.len() {
                let flag = args[idx].trim();
                if flag == "--lang" {
                    lang = Some(next_arg_value(args, &mut idx, "--lang")?.to_string());
                } else if let Some(val) = flag.strip_prefix("--lang=") {
                    let trimmed = val.trim();
                    if trimmed.is_empty() {
                        return Err("missing value for --lang=".into());
                    }
                    lang = Some(trimmed.to_string());
                } else {
                    return Err(format!("unknown ocr option: {flag}"));
                }
                idx += 1;
            }
            Ok(CliCommand::OcrFile { path, lang })
        }
        arg if arg.starts_with("--ocr=") => {
            let path = arg.trim_start_matches("--ocr=").trim();
            if path.is_empty() {
                return Err("missing value for --ocr=".into());
            }
            let mut lang: Option<String> = None;
            let mut idx = 1usize;
            while idx < args.len() {
                let flag = args[idx].trim();
                if flag == "--lang" {
                    lang = Some(next_arg_value(args, &mut idx, "--lang")?.to_string());
                } else if let Some(val) = flag.strip_prefix("--lang=") {
                    let trimmed = val.trim();
                    if trimmed.is_empty() {
                        return Err("missing value for --lang=".into());
                    }
                    lang = Some(trimmed.to_string());
                } else {
                    return Err(format!("unknown ocr option: {flag}"));
                }
                idx += 1;
            }
            Ok(CliCommand::OcrFile {
                path: path.to_string(),
                lang,
            })
        }
        "--music" => {
            if args.len() > 1 {
                return Err(format!("unexpected extra argument: {}", args[1]));
            }
            Ok(CliCommand::Action {
                name: "recognize-music".into(),
            })
        }
        "--translate" => {
            let mut idx = 0usize;
            let path = next_arg_value(args, &mut idx, first)?.to_string();
            if idx + 1 < args.len() {
                return Err(format!("unexpected extra argument: {}", args[idx + 1]));
            }
            Ok(CliCommand::OpenFile { path })
        }
        arg if arg.starts_with("--translate=") => {
            let path = arg.trim_start_matches("--translate=").trim();
            if path.is_empty() {
                return Err("missing value for --translate=".into());
            }
            if args.len() > 1 {
                return Err(format!("unexpected extra argument: {}", args[1]));
            }
            Ok(CliCommand::OpenFile {
                path: path.to_string(),
            })
        }
        "--action" | "action" => {
            let mut idx = 0usize;
            let name = next_arg_value(args, &mut idx, first)?.to_string();
            if idx + 1 < args.len() {
                return Err(format!("unexpected extra argument: {}", args[idx + 1]));
            }
            Ok(CliCommand::Action { name })
        }
        arg if arg.starts_with("--action=") => {
            let name = arg.trim_start_matches("--action=").trim();
            if name.is_empty() {
                return Err("missing value for --action=".into());
            }
            if args.len() > 1 {
                return Err(format!("unexpected extra argument: {}", args[1]));
            }
            Ok(CliCommand::Action {
                name: name.to_string(),
            })
        }
        other if !other.starts_with('-') => {
            if other.is_empty() {
                return Err("empty path argument".into());
            }
            if args.len() > 1 {
                return Err(format!("unexpected extra argument: {}", args[1]));
            }
            Ok(CliCommand::OpenFile {
                path: other.to_string(),
            })
        }
        other => Err(format!("unknown argument: {other}")),
    }
}

#[tauri::command]
pub fn list_dbus_actions() -> Vec<DbusActionInfo> {
    vec![
        DbusActionInfo {
            name: "toggle-overlay".into(),
            title: "Toggle Overlay".into(),
            description: "Show or hide the ZeroFlow screen capture overlay".into(),
            event_name: "zeroflow://dbus-toggle-overlay".into(),
        },
        DbusActionInfo {
            name: "capture-region".into(),
            title: "Capture Region".into(),
            description: "Start a new screen region capture".into(),
            event_name: "zeroflow://dbus-capture-region".into(),
        },
        DbusActionInfo {
            name: "ocr-selection".into(),
            title: "OCR Selection".into(),
            description: "Open overlay in text recognition mode".into(),
            event_name: "zeroflow://dbus-ocr-selection".into(),
        },
        DbusActionInfo {
            name: "recognize-music".into(),
            title: "Recognize Music".into(),
            description: "Start audio recognition on the active monitor".into(),
            event_name: "zeroflow://dbus-recognize-music".into(),
        },
        DbusActionInfo {
            name: "scan-qr".into(),
            title: "Scan QR / Barcode".into(),
            description: "Capture and decode QR or linear barcodes".into(),
            event_name: "zeroflow://dbus-scan-qr".into(),
        },
        DbusActionInfo {
            name: "open-settings".into(),
            title: "Open Settings".into(),
            description: "Open the ZeroFlow settings window".into(),
            event_name: "zeroflow://dbus-open-settings".into(),
        },
        DbusActionInfo {
            name: "toggle-pause-hotkeys".into(),
            title: "Pause / Resume Hotkeys".into(),
            description: "Toggle global shortcut listening".into(),
            event_name: "zeroflow://dbus-toggle-pause-hotkeys".into(),
        },
    ]
}

fn find_dbus_action(name: &str) -> Option<DbusActionInfo> {
    let normalized = name.trim().to_ascii_lowercase().replace('_', "-");
    let canonical = match normalized.as_str() {
        "ocr" => "ocr-selection",
        "music" => "recognize-music",
        other => other,
    };
    list_dbus_actions()
        .into_iter()
        .find(|a| a.name == canonical)
}

#[tauri::command]
pub fn dispatch_named_action(name: String) -> Result<DbusActionResult, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("action name cannot be empty".into());
    }
    let Some(info) = find_dbus_action(trimmed) else {
        return Err(format!("unknown D-Bus action: {trimmed}"));
    };
    Ok(DbusActionResult {
        action: info.name,
        event_name: info.event_name,
        accepted: true,
        message: format!("dispatched {}", info.title),
    })
}

pub fn dispatch_named_action_with_app(
    app: &tauri::AppHandle,
    name: &str,
) -> Result<DbusActionResult, String> {
    use tauri::Emitter;
    let result = dispatch_named_action(name.to_string())?;
    app.emit(&result.event_name, &result.action)
        .map_err(|e| format!("emit dbus action event: {e}"))?;
    Ok(result)
}

struct ZeroFlowDbusActions {
    app: tauri::AppHandle,
}

#[zbus::interface(name = "com.github.keekyslusus.zeroflow.Actions")]
impl ZeroFlowDbusActions {
    fn trigger_action(&self, name: &str) -> zbus::fdo::Result<String> {
        let result = dispatch_named_action_with_app(&self.app, name)
            .map_err(zbus::fdo::Error::Failed)?;
        serde_json::to_string(&result).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    fn list_actions(&self) -> Vec<String> {
        list_dbus_actions().into_iter().map(|a| a.name).collect()
    }
}

pub async fn start_dbus_service(app: tauri::AppHandle) -> Result<(), String> {
    let _conn = zbus::connection::Builder::session()
        .map_err(|e| format!("dbus session builder: {e}"))?
        .name("com.github.keekyslusus.zeroflow")
        .map_err(|e| format!("dbus name: {e}"))?
        .serve_at("/com/github/keekyslusus/zeroflow", ZeroFlowDbusActions { app })
        .map_err(|e| format!("dbus serve_at: {e}"))?
        .build()
        .await
        .map_err(|e| format!("dbus build: {e}"))?;
    std::future::pending::<()>().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_writes_and_removes_desktop_entry() {
        let dir = std::env::temp_dir().join(format!("zeroflow_autostart_{}", std::process::id()));
        let desktop = dir.join("autostart").join("zeroflow.desktop");
        let _ = fs::remove_dir_all(&dir);

        assert!(!is_autostart_enabled_at(&desktop));
        set_autostart_at(&desktop, "/usr/bin/zeroflow", true).unwrap();
        assert!(is_autostart_enabled_at(&desktop));
        let contents = fs::read_to_string(&desktop).unwrap();
        assert!(contents.contains("[Desktop Entry]"));
        assert!(contents.contains("Exec=/usr/bin/zeroflow --minimized"));
        assert!(contents.contains("X-GNOME-Autostart-enabled=true"));

        set_autostart_at(&desktop, "/usr/bin/zeroflow", false).unwrap();
        assert!(!is_autostart_enabled_at(&desktop));
        // Removing when already absent is a no-op success.
        set_autostart_at(&desktop, "/usr/bin/zeroflow", false).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_shortcut_conflict_reports_errors_warnings_and_ok() {
        let bad = check_shortcut_conflict("".into());
        assert!(!bad.valid);
        assert!(bad.has_conflict);
        assert_eq!(bad.severity, "error");

        let bare = check_shortcut_conflict("Z".into());
        assert!(bare.valid);
        assert!(bare.has_conflict);
        assert_eq!(bare.severity, "warning");

        let paseo = check_shortcut_conflict("Ctrl+Alt+Space".into());
        assert!(paseo.valid);
        assert!(paseo.has_conflict);
        assert_eq!(paseo.normalized, "ctrl+alt+space");

        let copy = check_shortcut_conflict("Ctrl+C".into());
        assert!(copy.has_conflict);

        let ok = check_shortcut_conflict("Ctrl+Alt+Z".into());
        assert!(ok.valid);
        assert!(!ok.has_conflict);
        assert_eq!(ok.severity, "ok");
        assert_eq!(ok.normalized, "ctrl+alt+z");
    }

    #[test]
    fn parse_cli_args_parses_all_commands_and_rejects_invalid() {
        let s = |arr: &[&str]| arr.iter().map(|v| (*v).to_string()).collect::<Vec<_>>();

        assert_eq!(parse_cli_args(&s(&["--help"])).unwrap(), CliCommand::Help);
        assert_eq!(
            parse_cli_args(&s(&["--version"])).unwrap(),
            CliCommand::Version
        );
        assert_eq!(
            parse_cli_args(&s(&["--open", "/tmp/a.png"])).unwrap(),
            CliCommand::OpenFile {
                path: "/tmp/a.png".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["capture", "--delay", "1500"])).unwrap(),
            CliCommand::Capture {
                delayed_ms: Some(1500)
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["--ocr=/tmp/doc.png", "--lang=por"])).unwrap(),
            CliCommand::OcrFile {
                path: "/tmp/doc.png".into(),
                lang: Some("por".into())
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["action", "recognize-music"])).unwrap(),
            CliCommand::Action {
                name: "recognize-music".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["--music"])).unwrap(),
            CliCommand::Action {
                name: "recognize-music".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["--ocr"])).unwrap(),
            CliCommand::Action {
                name: "ocr-selection".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["ocr"])).unwrap(),
            CliCommand::Action {
                name: "ocr-selection".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["--translate", "/tmp/doc.png"])).unwrap(),
            CliCommand::OpenFile {
                path: "/tmp/doc.png".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["--translate=/tmp/doc2.png"])).unwrap(),
            CliCommand::OpenFile {
                path: "/tmp/doc2.png".into()
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["/tmp/image.png"])).unwrap(),
            CliCommand::OpenFile {
                path: "/tmp/image.png".into()
            }
        );

        assert!(parse_cli_args(&[]).is_err());
        assert!(parse_cli_args(&s(&["--open"])).is_err());
        assert!(parse_cli_args(&s(&["--translate"])).is_err());
        assert!(parse_cli_args(&s(&["capture", "--delay", "abc"])).is_err());
        assert!(parse_cli_args(&s(&["--unknown"])).is_err());
    }

    #[test]
    fn dbus_actions_list_and_dispatch_work() {
        let actions = list_dbus_actions();
        assert!(actions.len() >= 5);
        assert!(actions.iter().any(|a| a.name == "toggle-overlay"));
        assert!(actions.iter().any(|a| a.name == "recognize-music"));

        let res = dispatch_named_action("toggle_overlay".into()).unwrap();
        assert!(res.accepted);
        assert_eq!(res.action, "toggle-overlay");
        assert_eq!(res.event_name, "zeroflow://dbus-toggle-overlay");

        let ocr_alias = dispatch_named_action("ocr".into()).unwrap();
        assert!(ocr_alias.accepted);
        assert_eq!(ocr_alias.action, "ocr-selection");
        assert_eq!(ocr_alias.event_name, "zeroflow://dbus-ocr-selection");

        let music_alias = dispatch_named_action("music".into()).unwrap();
        assert!(music_alias.accepted);
        assert_eq!(music_alias.action, "recognize-music");
        assert_eq!(music_alias.event_name, "zeroflow://dbus-recognize-music");

        let settings = dispatch_named_action("open-settings".into()).unwrap();
        assert!(settings.accepted);
        assert_eq!(settings.action, "open-settings");
        assert_eq!(settings.event_name, "zeroflow://dbus-open-settings");

        let pause = dispatch_named_action("toggle_pause_hotkeys".into()).unwrap();
        assert!(pause.accepted);
        assert_eq!(pause.action, "toggle-pause-hotkeys");
        assert_eq!(pause.event_name, "zeroflow://dbus-toggle-pause-hotkeys");

        assert!(dispatch_named_action("".into()).is_err());
        assert!(dispatch_named_action("nonexistent-action".into()).is_err());
    }
}
