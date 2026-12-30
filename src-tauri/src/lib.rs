use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdout, Command};
use tokio::sync::{oneshot, Mutex};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const BELOW_NORMAL_PRIORITY: u32 = 0x0000_4000;

type CancelMap = Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>;

/// Running jobs: job id -> cancel signal.
#[derive(Default)]
struct Jobs(CancelMap);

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

#[derive(Serialize, Clone)]
struct Progress {
    id: String,
    percent: f64,
    fps: f64,
    speed: f64,
    eta: f64,
    size: u64,
}

#[derive(Serialize, Clone)]
struct Done {
    id: String,
    success: bool,
    cancelled: bool,
    log: String,
}

/// Build a child-process command that never opens a console window
/// and (optionally) runs at below-normal priority so the PC stays smooth.
fn cmd(bin: &str, low_priority: bool) -> Command {
    let mut c = Command::new(bin);
    c.stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    {
        let mut flags = CREATE_NO_WINDOW;
        if low_priority {
            flags |= BELOW_NORMAL_PRIORITY;
        }
        c.creation_flags(flags);
    }
    #[cfg(not(windows))]
    {
        let _ = low_priority;
    }
    c
}

#[tauri::command]
async fn check_ffmpeg() -> FfmpegInfo {
    let ver = cmd("ffmpeg", false).arg("-version").output().await;
    match ver {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            let version = text.lines().next().unwrap_or("ffmpeg").to_string();
            let mut hw = Vec::new();
            let enc = cmd("ffmpeg", false)
                .args(["-hide_banner", "-encoders"])
                .output()
                .await;
            if let Ok(e) = enc {
                let t = String::from_utf8_lossy(&e.stdout).to_string();
                if t.contains("h264_nvenc") {
                    hw.push("NVENC".to_string());
                }
                if t.contains("h264_qsv") {
                    hw.push("QSV".to_string());
                }
                if t.contains("h264_amf") {
                    hw.push("AMF".to_string());
                }
            }
            FfmpegInfo { installed: true, version, hw_accel: hw }
        }
        _ => FfmpegInfo { installed: false, version: "Not found".into(), hw_accel: vec![] },
    }
}

#[tauri::command]
async fn probe_file(path: String) -> Result<String, String> {
    let out = cmd("ffprobe", false)
        .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(&path)
        .output()
        .await
        .map_err(|e| format!("Failed to run ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Starts ffmpeg in the background and returns immediately.
/// Progress arrives as "job-progress" events, the end as a "job-done" event.
#[tauri::command]
async fn run_ffmpeg(
    app: AppHandle,
    jobs: State<'_, Jobs>,
    id: String,
    args: Vec<String>,
    duration: f64,
    low_priority: bool,
    out: String,
) -> Result<(), String> {
    let mut c = cmd("ffmpeg", low_priority);
    c.args(["-y", "-hide_banner", "-nostdin", "-progress", "pipe:1", "-nostats"])
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("Failed to start ffmpeg: {e}"))?;
    let stdout = child.stdout.take().ok_or("could not read ffmpeg output")?;
    let stderr = child.stderr.take().ok_or("could not read ffmpeg errors")?;
    let (tx, rx) = oneshot::channel::<()>();
    jobs.inner().0.lock().await.insert(id.clone(), tx);
    let map = jobs.inner().0.clone();
    tauri::async_runtime::spawn(async move {
        worker(app, map, id, child, stdout, stderr, rx, duration, out).await;
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn worker(
    app: AppHandle,
    map: CancelMap,
    id: String,
    mut child: Child,
    stdout: ChildStdout,
    stderr: ChildStderr,
    mut cancel: oneshot::Receiver<()>,
    duration: f64,
    out: String,
) {
    // keep the last lines of stderr for error messages
    let tail: Arc<std::sync::Mutex<VecDeque<String>>> = Arc::new(std::sync::Mutex::new(VecDeque::new()));
    let tail2 = tail.clone();
    let err_task = tauri::async_runtime::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let mut q = tail2.lock().unwrap();
            if q.len() >= 40 {
                q.pop_front();
            }
            q.push_back(line);
        }
    });

    let mut lines = BufReader::new(stdout).lines();
    let (mut fps, mut speed, mut size, mut secs) = (0f64, 0f64, 0u64, 0f64);
    let mut cancelled = false;

    loop {
        tokio::select! {
            _ = &mut cancel => {
                cancelled = true;
                let _ = child.kill().await;
                break;
            }
            r = lines.next_line() => match r {
                Ok(Some(line)) => {
                    if let Some((k, v)) = line.split_once('=') {
                        let v = v.trim();
                        match k {
                            "out_time_us" | "out_time_ms" => {
                                if let Ok(n) = v.parse::<f64>() {
                                    secs = n / 1_000_000.0;
                                }
                            }
                            "fps" => fps = v.parse().unwrap_or(fps),
                            "speed" => speed = v.trim_end_matches('x').trim().parse().unwrap_or(speed),
                            "total_size" => size = v.parse().unwrap_or(size),
                            "progress" => {
                                let pct = if v == "end" {
                                    100.0
                                } else if duration > 0.0 {
                                    (secs / duration * 100.0).clamp(0.0, 99.9)
                                } else {
                                    0.0
                                };
                                let eta = if speed > 0.0 && duration > secs { (duration - secs) / speed } else { 0.0 };
                                let _ = app.emit(
                                    "job-progress",
                                    Progress { id: id.clone(), percent: pct, fps, speed, eta, size },
                                );
                            }
                            _ => {}
                        }
                    }
                }
                _ => break,
            }
        }
    }

    let status = child.wait().await;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), err_task).await;
    map.lock().await.remove(&id);
    let ok = !cancelled && matches!(&status, Ok(s) if s.success());
    if !ok {
        let _ = std::fs::remove_file(&out); // remove partial output
    }
    let log = tail.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
    let _ = app.emit("job-done", Done { id, success: ok, cancelled, log });
}

#[tauri::command]
async fn cancel_job(jobs: State<'_, Jobs>, id: String) -> Result<(), String> {
    if let Some(tx) = jobs.inner().0.lock().await.remove(&id) {
        let _ = tx.send(());
    }
    Ok(())
}

/// Picks a free output path (and reserves it) in the output folder.
#[tauri::command]
fn make_output(app: AppHandle, dir: String, stem: String, ext: String, overwrite: bool) -> Result<String, String> {
    let base: PathBuf = if dir.trim().is_empty() {
        app.path().video_dir().map_err(|e| e.to_string())?.join("ZR-Output")
    } else {
        PathBuf::from(dir)
    };
    std::fs::create_dir_all(&base).map_err(|e| format!("Cannot create output folder: {e}"))?;
    let clean: String = stem
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let mut p = base.join(format!("{clean}.{ext}"));
    if !overwrite {
        let mut n = 1;
        while p.exists() {
            p = base.join(format!("{clean}_{n}.{ext}"));
            n += 1;
        }
        let _ = std::fs::File::create(&p); // reserve the name
    }
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
fn list_media(dir: String, recursive: bool) -> Result<Vec<String>, String> {
    const EXT: &[&str] = &[
        "mp4", "mkv", "mov", "webm", "avi", "m4v", "ts", "mp3", "wav", "flac", "aac", "m4a", "ogg", "opus",
    ];
    let mut found = Vec::new();
    let mut stack = vec![PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if recursive {
                    stack.push(p);
                }
            } else if p
                .extension()
                .and_then(|x| x.to_str())
                .map(|x| EXT.contains(&x.to_lowercase().as_str()))
                .unwrap_or(false)
            {
                found.push(p.to_string_lossy().to_string());
            }
        }
    }
    found.sort();
    Ok(found)
}

#[tauri::command]
fn write_concat_list(files: Vec<String>) -> Result<String, String> {
    let mut s = String::new();
    for f in files {
        s.push_str(&format!("file '{}'\n", f.replace('\\', "/").replace('\'', "'\\''")));
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("zr_concat_{ms}.txt"));
    std::fs::write(&p, s).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    let dir = if p.is_dir() {
        p.to_path_buf()
    } else {
        p.parent().map(|x| x.to_path_buf()).unwrap_or_default()
    };
    #[cfg(windows)]
    let prog = "explorer";
    #[cfg(target_os = "macos")]
    let prog = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let prog = "xdg-open";
    std::process::Command::new(prog)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Makes a small H.264 copy so the built-in player can play any format.
#[tauri::command]
async fn make_proxy(path: String) -> Result<String, String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    let out = std::env::temp_dir().join(format!("zr_proxy_{:x}.mp4", h.finish()));
    if out.exists() {
        return Ok(out.to_string_lossy().to_string());
    }
    let res = cmd("ffmpeg", true)
        .args(["-y", "-hide_banner", "-nostdin", "-i"])
        .arg(&path)
        .args([
            "-vf", "scale=-2:480", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "30",
            "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "96k", "-movflags", "+faststart",
        ])
        .arg(&out)
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status.success() {
        let _ = std::fs::remove_file(&out);
        let err = String::from_utf8_lossy(&res.stderr).to_string();
        return Err(err.lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    Ok(out.to_string_lossy().to_string())
}

#[tauri::command]
async fn update_ffmpeg() -> RunResult {
    let res = cmd("winget", false)
        .args(["upgrade", "Gyan.FFmpeg", "--accept-source-agreements", "--accept-package-agreements"])
        .output()
        .await;
    match res {
        Ok(o) if o.status.success() => RunResult {
            success: true,
            output: format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        },
        Ok(o) if {
            let t = String::from_utf8_lossy(&o.stdout);
            t.contains("No available upgrade") || t.contains("No newer package")
        } => RunResult { success: true, output: "Already up to date.".into() },
        Ok(_) => {
            let inst = cmd("winget", false)
                .args(["install", "Gyan.FFmpeg", "--accept-source-agreements", "--accept-package-agreements"])
                .output()
                .await;
            match inst {
                Ok(o) => RunResult {
                    success: o.status.success(),
                    output: format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
                },
                Err(e) => RunResult { success: false, output: format!("winget not available: {e}") },
            }
        }
        Err(e) => RunResult { success: false, output: format!("winget not available: {e}") },
    }
}

#[tauri::command]
async fn check_app_update() -> RunResult {
    let res = cmd("powershell", false)
        .args(["-NoProfile", "-Command", "$ErrorActionPreference='Stop'; $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/golam-mowla/ZR-Cutter/releases/latest' -Headers @{'User-Agent'='ZR-Cutter'}; $exe = ($r.assets | Where-Object { $_.name -like '*-setup.exe' } | Select-Object -First 1).browser_download_url; \"$($r.tag_name)|$exe|$($r.html_url)\""])
        .output()
        .await;
    match res {
        Ok(o) => RunResult {
            success: o.status.success(),
            output: String::from_utf8_lossy(&o.stdout).trim().to_string(),
        },
        Err(e) => RunResult { success: false, output: format!("Failed: {e}") },
    }
}

#[tauri::command]
async fn install_app_update(app: AppHandle, url: String) -> RunResult {
    let script = format!(
        "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; $out = Join-Path $env:TEMP 'ZR-Cutter-setup.exe'; Invoke-WebRequest -Uri '{}' -OutFile $out -UseBasicParsing; Start-Process $out",
        url.replace('\'', "''")
    );
    let res = cmd("powershell", false)
        .args(["-NoProfile", "-Command", &script])
        .output()
        .await;
    match res {
        Ok(o) => {
            // Close the app so the installer can replace its files.
            if o.status.success() {
                app.exit(0);
            }
            RunResult {
                success: o.status.success(),
                output: String::from_utf8_lossy(&o.stderr).trim().to_string(),
            }
        }
        Err(e) => RunResult { success: false, output: format!("Failed: {e}") },
    }
}

#[derive(Serialize)]
pub struct Timeline {
    thumbs: Option<String>,
    wave: Option<String>,
}

/// Renders a thumbnail strip and an audio waveform for the range selector.
#[tauri::command]
async fn make_timeline(path: String, duration: f64, video: bool, audio: bool) -> Result<Timeline, String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    if let Ok(m) = std::fs::metadata(&path) {
        m.len().hash(&mut h);
        m.modified().ok().hash(&mut h);
    }
    let key = h.finish();
    let tmp = std::env::temp_dir();

    let mut thumbs = None;
    if video && duration > 0.0 {
        const N: usize = 10;
        let out = tmp.join(format!("zr_thumbs_{key:x}.png"));
        let mut c = cmd("ffmpeg", true);
        c.args(["-y", "-v", "error", "-nostdin"]);
        let mut graph = String::new();
        for i in 0..N {
            let t = duration * (i as f64 + 0.5) / N as f64;
            c.args(["-ss", &format!("{t:.3}"), "-i"]).arg(&path);
            graph.push_str(&format!(
                "[{i}:v:0]trim=end_frame=1,scale=100:56:force_original_aspect_ratio=increase,crop=100:56,setsar=1[t{i}];"
            ));
        }
        for i in 0..N {
            graph.push_str(&format!("[t{i}]"));
        }
        graph.push_str(&format!("hstack=inputs={N}[o]"));
        c.args(["-filter_complex", &graph, "-map", "[o]", "-frames:v", "1"]).arg(&out);
        if out.exists() || matches!(c.output().await, Ok(r) if r.status.success()) {
            thumbs = Some(out.to_string_lossy().to_string());
        }
    }

    let mut wave = None;
    if audio {
        let out = tmp.join(format!("zr_wave_{key:x}.png"));
        let mut c = cmd("ffmpeg", true);
        c.args(["-y", "-v", "error", "-nostdin", "-i"]).arg(&path);
        c.args([
            "-filter_complex",
            "[0:a:0]aformat=channel_layouts=mono,showwavespic=s=1000x56:colors=white",
            "-frames:v",
            "1",
        ])
        .arg(&out);
        if out.exists() || matches!(c.output().await, Ok(r) if r.status.success()) {
            wave = Some(out.to_string_lossy().to_string());
        }
    }
    Ok(Timeline { thumbs, wave })
}

fn is_project(path: &str) -> bool {
    path.to_lowercase().ends_with(".zrproj")
}

#[tauri::command]
fn save_project(path: String, data: String) -> Result<(), String> {
    if !is_project(&path) {
        return Err("Project files must end with .zrproj".into());
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_subtitle(path: String, data: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".srt") {
        return Err("Subtitle files must end with .srt".into());
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_project(path: String) -> Result<String, String> {
    if !is_project(&path) {
        return Err("Not a .zrproj file".into());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Jobs::default())
        .invoke_handler(tauri::generate_handler![
            check_ffmpeg,
            probe_file,
            run_ffmpeg,
            cancel_job,
            make_output,
            list_media,
            write_concat_list,
            open_folder,
            make_proxy,
            make_timeline,
            save_project,
            load_project,
            save_subtitle,
            update_ffmpeg,
            check_app_update,
            install_app_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZR Cutter");
}
