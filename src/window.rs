use crate::app::App;
use std::{cell::RefCell, env, fs, path::PathBuf, sync::mpsc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const WM_APP_CLOSE: u32 = WM_APP + 1;
const WM_APP_WAKE: u32 = WM_APP + 2;

pub fn wake_raw(hwnd: usize) {
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as _)), WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

struct InstanceLock(HANDLE);
impl Drop for InstanceLock {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}
thread_local! {
 static CONTROLLER:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};
}
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, value: *const i32, size: u32) -> i32;
}
pub fn error(msg: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(msg), w!("AstraClip"), MB_ICONERROR);
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SIZE => {
                CONTROLLER.with(|v| {
                    if let Some(c) = v.borrow().as_ref() {
                        let visible = wp.0 != SIZE_MINIMIZED as usize;
                        let _ = c.SetIsVisible(visible);
                        if visible {
                            let mut r = RECT::default();
                            let _ = GetClientRect(hwnd, &mut r);
                            let _ = c.SetBounds(r);
                        }
                    }
                });
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = match GetDpiForWindow(hwnd) {
                    0 => 96,
                    v => v as i32,
                };
                info.ptMinTrackSize = POINT {
                    x: 790 * dpi / 96,
                    y: 580 * dpi / 96,
                };
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER,
                );
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = PostMessageW(Some(hwnd), WM_APP_CLOSE, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
fn controller(hwnd: HWND, cache: HSTRING) -> Result<ICoreWebView2Controller> {
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &cache, None, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, env| {
            let _ = tx.send(
                status.and_then(|_| env.ok_or_else(|| windows::core::Error::from(E_POINTER))),
            );
            Ok(())
        }),
    )?;
    let env = rx.recv()??;
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            env.CreateCoreWebView2Controller(hwnd, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |status, controller| {
            let _ = tx.send(
                status
                    .and_then(|_| controller.ok_or_else(|| windows::core::Error::from(E_POINTER))),
            );
            Ok(())
        }),
    )?;
    Ok(rx.recv()??)
}
pub fn run() -> Result<()> {
    unsafe {
        windows::Win32::System::Ole::OleInitialize(None)?;
        struct OleGuard;
        impl Drop for OleGuard {
            fn drop(&mut self) {
                unsafe { windows::Win32::System::Ole::OleUninitialize() }
            }
        }
        let _ole = OleGuard;
        let _lock = match CreateMutexW(None, false, w!("Local\\AstraClipSingleInstance")) {
            Ok(mutex) => {
                let exists = GetLastError() == ERROR_ALREADY_EXISTS;
                let lock = InstanceLock(mutex);
                if exists {
                    if let Ok(hwnd) = FindWindowW(w!("AstraClipMain"), None) {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(hwnd);
                    }
                    return Ok(());
                }
                Some(lock)
            }
            Err(_) => {
                if let Ok(hwnd) = FindWindowW(w!("AstraClipMain"), None) {
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(hwnd);
                    return Ok(());
                }
                None
            }
        };
        let base =
            PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Нет LOCALAPPDATA")?).join("AstraClip");
        let folder = CoTaskMemPWSTR::from(SHGetKnownFolderPath(
            &FOLDERID_Videos,
            KF_FLAG_DEFAULT,
            None,
        )?);
        let default_clips = PathBuf::from(folder.to_string()).join("AstraClip");
        fs::create_dir_all(&base)?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            hInstance: instance,
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default(),
            lpfnWndProc: Some(procedure),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("AstraClipMain"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let scale = GetDpiForSystem() as i32;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let width = (1160 * scale / 96).min(sw - 40);
        let height = (820 * scale / 96).min(sh - 70);
        let hwnd = CreateWindowExW(
            Default::default(),
            wc.lpszClassName,
            w!("AstraClip"),
            WS_OVERLAPPEDWINDOW,
            (sw - width) / 2,
            (sh - height) / 2 - 14,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        DwmSetWindowAttribute(hwnd, 20, &1, 4);
        let mut app = App::new(hwnd, base.clone(), default_clips);
        let feedback = crate::feedback::SaveFeedback::new(instance);
        app.media.prepare()?;
        let ctl = controller(hwnd, HSTRING::from(base.join("webview").as_os_str()))?;
        let web = ctl.CoreWebView2()?;
        let settings = web.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        if let Ok(c) = ctl.cast::<ICoreWebView2Controller4>() {
            c.SetAllowExternalDrop(false)?
        }
        web.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
            w!("preview.astra.invalid"),
            &HSTRING::from(app.media.cache.as_os_str()),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
        )?;
        web.cast::<ICoreWebView2_3>()?
            .SetVirtualHostNameToFolderMapping(
                w!("clips.astra.invalid"),
                &HSTRING::from(app.clips.as_os_str()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
            )?;
        let (tx, rx) = mpsc::channel();
        let mut token = 0;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut p = PWSTR::null();
                    args.WebMessageAsJson(&mut p)?;
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(
                        &CoTaskMemPWSTR::from(p).to_string(),
                    ) {
                        let _ = tx.send(v);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let mut first = true;
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut p = PWSTR::null();
                    args.Uri(&mut p)?;
                    let uri = CoTaskMemPWSTR::from(p).to_string();
                    if first && (uri == "about:blank" || uri.starts_with("data:text/html")) {
                        first = false;
                    } else {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        CONTROLLER.with(|v| v.replace(Some(ctl.clone())));
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect)?;
        ctl.SetBounds(rect)?;
        ctl.SetIsVisible(true)?;
        let html = include_str!("../ui/index.html")
            .replace("/*STYLE*/", include_str!("../ui/style.css"))
            .replace("/*SCRIPT*/", include_str!("../ui/app.js"));
        web.NavigateToString(&HSTRING::from(html))?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        SetTimer(Some(hwnd), 1, 180, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.hwnd == hwnd && msg.message == WM_HOTKEY
                && matches!(msg.wParam.0, crate::hotkey::SAVE_ID | crate::hotkey::REC_ID)
            {
                app.on_hotkey(msg.wParam.0, msg.time);
            } else if msg.hwnd == hwnd && msg.message == WM_INPUT {
                app.on_raw_input(msg.time, msg.lParam);
                DispatchMessageW(&msg);
            } else if msg.hwnd == hwnd && matches!(msg.message, WM_TIMER | WM_APP_WAKE) {
                app.poll();
                while let Some((kind, sound, target, en)) = app.take_saved_feedback() {
                    feedback.show(kind, sound, target, en);
                }
            } else if msg.hwnd == hwnd && msg.message == WM_APP_CLOSE {
                if app.busy() {
                    app.handle(serde_json::json!({"cmd":"wait"}));
                } else {
                    PostQuitMessage(0);
                }
            } else {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            for v in rx.try_iter() {
                app.handle(v);
            }
            if app.take_clips_changed() {
                let _ = web.cast::<ICoreWebView2_3>().and_then(|w3| {
                    w3.SetVirtualHostNameToFolderMapping(
                        w!("clips.astra.invalid"),
                        &HSTRING::from(app.clips.as_os_str()),
                        COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
                    )
                });
            }
            while let Some(reply)=app.media_reply() {
                let _ = web.PostWebMessageAsJson(&HSTRING::from(reply.to_string()));
            }
            if app.dirty {
                let _ = web.PostWebMessageAsJson(&HSTRING::from(app.snapshot()));
            }
        }
        app.stop();
        app.media.shutdown();
        CONTROLLER.with(|v| v.replace(None));
        ctl.Close()?;
        let _=app.media.prepare();
        DestroyWindow(hwnd)?;
    }
    Ok(())
}
