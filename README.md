English | [Русский](README.ru.md)

# AstraClip

AstraClip saves the last seconds of your game when you press F8. Clips stay on your PC. In the built-in editor you can trim pauses, mute Discord or other apps, and export a separate MP4.

Switch the interface between Russian and English with the RU / EN toggle in the sidebar. Switching applies right away and does not clear the recording buffer.

## First clip

1. Run AstraClip.exe and accept the Windows prompt. Admin rights are needed so the hotkey also works in games running as administrator.
2. Wait until the status shows "Recording". You can minimize the window. By default AstraClip keeps the last 30 seconds in memory.
3. Press F8. A "Clip saved" popup appears and a short sound plays. The file is saved to Videos → AstraClip and opens from the Clips section.

Closing the app or changing recording settings clears the buffer. If less time has passed than the chosen length, only the available part is saved, and duration can differ by about a second. You can turn off the save sound in Settings → Sound → Save sound.

If you only have the source code, start with [Build](#build).

## Editing and audio

- Trim the start or end: drag the green handles on the timeline, or right-click and pick "Trim to this point" or "Trim after this point".
- Remove a part from the middle: right-click the timeline and pick "Cut here…", or click "Cut segment". Move the orange handles and click "Confirm cut". You can add more cuts, undo the last step, or reset all edits.
- Mute Discord, music, or your microphone: uncheck the tracks under "Tracks" to the right of the video. They are removed from the preview and the export.
- Save progress or export: "Save edits" remembers your cuts and muted tracks inside AstraClip without changing the original file. "Export to MP4" saves a separate MP4 next to the original and shows it in Explorer. The Copy button works for MP4 clips; export MKV clips to MP4 first to copy them.

Toggle "Preview cuts" to skip removed parts during playback.

To pick which apps are heard after recording, keep MKV with separate tracks and "Separate tracks (auto)" (the default). AstraClip finds apps playing audio and records them separately, up to six tracks total including the microphone. If an app just started playing sound, its track may begin with a short delay.

Other audio modes are in Settings → Sound: "Selected only" (pick running apps or add an .exe name manually, up to six tracks in MKV including the microphone), "All system audio" (all desktop audio on one shared track, which cannot be split later), and "Off". The microphone toggles separately in every mode.

If you want a ready-to-share file without editing tracks later, choose MP4 with mixed sound. It combines up to eight selected apps and your microphone into one track. When exporting from the editor, video is copied without re-encoding if you only changed audio tracks. If you trimmed or cut the clip, video is re-encoded to H.264 so cuts land on the chosen frames. Multiple remaining tracks are mixed into one, and muting every track exports an MP4 without sound.

## If something gets in the way

| Issue | What to check |
| --- | --- |
| F8 is used by another app | AstraClip still listens for it in shared mode. If needed, pick F1 to F11 or add Ctrl + Shift in Settings → Replay. |
| Popup is not visible over the game | Switch the game to borderless windowed mode. You can always check saved clips in the Clips section. |
| Black screen | Switch the capture method between DXGI and Windows Graphics Capture in Settings → Video. Windows must be unlocked. |
| Game loses FPS | Try 720p and 30 FPS. Auto mode picks hardware H.264 (AMD, NVIDIA, or Intel) when available; x264 uses the CPU. |
| An app is missing from the clip | The app needs an open window. In Settings → Sound → Selected only, you can also add its .exe name manually. |
| Recording does not start or stops | AstraClip retries automatically every 12 seconds. Check engine.log in your AstraClip data folder. |

Buffer length goes from 5 seconds to 5 minutes. You can record the primary monitor, a chosen monitor, or all monitors in one frame, at 24 to 120 FPS, original or 720p to 2160p height, and 2 to 80 Mbps. Settings, temporary previews, and engine.log are stored in %LOCALAPPDATA%\AstraClip.

## Build

To run AstraClip, you need Windows x64, [OBS Studio 32.x](https://github.com/obsproject/obs-studio/releases/tag/32.0.4), and [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). AstraClip uses libraries from the installed OBS, so OBS itself does not need to be open. If OBS is installed elsewhere, set `ASTRACLIP_OBS` to that folder.

For MKV preview and MP4 export, download [FFmpeg for Windows x64](https://www.gyan.dev/ffmpeg/builds/) with `libx264` support and place `ffmpeg.exe` in a `tools` folder in the project root. When moving the built executable elsewhere, keep the `tools` folder next to it.

To build from source, you need Rust stable with the `x86_64-pc-windows-msvc` target and Visual Studio Build Tools with C++ and the Windows SDK.

```powershell
cargo test --release --locked
cargo build --release --locked
```

The built executable appears at `target\release\AstraClip.exe`.

To check recording without capturing your desktop or microphone, run the self-test. It saves a solid-color MKV and a log into `astra-test`.

```powershell
Start-Process .\target\release\AstraClip.exe -ArgumentList '--self-test' -Wait
```

## License

AstraClip source code is licensed under GPL-2.0-or-later ([LICENSE](LICENSE)). Recording uses [libobs](https://docs.obsproject.com/reference-core), and playback and export use [FFmpeg](https://ffmpeg.org/) (license copy in [tools/COPYING.GPLv3](tools/COPYING.GPLv3)).

Interface and text work drew on recommendations from [Unslop](https://github.com/heydamir/unslop) by Damir Sokolovsky (CC BY 4.0), [Humanizer](https://github.com/blader/humanizer), and [humanize-writing](https://github.com/jpeggdev/humanize-writing).
