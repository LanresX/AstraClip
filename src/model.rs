use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::*,
};
use windows::core::BOOL;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Config {
    pub seconds: u32,
    pub fps: u32,
    pub height: u32,
    pub mbps: u32,
    pub key: u32,
    #[serde(default)]
    pub key_combo: bool,
    #[serde(default = "default_rec_key")]
    pub rec_key: u32,
    #[serde(default)]
    pub rec_key_combo: bool,
    #[serde(default)]
    pub method: u32,
    pub display: String,
    pub encoder: String,
    #[serde(default = "default_container")]
    pub container: String,
    pub audio: bool,
    #[serde(default = "default_auto_tracks")]
    pub auto_tracks: bool,
    #[serde(default)]
    pub selected_only: bool,
    #[serde(default)]
    pub audio_apps: Vec<String>,
    pub mic: bool,
    pub cursor: bool,
    #[serde(default = "default_save_sound")]
    pub save_sound: bool,
    #[serde(default)]
    pub clips_dir: String,
}
fn default_save_sound() -> bool {
    true
}
fn default_rec_key() -> u32 {
    9
}
fn default_container() -> String {
    "mkv".into()
}
fn default_auto_tracks() -> bool { true }
impl Default for Config {
    fn default() -> Self {
        Self {
            seconds: 30,
            fps: 60,
            height: 1080,
            mbps: 16,
            key: 8,
            key_combo: false,
            rec_key: default_rec_key(),
            rec_key_combo: false,
            method: 0,
            display: "primary".into(),
            encoder: "auto".into(),
            container: default_container(),
            audio: true,
            auto_tracks: true,
            selected_only: false,
            audio_apps: vec![],
            mic: false,
            cursor: true,
            save_sound: default_save_sound(),
            clips_dir: String::new(),
        }
    }
}
impl Config {
    pub fn automatic_tracks(&self) -> bool {
        self.audio && self.auto_tracks && !self.selected_only && self.container == "mkv"
    }
    pub fn valid(&self) -> bool {
        (5..=300).contains(&self.seconds)
            && [24, 30, 48, 60, 90, 120].contains(&self.fps)
            && [0, 720, 1080, 1440, 2160].contains(&self.height)
            && (2..=80).contains(&self.mbps)
            && (1..=11).contains(&self.key)
            && (1..=11).contains(&self.rec_key)
            && (self.key != self.rec_key || self.key_combo != self.rec_key_combo)
            && ["auto", "amf", "nvenc", "qsv", "cpu"].contains(&self.encoder.as_str())
            && self.display.len() < 64
            && self.method <= 2
            && matches!(self.container.as_str(), "mkv" | "mp4")
            && (self.container != "mkv" || !self.selected_only
                || self.audio_apps.len() + usize::from(self.mic) <= crate::audio::MIXES)
            && crate::audio::valid_selection(self)
            && valid_clips_dir(&self.clips_dir)
    }
}
pub fn valid_clips_dir(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.len() > 240 || trimmed.chars().any(char::is_control) {
        return false;
    }
    std::path::Path::new(trimmed).is_absolute()
}
pub fn resolve_clips_dir(raw: &str, default_dir: PathBuf) -> PathBuf {
    let trimmed = raw.trim();
    if !trimmed.is_empty() && valid_clips_dir(trimmed) {
        PathBuf::from(trimmed)
    } else {
        default_dir
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Display {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub primary: bool,
}
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn visit(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
        unsafe {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut info.monitorInfo).as_bool() {
                let r = info.monitorInfo.rcMonitor;
                let v = &mut *(p.0 as *mut Vec<Display>);
                v.push(Display {
                    name: String::from_utf16_lossy(&info.szDevice)
                        .trim_end_matches('\0')
                        .to_owned(),
                    x: r.left,
                    y: r.top,
                    w: (r.right - r.left) as u32,
                    h: (r.bottom - r.top) as u32,
                    primary: info.monitorInfo.dwFlags & 1 != 0,
                });
            }
            BOOL(1)
        }
    }
    let mut result: Vec<Display> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(visit),
            LPARAM(&mut result as *mut _ as isize),
        );
    }
    result.sort_by_key(|d| !d.primary);
    result
}

pub fn tr<'a>(en: bool, ru: &'a str, eng: &'a str) -> &'a str {
    if en { eng } else { ru }
}
pub fn env_en() -> bool {
    std::env::var("ASTRACLIP_LANG").is_ok_and(|v| v == "en")
}
pub fn normalize_lang(lang: &str) -> String {
    if lang == "en" { "en".into() } else { "ru".into() }
}
pub fn layout(c: &Config, mut screens: Vec<Display>, en: bool) -> Result<(Vec<Display>, [u32; 4]), String> {
    screens.retain(|d| {
        c.display == "all" || c.display == d.name || (c.display == "primary" && d.primary)
    });
    let x = screens
        .iter()
        .map(|d| d.x)
        .min()
        .ok_or_else(|| tr(en, "Монитор отключён. Выберите другой экран.", "Display disconnected. Choose another screen."))?;
    let y = screens.iter().map(|d| d.y).min().unwrap();
    let (mut w, mut h) = (0, 0);
    for d in &mut screens {
        d.x -= x;
        d.y -= y;
        w = w.max(d.x as u32 + d.w);
        h = h.max(d.y as u32 + d.h);
    }
    if w == 0 || h == 0 {
        return Err(tr(en, "Не удалось определить размер экрана", "Could not determine screen size").into());
    }
    let scale = if c.height == 0 {
        1.0
    } else {
        (c.height as f64 / h as f64).min(1.0)
    };
    let even = |n| ((n as f64 * scale / 2.).round() as u32) * 2;
    Ok((screens, [w, h, even(w), even(h)]))
}
pub fn obs_bin() -> PathBuf {
    std::env::var_os("ASTRACLIP_OBS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files\obs-studio"))
        .join("bin/64bit")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validation() {
        let mut c = Config::default();
        assert!(c.valid());
        c.seconds = 0;
        assert!(!c.valid());
        c.seconds = 300;
        c.fps = 120;
        assert!(c.valid());
        c.mbps = 900;
        assert!(!c.valid());
        c = Config::default();
        c.rec_key = c.key;
        c.rec_key_combo = c.key_combo;
        assert!(!c.valid());
        c.rec_key_combo = true;
        assert!(c.valid());
        c.clips_dir = "relative/path".into();
        assert!(!c.valid());
        c.clips_dir = r"F:\Астраклип".into();
        assert!(c.valid());
        assert_eq!(
            resolve_clips_dir(&c.clips_dir, PathBuf::from(r"C:\Default")),
            PathBuf::from(r"F:\Астраклип")
        );
        assert_eq!(
            resolve_clips_dir("", PathBuf::from(r"C:\Default")),
            PathBuf::from(r"C:\Default")
        )
    }
    #[test]
    fn composite() {
        let d = Display {
            name: "a".into(),
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            primary: true,
        };
        let v = vec![
            d.clone(),
            Display {
                x: -1920,
                y: -360,
                primary: false,
                name: "b".into(),
                ..d
            },
        ];
        assert_eq!(
            layout(&Config::default(), v.clone(), false).unwrap().1,
            [1920, 1080, 1920, 1080]
        );
        let c = Config {
            display: "all".into(),
            ..Default::default()
        };
        let (monitors, dims) = layout(&c, v, false).unwrap();
        assert_eq!(dims, [3840, 1440, 2880, 1080]);
        assert_eq!(monitors[0].y, 360);
        assert_eq!(monitors[1].x, 0)
    }
}
