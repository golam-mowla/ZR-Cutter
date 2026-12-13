use serde::Serialize;
use std::process::Command;

#[derive(Serialize)]
pub struct FfmpegInfo {
    pub installed: bool,
    pub version: String,
    pub hw_accel: Vec<String>,
}

#[derive(Serialize)]
pub struct RunResult {
    pub success: bool,
    pub output: String,
}

#[tauri::command]
fn check_ffmpeg() -> FfmpegInfo {
    let ver_out = Command::new("ffmpeg").arg("-version").output();
    match ver_out {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let first_line = text.lines().next().unwrap_or("ffmpeg").to_string();
            let mut hw = Vec::new();
            if let Ok(enc) = Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).output() {
                let enc_text = String::from_utf8_lossy(&enc.stdout);
                if enc_text.contains("h264_nvenc") { hw.push("NVENC".into()); }
                if enc_text.contains("h264_qsv") { hw.push("QSV".into()); }
                if enc_text.contains("h264_amf") { hw.push("AMF".into()); }
            }
            FfmpegInfo { installed: true, version: first_line, hw_accel: hw }
        }
        _ => FfmpegInfo { installed: false, version: "Not found".into(), hw_accel: vec![] },
    }
}

#[tauri::command]
fn probe_file(path: String) -> Result<String, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", &path])
        .output()
        .map_err(|e| format!("Failed to run ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[tauri::command]
fn run_ffmpeg(args: Vec<String>) -> RunResult {
    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-y");
    cmd.args(&args);
    match cmd.output() {
        Ok(out) => {
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            RunResult { success: out.status.success(), output: combined }
        }
        Err(e) => RunResult { success: false, output: format!("Failed to start ffmpeg: {e}") },
    }
}

#[tauri::command]
fn update_ffmpeg() -> RunResult {
    let out = Command::new("winget")
        .args(["upgrade", "Gyan.FFmpeg", "--accept-source-agreements", "--accept-package-agreements"])
        .output();
    match out {
        Ok(o) => RunResult {
            success: o.status.success(),
            output: format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        },
        Err(e) => RunResult { success: false, output: format!("winget not available: {e}") },
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            check_ffmpeg,
            probe_file,
            run_ffmpeg,
            update_ffmpeg
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZR Cutter");
}
