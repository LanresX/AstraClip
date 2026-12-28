use std::cell::Cell;
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::{*, KeyboardAndMouse::*}, WindowsAndMessaging::*},
};

pub const SAVE_ID: usize = 1;

#[derive(Clone, Copy)]
struct Binding {
    window: HWND,
    key: u32,
    combo: bool,
    down: bool,
}

thread_local! {
    static FALLBACK: Cell<Option<Binding>> = const { Cell::new(None) };
}

pub struct Hotkey {
    window: HWND,
    hook: Option<HHOOK>,
    registered: bool,
    raw: bool,
    key: u16,
    combo: bool,
    raw_down: bool,
    last_press: Option<u32>,
}
impl Hotkey {
    pub fn install(window: HWND, number: u32, combo: bool) -> windows::core::Result<Self> {
        let key = 0x6f + number;
        let mut modifiers = MOD_NOREPEAT;
        if combo {
            modifiers |= MOD_CONTROL | MOD_SHIFT;
        }
        let registered = unsafe { RegisterHotKey(Some(window), SAVE_ID as i32, modifiers, key) };
        let has_registration = registered.is_ok();
        // Preserve the shortcut if another application registered it first.
        // The hook passes the event on to Windows.
        let hook = if registered.is_err() {
            let instance = unsafe { GetModuleHandleW(None)? };
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(observe), Some(HINSTANCE(instance.0)), 0) }.ok()
        } else {
            None
        };
        if hook.is_some() {
            FALLBACK.set(Some(Binding { window, key, combo, down: false }));
        }
        // Some games handle device input separately from registered shortcuts.
        let raw = configure_raw(window, RIDEV_INPUTSINK).is_ok();
        if !raw && hook.is_none() && registered.is_err() {
            registered?;
        }
        Ok(Self {
            window, hook, raw, key: key as u16, combo, raw_down: false,
            registered: has_registration, last_press: None,
        })
    }

    pub fn shared(&self) -> bool {
        !self.registered
    }

    pub fn raw_press(&mut self, input: LPARAM) -> bool {
        if !self.raw { return false; }
        unsafe {
            let mut input_buffer = RAWINPUT::default();
            let mut size = size_of::<RAWINPUT>() as u32;
            let bytes = GetRawInputData(
                HRAWINPUT(input.0 as _), RID_INPUT, Some(std::ptr::from_mut(&mut input_buffer).cast()),
                &mut size, size_of::<RAWINPUTHEADER>() as u32,
            );
            if bytes == u32::MAX || input_buffer.header.dwType != RIM_TYPEKEYBOARD.0
                || bytes < (size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>()) as u32
            {
                return false;
            }
            let event = input_buffer.data.keyboard;
            self.observe_raw(event) && matches_modifiers(self.combo)
        }
    }

    fn observe_raw(&mut self, event: RAWKEYBOARD) -> bool {
        if event.VKey != self.key { return false; }
        let down = event.Flags & RI_KEY_BREAK as u16 == 0;
        let pressed = down && !self.raw_down;
        self.raw_down = down;
        pressed
    }

    pub fn accept(&mut self, millis: u32) -> bool {
        // One physical press may arrive through WM_INPUT and WM_HOTKEY.
        if self.last_press.is_some_and(|last| millis.wrapping_sub(last) < 160
            || last.wrapping_sub(millis) < 160) {
            return false;
        }
        self.last_press = Some(millis);
        true
    }
}

fn configure_raw(window: HWND, flags: RAWINPUTDEVICE_FLAGS) -> windows::core::Result<()> {
    let keyboard = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: flags, hwndTarget: window };
    unsafe { RegisterRawInputDevices(&[keyboard], size_of::<RAWINPUTDEVICE>() as u32) }
}

fn matches_modifiers(combo: bool) -> bool {
    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 };
    held(VK_SHIFT) == combo && held(VK_CONTROL) == combo && !held(VK_MENU)
        && !held(VK_LWIN) && !held(VK_RWIN)
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        if self.raw {
            let _ = configure_raw(HWND::default(), RIDEV_REMOVE);
        }
        unsafe {
            if let Some(hook) = self.hook {
                FALLBACK.set(None);
                let _ = UnhookWindowsHookEx(hook);
            }
            if self.registered {
                let _ = UnregisterHotKey(Some(self.window), SAVE_ID as i32);
            }
        }
    }
}

unsafe extern "system" fn observe(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && let Some(mut binding) = FALLBACK.get() {
            let event = &*(lp.0 as *const KBDLLHOOKSTRUCT);
            if event.vkCode == binding.key {
                let pressed = event.flags.0 & LLKHF_UP.0 == 0;
                let first_press = pressed && !binding.down;
                binding.down = pressed;
                FALLBACK.set(Some(binding));
                if first_press {
                    let modifiers_match = event.flags.0 & LLKHF_ALTDOWN.0 == 0
                        && matches_modifiers(binding.combo);
                    if modifiers_match {
                        let _ = PostMessageW(Some(binding.window), WM_HOTKEY, WPARAM(SAVE_ID), LPARAM(0));
                    }
                }
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding() -> Hotkey {
        Hotkey {
            window: HWND::default(), hook: None, registered: false, raw: false,
            key: VK_F8.0, combo: false, raw_down: false, last_press: None,
        }
    }

    #[test]
    fn raw_key_repeats_only_after_release() {
        let mut hotkey = binding();
        let down = RAWKEYBOARD { VKey: VK_F8.0, ..Default::default() };
        assert!(hotkey.observe_raw(down));
        assert!(!hotkey.observe_raw(down));
        assert!(!hotkey.observe_raw(RAWKEYBOARD { VKey: VK_F7.0, ..down }));
        assert!(!hotkey.observe_raw(RAWKEYBOARD { Flags: RI_KEY_BREAK as u16, ..down }));
        assert!(hotkey.observe_raw(down));
    }

    #[test]
    fn consecutive_backends_do_not_duplicate_a_clip() {
        let mut hotkey = binding();
        assert!(hotkey.accept(u32::MAX - 4));
        assert!(!hotkey.accept(5));
        assert!(hotkey.accept(500));
        assert!(!hotkey.accept(480));
    }
}
