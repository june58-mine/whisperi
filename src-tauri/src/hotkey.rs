use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyToken {
    AnyCtrl,
    LeftCtrl,
    RightCtrl,
    AnyAlt,
    LeftAlt,
    RightAlt,
    AnyShift,
    LeftShift,
    RightShift,
    AnyWin,
    LeftWin,
    RightWin,
    Vk(u32),
}

impl KeyToken {
    pub fn matches_vk(&self, vk: u32) -> bool {
        match self {
            Self::AnyCtrl => matches!(vk, 0x11 | 0xA2 | 0xA3),
            Self::LeftCtrl => vk == 0xA2,
            Self::RightCtrl => vk == 0xA3,
            Self::AnyAlt => matches!(vk, 0x12 | 0xA4 | 0xA5),
            Self::LeftAlt => vk == 0xA4,
            Self::RightAlt => vk == 0xA5,
            Self::AnyShift => matches!(vk, 0x10 | 0xA0 | 0xA1),
            Self::LeftShift => vk == 0xA0,
            Self::RightShift => vk == 0xA1,
            Self::AnyWin => matches!(vk, 0x5B | 0x5C),
            Self::LeftWin => vk == 0x5B,
            Self::RightWin => vk == 0x5C,
            Self::Vk(code) => vk == *code,
        }
    }

    pub fn is_win(&self) -> bool {
        matches!(self, Self::AnyWin | Self::LeftWin | Self::RightWin)
    }
}

pub fn parse_shortcut(shortcut: &str) -> Vec<KeyToken> {
    let mut tokens = Vec::new();
    for raw in shortcut.split('+') {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(tok) = parse_token(part) {
            if !tokens.contains(&tok) {
                tokens.push(tok);
            }
        }
    }
    tokens
}

fn parse_token(part: &str) -> Option<KeyToken> {
    let lower = part.to_ascii_lowercase();
    let compact: String = lower
        .chars()
        .filter(|c| *c != ' ' && *c != '_' && *c != '-')
        .collect();

    match compact.as_str() {
        "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" | "command" => {
            Some(KeyToken::AnyCtrl)
        }
        "leftctrl" | "lctrl" | "leftcontrol" | "lcontrol" => Some(KeyToken::LeftCtrl),
        "rightctrl" | "rctrl" | "rightcontrol" | "rcontrol" => Some(KeyToken::RightCtrl),
        "alt" | "option" | "menu" => Some(KeyToken::AnyAlt),
        "leftalt" | "lalt" | "leftoption" | "lmenu" => Some(KeyToken::LeftAlt),
        "rightalt" | "ralt" | "rightoption" | "rmenu" | "altgr" => Some(KeyToken::RightAlt),
        "shift" => Some(KeyToken::AnyShift),
        "leftshift" | "lshift" => Some(KeyToken::LeftShift),
        "rightshift" | "rshift" => Some(KeyToken::RightShift),
        "win" | "windows" | "super" | "meta" | "cmd" | "os" => Some(KeyToken::AnyWin),
        "leftwin" | "lwin" | "osleft" | "metaleft" | "leftmeta" | "leftsuper" => {
            Some(KeyToken::LeftWin)
        }
        "rightwin" | "rwin" | "osright" | "metaright" | "rightmeta" | "rightsuper" => {
            Some(KeyToken::RightWin)
        }
        "space" => Some(KeyToken::Vk(0x20)),
        "enter" | "return" | "numpadenter" => Some(KeyToken::Vk(0x0D)),
        "backspace" => Some(KeyToken::Vk(0x08)),
        "tab" => Some(KeyToken::Vk(0x09)),
        "escape" | "esc" => Some(KeyToken::Vk(0x1B)),
        "delete" | "del" => Some(KeyToken::Vk(0x2E)),
        "insert" | "ins" => Some(KeyToken::Vk(0x2D)),
        "home" => Some(KeyToken::Vk(0x24)),
        "end" => Some(KeyToken::Vk(0x23)),
        "pageup" | "pgup" => Some(KeyToken::Vk(0x21)),
        "pagedown" | "pgdn" => Some(KeyToken::Vk(0x22)),
        "up" | "arrowup" => Some(KeyToken::Vk(0x26)),
        "down" | "arrowdown" => Some(KeyToken::Vk(0x28)),
        "left" | "arrowleft" => Some(KeyToken::Vk(0x25)),
        "right" | "arrowright" => Some(KeyToken::Vk(0x27)),
        "capslock" => Some(KeyToken::Vk(0x14)),
        "numlock" => Some(KeyToken::Vk(0x90)),
        "scrolllock" => Some(KeyToken::Vk(0x91)),
        "pause" => Some(KeyToken::Vk(0x13)),
        "printscreen" | "prtsc" => Some(KeyToken::Vk(0x2C)),
        "apps" | "contextmenu" => Some(KeyToken::Vk(0x5D)),
        "hangul" | "kana" => Some(KeyToken::Vk(0x15)),
        "hanja" | "kanji" => Some(KeyToken::Vk(0x19)),
        "numpadmultiply" => Some(KeyToken::Vk(0x6A)),
        "numpadadd" => Some(KeyToken::Vk(0x6B)),
        "numpadsubtract" => Some(KeyToken::Vk(0x6D)),
        "numpaddecimal" => Some(KeyToken::Vk(0x6E)),
        "numpaddivide" => Some(KeyToken::Vk(0x6F)),
        "backquote" => Some(KeyToken::Vk(0xC0)),
        "minus" => Some(KeyToken::Vk(0xBD)),
        "equal" | "plus" => Some(KeyToken::Vk(0xBB)),
        "bracketleft" => Some(KeyToken::Vk(0xDB)),
        "bracketright" => Some(KeyToken::Vk(0xDD)),
        "backslash" => Some(KeyToken::Vk(0xDC)),
        "semicolon" => Some(KeyToken::Vk(0xBA)),
        "quote" => Some(KeyToken::Vk(0xDE)),
        "comma" => Some(KeyToken::Vk(0xBC)),
        "period" => Some(KeyToken::Vk(0xBE)),
        "slash" => Some(KeyToken::Vk(0xBF)),
        _ => {
            // Single character punctuation
            match part {
                "`" => return Some(KeyToken::Vk(0xC0)),
                "-" => return Some(KeyToken::Vk(0xBD)),
                "=" => return Some(KeyToken::Vk(0xBB)),
                "[" => return Some(KeyToken::Vk(0xDB)),
                "]" => return Some(KeyToken::Vk(0xDD)),
                "\\" => return Some(KeyToken::Vk(0xDC)),
                ";" => return Some(KeyToken::Vk(0xBA)),
                "'" => return Some(KeyToken::Vk(0xDE)),
                "," => return Some(KeyToken::Vk(0xBC)),
                "." => return Some(KeyToken::Vk(0xBE)),
                "/" => return Some(KeyToken::Vk(0xBF)),
                _ => {}
            }

            // Letter A-Z
            if compact.len() == 1 {
                let b = compact.as_bytes()[0];
                if b.is_ascii_alphabetic() {
                    return Some(KeyToken::Vk(b.to_ascii_uppercase() as u32));
                }
                if b.is_ascii_digit() {
                    return Some(KeyToken::Vk(b as u32));
                }
            }

            // Numpad 0-9
            if let Some(rest) = compact.strip_prefix("numpad") {
                if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
                    let digit = (rest.as_bytes()[0] - b'0') as u32;
                    return Some(KeyToken::Vk(0x60 + digit));
                }
            }

            // F1..F24
            if let Some(rest) = compact.strip_prefix('f') {
                if let Ok(num) = rest.parse::<u32>() {
                    if (1..=24).contains(&num) {
                        return Some(KeyToken::Vk(0x70 + (num - 1)));
                    }
                }
            }

            // Hex VK fallback: VK_0xXX or vk0xxx
            if let Some(hex) = compact.strip_prefix("vk0x") {
                if let Ok(vk) = u32::from_str_radix(hex, 16) {
                    return Some(KeyToken::Vk(vk));
                }
            }

            None
        }
    }
}

pub fn vk_to_capture_name(vk: u32, generic_modifiers: bool) -> String {
    if generic_modifiers {
        match vk {
            0x11 | 0xA2 | 0xA3 => return "Ctrl".to_string(),
            0x12 | 0xA4 | 0xA5 => return "Alt".to_string(),
            0x10 | 0xA0 | 0xA1 => return "Shift".to_string(),
            0x5B | 0x5C => return "Win".to_string(),
            _ => {}
        }
    } else {
        match vk {
            0x11 => return "Ctrl".to_string(),
            0xA2 => return "LeftCtrl".to_string(),
            0xA3 => return "RightCtrl".to_string(),
            0x12 => return "Alt".to_string(),
            0xA4 => return "LeftAlt".to_string(),
            0xA5 => return "RightAlt".to_string(),
            0x10 => return "Shift".to_string(),
            0xA0 => return "LeftShift".to_string(),
            0xA1 => return "RightShift".to_string(),
            0x5B => return "LeftWin".to_string(),
            0x5C => return "RightWin".to_string(),
            _ => {}
        }
    }

    match vk {
        0x20 => "Space".to_string(),
        0x0D => "Enter".to_string(),
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x1B => "Escape".to_string(),
        0x2E => "Delete".to_string(),
        0x2D => "Insert".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x26 => "Up".to_string(),
        0x28 => "Down".to_string(),
        0x25 => "Left".to_string(),
        0x27 => "Right".to_string(),
        0x14 => "CapsLock".to_string(),
        0x90 => "NumLock".to_string(),
        0x91 => "ScrollLock".to_string(),
        0x13 => "Pause".to_string(),
        0x2C => "PrintScreen".to_string(),
        0x5D => "ContextMenu".to_string(),
        0x15 => "Hangul".to_string(),
        0x19 => "Hanja".to_string(),
        0x6A => "NumpadMultiply".to_string(),
        0x6B => "NumpadAdd".to_string(),
        0x6D => "NumpadSubtract".to_string(),
        0x6E => "NumpadDecimal".to_string(),
        0x6F => "NumpadDivide".to_string(),
        0xC0 => "`".to_string(),
        0xBD => "-".to_string(),
        0xBB => "=".to_string(),
        0xDB => "[".to_string(),
        0xDD => "]".to_string(),
        0xDC => "\\".to_string(),
        0xBA => ";".to_string(),
        0xDE => "'".to_string(),
        0xBC => ",".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        _ => format!("VK_0x{:02X}", vk),
    }
}

fn modifier_sort_rank(vk: u32) -> (u8, String) {
    match vk {
        0x11 | 0xA2 | 0xA3 => (0, String::new()),
        0x12 | 0xA4 | 0xA5 => (1, String::new()),
        0x10 | 0xA0 | 0xA1 => (2, String::new()),
        0x5B | 0x5C => (3, String::new()),
        _ => (4, vk_to_capture_name(vk, true)),
    }
}

pub fn format_captured_vks(vks: &HashSet<u32>) -> String {
    if vks.is_empty() {
        return String::new();
    }
    // Single modifier keeps left/right distinction so RightCtrl can be bound
    // without colliding with LeftCtrl+C. Multi-key chords collapse modifiers
    // generically (e.g. Ctrl+Win) so either Ctrl/Win works naturally.
    let generic_modifiers = vks.len() > 1;
    let mut ordered: Vec<u32> = vks.iter().copied().collect();
    ordered.sort_by_key(|&vk| modifier_sort_rank(vk));

    let mut parts: Vec<String> = Vec::new();
    for vk in ordered {
        let name = vk_to_capture_name(vk, generic_modifiers);
        if !parts.contains(&name) {
            parts.push(name);
        }
    }
    parts.join("+")
}

pub fn all_tokens_pressed(tokens: &[KeyToken], pressed_vks: &HashSet<u32>) -> bool {
    !tokens.is_empty()
        && tokens
            .iter()
            .all(|token| pressed_vks.iter().any(|&vk| token.matches_vk(vk)))
}

pub fn exact_tokens_match(tokens: &[KeyToken], pressed_vks: &HashSet<u32>) -> bool {
    all_tokens_pressed(tokens, pressed_vks)
        && pressed_vks
            .iter()
            .all(|&vk| tokens.iter().any(|token| token.matches_vk(vk)))
}

const PHYSICAL_RELEASE_GRACE: Duration = Duration::from_millis(120);

fn modifier_family_vks(vk: u32) -> &'static [u32] {
    match vk {
        0x11 | 0xA2 | 0xA3 => &[0x11, 0xA2, 0xA3],
        0x12 | 0xA4 | 0xA5 => &[0x12, 0xA4, 0xA5],
        0x10 | 0xA0 | 0xA1 => &[0x10, 0xA0, 0xA1],
        0x5B | 0x5C => &[0x5B, 0x5C],
        _ => &[],
    }
}

fn reconcile_physical_state<F>(
    guard: &mut HookRuntimeState,
    now: Instant,
    is_physically_down: F,
) -> Vec<OutboundEvent>
where
    F: Fn(u32) -> bool,
{
    if guard.pressed_vks.is_empty() && !guard.active && guard.capture_pressed.is_empty() {
        return Vec::new();
    }

    let mut events = Vec::new();
    let stale_pressed: Vec<u32> = guard
        .pressed_vks
        .iter()
        .copied()
        .filter(|&k| {
            guard
                .pressed_at
                .get(&k)
                .is_none_or(|t| now.duration_since(*t) >= PHYSICAL_RELEASE_GRACE)
                && !is_physically_down(k)
        })
        .collect();
    for k in stale_pressed {
        guard.pressed_vks.remove(&k);
        guard.pressed_at.remove(&k);
    }

    if guard.capturing {
        let stale_capture: Vec<u32> = guard
            .capture_pressed
            .iter()
            .copied()
            .filter(|&k| {
                guard
                    .pressed_at
                    .get(&k)
                    .is_none_or(|t| now.duration_since(*t) >= PHYSICAL_RELEASE_GRACE)
                    && !is_physically_down(k)
            })
            .collect();
        for k in stale_capture {
            guard.capture_pressed.remove(&k);
            guard.capture_swallowed.remove(&k);
        }
        if guard.capture_pressed.is_empty() && !guard.capture_peak.is_empty() {
            let captured = format_captured_vks(&guard.capture_peak);
            guard.capture_peak.clear();
            guard.capturing = false;
            events.push(OutboundEvent::Captured(captured));
        }
    } else if guard.active && !all_tokens_pressed(&guard.tokens, &guard.pressed_vks) {
        guard.active = false;
        let tainted = std::mem::take(&mut guard.chord_tainted);
        events.push(OutboundEvent::HotkeyReleased);
        if !tainted {
            events.push(OutboundEvent::HotkeyTapped);
        }
        if guard.need_win_menu_mask
            && !guard.pressed_vks.contains(&0x5B)
            && !guard.pressed_vks.contains(&0x5C)
        {
            guard.need_win_menu_mask = false;
            events.push(OutboundEvent::MaskWinMenu);
        }
    }

    events
}

#[derive(Debug, Default)]
pub struct HookRuntimeState {
    pub tokens: Vec<KeyToken>,
    pub enabled: bool,
    pub capturing: bool,
    pub pressed_vks: HashSet<u32>,
    pub pressed_at: HashMap<u32, Instant>,
    pub active: bool,
    pub chord_tainted: bool,
    pub need_win_menu_mask: bool,
    pub capture_pressed: HashSet<u32>,
    pub capture_peak: HashSet<u32>,
    pub capture_swallowed: HashSet<u32>,
}

#[derive(Clone)]
pub struct HotkeyManager {
    state: Arc<Mutex<HookRuntimeState>>,
    #[cfg(windows)]
    hook_thread_id: Arc<AtomicU32>,
    #[cfg(windows)]
    tx: std::sync::mpsc::SyncSender<OutboundEvent>,
}

#[derive(Clone, Serialize)]
struct CapturePayload {
    hotkey: String,
}

#[derive(Debug)]
enum OutboundEvent {
    HotkeyPressed,
    HotkeyReleased,
    HotkeyTapped,
    MaskWinMenu,
    CapturePreview(String),
    Captured(String),
    CaptureCancelled,
}

impl HotkeyManager {
    pub fn start(app: AppHandle) -> Self {
        let state = Arc::new(Mutex::new(HookRuntimeState::default()));

        #[cfg(windows)]
        {
            let hook_thread_id = Arc::new(AtomicU32::new(0));
            let (tx, rx) = std::sync::mpsc::sync_channel::<OutboundEvent>(64);
            let app_clone = app.clone();
            std::thread::Builder::new()
                .name("whisperi-hotkey-emitter".into())
                .spawn(move || {
                    while let Ok(ev) = rx.recv() {
                        match ev {
                            OutboundEvent::HotkeyPressed => {
                                let _ = app_clone.emit("hotkey-pressed", ());
                            }
                            OutboundEvent::HotkeyReleased => {
                                let _ = app_clone.emit("hotkey-released", ());
                            }
                            OutboundEvent::HotkeyTapped => {
                                let _ = app_clone.emit("hotkey-tapped", ());
                            }
                            OutboundEvent::MaskWinMenu => {
                                win_hook::send_win_menu_mask_key();
                            }
                            OutboundEvent::CapturePreview(hotkey) => {
                                let _ = app_clone
                                    .emit("hotkey-capture-preview", CapturePayload { hotkey });
                            }
                            OutboundEvent::Captured(hotkey) => {
                                let _ = app_clone
                                    .emit("hotkey-captured", CapturePayload { hotkey });
                            }
                            OutboundEvent::CaptureCancelled => {
                                let _ = app_clone.emit("hotkey-capture-cancelled", ());
                            }
                        }
                    }
                })
                .ok();

            win_hook::install_hook_thread(state.clone(), tx.clone(), hook_thread_id.clone());

            Self {
                state,
                hook_thread_id,
                tx,
            }
        }

        #[cfg(not(windows))]
        {
            Self { state }
        }
    }

    pub fn configure(&self, shortcut: &str, enabled: bool) {
        if let Ok(mut guard) = self.state.lock() {
            guard.tokens = parse_shortcut(shortcut);
            guard.enabled = enabled && !guard.tokens.is_empty();
            guard.active = false;
            guard.chord_tainted = false;
            guard.need_win_menu_mask = false;
            guard.pressed_vks.clear();
            guard.pressed_at.clear();
        }
    }

    pub fn set_capturing(&self, capturing: bool) {
        if let Ok(mut guard) = self.state.lock() {
            guard.capturing = capturing;
            guard.active = false;
            guard.chord_tainted = false;
            guard.pressed_vks.clear();
            guard.pressed_at.clear();
            guard.capture_pressed.clear();
            guard.capture_peak.clear();
            if !capturing {
                guard.capture_swallowed.clear();
            }
        }
    }

    /// Reinstall the native low-level keyboard hook and reset transient key state.
    /// Recovers from Windows silently dropping WH_KEYBOARD_LL (e.g. sleep/wake,
    /// session lock/unlock, RDP reconnect, display changes, or hook timeouts).
    pub fn reinstall_hook(&self) {
        #[cfg(windows)]
        {
            let mut was_active = false;
            if let Ok(mut guard) = self.state.lock() {
                was_active = guard.active;
                guard.active = false;
                guard.chord_tainted = false;
                guard.need_win_menu_mask = false;
                guard.pressed_vks.clear();
                guard.pressed_at.clear();
            }
            if was_active {
                let _ = self.tx.try_send(OutboundEvent::HotkeyReleased);
            }
            let tid = self.hook_thread_id.load(Ordering::Acquire);
            if tid != 0 {
                win_hook::post_reinstall_hook(tid);
            }
        }
    }
}

#[cfg(windows)]
mod win_hook {
    use super::{
        all_tokens_pressed, exact_tokens_match, format_captured_vks, modifier_family_vks,
        reconcile_physical_state, HookRuntimeState, OutboundEvent,
    };
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::SyncSender;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, HHOOK, KBDLLHOOKSTRUCT, KillTimer,
        LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer,
        SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP,
        WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
    };

    const WM_REINSTALL_HOOK: u32 = WM_APP + 1;
    const STALE_VK_GRACE: Duration = Duration::from_millis(500);
    const WATCHDOG_INTERVAL_MS: u32 = 80;

    struct HookContext {
        state: Arc<Mutex<HookRuntimeState>>,
        tx: SyncSender<OutboundEvent>,
    }

    static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();

    fn is_vk_physically_down(vk: u32) -> bool {
        let state = unsafe { GetAsyncKeyState(vk as i32) } as u16;
        (state & 0x8000) != 0
    }

    pub fn send_win_menu_mask_key() {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0xFF),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn post_reinstall_hook(tid: u32) {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_REINSTALL_HOOK, WPARAM(0), LPARAM(0));
        }
    }

    unsafe extern "system" fn ll_keyboard_proc(
        n_code: i32,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        if n_code >= 0 && l_param.0 != 0 {
            let kb = unsafe { &*(l_param.0 as *const KBDLLHOOKSTRUCT) };
            let msg = w_param.0 as u32;

            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let is_injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
            let vk = kb.vkCode;

            // Ignore synthetic/Unicode keystrokes (such as Whisperi's Ctrl+V or typing).
            if (is_down || is_up) && !is_injected && vk != 0xE7 && vk != 0xFF {
                if let Some(ctx) = HOOK_CTX.get() {
                    let mut mask_win_release = false;
                    let mut swallow = false;

                    if let Ok(mut guard) = ctx.state.lock() {
                        if is_down {
                            let now = Instant::now();
                            // Prune stale VKs older than STALE_VK_GRACE whose key-up was missed
                            // (e.g. UAC, lock screen, elevated windows), without risking false
                            // pruning on fast multi-key chords before GetAsyncKeyState settles.
                            let stale: Vec<u32> = guard
                                .pressed_vks
                                .iter()
                                .copied()
                                .filter(|&k| {
                                    k != vk
                                        && guard
                                            .pressed_at
                                            .get(&k)
                                            .is_some_and(|t| now.duration_since(*t) >= STALE_VK_GRACE)
                                        && !is_vk_physically_down(k)
                                })
                                .collect();
                            for k in stale {
                                guard.pressed_vks.remove(&k);
                                guard.pressed_at.remove(&k);
                            }
                            guard.pressed_vks.insert(vk);
                            // Preserve initial press timestamp across OS key auto-repeat
                            // so watchdog physical-key recovery triggers promptly after release.
                            guard.pressed_at.entry(vk).or_insert(now);
                        } else if is_up {
                            guard.pressed_vks.remove(&vk);
                            guard.pressed_at.remove(&vk);
                            // Also clear any sibling modifier VK (e.g. LeftCtrl vs VK_CONTROL)
                            // that is no longer physically down to prevent ghost held keys.
                            for &sibling in modifier_family_vks(vk) {
                                if sibling != vk && !is_vk_physically_down(sibling) {
                                    guard.pressed_vks.remove(&sibling);
                                    guard.pressed_at.remove(&sibling);
                                    guard.capture_pressed.remove(&sibling);
                                }
                            }
                        }

                        if guard.capturing {
                            if is_down {
                                if vk == 0x1B {
                                    // Escape cancels shortcut capture.
                                    guard.capturing = false;
                                    guard.capture_pressed.clear();
                                    guard.capture_peak.clear();
                                    guard.capture_swallowed.insert(vk);
                                    swallow = true;
                                    let _ = ctx.tx.try_send(OutboundEvent::CaptureCancelled);
                                } else {
                                    guard.capture_pressed.insert(vk);
                                    guard.capture_peak.insert(vk);
                                    guard.capture_swallowed.insert(vk);
                                    swallow = true;
                                    let preview = format_captured_vks(&guard.capture_peak);
                                    let _ =
                                        ctx.tx.try_send(OutboundEvent::CapturePreview(preview));
                                }
                            } else if is_up {
                                guard.capture_pressed.remove(&vk);
                                if guard.capture_pressed.is_empty()
                                    && !guard.capture_peak.is_empty()
                                {
                                    let captured = format_captured_vks(&guard.capture_peak);
                                    guard.capture_peak.clear();
                                    guard.capturing = false;
                                    let _ = ctx.tx.try_send(OutboundEvent::Captured(captured));
                                }
                                if guard.capture_swallowed.remove(&vk) {
                                    swallow = true;
                                }
                            }
                        } else if guard.enabled && !guard.tokens.is_empty() {
                            if guard.active && !all_tokens_pressed(&guard.tokens, &guard.pressed_vks)
                            {
                                guard.active = false;
                                let tainted = std::mem::take(&mut guard.chord_tainted);
                                let _ = ctx.tx.try_send(OutboundEvent::HotkeyReleased);
                                if !tainted {
                                    let _ = ctx.tx.try_send(OutboundEvent::HotkeyTapped);
                                }
                            }
                            if is_down {
                                if !guard.active {
                                    if exact_tokens_match(&guard.tokens, &guard.pressed_vks) {
                                        guard.active = true;
                                        guard.chord_tainted = false;
                                        if guard.tokens.iter().any(|t| t.is_win()) {
                                            guard.need_win_menu_mask = true;
                                            // Proactively mask Win menu while Win is still held so
                                            // Windows doesn't open Start Menu and steal focus on release.
                                            mask_win_release = true;
                                        }
                                        let _ = ctx.tx.try_send(OutboundEvent::HotkeyPressed);
                                    }
                                } else if !guard.tokens.iter().any(|t| t.matches_vk(vk)) {
                                    // Extra key pressed while chord is held (e.g. Ctrl+Win+Arrow/D)
                                    guard.chord_tainted = true;
                                }
                            } else if is_up && guard.active {
                                if !all_tokens_pressed(&guard.tokens, &guard.pressed_vks) {
                                    guard.active = false;
                                    let tainted = std::mem::take(&mut guard.chord_tainted);
                                    let _ = ctx.tx.try_send(OutboundEvent::HotkeyReleased);
                                    if !tainted {
                                        let _ = ctx.tx.try_send(OutboundEvent::HotkeyTapped);
                                    }
                                }
                            }

                            if is_up && (vk == 0x5B || vk == 0x5C) && guard.need_win_menu_mask {
                                guard.need_win_menu_mask = false;
                                mask_win_release = true;
                            }
                        } else if guard.active {
                            guard.active = false;
                            guard.chord_tainted = false;
                        }
                    }

                    if mask_win_release {
                        let _ = ctx.tx.try_send(OutboundEvent::MaskWinMenu);
                    }

                    if swallow {
                        return LRESULT(1);
                    }
                }
            }
        }

        unsafe { CallNextHookEx(HHOOK::default(), n_code, w_param, l_param) }
    }

    pub fn install_hook_thread(
        state: Arc<Mutex<HookRuntimeState>>,
        tx: SyncSender<OutboundEvent>,
        hook_thread_id: Arc<AtomicU32>,
    ) {
        let _ = HOOK_CTX.set(HookContext { state, tx });
        std::thread::Builder::new()
            .name("whisperi-hotkey-hook".into())
            .spawn(move || unsafe {
                // Force creation of the thread's Win32 message queue before exposing its TID
                // so PostThreadMessageW(WM_REINSTALL_HOOK) never fails on startup.
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                hook_thread_id.store(GetCurrentThreadId(), Ordering::Release);

                let mut hook = match SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(ll_keyboard_proc),
                    None,
                    0,
                ) {
                    Ok(h) => Some(h),
                    Err(e) => {
                        log::error!("Failed to install Windows low-level keyboard hook: {e}");
                        None
                    }
                };

                let timer_id = SetTimer(None, 0, WATCHDOG_INTERVAL_MS, None);

                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.hwnd.is_invalid() && msg.message == WM_TIMER {
                        let events = HOOK_CTX.get().and_then(|ctx| {
                            ctx.state.lock().ok().map(|mut guard| {
                                let evs = reconcile_physical_state(
                                    &mut guard,
                                    Instant::now(),
                                    is_vk_physically_down,
                                );
                                (ctx, evs)
                            })
                        });
                        if let Some((ctx, evs)) = events {
                            if evs.iter().any(|ev| {
                                matches!(
                                    ev,
                                    OutboundEvent::HotkeyReleased | OutboundEvent::Captured(_)
                                )
                            }) {
                                log::info!(
                                    "[Whisperi] Recovered missed key-up via physical key check"
                                );
                            }
                            for ev in evs {
                                let _ = ctx.tx.try_send(ev);
                            }
                        }
                        continue;
                    }
                    if msg.hwnd.is_invalid() && msg.message == WM_REINSTALL_HOOK {
                        if let Some(old) = hook.take() {
                            let _ = UnhookWindowsHookEx(old);
                        }
                        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0) {
                            Ok(new_hook) => {
                                hook = Some(new_hook);
                                log::info!("Reinstalled Windows low-level keyboard hook");
                            }
                            Err(e) => {
                                log::error!("Failed to reinstall Windows low-level keyboard hook: {e}");
                            }
                        }
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if timer_id != 0 {
                    let _ = KillTimer(None, timer_id);
                }
                if let Some(old) = hook.take() {
                    let _ = UnhookWindowsHookEx(old);
                }
            })
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ctrl_win_and_single_modifiers() {
        assert_eq!(
            parse_shortcut("Ctrl+Win"),
            vec![KeyToken::AnyCtrl, KeyToken::AnyWin]
        );
        assert_eq!(
            parse_shortcut("CommandOrControl+Shift+Space"),
            vec![KeyToken::AnyCtrl, KeyToken::AnyShift, KeyToken::Vk(0x20)]
        );
        assert_eq!(parse_shortcut("RightCtrl"), vec![KeyToken::RightCtrl]);
        assert_eq!(parse_shortcut("F13"), vec![KeyToken::Vk(0x7C)]);
    }

    #[test]
    fn formats_multi_key_generically_and_single_modifier_specifically() {
        let ctrl_win: HashSet<u32> = [0xA2, 0x5B].into_iter().collect();
        assert_eq!(format_captured_vks(&ctrl_win), "Ctrl+Win");

        let right_ctrl: HashSet<u32> = [0xA3].into_iter().collect();
        assert_eq!(format_captured_vks(&right_ctrl), "RightCtrl");
    }

    #[test]
    fn exact_match_prevents_extra_keys() {
        let tokens = parse_shortcut("Ctrl+Win");
        let pressed_ok: HashSet<u32> = [0xA2, 0x5B].into_iter().collect();
        let pressed_extra: HashSet<u32> = [0xA2, 0x5B, 0xA0].into_iter().collect();

        assert!(exact_tokens_match(&tokens, &pressed_ok));
        assert!(!exact_tokens_match(&tokens, &pressed_extra));
    }

    #[test]
    fn configure_and_capture_clear_stale_pressed_state() {
        let state = Arc::new(Mutex::new(HookRuntimeState {
            pressed_vks: [0xA2, 0x0D].into_iter().collect(),
            pressed_at: [(0xA2, Instant::now()), (0x0D, Instant::now())]
                .into_iter()
                .collect(),
            active: true,
            need_win_menu_mask: true,
            ..Default::default()
        }));
        #[cfg(windows)]
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let manager = HotkeyManager {
            state: state.clone(),
            #[cfg(windows)]
            hook_thread_id: Arc::new(AtomicU32::new(0)),
            #[cfg(windows)]
            tx,
        };

        manager.configure("Ctrl+Win", true);
        {
            let guard = state.lock().unwrap();
            assert!(guard.enabled);
            assert_eq!(guard.tokens, vec![KeyToken::AnyCtrl, KeyToken::AnyWin]);
            assert!(!guard.active);
            assert!(!guard.need_win_menu_mask);
            assert!(guard.pressed_vks.is_empty());
            assert!(guard.pressed_at.is_empty());
        }

        {
            let mut guard = state.lock().unwrap();
            guard.pressed_vks.insert(0x5B);
            guard.pressed_at.insert(0x5B, Instant::now());
            guard.active = true;
        }
        manager.set_capturing(true);
        {
            let guard = state.lock().unwrap();
            assert!(guard.capturing);
            assert!(!guard.active);
            assert!(guard.pressed_vks.is_empty());
            assert!(guard.pressed_at.is_empty());
        }

        {
            let mut guard = state.lock().unwrap();
            guard.capturing = false;
            guard.pressed_vks.insert(0xA2);
            guard.active = true;
        }
        manager.reinstall_hook();
        {
            let guard = state.lock().unwrap();
            assert!(!guard.active);
            assert!(guard.pressed_vks.is_empty());
        }
        #[cfg(windows)]
        assert!(matches!(rx.try_recv(), Ok(OutboundEvent::HotkeyReleased)));
    }

    #[test]
    fn watchdog_recovers_missed_ctrl_win_release_and_emits_released_and_tapped() {
        let now = Instant::now();
        let old = now - Duration::from_millis(200);
        let mut state = HookRuntimeState {
            tokens: parse_shortcut("Ctrl+Win"),
            enabled: true,
            active: true,
            need_win_menu_mask: true,
            pressed_vks: [0xA2, 0x5B].into_iter().collect(),
            pressed_at: [(0xA2, old), (0x5B, old)].into_iter().collect(),
            ..Default::default()
        };

        // Simulate Win key-up lost while Ctrl is still physically held
        let events = reconcile_physical_state(&mut state, now, |vk| vk == 0xA2);
        assert!(!state.active);
        assert!(!state.need_win_menu_mask);
        assert!(state.pressed_vks.contains(&0xA2));
        assert!(!state.pressed_vks.contains(&0x5B));
        assert!(matches!(events.first(), Some(OutboundEvent::HotkeyReleased)));
        assert!(matches!(events.get(1), Some(OutboundEvent::HotkeyTapped)));
        assert!(matches!(events.get(2), Some(OutboundEvent::MaskWinMenu)));
    }

    #[test]
    fn watchdog_does_not_prune_before_grace_window() {
        let now = Instant::now();
        let recent = now - Duration::from_millis(50);
        let mut state = HookRuntimeState {
            tokens: parse_shortcut("Ctrl+Win"),
            enabled: true,
            active: true,
            pressed_vks: [0xA2, 0x5B].into_iter().collect(),
            pressed_at: [(0xA2, recent), (0x5B, recent)].into_iter().collect(),
            ..Default::default()
        };

        let events = reconcile_physical_state(&mut state, now, |_| false);
        assert!(events.is_empty());
        assert!(state.active);
        assert_eq!(state.pressed_vks.len(), 2);
    }

    #[test]
    fn tainted_ctrl_win_chord_emits_released_but_not_tapped() {
        let now = Instant::now();
        let old = now - Duration::from_millis(200);
        let mut state = HookRuntimeState {
            tokens: parse_shortcut("Ctrl+Win"),
            enabled: true,
            active: true,
            chord_tainted: true,
            pressed_vks: [0xA2, 0x5B].into_iter().collect(),
            pressed_at: [(0xA2, old), (0x5B, old)].into_iter().collect(),
            ..Default::default()
        };

        let events = reconcile_physical_state(&mut state, now, |_| false);
        assert!(!state.active);
        assert!(!state.chord_tainted);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], OutboundEvent::HotkeyReleased));
    }

    #[test]
    fn watchdog_finishes_hotkey_capture_when_keyup_is_missed() {
        let now = Instant::now();
        let old = now - Duration::from_millis(200);
        let mut state = HookRuntimeState {
            capturing: true,
            pressed_vks: [0xA2, 0x5B].into_iter().collect(),
            pressed_at: [(0xA2, old), (0x5B, old)].into_iter().collect(),
            capture_pressed: [0xA2, 0x5B].into_iter().collect(),
            capture_peak: [0xA2, 0x5B].into_iter().collect(),
            capture_swallowed: [0xA2, 0x5B].into_iter().collect(),
            ..Default::default()
        };

        let events = reconcile_physical_state(&mut state, now, |_| false);
        assert!(!state.capturing);
        assert!(state.capture_pressed.is_empty());
        assert!(state.capture_peak.is_empty());
        assert!(state.capture_swallowed.is_empty());
        assert_eq!(events.len(), 1);
        assert!(matches!(&events[0], OutboundEvent::Captured(h) if h == "Ctrl+Win"));
    }
}
