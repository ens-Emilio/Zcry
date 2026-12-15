use zeroflow::system_integration::{
    dispatch_named_action, list_dbus_actions, parse_cli_args, CliCommand,
};
use zeroflow::{run, run_cli_ocr, run_with_cli};

fn format_help_text() -> String {
    let actions = list_dbus_actions()
        .into_iter()
        .map(|a| format!("  {:<22} {}", a.name, a.description))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "ZeroFlow {version}\n\
Usage: zeroflow [OPTIONS | COMMAND]\n\
\n\
Options:\n\
  -h, --help                 Show this help message and exit\n\
  -V, --version              Show version information and exit\n\
      --open <FILE>          Open an image file in the overlay\n\
      --capture [--delay MS] Capture the screen (optional delay in ms)\n\
      --ocr <FILE> [--lang TAG] Run OCR on an image file and print JSON\n\
      --action <NAME>        Dispatch a named desktop action\n\
\n\
Actions:\n\
{actions}\n",
        version = env!("CARGO_PKG_VERSION")
    )
}

fn format_version_text() -> String {
    format!("zeroflow {}", env!("CARGO_PKG_VERSION"))
}

fn launch_app(cmd: CliCommand) {
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    run_with_cli(Some(cmd));
}

fn execute_cli_with<F>(args: &[String], mut launch: F) -> Result<(), (i32, String)>
where
    F: FnMut(CliCommand),
{
    let cmd = parse_cli_args(args).map_err(|e| (2, e))?;
    match cmd {
        CliCommand::Help => {
            println!("{}", format_help_text());
            Ok(())
        }
        CliCommand::Version => {
            println!("{}", format_version_text());
            Ok(())
        }
        CliCommand::Action { name } => {
            let result = dispatch_named_action(name).map_err(|e| (1, e))?;
            let json = serde_json::to_string_pretty(&result)
                .map_err(|e| (1, format!("serialize action result: {e}")))?;
            println!("{json}");
            launch(CliCommand::Action {
                name: result.action,
            });
            Ok(())
        }
        CliCommand::OcrFile { path, lang } => {
            let bytes = std::fs::read(&path).map_err(|e| (1, format!("read {path}: {e}")))?;
            let doc =
                run_cli_ocr(&bytes, lang.as_deref().unwrap_or("eng")).map_err(|e| (1, e))?;
            let json = serde_json::to_string_pretty(&doc)
                .map_err(|e| (1, format!("serialize ocr output: {e}")))?;
            println!("{json}");
            Ok(())
        }
        CliCommand::OpenFile { ref path } => {
            if !std::path::Path::new(path).is_file() {
                return Err((1, format!("file not found: {path}")));
            }
            launch(cmd);
            Ok(())
        }
        CliCommand::Capture { .. } => {
            launch(cmd);
            Ok(())
        }
    }
}

#[cfg(test)]
fn execute_cli(args: &[String]) -> Result<(), (i32, String)> {
    execute_cli_with(args, |_| {})
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || (args.len() == 1 && args[0] == "--minimized") {
        // WebKitGTK + KWin/Wayland: protocol error 71 unless the dmabuf renderer
        // is disabled (AMDGPU/NVIDIA compositing path unsupported here).
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        run();
        return;
    }

    if let Err((code, msg)) = execute_cli_with(&args, launch_app) {
        eprintln!("zeroflow: {msg}");
        std::process::exit(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_help_version_and_action_succeed_cleanly() {
        assert!(execute_cli(&["--help".into()]).is_ok());
        assert!(execute_cli(&["--version".into()]).is_ok());
        assert!(execute_cli(&["--action".into(), "toggle-overlay".into()]).is_ok());

        let help = format_help_text();
        assert!(help.contains("--ocr"));
        assert!(help.contains("toggle-overlay"));
        assert!(format_version_text().starts_with("zeroflow "));
    }

    #[test]
    fn cli_rejects_unknown_action_and_missing_open_file() {
        let err_action = execute_cli(&["--action".into(), "not-a-real-action".into()]).unwrap_err();
        assert_eq!(err_action.0, 1);

        let err_open =
            execute_cli(&["--open".into(), "/nonexistent/zeroflow/missing.png".into()])
                .unwrap_err();
        assert_eq!(err_open.0, 1);

        let err_flag = execute_cli(&["--bogus".into()]).unwrap_err();
        assert_eq!(err_flag.0, 2);
    }

    #[test]
    fn cli_action_validates_canonicalizes_and_invokes_launcher() {
        let mut launched = Vec::new();
        execute_cli_with(&["--action".into(), "music".into()], |cmd| launched.push(cmd)).unwrap();
        execute_cli_with(&["--action=open-settings".into()], |cmd| launched.push(cmd)).unwrap();
        execute_cli_with(&["--action".into(), "toggle-pause-hotkeys".into()], |cmd| {
            launched.push(cmd)
        })
        .unwrap();
        assert_eq!(
            launched,
            vec![
                CliCommand::Action {
                    name: "recognize-music".into()
                },
                CliCommand::Action {
                    name: "open-settings".into()
                },
                CliCommand::Action {
                    name: "toggle-pause-hotkeys".into()
                },
            ]
        );

        let mut bad_launched = Vec::new();
        let err = execute_cli_with(&["--action".into(), "unknown".into()], |cmd| {
            bad_launched.push(cmd)
        })
        .unwrap_err();
        assert_eq!(err.0, 1);
        assert!(bad_launched.is_empty());
    }
}