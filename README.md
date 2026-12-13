# ZR Cutter

A fast, lightweight desktop GUI for **ffmpeg** (Tauri + Rust). Cut, merge, convert, compress, extract audio, crop, speed, GIF, subtitles and batch jobs, with a live ffmpeg command bar.

## What is new in v1.1
- **No more freezing.** ffmpeg now runs in a background task. The UI stays smooth, with real progress, speed and ETA, and a working **Cancel** button.
- **Built-in video player** with Set In / Set Out, play selection, loop, speed, frame step. Formats the player cannot play get an automatic small preview copy.
- **Timeline range selector** (drag handles, typed timecodes, ±1 frame / ±1 second nudges) for Cut, Extract Audio and GIF.
- **Separate formats** for video, audio and GIF/image.
- **Compress by** target size (MB), quality (CRF) or platform preset, with an estimated output size.
- **Job queue** with parallel jobs, **Batch** folder mode, **Merge** list, drag and drop.
- **Settings:** output folder, file name template, parallel jobs, CPU priority, GPU encoder, defaults, after-finish actions.

## Requirements
- Windows 10/11 (macOS and Linux should also build)
- ffmpeg and ffprobe in PATH: `winget install Gyan.FFmpeg`

## Develop
```
npm install
npm run tauri dev
```

## Build an installer
```
npm run tauri build
```

## Publish a release on GitHub
```
git tag v1.1.0
git push origin v1.1.0
```
The workflow in `.github/workflows/release.yml` builds the Windows installer and attaches it to a GitHub Release automatically.

## Keyboard shortcuts
Tool letters (C, M, V, K, A, R, S, G, T, B) · Space play/pause · I / O set In and Out · , and . step one frame

## Notes
- Compress target size uses single-pass average bitrate, so the result is close to, not exactly, the target.
- Pause/Resume of a running job is not included yet. Cancel is.
