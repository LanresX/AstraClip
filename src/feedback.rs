use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Media::Audio::*,
        System::Com::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const WIDTH: i32 = 216;
const HEIGHT: i32 = 48;
const HIDE_TIMER: usize = 1;
const VISIBLE_MS: u32 = 2400;
static SAVE_SOUND: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/saved.wav"));
static USE_EN: AtomicBool = AtomicBool::new(false);
static KIND: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FeedbackKind {
    ClipSaved = 0,
    RecStarted = 1,
    RecSaved = 2,
}

pub struct SaveFeedback {
    window: HWND,
}

impl SaveFeedback {
    pub fn new(instance: HINSTANCE) -> Self {
        unsafe {
            let class = WNDCLASSW {
                hInstance: instance,
                lpfnWndProc: Some(procedure),
                lpszClassName: w!("AstraClipSaveFeedback"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                class.lpszClassName, w!("Клип сохранён"), WS_POPUP, 0, 0, WIDTH, HEIGHT,
                None, None, Some(instance), None,
            ).unwrap_or_default();
            if !window.is_invalid() {
                let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
                let _ = SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE);
            }
            Self { window }
        }
    }

    pub fn show(&self, kind: FeedbackKind, sound: bool, target: HWND, en: bool) {
        USE_EN.store(en, Ordering::Release);
        KIND.store(kind as u8, Ordering::Release);
        unsafe {
            let foreground = if IsWindow(Some(target)).as_bool() { target } else { GetForegroundWindow() };
            if sound {
                let mut pid = 0;
                GetWindowThreadProcessId(foreground, Some(&mut pid));
                let _ = std::thread::Builder::new().name("astra-feedback".into()).spawn(move || {
                    if play_on_game_output(pid).is_err() {
                        // The borrowed WAV has static lifetime.
                        let _ = PlaySoundW(PCWSTR(SAVE_SOUND.as_ptr().cast()), None,
                            SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
                    }
                });
            }
            if self.window.is_invalid() {
                return;
            }
            let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return;
            }
            let (mut x_dpi, mut y_dpi) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x_dpi, &mut y_dpi);
            let scale = |n| n * x_dpi as i32 / 96;
            let width = scale(WIDTH);
            let height = scale(HEIGHT);
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, scale(16), scale(16));
            if !region.is_invalid() && SetWindowRgn(self.window, Some(region), false) == 0 {
                let _ = DeleteObject(HGDIOBJ(region.0));
            }
            if SetTimer(Some(self.window), HIDE_TIMER, VISIBLE_MS, None) == 0 {
                return;
            }
            let _ = SetWindowPos(
                self.window, Some(HWND_TOPMOST), info.rcWork.right - width - scale(20),
                info.rcWork.bottom - height - scale(20), width, height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(self.window), None, false);
        }
    }
}

fn play_on_game_output(pid: u32) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = play_buffer(pid);
        CoUninitialize();
        result
    }
}

fn play_buffer(pid: u32) -> windows::core::Result<()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let game_output = if pid != 0 && pid != std::process::id() {
            enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok().and_then(|devices| {
                (0..devices.GetCount().ok()?)
                    .filter_map(|i| devices.Item(i).ok())
                    .find(|device| crate::audio::active_render_processes(device).contains(&pid))
            })
        } else { None };
        let device = match game_output {
            Some(device) => device,
            None => enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?,
        };
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        // Use the PCM format from the embedded WAV.
        let pcm = &SAVE_SOUND[44..];
        let rate = u32::from_le_bytes(SAVE_SOUND[24..28].try_into().unwrap());
        let audio_format = WAVEFORMATEX {
            wFormatTag: 1, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2,
            nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0,
        };
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            3_500_000, 0, &audio_format, None,
        )?;
        let total_frames = pcm.len() as u32 / 2;
        let buffer_frames = client.GetBufferSize()?;
        if buffer_frames == 0 {
            return Err(windows::core::Error::from(E_FAIL));
        }
        let render: IAudioRenderClient = client.GetService()?;
        let mut written = 0u32;
        let first = total_frames.min(buffer_frames);
        let buffer = render.GetBuffer(first)?;
        std::ptr::copy_nonoverlapping(pcm.as_ptr(), buffer, first as usize * 2);
        render.ReleaseBuffer(first, 0)?;
        written += first;
        client.Start()?;
        let deadline = std::time::Instant::now()
            + std::time::Duration::from_millis(1000 * u64::from(total_frames) / u64::from(rate) + 500);
        while written < total_frames && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let padding = client.GetCurrentPadding()?;
            let avail = buffer_frames.saturating_sub(padding);
            if avail == 0 {
                continue;
            }
            let chunk = (total_frames - written).min(avail);
            let buffer = render.GetBuffer(chunk)?;
            std::ptr::copy_nonoverlapping(
                pcm.as_ptr().add(written as usize * 2),
                buffer,
                chunk as usize * 2,
            );
            render.ReleaseBuffer(chunk, 0)?;
            written += chunk;
        }
        while client.GetCurrentPadding()? > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = client.Stop();
        Ok(())
    }
}

impl Drop for SaveFeedback {
    fn drop(&mut self) {
        if !self.window.is_invalid() {
            unsafe { let _ = DestroyWindow(self.window); }
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                if !dc.is_invalid() { draw(hwnd, dc); }
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER if wp.0 == HIDE_TIMER => {
                let _ = KillTimer(Some(hwnd), HIDE_TIMER);
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from_le_bytes([r, g, b, 0]))
}

fn draw(hwnd: HWND, dc: HDC) {
    unsafe {
        let mut bounds = RECT::default();
        if GetClientRect(hwnd, &mut bounds).is_err() { return }
        let scale = |n| (n * bounds.right + WIDTH / 2) / WIDTH;
        let background = CreateSolidBrush(rgb(25, 27, 30));
        FillRect(dc, &bounds, background);
        let edge = CreatePen(PS_SOLID, 1, rgb(52, 56, 61));
        let old_pen = SelectObject(dc, HGDIOBJ(edge.0));
        let old_brush = SelectObject(dc, HGDIOBJ(background.0));
        let _ = RoundRect(dc, 0, 0, bounds.right, bounds.bottom, scale(16), scale(16));
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = DeleteObject(HGDIOBJ(background.0));

        let kind = KIND.load(Ordering::Acquire);
        if kind == FeedbackKind::RecStarted as u8 {
            let brush = CreateSolidBrush(rgb(240, 108, 108));
            let pen = CreatePen(PS_SOLID, 1, rgb(240, 108, 108));
            let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
            let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
            let _ = Ellipse(dc, scale(17), scale(18), scale(29), scale(30));
            SelectObject(dc, old_pen);
            SelectObject(dc, old_brush);
            let _ = DeleteObject(HGDIOBJ(pen.0));
            let _ = DeleteObject(HGDIOBJ(brush.0));
        } else {
            let pen = CreatePen(PS_SOLID, scale(2).max(1), rgb(156, 234, 198));
            let previous_pen = SelectObject(dc, HGDIOBJ(pen.0));
            let _ = MoveToEx(dc, scale(16), scale(24), None);
            let _ = LineTo(dc, scale(21), scale(29));
            let _ = LineTo(dc, scale(30), scale(19));
            SelectObject(dc, previous_pen);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }

        SetBkMode(dc, TRANSPARENT);
        let mut row = RECT {
            left: scale(42), top: 0, right: bounds.right - scale(12), bottom: bounds.bottom,
        };
        let font = CreateFontW(
            -scale(16), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
        );
        let previous_font = SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, rgb(240, 242, 243));
        let en = USE_EN.load(Ordering::Acquire);
        let label = match kind {
            1 => crate::model::tr(en, "Запись началась", "Recording started"),
            2 => crate::model::tr(en, "Запись сохранена", "Recording saved"),
            _ => crate::model::tr(en, "Клип сохранён", "Clip saved"),
        };
        let mut title: Vec<u16> = label.encode_utf16().collect();
        DrawTextW(dc, &mut title, &mut row, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, previous_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}
