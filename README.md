# ZR Cutter

A fast, lightweight desktop GUI for **FFmpeg**, built with **Tauri (Rust + WebView2)**.

## Features
- **CLI Speed:** Runs `ffmpeg` and `ffprobe` directly as native child processes (supports `-c copy` lossless stream copy and hardware acceleration: NVENC, QSV, AMF).
- **All-in-One Media Tools:** Cut / Trim, Merge, Convert, Compress, Extract Audio, Crop / Resize, Speed, GIF Maker, Subtitles.
- **Live FFmpeg Command Bar:** View and copy the exact `ffmpeg` command in real time.
- **Light / Night Theme:** Toggle between dark and light modes.
- **Built-in Updates:** Check for ZR Cutter app updates and update FFmpeg directly from the UI.

## Development
```bash
npm install
npm run dev
```

## Build
```bash
npm run build
```
