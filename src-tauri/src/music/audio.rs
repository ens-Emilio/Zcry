//! Audio capture and local audio decoding for music recognition.
//! Live capture spawns `parec` (PulseAudio/PipeWire compat) with fallback to `pw-record`,
//! then downsamples to 16 kHz mono. File decoding supports PCM/float WAV in pure Rust
//! with an optional `ffmpeg` CLI fallback for MP3/OGG/FLAC.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSource {
    pub id: String,
    pub name: String,
    pub description: String,
    pub is_monitor: bool,
}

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

    fn args(self, source_name: Option<&str>) -> Vec<String> {
        let trimmed = source_name.map(str::trim).filter(|s| !s.is_empty());
        match self {
            AudioBackend::Parec => {
                let device = trimmed.unwrap_or("@DEFAULT_MONITOR@");
                vec![
                    "--raw".into(),
                    "--format=s16le".into(),
                    "--rate=48000".into(),
                    "--channels=2".into(),
                    format!("--device={device}"),
                ]
            }
            AudioBackend::PwRecord => {
                let mut args = vec![
                    "-P".into(),
                    "stream.capture.sink=true".into(),
                    "--raw".into(),
                    "--format=s16".into(),
                    "--rate=48000".into(),
                    "--channels=2".into(),
                ];
                if let Some(target) = trimmed {
                    let node = target.strip_suffix(".monitor").unwrap_or(target);
                    args.push(format!("--target={node}"));
                }
                args.push("-".into());
                args
            }
        }
    }

    fn spawn(self, source_name: Option<&str>) -> Result<Child, String> {
        Command::new(self.program())
            .args(self.args(source_name))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{} spawn: {e}", self.program()))
    }
}

pub fn parse_pactl_sources_short(output: &str) -> Vec<AudioSource> {
    let mut sources = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        let (id, name, extra) = if cols.len() >= 2 {
            (
                cols[0].trim().to_string(),
                cols[1].trim().to_string(),
                cols.get(3).map(|s| s.trim()).unwrap_or(""),
            )
        } else {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            (parts[0].to_string(), parts[1].to_string(), "")
        };
        if name.is_empty() {
            continue;
        }
        let is_monitor = name.ends_with(".monitor");
        let description = if extra.is_empty() {
            name.clone()
        } else {
            format!("{name} ({extra})")
        };
        sources.push(AudioSource {
            id,
            name,
            description,
            is_monitor,
        });
    }
    sources
}

pub fn parse_pw_cli_nodes(output: &str) -> Vec<AudioSource> {
    let mut sources = Vec::new();
    let mut current_id: Option<String> = None;
    let mut node_name: Option<String> = None;
    let mut node_desc: Option<String> = None;
    let mut media_class: Option<String> = None;

    let flush = |sources: &mut Vec<AudioSource>,
                 id: &mut Option<String>,
                 name: &mut Option<String>,
                 desc: &mut Option<String>,
                 mclass: &mut Option<String>| {
        if let (Some(nid), Some(nname), Some(mc)) = (id.take(), name.take(), mclass.take()) {
            let is_sink = mc == "Audio/Sink";
            let is_source = mc == "Audio/Source";
            if is_sink || is_source {
                let effective_name = if is_sink && !nname.ends_with(".monitor") {
                    format!("{nname}.monitor")
                } else {
                    nname.clone()
                };
                let description = desc.take().unwrap_or_else(|| nname.clone());
                sources.push(AudioSource {
                    id: nid,
                    name: effective_name,
                    description,
                    is_monitor: is_sink,
                });
            }
        }
        *desc = None;
    };

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("id ") {
            flush(
                &mut sources,
                &mut current_id,
                &mut node_name,
                &mut node_desc,
                &mut media_class,
            );
            let id_tok = rest.split(',').next().unwrap_or("").trim();
            if !id_tok.is_empty() {
                current_id = Some(id_tok.to_string());
            }
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            let key = key.trim();
            let val = val.trim().trim_matches('"').to_string();
            match key {
                "node.name" => node_name = Some(val),
                "node.description" => node_desc = Some(val),
                "media.class" => media_class = Some(val),
                _ => {}
            }
        }
    }
    flush(
        &mut sources,
        &mut current_id,
        &mut node_name,
        &mut node_desc,
        &mut media_class,
    );
    sources
}

pub fn list_audio_sources() -> Result<Vec<AudioSource>, String> {
    if let Ok(out) = Command::new("pactl").args(["list", "sources", "short"]).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_pactl_sources_short(&text);
            if !parsed.is_empty() {
                return Ok(parsed);
            }
        }
    }

    match Command::new("pw-cli").args(["ls", "Node"]).output() {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            Ok(parse_pw_cli_nodes(&text))
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("pw-cli ls Node failed: {err}"))
        }
        Err(e) => Err(format!("could not list audio sources via pactl or pw-cli: {e}")),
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
    source_name: Option<&str>,
    duration_secs: u32,
    cancelled: &AtomicBool,
) -> CaptureOutcome {
    if cancelled.load(Ordering::Relaxed) {
        return CaptureOutcome::Cancelled;
    }

    let mut child = match backend.spawn(source_name) {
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

    let s16 = s16le_bytes_to_i16(&out);
    CaptureOutcome::Samples(stereo_s16_48k_to_mono_f32_16k(&s16))
}

#[cfg(test)]
pub fn capture_monitor(duration_secs: u32, cancelled: &AtomicBool) -> Result<Vec<f32>, String> {
    capture_monitor_from(None, duration_secs, cancelled)
}

pub fn capture_monitor_from(
    source_name: Option<&str>,
    duration_secs: u32,
    cancelled: &AtomicBool,
) -> Result<Vec<f32>, String> {
    match capture_with_backend(AudioBackend::Parec, source_name, duration_secs, cancelled) {
        CaptureOutcome::Samples(samples) => Ok(samples),
        CaptureOutcome::Cancelled => Err("music recognition cancelled".into()),
        CaptureOutcome::Failed(err) => Err(err),
        CaptureOutcome::RetryWithFallback(reason) => {
            eprintln!("zeroflow: parec unavailable ({reason}), falling back to pw-record");
            match capture_with_backend(AudioBackend::PwRecord, source_name, duration_secs, cancelled)
            {
                CaptureOutcome::Samples(samples) => Ok(samples),
                CaptureOutcome::Cancelled => Err("music recognition cancelled".into()),
                CaptureOutcome::RetryWithFallback(err) | CaptureOutcome::Failed(err) => {
                    Err(format!("parec failed ({reason}); pw-record failed ({err})"))
                }
            }
        }
    }
}

fn s16le_bytes_to_i16(bytes: &[u8]) -> Vec<i16> {
    let mut s16 = Vec::with_capacity(bytes.len() / 2);
    for c in bytes.chunks_exact(2) {
        s16.push(i16::from_le_bytes([c[0], c[1]]));
    }
    s16
}

fn stereo_s16_48k_to_mono_f32_16k(src: &[i16]) -> Vec<f32> {
    let frames = src.len() / 2;
    let mono: Vec<f32> = (0..frames)
        .map(|i| {
            let l = src[i * 2] as f32 / 32768.0;
            let r = src[i * 2 + 1] as f32 / 32768.0;
            (l + r) * 0.5
        })
        .collect();
    let out_len = mono.len() / 3;
    (0..out_len)
        .map(|i| (mono[i * 3] + mono[i * 3 + 1] + mono[i * 3 + 2]) / 3.0)
        .collect()
}

pub fn resample_mono_to_16k(samples: &[f32], src_rate: u32) -> Vec<f32> {
    if samples.is_empty() || src_rate == 0 {
        return Vec::new();
    }
    if src_rate == 16000 {
        return samples.to_vec();
    }
    let out_len = ((samples.len() as f64) * 16000.0 / (src_rate as f64)).floor() as usize;
    if out_len == 0 {
        return Vec::new();
    }
    let ratio = src_rate as f64 / 16000.0;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = (i as f64) * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let a = samples[idx.min(samples.len() - 1)];
        let b = samples[(idx + 1).min(samples.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

pub fn decode_wav_bytes_to_mono_16k(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }

    let mut offset = 12usize;
    let mut format_code: Option<u16> = None;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut data_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let body_start = offset + 8;
        let body_end = body_start.saturating_add(chunk_size).min(bytes.len());
        let body = &bytes[body_start..body_end];

        if chunk_id == b"fmt " {
            if body.len() < 16 {
                return Err("truncated WAV fmt chunk".into());
            }
            let raw_fmt = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
            format_code = Some(if raw_fmt == 0xFFFE && body.len() >= 26 {
                u16::from_le_bytes([body[24], body[25]])
            } else {
                raw_fmt
            });
        } else if chunk_id == b"data" {
            data_slice = Some(body);
        }

        let padded = chunk_size + (chunk_size & 1);
        offset = match body_start.checked_add(padded) {
            Some(next) if next > offset => next,
            _ => break,
        };
    }

    let fmt = format_code.ok_or_else(|| "missing WAV fmt chunk".to_string())?;
    let data = data_slice.ok_or_else(|| "missing WAV data chunk".to_string())?;
    if channels == 0 || sample_rate == 0 {
        return Err("invalid WAV channel count or sample rate".into());
    }

    let bytes_per_sample = match (fmt, bits_per_sample) {
        (1, 8) => 1usize,
        (1, 16) => 2usize,
        (1, 24) => 3usize,
        (1, 32) | (3, 32) => 4usize,
        (3, 64) => 8usize,
        _ => {
            return Err(format!(
                "unsupported WAV format code {fmt} ({bits_per_sample}-bit)"
            ))
        }
    };

    let frame_bytes = bytes_per_sample * channels as usize;
    let frame_count = data.len() / frame_bytes;
    let mut mono = Vec::with_capacity(frame_count);

    for frame in data.chunks_exact(frame_bytes) {
        let mut sum = 0.0f32;
        for ch in 0..channels as usize {
            let s = &frame[ch * bytes_per_sample..(ch + 1) * bytes_per_sample];
            let sample = match (fmt, bits_per_sample) {
                (1, 8) => (s[0] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                (1, 24) => {
                    let sign = if s[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    let val = i32::from_le_bytes([s[0], s[1], s[2], sign]);
                    val as f32 / 8388608.0
                }
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2147483648.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]).clamp(-1.0, 1.0),
                (3, 64) => {
                    f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
                        .clamp(-1.0, 1.0) as f32
                }
                _ => 0.0,
            };
            sum += sample;
        }
        mono.push(sum / channels as f32);
    }

    Ok(resample_mono_to_16k(&mono, sample_rate))
}

fn decode_with_ffmpeg(path: &Path) -> Result<Vec<f32>, String> {
    let out = Command::new("ffmpeg")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(path)
        .args(["-f", "s16le", "-acodec", "pcm_s16le", "-ac", "1", "-ar", "16000", "-"])
        .output()
        .map_err(|e| {
            format!("unsupported audio format and ffmpeg fallback failed to launch: {e}")
        })?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("ffmpeg failed with status {}", out.status)
        } else {
            format!("ffmpeg decode failed: {stderr}")
        });
    }

    let samples: Vec<f32> = s16le_bytes_to_i16(&out.stdout)
        .into_iter()
        .map(|s| s as f32 / 32768.0)
        .collect();
    if samples.is_empty() {
        return Err("decoded audio contains no samples".into());
    }
    Ok(samples)
}

pub fn decode_audio_file_to_mono_16k(path: &Path) -> Result<Vec<f32>, String> {
    if !path.exists() {
        return Err(format!("audio file not found: {}", path.display()));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("read audio file: {e}"))?;
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        if let Ok(samples) = decode_wav_bytes_to_mono_16k(&bytes) {
            return Ok(samples);
        }
    }
    decode_with_ffmpeg(path)
}

pub fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum / samples.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn build_pcm16_wav(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let riff_len = 36 + data_len;
        let byte_rate = sample_rate * channels as u32 * 2;
        let block_align = channels * 2;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&riff_len.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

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
        assert!(is_parec_device_error(
            "pa_stream_connect_record() failed: No such device"
        ));
        assert!(is_parec_device_error("Failure: No such entity"));
        assert!(is_parec_device_error(
            "Connection failure: Connection refused"
        ));
        assert!(!is_parec_device_error("recording started"));
    }

    #[test]
    fn backend_args_include_selected_source_name() {
        let parec_default = AudioBackend::Parec.args(None);
        assert!(parec_default.contains(&"--device=@DEFAULT_MONITOR@".to_string()));

        let parec_custom = AudioBackend::Parec.args(Some("alsa_output.hdmi.monitor"));
        assert!(parec_custom.contains(&"--device=alsa_output.hdmi.monitor".to_string()));

        let pw_default = AudioBackend::PwRecord.args(None);
        assert_eq!(AudioBackend::PwRecord.program(), "pw-record");
        assert!(pw_default.contains(&"stream.capture.sink=true".to_string()));
        assert!(pw_default.contains(&"--raw".to_string()));

        let pw_custom = AudioBackend::PwRecord.args(Some("alsa_output.hdmi.monitor"));
        assert!(pw_custom.contains(&"--target=alsa_output.hdmi".to_string()));
    }

    #[test]
    fn downsamples_48k_stereo_to_16k_mono() {
        let src = vec![16384i16; 6];
        let out = stereo_s16_48k_to_mono_f32_16k(&src);
        assert_eq!(out.len(), 1);
        assert!((out[0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn parses_pactl_sources_short_output() {
        let fixture = "\
42\talsa_output.pci-0000_00_1f.3.analog-stereo.monitor\tPipeWire\ts32le 2ch 48000Hz\tRUNNING
43\talsa_input.pci-0000_00_1f.3.analog-stereo\tPipeWire\ts16le 2ch 48000Hz\tSUSPENDED
";
        let parsed = parse_pactl_sources_short(fixture);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "42");
        assert!(parsed[0].is_monitor);
        assert_eq!(
            parsed[0].name,
            "alsa_output.pci-0000_00_1f.3.analog-stereo.monitor"
        );
        assert!(!parsed[1].is_monitor);
    }

    #[test]
    fn parses_pw_cli_nodes_fallback_output() {
        let fixture = r#"
id 35, type PipeWire:Interface:Node/3
    node.name = "alsa_output.usb-DAC.analog-stereo"
    node.description = "USB Audio DAC"
    media.class = "Audio/Sink"
id 36, type PipeWire:Interface:Node/3
    node.name = "alsa_input.usb-Mic.mono"
    node.description = "USB Microphone"
    media.class = "Audio/Source"
id 37, type PipeWire:Interface:Node/3
    node.name = "Dummy-Video"
    media.class = "Video/Source"
"#;
        let parsed = parse_pw_cli_nodes(fixture);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "alsa_output.usb-DAC.analog-stereo.monitor");
        assert_eq!(parsed[0].description, "USB Audio DAC");
        assert!(parsed[0].is_monitor);
        assert_eq!(parsed[1].name, "alsa_input.usb-Mic.mono");
        assert!(!parsed[1].is_monitor);
    }

    #[test]
    fn decodes_48k_stereo_wav_to_16k_mono_and_reads_file() {
        let samples = vec![16384i16; 960]; // 480 stereo frames @ 48 kHz = 10ms
        let wav = build_pcm16_wav(48000, 2, &samples);
        let decoded = decode_wav_bytes_to_mono_16k(&wav).unwrap();
        assert_eq!(decoded.len(), 160);
        assert!((decoded[0] - 0.5).abs() < 1e-4);

        let dir = std::env::temp_dir();
        let path = dir.join(format!("zeroflow_test_{}.wav", std::process::id()));
        std::fs::write(&path, &wav).unwrap();
        let file_decoded = decode_audio_file_to_mono_16k(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(file_decoded.len(), 160);
    }
}
