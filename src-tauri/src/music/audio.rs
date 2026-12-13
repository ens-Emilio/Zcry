
//! Audio capture for music recognition: spawns `parec` (PulseAudio/PipeWire compat)
//! recording the default monitor at 48 kHz with fallback to native `pw-record`,
//! then downsamples to 16 kHz mono.
//! No cpal: avoids blocking the tokio runtime and works headless.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioBackend {
    Parec,
    PwRecord,
}

impl AudioBackend {
    fn program(self) -> &'static str {
        match self {
            AudioBackend::Parec => "parec",
            AudioBackend::PwRecord => "pw-record",
        }
    }

    fn args(self) -> &'static [&'static str] {
        match self {
            AudioBackend::Parec => &[
                "--raw",
                "--format=s16le",
                "--rate=48000",
                "--channels=2",
                "--device=@DEFAULT_MONITOR@",
            ],
            AudioBackend::PwRecord => &[
                "-P",
                "stream.capture.sink=true",
                "--raw",
                "--format=s16",
                "--rate=48000",
                "--channels=2",
                "-",
            ],
        }
    }

    fn spawn(self) -> Result<Child, String> {
        Command::new(self.program())
            .args(self.args())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{} spawn: {e}", self.program()))
    }
}

enum CaptureOutcome {
    Samples(Vec<f32>),
    RetryWithFallback(String),
    Cancelled,
    Failed(String),
}

fn is_parec_device_error(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("no such device")
        || lower.contains("no such entity")
        || lower.contains("connection failure")
        || lower.contains("connection refused")
        || lower.contains("stream error")
}

fn spawn_bounded_reader<R: Read + Send + 'static>(
    reader: Option<R>,
    max_bytes: usize,
) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(mut stream) = reader {
            let mut buf = vec![0u8; 8192];
            while out.len() < max_bytes {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let take = n.min(max_bytes - out.len());
                        out.extend_from_slice(&buf[..take]);
                    }
                }
            }
        }
        let _ = tx.send(out);
    });
    rx
}

fn capture_with_backend(
    backend: AudioBackend,
    duration_secs: u32,
    cancelled: &AtomicBool,
) -> CaptureOutcome {
    if cancelled.load(Ordering::Relaxed) {
        return CaptureOutcome::Cancelled;
    }

    let mut child = match backend.spawn() {
        Ok(c) => c,
        Err(e) => {
            return if backend == AudioBackend::Parec {
                CaptureOutcome::RetryWithFallback(e)
            } else {
                CaptureOutcome::Failed(format!("{e} (is pipewire installed?)"))
            };
        }
    };

    let max_bytes = duration_secs as usize * 48000 * 2 * 2;
    let stdout_rx = spawn_bounded_reader(child.stdout.take(), max_bytes);
    let stderr_rx = spawn_bounded_reader(child.stderr.take(), 8192);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(duration_secs as u64);
    let mut exited_status = None;
    while std::time::Instant::now() < deadline {
        if cancelled.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return CaptureOutcome::Cancelled;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exited_status = Some(status);
                break;
            }
            Ok(None) => {}
            Err(_) => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    if cancelled.load(Ordering::Relaxed) {
        let _ = child.kill();
        let _ = child.wait();
        return CaptureOutcome::Cancelled;
    }

    if exited_status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }

    let out = stdout_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap_or_default();
    let stderr_bytes = stderr_rx
        .recv_timeout(std::time::Duration::from_millis(250))
        .unwrap_or_default();
    let stderr_text = String::from_utf8_lossy(&stderr_bytes).trim().to_string();

    if out.is_empty() || exited_status.is_some_and(|s| !s.success()) {
        if backend == AudioBackend::Parec
            && (exited_status.is_some() || is_parec_device_error(&stderr_text) || out.is_empty())
        {
            let reason = if stderr_text.is_empty() {
                format!("parec exited early (status: {exited_status:?})")
            } else {
                stderr_text
            };
            return CaptureOutcome::RetryWithFallback(reason);
        }
        if !stderr_text.is_empty() {
            return CaptureOutcome::Failed(format!("{}: {stderr_text}", backend.program()));
        }
        return CaptureOutcome::Failed("no audio captured (is anything playing?)".into());
    }

    let mut s16 = Vec::with_capacity(out.len() / 2);
    for c in out.chunks_exact(2) {
        s16.push(i16::from_le_bytes([c[0], c[1]]));
    }
    CaptureOutcome::Samples(stereo_s16_48k_to_mono_f32_16k(&s16))
}

/// Capture `duration_secs` seconds of audio from the default monitor,
/// return mono f32 samples at 16 kHz (downsampled from 48 kHz stereo s16le).
pub fn capture_monitor(duration_secs: u32, cancelled: &AtomicBool) -> Result<Vec<f32>, String> {
    match capture_with_backend(AudioBackend::Parec, duration_secs, cancelled) {
        CaptureOutcome::Samples(samples) => Ok(samples),
        CaptureOutcome::Cancelled => Err("music recognition cancelled".into()),
        CaptureOutcome::Failed(err) => Err(err),
        CaptureOutcome::RetryWithFallback(reason) => {
            eprintln!("zeroflow: parec unavailable ({reason}), falling back to pw-record");
            match capture_with_backend(AudioBackend::PwRecord, duration_secs, cancelled) {
                CaptureOutcome::Samples(samples) => Ok(samples),
                CaptureOutcome::Cancelled => Err("music recognition cancelled".into()),
                CaptureOutcome::RetryWithFallback(err) | CaptureOutcome::Failed(err) => {
                    Err(format!("parec failed ({reason}); pw-record failed ({err})"))
                }
            }
        }
    }
}

fn stereo_s16_48k_to_mono_f32_16k(src: &[i16]) -> Vec<f32> {
    // src is interleaved stereo s16 @ 48 kHz. Average to mono, then downsample 3:1 to 16 kHz.
    let frames = src.len() / 2;
    let mono: Vec<f32> = (0..frames).map(|i| {
        let l = src[i * 2] as f32 / 32768.0;
        let r = src[i * 2 + 1] as f32 / 32768.0;
        (l + r) * 0.5
    }).collect();
    // Simple box downsample 48k -> 16k: average every 3 samples
    let out_len = mono.len() / 3;
    (0..out_len).map(|i| {
        let a = mono[i * 3];
        let b = mono[i * 3 + 1];
        let c = mono[i * 3 + 2];
        (a + b + c) / 3.0
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{capture_monitor, is_parec_device_error, stereo_s16_48k_to_mono_f32_16k, AudioBackend};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn capture_stops_before_spawning_when_cancelled() {
        let cancelled = AtomicBool::new(true);
        assert_eq!(
            capture_monitor(12, &cancelled).unwrap_err(),
            "music recognition cancelled"
        );
    }

    #[test]
    fn detects_parec_no_such_device_errors() {
        assert!(is_parec_device_error("pa_stream_connect_record() failed: No such device"));
        assert!(is_parec_device_error("Failure: No such entity"));
        assert!(is_parec_device_error("Connection failure: Connection refused"));
        assert!(!is_parec_device_error("recording started"));
    }

    #[test]
    fn pw_record_backend_targets_default_sink_monitor() {
        assert_eq!(AudioBackend::PwRecord.program(), "pw-record");
        assert!(AudioBackend::PwRecord.args().contains(&"stream.capture.sink=true"));
        assert!(AudioBackend::PwRecord.args().contains(&"--raw"));
    }

    #[test]
    fn downsamples_48k_stereo_to_16k_mono() {
        let src = vec![16384i16; 6];
        let out = stereo_s16_48k_to_mono_f32_16k(&src);
        assert_eq!(out.len(), 1);
        assert!((out[0] - 0.5).abs() < 1e-4);
    }
}

pub fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() { return 0.0; }
    let sum: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum / samples.len() as f64).sqrt()
}
