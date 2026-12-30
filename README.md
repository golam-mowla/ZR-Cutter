# ZR Cutter

A fast, lightweight desktop GUI for **ffmpeg** (Tauri + Rust). Cut, merge, convert, compress, extract audio, crop, speed, GIF, subtitles and batch jobs, with a live ffmpeg command bar.

## What is new in v2.1
- **Seek step:** frame, second or minute steps with the arrow keys (Shift for 10x).
- **J / L** shuttle, **[ ]** jump to In and Out, and markers.
- **Typed time:** Hour, Min, Sec and Frame boxes with Mark In / Mark Out.
- **Subtitle editor:** load SRT or VTT, edit with live preview, and save as SRT.

## What is new in v1.8
- New minimal design with light and dark themes, icons and a responsive layout.
- Cut: remove selection, split into 30/60/90 s parts, 9:16 crop, saved ranges.
- Redesigned Settings with an Updates page for the app and FFmpeg.
- Update popup on start: update now, skip this version, or later.

## What is new in v1.3
- **Extract Subs:** save embedded subtitle tracks as SRT, ASS or VTT.
- **Transitions** in Merge and Multi Cut.
- **Undo / Redo** and **project files** (.zrproj).
- **Timeline** thumbnails and audio waveform.

## What is new in v1.2
- **Multi Cut:** keep several parts of one video and join them.
- **Text / Logo:** title text and image watermark.
- **Add Music:** mix or replace audio with background music.
- **Color / Fade:** brightness, contrast, saturation, fade in and out.
- **Save frame:** export the current frame as PNG.
- Fixed: 21:9 and 4:3 crop, 0.25x speed with audio, filters on a lossless cut.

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
git tag v1.8.0
git push origin v1.8.0
```
The workflow in `.github/workflows/release.yml` builds the Windows installer and attaches it to a GitHub Release automatically.

## Keyboard shortcuts
Tool letters (C, M, V, K, A, R, S, G, T, B, P, W, U, F, E) · Ctrl+Z / Ctrl+Y undo and redo · Ctrl+S save project · Space play/pause · I / O set In and Out · , and . step one frame

## Notes
- Compress target size uses single-pass average bitrate, so the result is close to, not exactly, the target.
- Pause/Resume of a running job is not included yet. Cancel is.
