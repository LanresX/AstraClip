English | [Русский](README.ru.md)

# AstraClip

AstraClip saves the last seconds of your game when you press F8 and records full videos to MKV when you press F9. Both work at the same time and files stay on your PC. In the built-in editor you can trim pauses, mute Discord or other apps, and export a separate MP4.

Switch the interface between Russian and English with the RU / EN toggle in the sidebar. Switching applies right away and does not clear the recording buffer.

## First clip

1. Unpack AstraClip-1.2.1.zip (keep the tools folder next to AstraClip.exe), run AstraClip.exe, and accept the Windows prompt. Admin rights are needed so the hotkeys also work in games running as administrator.
2. Wait until the status shows "Recording". You can minimize the window. By default AstraClip keeps the last 30 seconds in memory.
3. Press F8 to save a replay clip. A "Clip saved" popup appears and a short sound plays. The file is saved to Videos -> AstraClip and opens from the Clips section.

Closing the app or changing recording settings clears the replay buffer. If less time has passed than the chosen length, only the available part is saved, and duration can differ by about a second. You can turn off the save sound in Settings -> Audio -> Save sound.

If you only have the source code, start with [Build](#build).

## Full recording

Press F9 to start recording a video to MKV and press F9 again to stop and save it, or use the Record button in the sidebar. The button shows the elapsed time while recording is active.

- Saving replay clips with F8 continues working while full recording is running.
- Full recordings appear in Clips with a REC label and open in the same editor for trimming, muting tracks, and exporting to MP4.
- You can pick another hotkey (F1 to F11), add Ctrl + Shift, and choose a different storage folder under Settings -> Replay. Save and record hotkeys cannot be the same.
- Settings cannot be changed while a full recording is running or saving. Closing the app waits until the recording is saved.
- Apps that start playing sound after recording begins, such as Spotify, are picked up on a free separate track inside AstraClip (within the six-track limit, including the microphone).
- Full recordings are saved as MKV. If MP4 with mixed sound is selected for replay clips, full recordings also use one mixed audio track.

## Editing and audio

- Trim the start or end: drag the green handles on the timeline, or right-click and pick "Trim to this point" or "Trim after this point".
- Remove a part from the middle: right-click the timeline and pick "Cut here…", or click "Cut segment". Drag the orange handles or move the selection body, then click "Confirm cut" or press Enter. You can add more cuts, undo the last step (Ctrl + Z), or reset all edits.
- Edit individual audio tracks: use the track lanes right above the video timeline. Right-click a lane to cut a section, keep only a section, add more kept sections on the same track, cut before or after a point, restore a cut section, or reset the track.
- Zoom and scrub: use the zoom buttons (up to 40x), Ctrl + wheel, or Ctrl + -, Ctrl + +, and Ctrl + 0. Drag the ruler or playhead to scrub, scroll horizontally when zoomed in, or hold the middle mouse button to pan. Press Space to play or pause and Left/Right arrows to nudge the position.
- Mute Discord, Spotify, music, or your microphone: uncheck the tracks under "Tracks" to the right of the video. They toggle immediately in preview and are left out of the export.
- Save progress or export: "Save edits" remembers your cuts and muted tracks inside AstraClip without changing the original file. "Export to MP4" saves a separate MP4 into the Exported subfolder inside your clips folder, shows it in Explorer, and lists it in the Exported section. The Copy button works for MP4 clips; export MKV clips to MP4 first to copy them.

Toggle "Preview cuts" to skip removed parts during playback.

To pick which apps are heard after recording, keep MKV with separate tracks and "Separate tracks (auto)" (the default). AstraClip finds apps playing audio and records them separately, up to six tracks total including the microphone. If an app just started playing sound, its track may begin with a short delay.

Other audio modes are in Settings -> Audio: "Selected only" (pick running apps or add an .exe name manually, up to six tracks in MKV including the microphone), "All system audio" (all desktop audio on one shared track, which cannot be split later), and "Off". The microphone toggles separately in every mode.

If you want a ready-to-share file without editing tracks later, choose MP4 with mixed sound. It combines up to eight selected apps and your microphone into one track. When exporting from the editor, video is copied without re-encoding if you only changed audio tracks. If you trimmed or cut the clip, video is re-encoded to H.264 so cuts land on the chosen frames. Multiple remaining tracks are mixed into one, and muting every track exports an MP4 without sound.

## If something gets in the way

| Issue | What to check |
| --- | --- |
| F8 or F9 is used by another app | AstraClip still listens for them in shared mode. If needed, pick F1 to F11 or add Ctrl + Shift in Settings -> Replay. |
| Popup is not visible over the game | Switch the game to borderless windowed mode. You can always check saved clips and recordings in the Clips section. |
| Black screen | Switch the capture method between DXGI and Windows Graphics Capture in Settings -> Video. Windows must be unlocked. |
| Game loses FPS | Try 720p and 30 FPS. Auto mode picks hardware H.264 (AMD, NVIDIA, or Intel) when available; x264 uses the CPU. |
| An app is missing from the clip or recording | The app needs an open window when it starts playing sound, and up to six tracks fit including the microphone. In Settings -> Audio -> Selected only, you can also add its .exe name manually. |
| Recording does not start or stops | AstraClip retries automatically every 12 seconds. Check engine.log in your AstraClip data folder. |

Buffer length goes from 5 seconds to 5 minutes. You can record the primary monitor, a chosen monitor, or all monitors in one frame, at 24 to 120 FPS, original or 720p to 2160p height, and 2 to 80 Mbps. Settings, temporary previews, and engine.log are stored in %LOCALAPPDATA%\AstraClip.

## Changes in 1.2.1

### What's new

- Added a separate Exported section in the sidebar. Exported MP4 videos are now saved to the Exported subfolder inside your clips folder, and the folder button switches between clips and exports.
- Thumbnails in the library and recording notifications now appear faster without polling delays.
- External MKV clips with other audio formats can now be previewed and exported to MP4.

### Fixes

- Fixed closing AstraClip while a clip is saving, a recording is finishing, or an MP4 is exporting so files no longer get cut short.
- Fixed replay clips recorded in MP4 format showing up in Exported instead of Clips.
- Fixed the player dialog getting stuck if a file was deleted or moved before opening or exporting, and fixed gallery thumbnails stopping on missing files.
- Fixed the mute button on the video player not working on single-track MP4 files, and fixed brief audio leaks on tracks muted from the start.
- Fixed Ctrl + Z undo not working on Russian keyboard layouts, Space double-toggling play/pause when the video player is focused, selection dragging stalling during zoomed auto-scroll, and stuck panning after middle-click drag.
- Fixed apps that started playing sound mid-recording losing their track names when AstraClip is closed during an active recording.
- Fixed startup failing when a custom storage folder is disconnected or unavailable: AstraClip now falls back to the default folder with a warning.
- Fixed GPU auto-selection preferring integrated AMD graphics over a discrete NVIDIA card on hybrid systems.
- Fixed the save sound falling back to the wrong audio device on some audio drivers.
- Fixed favorites and saved edits colliding between files with the same name in Clips and Exported.
- Fixed untitled track names staying in the previous language after switching between RU and EN, and fixed chapter titles overwriting the last audio track name.
- Fixed Settings closing and discarding edits when a custom folder path is invalid, fixed blank display selection when a saved monitor is disconnected, and fixed hotkey conflict hints staying visible after fixing the key.
- Fixed single-instance launch un-maximizing an already open window, fixed minimum window size scaling at high Windows DPI, and prevented leftover background processes after stopping capture.

## Changes in 1.2.0

### What's new

- Multi-track MKV recordings open much faster without re-encoding audio for preview, and track toggles apply immediately.
- Single-track and silent MP4 files open directly without copying, and MP4 export runs in one pass without extra temporary copies.
- Added editable audio track lanes above the video timeline with cut, keep only, multiple kept sections, cut before or after, restore section, and reset track actions.
- Added timeline zoom up to 40x, a time ruler, sticky track labels, middle-mouse panning, edge auto-scroll, draggable selection boxes, and editor keyboard shortcuts.
- Added a Storage folder setting under Settings -> Replay with a folder picker and reset to default.

### Fixes

- Fixed "Cut here…" on long videos where handles overlapped on a tiny 1-second selection. Handles now sit outside selection edges with larger grab areas.
- Fixed dropped handle drags and jumpy scrubbing on long recordings.
- Audio track cuts now mute immediately in preview without reloading the video.

## Changes in 1.1.0

### What's new

- Added manual video recording to MKV alongside the replay buffer (F9 or the Record button with a timer).
- Saving replays with F8 continues working during manual recording.
- Added a separate recording hotkey with an optional Ctrl + Shift modifier under Settings -> Replay.
- Starting and saving a recording shows a popup and plays the save sound when enabled.
- Manual recordings appear in Clips with a REC label and open in the same editor.

### Fixes

- Apps that start playing sound mid-recording, such as Spotify, are now captured on their own track, heard in preview, toggled on or off, and exported to MP4.
- Already assigned apps stay on their own tracks until the recording ends and do not mix together.
- Recording settings are locked while a recording is active or saving, and closing the app waits until the recording is saved.
- Older settings using F9 for replay automatically move the recording hotkey to F10 instead of resetting settings.

## Build

To run AstraClip, you need Windows x64, [OBS Studio 32.x](https://github.com/obsproject/obs-studio/releases/tag/32.0.4), and [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). AstraClip uses libraries from the installed OBS, so OBS itself does not need to be open. If OBS is installed elsewhere, set `ASTRACLIP_OBS` to that folder.

For MKV preview and MP4 export, download [FFmpeg for Windows x64](https://www.gyan.dev/ffmpeg/builds/) with `libx264` support and place `ffmpeg.exe` in a `tools` folder in the project root. When moving the built executable elsewhere, keep the `tools` folder next to it.

To build from source, you need Rust stable with the `x86_64-pc-windows-msvc` target and Visual Studio Build Tools with C++ and the Windows SDK.

```powershell
cargo test --release --locked
cargo build --release --locked
```

The built executable appears at `target\release\AstraClip.exe`.

To check recording without capturing your desktop or microphone, run the self-test. It saves a solid-color replay MKV, two manual recording MKVs, and a log into `astra-test`.

```powershell
Start-Process .\target\release\AstraClip.exe -ArgumentList '--self-test' -Wait
```

## License

AstraClip source code is licensed under GPL-2.0-or-later ([LICENSE](LICENSE)). Recording uses [libobs](https://docs.obsproject.com/reference-core), and playback and export use [FFmpeg](https://ffmpeg.org/) (license copy in [tools/COPYING.GPLv3](tools/COPYING.GPLv3)).

Interface and text work drew on recommendations from [Unslop](https://github.com/heydamir/unslop) by Damir Sokolovsky (CC BY 4.0), [Humanizer](https://github.com/blader/humanizer), and [humanize-writing](https://github.com/jpeggdev/humanize-writing).
