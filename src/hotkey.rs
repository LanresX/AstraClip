use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::{*, KeyboardAndMouse::*}, WindowsAndMessaging::*},
};

pub const SAVE_ID: usize = 1;
pub const REC_ID: usize = 2;

#[derive(Clone, Copy)]
struct Binding {
    id: usize,
    window: HWND,
    key: u32,
    combo: bool,
    down: bool,
}

thread_local! {
    static FALLBACK: RefCell<Vec<Binding>> = const { RefCell::new(Vec::new()) };
}

struct Slot {
    id: usize,
    key: u16,
    combo: bool,
    registered: bool,
    hooked: bool,
    raw_down: bool,
    last_press: Option<u32>,
}

pub struct Hotkey {
    window: HWND,
    hook: Option<HHOOK>,
    raw: bool,
    slots: Vec<Slot>,
}
impl Hotkey {
    pub fn install(window: HWND, bindings: &[(usize, u32, bool)]) -> Self {
        let mut slots = Vec::with_capacity(bindings.len());
        let mut fallbacks = Vec::new();
        for &(id, number, combo) in bindings {
            let key = 0x6f + number;
            let mut modifiers = MOD_NOREPEAT;
            if combo {
                modifiers |= MOD_CONTROL | MOD_SHIFT;
            }
            let registered = unsafe { RegisterHotKey(Some(window), id as i32, modifiers, key) }.is_ok();
            slots.push(Slot {
                id,
                key: key as u16,
                combo,
                registered,
                hooked: false,
                raw_down: false,
                last_press: None,
            });
            if !registered {
                fallbacks.push(Binding { id, window, key, combo, down: false });
            }
        }
        // Preserve shortcuts if another application registered them first.
        // The hook passes events on to Windows.
        let hook = if !fallbacks.is_empty() {
            unsafe {
                GetModuleHandleW(None)
                    .ok()
                    .and_then(|instance| SetWindowsHookExW(WH_KEYBOARD_LL, Some(observe), Some(HINSTANCE(instance.0)), 0).ok())
            }
        } else {
            None
        };
        if hook.is_some() {
            for slot in &mut slots {
                if !slot.registered {
                    slot.hooked = true;
                }
            }
            FALLBACK.with(|list| *list.borrow_mut() = fallbacks);
        } else {
            FALLBACK.with(|list| list.borrow_mut().clear());
        }
        // Some games handle device input separately from registered shortcuts.
        let raw = configure_raw(window, RIDEV_INPUTSINK).is_ok();
        Self { window, hook, raw, slots }
    }

    pub fn status(&self, id: usize) -> &'static str {
        let Some(slot) = self.slots.iter().find(|s| s.id == id) else {
            return "unavailable";
        };
        if slot.registered {
            "registered"
        } else if slot.hooked || self.raw {
            "shared"
        } else {
            "unavailable"
        }
    }

    pub fn raw_press(&mut self, input: LPARAM) -> Option<usize> {
        if !self.raw { return None; }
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
                return None;
            }
            let event = input_buffer.data.keyboard;
            self.match_raw(event, |combo| matches_modifiers(combo))
        }
    }

    fn match_raw(&mut self, event: RAWKEYBOARD, mod_match: impl Fn(bool) -> bool) -> Option<usize> {
        let mut matched = None;
        for slot in &mut self.slots {
            if observe_slot(slot, event) && mod_match(slot.combo) && matched.is_none() {
                matched = Some(slot.id);
            }
        }
        matched
    }

    pub fn accept(&mut self, id: usize, millis: u32) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        // One physical press may arrive through WM_INPUT and WM_HOTKEY.
        accept_slot(slot, millis)
    }
}

fn observe_slot(slot: &mut Slot, event: RAWKEYBOARD) -> bool {
    if event.VKey != slot.key { return false; }
    let down = event.Flags & RI_KEY_BREAK as u16 == 0;
    let pressed = down && !slot.raw_down;
    slot.raw_down = down;
    pressed
}

fn accept_slot(slot: &mut Slot, millis: u32) -> bool {
    if slot.last_press.is_some_and(|last| millis.wrapping_sub(last) < 160
        || last.wrapping_sub(millis) < 160) {
        return false;
    }
    slot.last_press = Some(millis);
    true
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
                FALLBACK.with(|list| list.borrow_mut().clear());
                let _ = UnhookWindowsHookEx(hook);
            }
            for slot in &self.slots {
                if slot.registered {
                    let _ = UnregisterHotKey(Some(self.window), slot.id as i32);
                }
            }
        }
    }
}

unsafe extern "system" fn observe(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let event = &*(lp.0 as *const KBDLLHOOKSTRUCT);
            let mut notify = Vec::new();
            FALLBACK.with(|list| {
                for binding in list.borrow_mut().iter_mut() {
                    if event.vkCode == binding.key {
                        let pressed = event.flags.0 & LLKHF_UP.0 == 0;
                        let first_press = pressed && !binding.down;
                        binding.down = pressed;
                        if first_press
                            && event.flags.0 & LLKHF_ALTDOWN.0 == 0
                            && matches_modifiers(binding.combo)
                        {
                            notify.push((binding.window, binding.id));
                        }
                    }
                }
            });
            for (window, id) in notify {
                let _ = PostMessageW(Some(window), WM_HOTKEY, WPARAM(id), LPARAM(0));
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
            window: HWND::default(),
            hook: None,
            raw: false,
            slots: vec![
                Slot {
                    id: SAVE_ID, key: VK_F8.0, combo: false,
                    registered: false, hooked: false, raw_down: false, last_press: None,
                },
                Slot {
                    id: REC_ID, key: VK_F9.0, combo: false,
                    registered: false, hooked: false, raw_down: false, last_press: None,
                },
            ],
        }
    }

    #[test]
    fn raw_key_repeats_only_after_release() {
        let mut hotkey = binding();
        let down = RAWKEYBOARD { VKey: VK_F8.0, ..Default::default() };
        assert_eq!(hotkey.match_raw(down, |_| true), Some(SAVE_ID));
        assert_eq!(hotkey.match_raw(down, |_| true), None);
        assert_eq!(hotkey.match_raw(RAWKEYBOARD { VKey: VK_F7.0, ..down }, |_| true), None);
        assert_eq!(hotkey.match_raw(RAWKEYBOARD { Flags: RI_KEY_BREAK as u16, ..down }, |_| true), None);
        assert_eq!(hotkey.match_raw(down, |_| true), Some(SAVE_ID));
    }

    #[test]
    fn same_key_different_modifiers_and_independent_debounce() {
        let mut hotkey = binding();
        hotkey.slots[1].key = VK_F8.0;
        hotkey.slots[1].combo = true;
        let down = RAWKEYBOARD { VKey: VK_F8.0, ..Default::default() };
        let up = RAWKEYBOARD { Flags: RI_KEY_BREAK as u16, ..down };
        assert_eq!(hotkey.match_raw(down, |combo| combo), Some(REC_ID));
        assert!(hotkey.accept(REC_ID, 100));
        assert!(hotkey.accept(SAVE_ID, 120));
        assert!(!hotkey.accept(REC_ID, 150));
        assert_eq!(hotkey.match_raw(up, |combo| combo), None);
        assert_eq!(hotkey.match_raw(down, |combo| !combo), Some(SAVE_ID));
    }

    #[test]
    fn consecutive_backends_do_not_duplicate_a_clip() {
        let mut hotkey = binding();
        assert!(hotkey.accept(SAVE_ID, u32::MAX - 4));
        assert!(!hotkey.accept(SAVE_ID, 5));
        assert!(hotkey.accept(SAVE_ID, 500));
        assert!(!hotkey.accept(SAVE_ID, 480));
    }
}
