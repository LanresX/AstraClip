use crate::model::Config;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PWSTR},
};

pub const MAX_APPS: usize = 8;
pub const MIXES: usize = 6;
// Channel 0 holds the desktop, channel 1 the mic, channels 2..9 the output mix.
pub const CHANNELS: u32 = MAX_APPS as u32 + 2;

fn valid_exe(name: &str) -> bool {
    name.trim() == name
        && name.len() > 4
        && name.encode_utf16().count() <= 255
        && name.to_ascii_lowercase().ends_with(".exe")
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

pub fn valid_selection(config: &Config) -> bool {
    let apps = &config.audio_apps;
    (!config.selected_only || (config.audio && !apps.is_empty()))
        && apps.len() <= MAX_APPS
        && apps.iter().enumerate().all(|(i, name)| {
            valid_exe(name) && !apps[..i].iter().any(|n| n.to_lowercase() == name.to_lowercase())
        })
}

// Only enumerate when the picker opens or the user requests a refresh.
// Window titles and full paths never leave this function.
pub fn applications() -> Vec<String> {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(window).as_bool()
                || GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
                || GetWindowLongW(window, GWL_STYLE) as u32 & WS_CHILD.0 != 0
            {
                return BOOL(1);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == 0 || pid == std::process::id() {
                return BOOL(1);
            }
            if let Some(name) = process_exe(pid) {
                let apps = &mut *(data.0 as *mut BTreeMap<String, String>);
                apps.insert(name.to_lowercase(), name);
            }
            BOOL(1)
        }
    }
    let mut apps = BTreeMap::<String, String>::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut apps as *mut _ as isize));
    }
    apps.into_values().collect()
}

fn process_exe(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let query = QueryFullProcessImageNameW(
            handle, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut size,
        );
        let _ = CloseHandle(handle);
        query.ok()?;
        let full = String::from_utf16_lossy(&path[..size as usize]);
        full.rsplit('\\').next().filter(|n| valid_exe(n)).map(str::to_owned)
    }
}

pub fn playing_applications() -> windows::core::Result<Vec<String>> {
    use windows::{
        Win32::{Media::Audio::*, System::Com::{CoCreateInstance, CLSCTX_ALL}},
    };
    let mut active = BTreeMap::new();
    let host_pid = std::env::var("ASTRACLIP_HOST_PID").ok().and_then(|s| s.parse::<u32>().ok());
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoints = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..endpoints.GetCount()? {
            let Ok(device) = endpoints.Item(i) else { continue };
            for pid in active_render_processes(&device) {
                if pid != 0 && pid != std::process::id() && Some(pid) != host_pid
                    && let Some(name) = process_exe(pid)
                {
                    active.insert(name.to_lowercase(), name);
                }
            }
        }
    }
    if active.is_empty() { return Ok(Vec::new()); }
    // The OBS per-process source needs a top-level window to resolve an app.
    Ok(applications().into_iter().filter(|name| active.contains_key(&name.to_lowercase())).collect())
}

pub fn active_render_processes(device: &windows::Win32::Media::Audio::IMMDevice) -> Vec<u32> {
    use windows::{
        Win32::{Media::Audio::*, System::Com::CLSCTX_ALL},
        core::Interface,
    };
    unsafe {
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return Vec::new();
        };
        let Ok(sessions) = manager.GetSessionEnumerator() else { return Vec::new(); };
        (0..sessions.GetCount().unwrap_or_default())
            .filter_map(|i| sessions.GetSession(i).ok())
            .filter(|s| s.GetState().ok() == Some(AudioSessionStateActive))
            .filter_map(|s| s.cast::<IAudioSessionControl2>().ok()?.GetProcessId().ok())
            .collect()
    }
}

pub const EMPTY_TRACK_PREFIX: &str = "AstraClip unused track ";

pub fn app_settings(name: &str) -> Value {
    let encoded = name.replace('#', "#22").replace(':', "#3A");
    json!({"window":format!("::{encoded}"),"priority":2})
}

pub struct Source<'a> {
    pub channel: u32,
    pub kind: &'static str,
    pub app: Option<&'a str>,
    pub settings: Value,
}
impl Source<'_> {
    pub fn title(&self, en: bool) -> &str {
        self.app.unwrap_or(if self.kind == "wasapi_input_capture" {
            crate::model::tr(en, "Микрофон", "Microphone")
        } else {
            crate::model::tr(en, "Системный звук", "System sound")
        })
    }
}

pub fn routes(config: &Config) -> Vec<Source<'_>> {
    let mut sources = Vec::new();
    if config.mic {
        sources.push(Source {
            channel: 1, kind: "wasapi_input_capture", app: None,
            settings: json!({"device_id":"default"}),
        });
    }
    if config.audio && config.selected_only {
        // OBS WINDOW_PRIORITY_EXE (2) requires an executable match. Empty title
        // and class allow the game to change titles or restart with a new PID.
        for (i, name) in config.audio_apps.iter().enumerate() {
            sources.push(Source {
                channel: 2 + i as u32, kind: "wasapi_process_output_capture",
                app: Some(name),
                settings: app_settings(name),
            });
        }
    } else if config.audio && !config.automatic_tracks() {
        sources.push(Source {
            channel: 2, kind: "wasapi_output_capture", app: None,
            settings: json!({"device_id":"default"}),
        });
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_enable_automatic_tracks_and_preserve_sound_off() {
        let mut old = serde_json::to_value(Config::default()).unwrap();
        old.as_object_mut().unwrap().remove("selected_only");
        old.as_object_mut().unwrap().remove("audio_apps");
        old.as_object_mut().unwrap().remove("auto_tracks");
        let cfg: Config = serde_json::from_value(old.clone()).unwrap();
        assert!(cfg.automatic_tracks());
        assert!(routes(&cfg).is_empty());
        old["auto_tracks"] = json!(false);
        let mixed: Config = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(routes(&mixed)[0].kind, "wasapi_output_capture");
        old["audio"] = json!(false);
        let cfg: Config = serde_json::from_value(old).unwrap();
        assert!(routes(&cfg).is_empty());
    }

    #[test]
    fn selective_capture_is_exclusive_and_mic_is_independent() {
        let mut cfg = Config {
            selected_only: true,
            audio_apps: vec!["Game#1.exe".into(), "Игра.exe".into()],
            ..Default::default()
        };
        assert!(cfg.valid());
        let mix = routes(&cfg);
        assert_eq!(mix.len(), 2);
        assert!(mix.iter().all(|s| s.kind == "wasapi_process_output_capture"));
        assert_eq!(mix[0].settings, json!({"window":"::Game#221.exe","priority":2}));
        assert_ne!(mix[0].channel, mix[1].channel);
        cfg.mic = true;
        assert_eq!(routes(&cfg).len(), 3);
        cfg.audio = false;
        cfg.selected_only = false;
        assert_eq!(routes(&cfg).len(), 1);
        assert_eq!(routes(&cfg)[0].kind, "wasapi_input_capture");
    }

    #[test]
    fn invalid_lists_cannot_enable_system_mix() {
        let mut cfg = Config { selected_only: true, ..Default::default() };
        assert!(!cfg.valid());
        assert!(routes(&cfg).is_empty());
        for name in ["game.exe", "a:b.exe", "../game.exe", "x\0.exe", "a.mp3"] {
            cfg.audio_apps = vec!["Game.exe".into(), name.into()];
            assert!(!cfg.valid());
        }
        cfg.audio_apps = (0..=MAX_APPS).map(|i| format!("game{i}.exe")).collect();
        assert!(!cfg.valid());
    }
}