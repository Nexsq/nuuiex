use super::ast::{BinaryOp, Expr, FunctionDef, Stmt, StringPart};
pub use super::value::encode_base64;
use super::value::{CachedImage, ImageData, Value, decode_base64, encode_rgba_png};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "linux")]
use crate::editor::{build_clipboard_cmd, fix_x11_sudo_env, is_wayland_session};

#[cfg(windows)]
struct WinKeyInfo {
    vk: u16,
    req_shift: bool,
    req_ctrl: bool,
    req_alt: bool,
    is_mouse: bool,
    mouse_down: u32,
    mouse_up: u32,
    mouse_data: u32,
}

#[cfg(windows)]
fn parse_win_key(key: &str) -> Result<WinKeyInfo, String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

    let mut info = WinKeyInfo {
        vk: 0,
        req_shift: false,
        req_ctrl: false,
        req_alt: false,
        is_mouse: false,
        mouse_down: 0,
        mouse_up: 0,
        mouse_data: 0,
    };

    let mut base = key;
    while base.len() > 1 {
        if let Some(rest) = base.strip_prefix("ctrl+") {
            info.req_ctrl = true;
            base = rest;
        } else if let Some(rest) = base.strip_prefix("alt+") {
            info.req_alt = true;
            base = rest;
        } else if let Some(rest) = base.strip_prefix("shift+") {
            info.req_shift = true;
            base = rest;
        } else {
            break;
        }
    }

    match base.to_lowercase().as_str() {
        "lmb" => {
            info.is_mouse = true;
            info.vk = VK_LBUTTON;
            info.mouse_down = MOUSEEVENTF_LEFTDOWN;
            info.mouse_up = MOUSEEVENTF_LEFTUP;
        }
        "rmb" => {
            info.is_mouse = true;
            info.vk = VK_RBUTTON;
            info.mouse_down = MOUSEEVENTF_RIGHTDOWN;
            info.mouse_up = MOUSEEVENTF_RIGHTUP;
        }
        "mmb" => {
            info.is_mouse = true;
            info.vk = VK_MBUTTON;
            info.mouse_down = MOUSEEVENTF_MIDDLEDOWN;
            info.mouse_up = MOUSEEVENTF_MIDDLEUP;
        }
        "sb1" => {
            info.is_mouse = true;
            info.vk = VK_XBUTTON1;
            info.mouse_down = MOUSEEVENTF_XDOWN;
            info.mouse_up = MOUSEEVENTF_XUP;
            info.mouse_data = 0x0001;
        }
        "sb2" => {
            info.is_mouse = true;
            info.vk = VK_XBUTTON2;
            info.mouse_down = MOUSEEVENTF_XDOWN;
            info.mouse_up = MOUSEEVENTF_XUP;
            info.mouse_data = 0x0002;
        }

        "backspace" | "back" => info.vk = VK_BACK,
        "tab" | "\t" => info.vk = VK_TAB,
        "enter" | "return" | "\n" => info.vk = VK_RETURN,
        "shift" => info.vk = VK_SHIFT,
        "ctrl" | "control" => info.vk = VK_CONTROL,
        "alt" | "menu" => info.vk = VK_MENU,
        "pause" => info.vk = VK_PAUSE,
        "capslock" | "caps" => info.vk = VK_CAPITAL,
        "esc" | "escape" => info.vk = VK_ESCAPE,
        "space" => info.vk = VK_SPACE,
        "pgup" | "pageup" => info.vk = VK_PRIOR,
        "pgdn" | "pagedown" => info.vk = VK_NEXT,
        "end" => info.vk = VK_END,
        "home" => info.vk = VK_HOME,
        "left" => info.vk = VK_LEFT,
        "up" => info.vk = VK_UP,
        "right" => info.vk = VK_RIGHT,
        "down" => info.vk = VK_DOWN,
        "prtscr" | "printscreen" => info.vk = VK_SNAPSHOT,
        "ins" | "insert" => info.vk = VK_INSERT,
        "del" | "delete" => info.vk = VK_DELETE,
        "lmeta" | "cmd" | "super" | "win" => info.vk = VK_LWIN,
        "rmeta" => info.vk = VK_RWIN,
        "f1" => info.vk = VK_F1,
        "f2" => info.vk = VK_F2,
        "f3" => info.vk = VK_F3,
        "f4" => info.vk = VK_F4,
        "f5" => info.vk = VK_F5,
        "f6" => info.vk = VK_F6,
        "f7" => info.vk = VK_F7,
        "f8" => info.vk = VK_F8,
        "f9" => info.vk = VK_F9,
        "f10" => info.vk = VK_F10,
        "f11" => info.vk = VK_F11,
        "f12" => info.vk = VK_F12,
        "f13" => info.vk = VK_F13,
        "f14" => info.vk = VK_F14,
        "f15" => info.vk = VK_F15,
        "f16" => info.vk = VK_F16,
        "f17" => info.vk = VK_F17,
        "f18" => info.vk = VK_F18,
        "f19" => info.vk = VK_F19,
        "f20" => info.vk = VK_F20,
        "f21" => info.vk = VK_F21,
        "f22" => info.vk = VK_F22,
        "f23" => info.vk = VK_F23,
        "f24" => info.vk = VK_F24,

        "shiftup" => {
            info.req_shift = true;
            info.vk = VK_UP;
        }
        "shiftdown" => {
            info.req_shift = true;
            info.vk = VK_DOWN;
        }
        "shiftleft" => {
            info.req_shift = true;
            info.vk = VK_LEFT;
        }
        "shiftright" => {
            info.req_shift = true;
            info.vk = VK_RIGHT;
        }
        "ctrlup" => {
            info.req_ctrl = true;
            info.vk = VK_UP;
        }
        "ctrldown" => {
            info.req_ctrl = true;
            info.vk = VK_DOWN;
        }
        "ctrlleft" => {
            info.req_ctrl = true;
            info.vk = VK_LEFT;
        }
        "ctrlright" => {
            info.req_ctrl = true;
            info.vk = VK_RIGHT;
        }
        "ctrlshiftup" => {
            info.req_ctrl = true;
            info.req_shift = true;
            info.vk = VK_UP;
        }
        "ctrlshiftdown" => {
            info.req_ctrl = true;
            info.req_shift = true;
            info.vk = VK_DOWN;
        }
        "ctrlshiftleft" => {
            info.req_ctrl = true;
            info.req_shift = true;
            info.vk = VK_LEFT;
        }
        "ctrlshiftright" => {
            info.req_ctrl = true;
            info.req_shift = true;
            info.vk = VK_RIGHT;
        }
        "ctrldelete" => {
            info.req_ctrl = true;
            info.vk = VK_DELETE;
        }
        "ctrlbackspace" => {
            info.req_ctrl = true;
            info.vk = VK_BACK;
        }

        s if s.chars().count() == 1 => {
            let c = base.chars().next().unwrap();
            unsafe {
                let res = VkKeyScanW(c as u16);
                if res == -1 {
                    return Err(format!("Unrecognized key: '{}'", key));
                }
                let state = (res >> 8) & 0xFF;

                if state & 1 != 0 {
                    info.req_shift = true;
                }
                if state & 2 != 0 {
                    info.req_ctrl = true;
                }
                if state & 4 != 0 {
                    info.req_alt = true;
                }

                info.vk = (res & 0xFF) as u16;
            }
        }
        _ => return Err(format!("Unrecognized key: '{}'", key)),
    }
    Ok(info)
}

fn check_key_down_focus(key_str: &str) -> Result<bool, String> {
    if !crate::render::terminal::HAS_FOCUS.load(Ordering::Relaxed) {
        return Ok(false);
    }
    check_key_down(key_str)
}

#[cfg(windows)]
fn check_key_down(key: &str) -> Result<bool, String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let info = parse_win_key(key)?;

    unsafe {
        let is_down = (GetAsyncKeyState(info.vk as i32) as u16 & 0x8000) != 0;
        if !is_down {
            return Ok(false);
        }
        if info.req_shift && (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) == 0 {
            return Ok(false);
        }
        if info.req_ctrl && (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) == 0 {
            return Ok(false);
        }
        if info.req_alt && (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) == 0 {
            return Ok(false);
        }
        Ok(true)
    }
}

#[cfg(windows)]
fn simulate_key(key: &str, down: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let info = parse_win_key(key)?;
    unsafe {
        let mut inputs: [INPUT; 4] = std::mem::zeroed();
        let mut count = 0;

        if down {
            if info.req_shift {
                let s_scan = MapVirtualKeyW(VK_SHIFT as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_SHIFT;
                inputs[count].Anonymous.ki.wScan = s_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    if s_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                count += 1;
            }
            if info.req_ctrl {
                let c_scan = MapVirtualKeyW(VK_CONTROL as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_CONTROL;
                inputs[count].Anonymous.ki.wScan = c_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    if c_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                count += 1;
            }
            if info.req_alt {
                let a_scan = MapVirtualKeyW(VK_MENU as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_MENU;
                inputs[count].Anonymous.ki.wScan = a_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    if a_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                count += 1;
            }
        }

        if info.is_mouse {
            inputs[count].r#type = INPUT_MOUSE;
            inputs[count].Anonymous.mi.dwFlags = if down { info.mouse_down } else { info.mouse_up };
            inputs[count].Anonymous.mi.mouseData = info.mouse_data;
            count += 1;
        } else {
            let scan = MapVirtualKeyW(info.vk as u32, MAPVK_VK_TO_VSC) as u16;
            let use_scan = scan != 0;
            let mut base_flags = if use_scan { KEYEVENTF_SCANCODE } else { 0 };

            match info.vk {
                VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_END | VK_HOME
                | VK_INSERT | VK_DELETE | VK_DIVIDE | VK_RMENU | VK_RCONTROL => {
                    base_flags |= KEYEVENTF_EXTENDEDKEY;
                }
                _ => {}
            }

            inputs[count].r#type = INPUT_KEYBOARD;
            inputs[count].Anonymous.ki.wVk = info.vk;
            inputs[count].Anonymous.ki.wScan = scan;
            inputs[count].Anonymous.ki.dwFlags =
                base_flags | if down { 0 } else { KEYEVENTF_KEYUP };
            count += 1;
        }

        if !down {
            if info.req_alt {
                let a_scan = MapVirtualKeyW(VK_MENU as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_MENU;
                inputs[count].Anonymous.ki.wScan = a_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    (if a_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                count += 1;
            }
            if info.req_ctrl {
                let c_scan = MapVirtualKeyW(VK_CONTROL as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_CONTROL;
                inputs[count].Anonymous.ki.wScan = c_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    (if c_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                count += 1;
            }
            if info.req_shift {
                let s_scan = MapVirtualKeyW(VK_SHIFT as u32, MAPVK_VK_TO_VSC) as u16;
                inputs[count].r#type = INPUT_KEYBOARD;
                inputs[count].Anonymous.ki.wVk = VK_SHIFT;
                inputs[count].Anonymous.ki.wScan = s_scan;
                inputs[count].Anonymous.ki.dwFlags =
                    (if s_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                count += 1;
            }
        }

        SendInput(
            count as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
    Ok(())
}

#[cfg(windows)]
fn simulate_write(text: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

    for c in text.chars() {
        let key_str = match c {
            '\n' => "enter".to_string(),
            '\t' => "tab".to_string(),
            _ => c.to_string(),
        };

        if let Ok(info) = parse_win_key(&key_str) {
            unsafe {
                let scan = MapVirtualKeyW(info.vk as u32, MAPVK_VK_TO_VSC) as u16;
                let use_scan = scan != 0;
                let mut base_flags = if use_scan { KEYEVENTF_SCANCODE } else { 0 };

                match info.vk {
                    VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_END
                    | VK_HOME | VK_INSERT | VK_DELETE | VK_DIVIDE | VK_RMENU | VK_RCONTROL => {
                        base_flags |= KEYEVENTF_EXTENDEDKEY;
                    }
                    _ => {}
                }

                let mut inputs_down: [INPUT; 4] = std::mem::zeroed();
                let mut down_count = 0;

                if info.req_shift {
                    let s_scan = MapVirtualKeyW(VK_SHIFT as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_down[down_count].r#type = INPUT_KEYBOARD;
                    inputs_down[down_count].Anonymous.ki.wVk = VK_SHIFT;
                    inputs_down[down_count].Anonymous.ki.wScan = s_scan;
                    inputs_down[down_count].Anonymous.ki.dwFlags =
                        if s_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                    down_count += 1;
                }
                if info.req_ctrl {
                    let c_scan = MapVirtualKeyW(VK_CONTROL as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_down[down_count].r#type = INPUT_KEYBOARD;
                    inputs_down[down_count].Anonymous.ki.wVk = VK_CONTROL;
                    inputs_down[down_count].Anonymous.ki.wScan = c_scan;
                    inputs_down[down_count].Anonymous.ki.dwFlags =
                        if c_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                    down_count += 1;
                }
                if info.req_alt {
                    let a_scan = MapVirtualKeyW(VK_MENU as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_down[down_count].r#type = INPUT_KEYBOARD;
                    inputs_down[down_count].Anonymous.ki.wVk = VK_MENU;
                    inputs_down[down_count].Anonymous.ki.wScan = a_scan;
                    inputs_down[down_count].Anonymous.ki.dwFlags =
                        if a_scan != 0 { KEYEVENTF_SCANCODE } else { 0 };
                    down_count += 1;
                }

                inputs_down[down_count].r#type = INPUT_KEYBOARD;
                inputs_down[down_count].Anonymous.ki.wVk = info.vk;
                inputs_down[down_count].Anonymous.ki.wScan = scan;
                inputs_down[down_count].Anonymous.ki.dwFlags = base_flags;
                down_count += 1;

                SendInput(
                    down_count as u32,
                    inputs_down.as_ptr(),
                    std::mem::size_of::<INPUT>() as i32,
                );

                std::thread::sleep(std::time::Duration::from_millis(2));

                let mut inputs_up: [INPUT; 4] = std::mem::zeroed();
                let mut up_count = 0;

                inputs_up[up_count].r#type = INPUT_KEYBOARD;
                inputs_up[up_count].Anonymous.ki.wVk = info.vk;
                inputs_up[up_count].Anonymous.ki.wScan = scan;
                inputs_up[up_count].Anonymous.ki.dwFlags = base_flags | KEYEVENTF_KEYUP;
                up_count += 1;

                if info.req_alt {
                    let a_scan = MapVirtualKeyW(VK_MENU as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_up[up_count].r#type = INPUT_KEYBOARD;
                    inputs_up[up_count].Anonymous.ki.wVk = VK_MENU;
                    inputs_up[up_count].Anonymous.ki.wScan = a_scan;
                    inputs_up[up_count].Anonymous.ki.dwFlags =
                        (if a_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                    up_count += 1;
                }
                if info.req_ctrl {
                    let c_scan = MapVirtualKeyW(VK_CONTROL as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_up[up_count].r#type = INPUT_KEYBOARD;
                    inputs_up[up_count].Anonymous.ki.wVk = VK_CONTROL;
                    inputs_up[up_count].Anonymous.ki.wScan = c_scan;
                    inputs_up[up_count].Anonymous.ki.dwFlags =
                        (if c_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                    up_count += 1;
                }
                if info.req_shift {
                    let s_scan = MapVirtualKeyW(VK_SHIFT as u32, MAPVK_VK_TO_VSC) as u16;
                    inputs_up[up_count].r#type = INPUT_KEYBOARD;
                    inputs_up[up_count].Anonymous.ki.wVk = VK_SHIFT;
                    inputs_up[up_count].Anonymous.ki.wScan = s_scan;
                    inputs_up[up_count].Anonymous.ki.dwFlags =
                        (if s_scan != 0 { KEYEVENTF_SCANCODE } else { 0 }) | KEYEVENTF_KEYUP;
                    up_count += 1;
                }

                SendInput(
                    up_count as u32,
                    inputs_up.as_ptr(),
                    std::mem::size_of::<INPUT>() as i32,
                );
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    Ok(())
}

#[cfg(target_os = "linux")]
struct LinuxKeyInfo {
    code: u16,
    req_shift: bool,
    req_ctrl: bool,
    req_alt: bool,
    base_lower: String,
}

#[cfg(target_os = "linux")]
fn parse_linux_key(key: &str) -> Result<LinuxKeyInfo, String> {
    let mut info = LinuxKeyInfo {
        code: 0,
        req_shift: false,
        req_ctrl: false,
        req_alt: false,
        base_lower: String::new(),
    };

    let mut base = key;
    while base.len() > 1 {
        if let Some(rest) = base.strip_prefix("ctrl+") {
            info.req_ctrl = true;
            base = rest;
        } else if let Some(rest) = base.strip_prefix("alt+") {
            info.req_alt = true;
            base = rest;
        } else if let Some(rest) = base.strip_prefix("shift+") {
            info.req_shift = true;
            base = rest;
        } else {
            break;
        }
    }

    let mut search_str = base.to_string();

    if base.chars().count() == 1 {
        let c = base.chars().next().unwrap();
        if c.is_ascii_alphabetic() {
            if c.is_ascii_uppercase() {
                info.req_shift = true;
            }
            search_str = c.to_ascii_lowercase().to_string();
        } else {
            let shift_map = [
                ('~', "`"),
                ('!', "1"),
                ('@', "2"),
                ('#', "3"),
                ('$', "4"),
                ('%', "5"),
                ('^', "6"),
                ('&', "7"),
                ('*', "8"),
                ('(', "9"),
                (')', "0"),
                ('_', "-"),
                ('+', "="),
                ('{', "["),
                ('}', "]"),
                ('|', "\\"),
                (':', ";"),
                ('"', "'"),
                ('<', ","),
                ('>', "."),
                ('?', "/"),
            ];
            for &(shifted, unshifted) in &shift_map {
                if c == shifted {
                    info.req_shift = true;
                    search_str = unshifted.to_string();
                    break;
                }
            }
        }
    }

    info.base_lower = search_str.to_lowercase();
    info.code = match info.base_lower.as_str() {
        "lmb" => 272,
        "rmb" => 273,
        "mmb" => 274,
        "sb1" => 275,
        "sb2" => 276,
        "esc" | "escape" => 1,
        "1" => 2,
        "2" => 3,
        "3" => 4,
        "4" => 5,
        "5" => 6,
        "6" => 7,
        "7" => 8,
        "8" => 9,
        "9" => 10,
        "0" => 11,
        "minus" | "-" => 12,
        "equal" | "=" => 13,
        "backspace" | "back" => 14,
        "tab" | "\t" => 15,
        "q" => 16,
        "w" => 17,
        "e" => 18,
        "r" => 19,
        "t" => 20,
        "y" => 21,
        "u" => 22,
        "i" => 23,
        "o" => 24,
        "p" => 25,
        "[" => 26,
        "]" => 27,
        "enter" | "return" | "\n" => 28,
        "ctrl" | "control" => 29,
        "a" => 30,
        "s" => 31,
        "d" => 32,
        "f" => 33,
        "g" => 34,
        "h" => 35,
        "j" => 36,
        "k" => 37,
        "l" => 38,
        ";" => 39,
        "'" => 40,
        "`" => 41,
        "shift" => 42,
        "\\" => 43,
        "z" => 44,
        "x" => 45,
        "c" => 46,
        "v" => 47,
        "b" => 48,
        "n" => 49,
        "m" => 50,
        "," => 51,
        "." => 52,
        "/" => 53,
        "alt" | "menu" => 56,
        "space" | " " => 57,
        "capslock" | "caps" => 58,
        "f1" => 59,
        "f2" => 60,
        "f3" => 61,
        "f4" => 62,
        "f5" => 63,
        "f6" => 64,
        "f7" => 65,
        "f8" => 66,
        "f9" => 67,
        "f10" => 68,
        "f11" => 87,
        "f12" => 88,
        "f13" => 183,
        "f14" => 184,
        "f15" => 185,
        "f16" => 186,
        "f17" => 187,
        "f18" => 188,
        "f19" => 189,
        "f20" => 190,
        "f21" => 191,
        "f22" => 192,
        "f23" => 193,
        "f24" => 194,
        "up" => 103,
        "left" => 105,
        "right" => 106,
        "down" => 108,
        "home" => 102,
        "end" => 107,
        "pgup" | "pageup" => 104,
        "pgdn" | "pagedown" => 109,
        "ins" | "insert" => 110,
        "del" | "delete" => 111,
        "prtscr" | "printscreen" => 99,
        "lmeta" | "cmd" | "super" | "win" => 125,
        "rmeta" => 126,
        "shiftup" => {
            info.req_shift = true;
            103
        }
        "shiftdown" => {
            info.req_shift = true;
            108
        }
        "shiftleft" => {
            info.req_shift = true;
            105
        }
        "shiftright" => {
            info.req_shift = true;
            106
        }
        "ctrlup" => {
            info.req_ctrl = true;
            103
        }
        "ctrldown" => {
            info.req_ctrl = true;
            108
        }
        "ctrlleft" => {
            info.req_ctrl = true;
            105
        }
        "ctrlright" => {
            info.req_ctrl = true;
            106
        }
        "ctrlshiftup" => {
            info.req_ctrl = true;
            info.req_shift = true;
            103
        }
        "ctrlshiftdown" => {
            info.req_ctrl = true;
            info.req_shift = true;
            108
        }
        "ctrlshiftleft" => {
            info.req_ctrl = true;
            info.req_shift = true;
            105
        }
        "ctrlshiftright" => {
            info.req_ctrl = true;
            info.req_shift = true;
            106
        }
        "ctrldelete" => {
            info.req_ctrl = true;
            111
        }
        "ctrlbackspace" => {
            info.req_ctrl = true;
            14
        }
        _ => return Err(format!("Unrecognized key: '{}'", key)),
    };
    Ok(info)
}

#[cfg(target_os = "linux")]
fn check_x11_key_down(key_str: &str) -> Option<bool> {
    let info = parse_linux_key(key_str).ok()?;

    use libc::{RTLD_LAZY, c_void, dlclose, dlopen, dlsym};

    unsafe {
        if is_wayland_session() || libc::geteuid() == 0 {
            return None;
        }

        let libx11 = dlopen(b"libX11.so.6\0".as_ptr() as *const i8, RTLD_LAZY);
        if libx11.is_null() {
            return None;
        }

        let xopen_sym = dlsym(libx11, b"XOpenDisplay\0".as_ptr() as *const i8);
        let xclose_sym = dlsym(libx11, b"XCloseDisplay\0".as_ptr() as *const i8);

        if xopen_sym.is_null() || xclose_sym.is_null() {
            dlclose(libx11);
            return None;
        }

        let xopendisplay: extern "C" fn(*const i8) -> *mut c_void = std::mem::transmute(xopen_sym);
        let xclosedisplay: extern "C" fn(*mut c_void) -> i32 = std::mem::transmute(xclose_sym);

        let display = xopendisplay(std::ptr::null());
        if display.is_null() {
            dlclose(libx11);
            return None;
        }

        if info.code >= 272 {
            let xquery_ptr_sym = dlsym(libx11, b"XQueryPointer\0".as_ptr() as *const i8);
            let xroot_sym = dlsym(libx11, b"XDefaultRootWindow\0".as_ptr() as *const i8);
            if !xquery_ptr_sym.is_null() && !xroot_sym.is_null() {
                let xquerypointer: extern "C" fn(
                    *mut c_void,
                    libc::c_ulong,
                    *mut libc::c_ulong,
                    *mut libc::c_ulong,
                    *mut i32,
                    *mut i32,
                    *mut i32,
                    *mut i32,
                    *mut u32,
                ) -> i32 = std::mem::transmute(xquery_ptr_sym);
                let xdefaultrootwindow: extern "C" fn(*mut c_void) -> libc::c_ulong =
                    std::mem::transmute(xroot_sym);

                let root = xdefaultrootwindow(display);
                let mut root_return = 0;
                let mut child_return = 0;
                let mut root_x = 0;
                let mut root_y = 0;
                let mut win_x = 0;
                let mut win_y = 0;
                let mut mask = 0;

                xquerypointer(
                    display,
                    root,
                    &mut root_return,
                    &mut child_return,
                    &mut root_x,
                    &mut root_y,
                    &mut win_x,
                    &mut win_y,
                    &mut mask,
                );

                let mut mouse_down = match info.code {
                    272 => (mask & (1 << 8)) != 0,
                    273 => (mask & (1 << 10)) != 0,
                    274 => (mask & (1 << 9)) != 0,
                    _ => false,
                };

                if mouse_down && (info.req_shift || info.req_ctrl || info.req_alt) {
                    let xquery_sym = dlsym(libx11, b"XQueryKeymap\0".as_ptr() as *const i8);
                    if !xquery_sym.is_null() {
                        let xquerykeymap: extern "C" fn(*mut c_void, *mut u8) -> i32 =
                            std::mem::transmute(xquery_sym);
                        let mut keys = [0u8; 32];
                        xquerykeymap(display, keys.as_mut_ptr());
                        let is_key_pressed = |linux_code: u16| -> bool {
                            let x11_code = linux_code + 8;
                            x11_code <= 255
                                && (keys[(x11_code / 8) as usize] & (1 << (x11_code % 8))) != 0
                        };
                        if info.req_shift && !(is_key_pressed(42) || is_key_pressed(54)) {
                            mouse_down = false;
                        }
                        if info.req_ctrl && !(is_key_pressed(29) || is_key_pressed(97)) {
                            mouse_down = false;
                        }
                        if info.req_alt && !(is_key_pressed(56) || is_key_pressed(100)) {
                            mouse_down = false;
                        }
                    }
                }

                xclosedisplay(display);
                dlclose(libx11);
                return Some(mouse_down);
            }

            xclosedisplay(display);
            dlclose(libx11);
            return None;
        }

        let xquery_sym = dlsym(libx11, b"XQueryKeymap\0".as_ptr() as *const i8);
        if xquery_sym.is_null() {
            xclosedisplay(display);
            dlclose(libx11);
            return None;
        }
        let xquerykeymap: extern "C" fn(*mut c_void, *mut u8) -> i32 =
            std::mem::transmute(xquery_sym);

        let mut keys = [0u8; 32];
        xquerykeymap(display, keys.as_mut_ptr());
        xclosedisplay(display);
        dlclose(libx11);

        let is_key_pressed = |linux_code: u16| -> bool {
            let x11_code = linux_code + 8;
            if x11_code > 255 {
                return false;
            }
            let byte = (x11_code / 8) as usize;
            let bit = x11_code % 8;
            (keys[byte] & (1 << bit)) != 0
        };

        let mut is_down = match info.base_lower.as_str() {
            "shift" => is_key_pressed(42) || is_key_pressed(54),
            "ctrl" | "control" => is_key_pressed(29) || is_key_pressed(97),
            "alt" | "menu" => is_key_pressed(56) || is_key_pressed(100),
            _ => is_key_pressed(info.code),
        };

        if is_down {
            if info.req_shift && !(is_key_pressed(42) || is_key_pressed(54)) {
                is_down = false;
            }
            if info.req_ctrl && !(is_key_pressed(29) || is_key_pressed(97)) {
                is_down = false;
            }
            if info.req_alt && !(is_key_pressed(56) || is_key_pressed(100)) {
                is_down = false;
            }
        }

        Some(is_down)
    }
}

#[cfg(target_os = "linux")]
fn check_key_down(key: &str) -> Result<bool, String> {
    if let Some(pressed) = check_x11_key_down(key) {
        return Ok(pressed);
    }

    let info = parse_linux_key(key)?;

    use libc::{O_NONBLOCK, O_RDONLY, close, ioctl, open};

    struct FdList(Vec<i32>);
    impl Drop for FdList {
        fn drop(&mut self) {
            for &fd in &self.0 {
                unsafe {
                    close(fd);
                }
            }
        }
    }

    thread_local! {
        static KBD_FDS: std::cell::RefCell<Option<FdList>> = std::cell::RefCell::new(None);
    }

    let mut is_down = false;
    let mut shift_down = false;
    let mut ctrl_down = false;
    let mut alt_down = false;
    let mut any_opened = false;

    KBD_FDS.with(|f| {
        if f.borrow().is_none() {
            let mut fds = Vec::new();
            if let Ok(entries) = std::fs::read_dir("/dev/input") {
                for entry in entries.filter_map(Result::ok) {
                    let path = entry.path();
                    if path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with("event")
                    {
                        unsafe {
                            let mut path_bytes = path.to_str().unwrap_or("").as_bytes().to_vec();
                            path_bytes.push(0);
                            let fd = open(
                                path_bytes.as_ptr() as *const libc::c_char,
                                O_RDONLY | O_NONBLOCK,
                            );
                            if fd >= 0 {
                                let mut ev_bits = [0u8; 4];
                                let eviogbit = 0x80204520;
                                if ioctl(fd, eviogbit, ev_bits.as_mut_ptr()) >= 0 {
                                    if (ev_bits[0] & (1 << 1)) != 0 {
                                        let mut key_bits = [0u8; 96];
                                        let eviogbit_key = 0x80604521;
                                        if ioctl(fd, eviogbit_key, key_bits.as_mut_ptr()) >= 0 {
                                            if (key_bits[57 / 8] & (1 << (57 % 8))) != 0
                                                || (key_bits[1 / 8] & (1 << (1 % 8))) != 0
                                                || (key_bits[272 / 8] & (1 << (272 % 8))) != 0
                                            {
                                                fds.push(fd);
                                            } else {
                                                close(fd);
                                            }
                                        } else {
                                            close(fd);
                                        }
                                    } else {
                                        close(fd);
                                    }
                                } else {
                                    close(fd);
                                }
                            }
                        }
                    }
                }
            }
            *f.borrow_mut() = Some(FdList(fds));
        }

        if let Some(fd_list) = f.borrow().as_ref() {
            if !fd_list.0.is_empty() {
                any_opened = true;
            }
            for &fd in &fd_list.0 {
                unsafe {
                    let mut key_bits = [0u8; 96];
                    let evioca: libc::c_ulong = 0x80604518;
                    if ioctl(fd, evioca as _, key_bits.as_mut_ptr()) >= 0 {
                        let has_code =
                            |c: u16| -> bool { (key_bits[(c / 8) as usize] & (1 << (c % 8))) != 0 };

                        match info.base_lower.as_str() {
                            "shift" => {
                                if has_code(42) || has_code(54) {
                                    is_down = true;
                                }
                            }
                            "ctrl" | "control" => {
                                if has_code(29) || has_code(97) {
                                    is_down = true;
                                }
                            }
                            "alt" | "menu" => {
                                if has_code(56) || has_code(100) {
                                    is_down = true;
                                }
                            }
                            _ => {
                                if has_code(info.code) {
                                    is_down = true;
                                }
                            }
                        }

                        if info.req_shift && (has_code(42) || has_code(54)) {
                            shift_down = true;
                        }
                        if info.req_ctrl && (has_code(29) || has_code(97)) {
                            ctrl_down = true;
                        }
                        if info.req_alt && (has_code(56) || has_code(100)) {
                            alt_down = true;
                        }
                    }
                }
            }
        }
    });

    if !any_opened {
        return Err("Permission denied.\nRun with sudo or add user to 'input' group.".to_string());
    }

    if info.req_shift && !shift_down {
        return Ok(false);
    }
    if info.req_ctrl && !ctrl_down {
        return Ok(false);
    }
    if info.req_alt && !alt_down {
        return Ok(false);
    }

    Ok(is_down)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn check_key_down(_key: &str) -> Result<bool, String> {
    Err("Key detection is not supported on this OS".to_string())
}

#[cfg(target_os = "linux")]
static UINPUT_FD: Mutex<Option<i32>> = Mutex::new(None);

#[cfg(target_os = "linux")]
fn get_or_create_uinput() -> Result<i32, String> {
    let mut guard = UINPUT_FD.lock().unwrap();
    if let Some(fd) = *guard {
        return Ok(fd);
    }

    unsafe {
        let fd = libc::open(
            b"/dev/uinput\0".as_ptr() as *const libc::c_char,
            libc::O_WRONLY | libc::O_NONBLOCK,
        );
        if fd < 0 {
            return Err("Failed to open /dev/uinput. Are you root?".to_string());
        }

        libc::ioctl(fd, 0x40045564, 1);
        libc::ioctl(fd, 0x40045564, 2);

        for i in 1..=276 {
            libc::ioctl(fd, 0x40045565, i);
        }

        libc::ioctl(fd, 0x40045566, 0);
        libc::ioctl(fd, 0x40045566, 1);
        libc::ioctl(fd, 0x40045566, 8);

        #[repr(C)]
        struct input_id {
            bustype: u16,
            vendor: u16,
            product: u16,
            version: u16,
        }
        #[repr(C)]
        struct uinput_user_dev {
            name: [u8; 80],
            id: input_id,
            ff_effects_max: u32,
            absmax: [i32; 64],
            absmin: [i32; 64],
            absfuzz: [i32; 64],
            absflat: [i32; 64],
        }

        let mut dev: uinput_user_dev = std::mem::zeroed();
        let name = b"nuui_virtual_keyboard\0";
        dev.name[..name.len()].copy_from_slice(name);
        dev.id.bustype = 3;
        dev.id.vendor = 0x1234;
        dev.id.product = 0x5678;
        dev.id.version = 1;

        libc::write(
            fd,
            &dev as *const _ as *const libc::c_void,
            std::mem::size_of::<uinput_user_dev>(),
        );

        if libc::ioctl(fd, 0x5501) < 0 {
            libc::close(fd);
            return Err("Failed to create uinput device".to_string());
        }

        std::thread::sleep(std::time::Duration::from_millis(50));
        *guard = Some(fd);
        Ok(fd)
    }
}

#[cfg(target_os = "linux")]
fn xdotool_mouse_btn(base_lower: &str) -> Option<&'static str> {
    match base_lower {
        "lmb" => Some("1"),
        "mmb" => Some("2"),
        "rmb" => Some("3"),
        "sb1" => Some("8"),
        "sb2" => Some("9"),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn xdotool_key_name(base_lower: &str) -> String {
    if let Some(num) = base_lower.strip_prefix('f') {
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            return format!("F{}", num);
        }
    }
    match base_lower {
        "ctrl" | "control" => "Control_L",
        "shift" => "Shift_L",
        "alt" | "menu" => "Alt_L",
        "lmeta" | "cmd" | "super" | "win" => "Super_L",
        "rmeta" => "Super_R",
        "enter" | "return" | "\n" => "Return",
        "esc" | "escape" => "Escape",
        "backspace" | "back" => "BackSpace",
        "tab" | "\t" => "Tab",
        "space" | " " => "space",
        "capslock" | "caps" => "Caps_Lock",
        "prtscr" | "printscreen" => "Print",
        "pause" => "Pause",
        "del" | "delete" | "ctrldelete" => "Delete",
        "ctrlbackspace" => "BackSpace",
        "ins" | "insert" => "Insert",
        "up" | "shiftup" | "ctrlup" | "ctrlshiftup" => "Up",
        "down" | "shiftdown" | "ctrldown" | "ctrlshiftdown" => "Down",
        "left" | "shiftleft" | "ctrlleft" | "ctrlshiftleft" => "Left",
        "right" | "shiftright" | "ctrlright" | "ctrlshiftright" => "Right",
        "home" => "Home",
        "end" => "End",
        "pgup" | "pageup" => "Page_Up",
        "pgdn" | "pagedown" => "Page_Down",
        "minus" | "-" => "minus",
        "equal" | "=" => "equal",
        "[" => "bracketleft",
        "]" => "bracketright",
        "\\" => "backslash",
        ";" => "semicolon",
        "'" => "apostrophe",
        "`" => "grave",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        other => other,
    }
    .to_string()
}

#[cfg(target_os = "linux")]
fn simulate_key(key: &str, down: bool) -> Result<(), String> {
    let info = parse_linux_key(key)?;
    if let Ok(fd) = get_or_create_uinput() {
        let mut evs: Vec<libc::input_event> = Vec::with_capacity(8);

        macro_rules! add_ev {
            ($code:expr, $val:expr) => {
                let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
                ev.type_ = 1;
                ev.code = $code;
                ev.value = $val;
                evs.push(ev);
            };
        }

        if down {
            if info.req_shift {
                add_ev!(42, 1);
            }
            if info.req_ctrl {
                add_ev!(29, 1);
            }
            if info.req_alt {
                add_ev!(56, 1);
            }
        }

        add_ev!(info.code, if down { 1 } else { 0 });

        if !down {
            if info.req_alt {
                add_ev!(56, 0);
            }
            if info.req_ctrl {
                add_ev!(29, 0);
            }
            if info.req_shift {
                add_ev!(42, 0);
            }
        }

        let mut syn: libc::input_event = unsafe { std::mem::zeroed() };
        syn.type_ = 0;
        syn.code = 0;
        syn.value = 0;
        evs.push(syn);

        unsafe {
            libc::write(
                fd,
                evs.as_ptr() as *const libc::c_void,
                evs.len() * std::mem::size_of::<libc::input_event>(),
            );
        }
        return Ok(());
    }

    if is_wayland_session() {
        Err("uinput failed. Run with sudo for keyboard simulation on Wayland.".into())
    } else {
        fix_x11_sudo_env();
        let mut mods = Vec::with_capacity(3);
        if info.req_shift {
            mods.push("Shift_L");
        }
        if info.req_ctrl {
            mods.push("Control_L");
        }
        if info.req_alt {
            mods.push("Alt_L");
        }

        if down {
            for m in &mods {
                let _ = std::process::Command::new("xdotool")
                    .args(["keydown", m])
                    .output();
            }
        }

        if let Some(btn) = xdotool_mouse_btn(&info.base_lower) {
            let m_act = if down { "mousedown" } else { "mouseup" };
            if std::process::Command::new("xdotool")
                .args([m_act, btn])
                .output()
                .is_err()
            {
                return Err(
                    "Failed to simulate mouse button. Run with sudo or install xdotool.".into(),
                );
            }
        } else {
            let kname = xdotool_key_name(&info.base_lower);
            let k_act = if down { "keydown" } else { "keyup" };
            if std::process::Command::new("xdotool")
                .args([k_act, &kname])
                .output()
                .is_err()
            {
                return Err("Failed to simulate key. Run with sudo or install xdotool.".into());
            }
        }

        if !down {
            for m in mods.iter().rev() {
                let _ = std::process::Command::new("xdotool")
                    .args(["keyup", m])
                    .output();
            }
        }
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn simulate_key(_key: &str, _down: bool) -> Result<(), String> {
    Err("Key simulation is not supported on this OS".to_string())
}

#[cfg(target_os = "linux")]
fn simulate_write(text: &str) -> Result<(), String> {
    if let Ok(fd) = get_or_create_uinput() {
        for c in text.chars() {
            let key_str = match c {
                '\n' => "enter".to_string(),
                '\t' => "tab".to_string(),
                _ => c.to_string(),
            };

            if let Ok(info) = parse_linux_key(&key_str) {
                let mut evs: Vec<libc::input_event> = Vec::with_capacity(8);

                macro_rules! add_ev {
                    ($code:expr, $val:expr) => {
                        let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
                        ev.type_ = 1;
                        ev.code = $code;
                        ev.value = $val;
                        evs.push(ev);
                    };
                }

                if info.req_shift {
                    add_ev!(42, 1);
                }
                if info.req_ctrl {
                    add_ev!(29, 1);
                }
                if info.req_alt {
                    add_ev!(56, 1);
                }

                add_ev!(info.code, 1);

                let mut syn: libc::input_event = unsafe { std::mem::zeroed() };
                syn.type_ = 0;
                syn.code = 0;
                syn.value = 0;
                evs.push(syn);

                unsafe {
                    libc::write(
                        fd,
                        evs.as_ptr() as *const libc::c_void,
                        evs.len() * std::mem::size_of::<libc::input_event>(),
                    );
                }

                std::thread::sleep(std::time::Duration::from_millis(2));

                evs.clear();
                add_ev!(info.code, 0);

                if info.req_alt {
                    add_ev!(56, 0);
                }
                if info.req_ctrl {
                    add_ev!(29, 0);
                }
                if info.req_shift {
                    add_ev!(42, 0);
                }

                evs.push(syn);

                unsafe {
                    libc::write(
                        fd,
                        evs.as_ptr() as *const libc::c_void,
                        evs.len() * std::mem::size_of::<libc::input_event>(),
                    );
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return Ok(());
    }

    if is_wayland_session() {
        if std::process::Command::new("ydotool")
            .args(["type", text])
            .output()
            .is_ok()
        {
            return Ok(());
        }
        Err("uinput failed. Run with sudo for write simulation on Wayland.".into())
    } else {
        fix_x11_sudo_env();
        if std::process::Command::new("xdotool")
            .args(["type", "--delay", "5", text])
            .output()
            .is_ok()
        {
            Ok(())
        } else {
            Err("Failed to simulate write. Run with sudo or install xdotool.".into())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn simulate_write(_text: &str) -> Result<(), String> {
    Err("Typing simulation is not supported on this OS".to_string())
}

fn variant_to_key_str(v: &Value) -> Result<String, String> {
    if let Value::EnumVariant(e, variant, inner) = v {
        if e == "Key" {
            match variant.as_str() {
                "Char" => {
                    if let Some(inner_val) = inner {
                        if let Value::String(ref s) = **inner_val {
                            if s.chars().count() == 1 {
                                return Ok(s.clone());
                            }
                            return Err(format!(
                                "Variant '{}' expects a single character string argument",
                                variant
                            ));
                        }
                    }
                    return Err(format!("Variant '{}' expects a string argument", variant));
                }
                "Shift" => {
                    if let Some(inner_val) = inner {
                        match &**inner_val {
                            Value::String(s) => {
                                if s.chars().count() == 1 {
                                    return Ok(s.to_uppercase());
                                }
                                return Err(format!(
                                    "Variant '{}' expects a single character string argument",
                                    variant
                                ));
                            }
                            Value::EnumVariant(sub_e, _, _) if sub_e == "Key" => {
                                let sub = variant_to_key_str(inner_val)?;
                                return Ok(format!("shift+{}", sub));
                            }
                            _ => {
                                return Err(format!(
                                    "Variant '{}' expects a single character string or Key argument",
                                    variant
                                ));
                            }
                        }
                    }
                    return Ok("shift".to_string());
                }
                "Ctrl" | "Alt" => {
                    let prefix = if variant == "Ctrl" { "ctrl+" } else { "alt+" };
                    if let Some(inner_val) = inner {
                        match &**inner_val {
                            Value::String(s) => {
                                if s.chars().count() == 1 {
                                    return Ok(format!("{}{}", prefix, s));
                                }
                                return Err(format!(
                                    "Variant '{}' expects a single character string argument",
                                    variant
                                ));
                            }
                            Value::EnumVariant(sub_e, _, _) if sub_e == "Key" => {
                                let sub = variant_to_key_str(inner_val)?;
                                return Ok(format!("{}{}", prefix, sub));
                            }
                            _ => {
                                return Err(format!(
                                    "Variant '{}' expects a single character string or Key argument",
                                    variant
                                ));
                            }
                        }
                    }
                    return Ok(variant.to_lowercase());
                }
                "Space" | "CapsLock" | "PgUp" | "PgDn" | "Home" | "End" | "PrtScr" | "Insert"
                | "LMeta" | "RMeta" | "LMB" | "RMB" | "MMB" | "SB1" | "SB2" => {
                    if inner.is_some() {
                        return Err(format!("Variant '{}' does not take arguments", variant));
                    }
                    return Ok(variant.to_lowercase());
                }
                "F" => {
                    if let Some(inner_val) = inner {
                        if let Value::Number(ref n) = **inner_val {
                            if n.is_finite() && n.fract() == 0.0 && *n >= 1.0 && *n <= 24.0 {
                                return Ok(format!("f{}", *n as u32));
                            }
                            return Err(
                                "Variant 'F' expects an integer between 1 and 24".to_string()
                            );
                        }
                    }
                    return Err(format!("Variant '{}' expects a number argument", variant));
                }
                _ => {
                    if inner.is_some() {
                        return Err(format!("Variant '{}' does not take arguments", variant));
                    }
                    return Ok(variant.to_lowercase());
                }
            }
        }
    }
    Err("Expected a Key".to_string())
}

static MOUSE_DX: AtomicI32 = AtomicI32::new(0);
static MOUSE_DY: AtomicI32 = AtomicI32::new(0);
static MOUSE_TRACKER_FAILED: AtomicBool = AtomicBool::new(false);
static INIT_MOUSE: std::sync::Once = std::sync::Once::new();

#[cfg(windows)]
fn start_mouse_tracker() {
    use std::thread;
    use windows_sys::Win32::UI::Input::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<bool>(1);

    thread::spawn(move || unsafe {
        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );

        if hwnd.is_null() {
            MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
            let _ = ready_tx.send(false);
            return;
        }

        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x02,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };

        if RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
            MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
            let _ = ready_tx.send(false);
            return;
        }

        let _ = ready_tx.send(true);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_INPUT {
                let mut dw_size = 0;
                GetRawInputData(
                    msg.lParam as isize as HRAWINPUT,
                    RID_INPUT,
                    std::ptr::null_mut(),
                    &mut dw_size,
                    std::mem::size_of::<RAWINPUTHEADER>() as u32,
                );

                if dw_size > 0 {
                    let mut raw_data: Vec<u8> = vec![0; dw_size as usize];
                    if GetRawInputData(
                        msg.lParam as isize as HRAWINPUT,
                        RID_INPUT,
                        raw_data.as_mut_ptr() as *mut _,
                        &mut dw_size,
                        std::mem::size_of::<RAWINPUTHEADER>() as u32,
                    ) == dw_size
                    {
                        let raw = &*(raw_data.as_ptr() as *const RAWINPUT);
                        if raw.header.dwType == RIM_TYPEMOUSE {
                            if (raw.data.mouse.usFlags & MOUSE_MOVE_ABSOLUTE as u16) == 0 {
                                MOUSE_DX.fetch_add(raw.data.mouse.lLastX, Ordering::Relaxed);
                                MOUSE_DY.fetch_add(raw.data.mouse.lLastY, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });

    if ready_rx.recv().unwrap_or(false) == false {
        MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
    }
}

#[cfg(target_os = "linux")]
fn start_mouse_tracker() {
    use std::fs::File;
    use std::io::Read;
    use std::thread;

    let mice_file = File::open("/dev/input/mice").ok();
    let initial_pos = if mice_file.is_none() {
        get_mouse_pos().ok()
    } else {
        None
    };

    if mice_file.is_none() && initial_pos.is_none() {
        MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
        return;
    }

    thread::spawn(move || {
        if let Some(mut file) = mice_file {
            let mut buf = [0u8; 3];
            loop {
                if file.read_exact(&mut buf).is_ok() {
                    let x_sign = (buf[0] & 0x10) != 0;
                    let y_sign = (buf[0] & 0x20) != 0;

                    let mut dx = buf[1] as i32;
                    if x_sign && dx != 0 {
                        dx -= 256;
                    } else if x_sign && dx == 0 {
                        dx = -256;
                    }

                    let mut dy = buf[2] as i32;
                    if y_sign && dy != 0 {
                        dy -= 256;
                    } else if y_sign && dy == 0 {
                        dy = -256;
                    }

                    dy = -dy;

                    MOUSE_DX.fetch_add(dx, Ordering::Relaxed);
                    MOUSE_DY.fetch_add(dy, Ordering::Relaxed);
                } else {
                    break;
                }
            }
        }

        let mut last_pos = match initial_pos.or_else(|| get_mouse_pos().ok()) {
            Some(pos) => pos,
            None => {
                MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
                return;
            }
        };

        loop {
            thread::sleep(std::time::Duration::from_millis(5));
            if let Ok(pos) = get_mouse_pos() {
                let dx = pos.0 - last_pos.0;
                let dy = pos.1 - last_pos.1;
                if dx != 0 {
                    MOUSE_DX.fetch_add(dx, Ordering::Relaxed);
                }
                if dy != 0 {
                    MOUSE_DY.fetch_add(dy, Ordering::Relaxed);
                }
                last_pos = pos;
            }
        }
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
fn start_mouse_tracker() {
    MOUSE_TRACKER_FAILED.store(true, Ordering::Relaxed);
}

#[cfg(windows)]
fn get_mouse_pos() -> Result<(i32, i32), String> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt: POINT = std::mem::zeroed();
        if GetCursorPos(&mut pt) != 0 {
            Ok((pt.x, pt.y))
        } else {
            Err("Failed to get cursor position".to_string())
        }
    }
}

#[cfg(target_os = "linux")]
fn get_mouse_pos() -> Result<(i32, i32), String> {
    if is_wayland_session() {
        if let Ok(output) = build_clipboard_cmd("hyprctl", &["cursorpos"]).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<&str> = stdout.trim().split(',').collect();
            if parts.len() == 2 {
                if let (Ok(x), Ok(y)) = (parts[0].trim().parse(), parts[1].trim().parse()) {
                    return Ok((x, y));
                }
            }
        }
        return Err("Mouse position on Wayland requires Hyprland (hyprctl).".to_string());
    }

    use libc::{RTLD_LAZY, c_void, dlclose, dlopen, dlsym};
    unsafe {
        fix_x11_sudo_env();
        let libx11 = dlopen(b"libX11.so.6\0".as_ptr() as *const i8, RTLD_LAZY);
        if !libx11.is_null() {
            let xopen_sym = dlsym(libx11, b"XOpenDisplay\0".as_ptr() as *const i8);
            let xquery_sym = dlsym(libx11, b"XQueryPointer\0".as_ptr() as *const i8);
            let xclose_sym = dlsym(libx11, b"XCloseDisplay\0".as_ptr() as *const i8);
            let xroot_sym = dlsym(libx11, b"XDefaultRootWindow\0".as_ptr() as *const i8);

            if !xopen_sym.is_null()
                && !xquery_sym.is_null()
                && !xclose_sym.is_null()
                && !xroot_sym.is_null()
            {
                let xopendisplay: extern "C" fn(*const i8) -> *mut c_void =
                    std::mem::transmute(xopen_sym);
                let xquerypointer: extern "C" fn(
                    *mut c_void,
                    libc::c_ulong,
                    *mut libc::c_ulong,
                    *mut libc::c_ulong,
                    *mut i32,
                    *mut i32,
                    *mut i32,
                    *mut i32,
                    *mut u32,
                ) -> i32 = std::mem::transmute(xquery_sym);
                let xclosedisplay: extern "C" fn(*mut c_void) -> i32 =
                    std::mem::transmute(xclose_sym);
                let xdefaultrootwindow: extern "C" fn(*mut c_void) -> libc::c_ulong =
                    std::mem::transmute(xroot_sym);

                let display = xopendisplay(std::ptr::null());
                if !display.is_null() {
                    let root = xdefaultrootwindow(display);
                    let mut root_return = 0;
                    let mut child_return = 0;
                    let mut root_x = 0;
                    let mut root_y = 0;
                    let mut win_x = 0;
                    let mut win_y = 0;
                    let mut mask = 0;

                    xquerypointer(
                        display,
                        root,
                        &mut root_return,
                        &mut child_return,
                        &mut root_x,
                        &mut root_y,
                        &mut win_x,
                        &mut win_y,
                        &mut mask,
                    );
                    xclosedisplay(display);
                    dlclose(libx11);
                    return Ok((root_x, root_y));
                }
            }
            dlclose(libx11);
        }
    }

    fix_x11_sudo_env();
    let output = std::process::Command::new("xdotool")
        .arg("getmouselocation")
        .output()
        .map_err(|e| format!("Failed to run xdotool (is it installed?): {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut x = 0;
    let mut y = 0;
    for part in stdout.split_whitespace() {
        if let Some(stripped) = part.strip_prefix("x:") {
            x = stripped.parse().unwrap_or(0);
        } else if let Some(stripped) = part.strip_prefix("y:") {
            y = stripped.parse().unwrap_or(0);
        }
    }
    Ok((x, y))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn get_mouse_pos() -> Result<(i32, i32), String> {
    Err("Mouse position is not supported on this OS".to_string())
}

#[cfg(windows)]
fn get_screen_size() -> Result<(i32, i32), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w > 0 && h > 0 {
            Ok((w, h))
        } else {
            Err("Failed to get screen size".to_string())
        }
    }
}

#[cfg(windows)]
fn get_virtual_screen_bounds() -> Result<(i32, i32, i32, i32), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 {
            return Ok((vx, vy, vw, vh));
        }
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w > 0 && h > 0 {
            Ok((0, 0, w, h))
        } else {
            Err("Failed to get screen size".to_string())
        }
    }
}

#[cfg(target_os = "linux")]
fn get_screen_size() -> Result<(i32, i32), String> {
    if !is_wayland_session() {
        fix_x11_sudo_env();
        unsafe {
            let libx11 = libc::dlopen(b"libX11.so.6\0".as_ptr() as *const i8, libc::RTLD_LAZY);
            if !libx11.is_null() {
                let xopen_sym = libc::dlsym(libx11, b"XOpenDisplay\0".as_ptr() as *const i8);
                let xscreen_sym = libc::dlsym(libx11, b"XDefaultScreen\0".as_ptr() as *const i8);
                let xwidth_sym = libc::dlsym(libx11, b"XDisplayWidth\0".as_ptr() as *const i8);
                let xheight_sym = libc::dlsym(libx11, b"XDisplayHeight\0".as_ptr() as *const i8);
                let xclose_sym = libc::dlsym(libx11, b"XCloseDisplay\0".as_ptr() as *const i8);
                if !xopen_sym.is_null()
                    && !xscreen_sym.is_null()
                    && !xwidth_sym.is_null()
                    && !xheight_sym.is_null()
                    && !xclose_sym.is_null()
                {
                    let xopendisplay: extern "C" fn(*const i8) -> *mut libc::c_void =
                        std::mem::transmute(xopen_sym);
                    let xdefaultscreen: extern "C" fn(*mut libc::c_void) -> i32 =
                        std::mem::transmute(xscreen_sym);
                    let xdisplaywidth: extern "C" fn(*mut libc::c_void, i32) -> i32 =
                        std::mem::transmute(xwidth_sym);
                    let xdisplayheight: extern "C" fn(*mut libc::c_void, i32) -> i32 =
                        std::mem::transmute(xheight_sym);
                    let xclosedisplay: extern "C" fn(*mut libc::c_void) -> i32 =
                        std::mem::transmute(xclose_sym);
                    let display = xopendisplay(std::ptr::null());
                    if !display.is_null() {
                        let screen = xdefaultscreen(display);
                        let w = xdisplaywidth(display, screen);
                        let h = xdisplayheight(display, screen);
                        xclosedisplay(display);
                        libc::dlclose(libx11);
                        if w > 0 && h > 0 {
                            return Ok((w, h));
                        }
                    }
                }
                libc::dlclose(libx11);
            }
        }

        if let Ok(output) = std::process::Command::new("xdotool")
            .arg("getdisplaygeometry")
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let parts: Vec<&str> = stdout.trim().split_whitespace().collect();
                if parts.len() >= 2 {
                    if let (Ok(w), Ok(h)) = (parts[0].parse(), parts[1].parse()) {
                        return Ok((w, h));
                    }
                }
            }
        }

        if let Ok(output) = std::process::Command::new("xrandr").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    if line.contains('*') {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if let Some(res) = parts.first() {
                            let dims: Vec<&str> = res.split('x').collect();
                            if dims.len() == 2 {
                                if let (Ok(w), Ok(h)) = (dims[0].parse(), dims[1].parse()) {
                                    return Ok((w, h));
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if let Ok(output) = build_clipboard_cmd("hyprctl", &["monitors"]).output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let trimmed = line.trim();
                if let Some(x_idx) = trimmed.find('x') {
                    if let Some(at_idx) = trimmed.find('@') {
                        if x_idx < at_idx {
                            let w_str = &trimmed[..x_idx];
                            let h_str = &trimmed[x_idx + 1..at_idx];
                            if let (Ok(w), Ok(h)) = (w_str.parse(), h_str.parse()) {
                                return Ok((w, h));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.filter_map(Result::ok) {
            let status_path = entry.path().join("status");
            if let Ok(status) = std::fs::read_to_string(status_path) {
                if status.trim() == "connected" {
                    let modes_path = entry.path().join("modes");
                    if let Ok(modes) = std::fs::read_to_string(modes_path) {
                        if let Some(first_line) = modes.lines().next() {
                            let dims: Vec<&str> = first_line.split('x').collect();
                            if dims.len() == 2 {
                                let w_str = dims[0];
                                let h_str = dims[1]
                                    .chars()
                                    .take_while(|c| c.is_ascii_digit())
                                    .collect::<String>();
                                if let (Ok(w), Ok(h)) = (w_str.parse::<i32>(), h_str.parse::<i32>())
                                {
                                    return Ok((w, h));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Err("Failed to get screen size. Is xdotool or xrandr installed?".to_string())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn get_screen_size() -> Result<(i32, i32), String> {
    Err("Screen size is not supported on this OS".to_string())
}

#[cfg(windows)]
fn get_focused_window() -> Result<String, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return Ok(String::new());
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return Ok(String::new());
        }

        let h_process = OpenProcess(0x1000, 0, pid);
        if h_process.is_null() {
            return Ok(String::new());
        }

        let mut buf = [0u16; MAX_PATH as usize];
        let mut size = MAX_PATH;
        let res = QueryFullProcessImageNameW(h_process, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(h_process);

        if res != 0 {
            let full_path = String::from_utf16_lossy(&buf[..size as usize]);
            let file_name = std::path::Path::new(&full_path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            return Ok(file_name);
        }
        Ok(String::new())
    }
}

#[cfg(target_os = "linux")]
fn get_focused_window() -> Result<String, String> {
    if is_wayland_session() {
        if let Ok(output) = build_clipboard_cmd("hyprctl", &["activewindow"]).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("class:") || trimmed.starts_with("initialClass:") {
                    if let Some((_, val)) = trimmed.split_once(':') {
                        return Ok(val.trim().to_string());
                    }
                }
            }
        }
        return Ok(String::new());
    }

    fix_x11_sudo_env();
    if let Ok(output) = std::process::Command::new("xdotool")
        .args(["getwindowfocus", "getwindowpid"])
        .output()
    {
        if output.status.success() {
            let pid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(pid) = pid_str.parse::<u32>() {
                if let Ok(comm) = std::fs::read_to_string(format!("/proc/{}/comm", pid)) {
                    return Ok(comm.trim().to_string());
                }
            }
        }
    }

    if let Ok(output) = std::process::Command::new("xdotool")
        .args(["getwindowfocus", "getwindowname"])
        .output()
    {
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
    }

    Ok(String::new())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn get_focused_window() -> Result<String, String> {
    Err("Focused window detection is not supported on this OS".to_string())
}

#[cfg(windows)]
mod win_gdi {
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetDC(hWnd: isize) -> isize;
        pub fn ReleaseDC(hWnd: isize, hDC: isize) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn GetPixel(hDC: isize, x: i32, y: i32) -> u32;
        pub fn CreateCompatibleDC(hdc: isize) -> isize;
        pub fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
        pub fn SelectObject(hdc: isize, h: isize) -> isize;
        pub fn DeleteObject(ho: isize) -> i32;
        pub fn DeleteDC(hdc: isize) -> i32;
        pub fn BitBlt(
            hdc: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdcSrc: isize,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> i32;
        pub fn GetDIBits(
            hdc: isize,
            hbm: isize,
            start: u32,
            cLines: u32,
            lpvBits: *mut u32,
            lpbmi: *mut BITMAPINFO,
            colorUse: u32,
        ) -> i32;
    }

    #[allow(non_snake_case)]
    #[repr(C)]
    pub struct BITMAPINFOHEADER {
        pub biSize: u32,
        pub biWidth: i32,
        pub biHeight: i32,
        pub biPlanes: u16,
        pub biBitCount: u16,
        pub biCompression: u32,
        pub biSizeImage: u32,
        pub biXPelsPerMeter: i32,
        pub biYPelsPerMeter: i32,
        pub biClrUsed: u32,
        pub biClrImportant: u32,
    }

    #[allow(non_snake_case)]
    #[repr(C)]
    pub struct BITMAPINFO {
        pub bmiHeader: BITMAPINFOHEADER,
        pub bmiColors: [u32; 1],
    }

    pub struct ScreenCaptureCtx {
        pub hdc_screen: isize,
        pub hdc_mem: isize,
        pub hbm: isize,
        pub bm_w: i32,
        pub bm_h: i32,
        pub pixels: Vec<u32>,
    }

    impl ScreenCaptureCtx {
        pub fn capture(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<&[u32], String> {
            unsafe {
                if self.hbm == 0 || self.bm_w != w || self.bm_h != h {
                    if self.hbm != 0 {
                        DeleteObject(self.hbm);
                        self.hbm = 0;
                        self.bm_w = 0;
                        self.bm_h = 0;
                    }
                    self.hbm = CreateCompatibleBitmap(self.hdc_screen, w, h);
                    if self.hbm == 0 {
                        return Err("Failed to create compatible bitmap".into());
                    }
                    self.bm_w = w;
                    self.bm_h = h;
                }

                let old_obj = SelectObject(self.hdc_mem, self.hbm);
                BitBlt(self.hdc_mem, 0, 0, w, h, self.hdc_screen, x, y, 0x00CC0020);
                SelectObject(self.hdc_mem, old_obj);

                let needed = (w as usize).saturating_mul(h as usize);
                self.pixels.resize(needed, 0);

                let mut bmi: BITMAPINFO = std::mem::zeroed();
                bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w;
                bmi.bmiHeader.biHeight = -h;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = 0;

                let res = GetDIBits(
                    self.hdc_mem,
                    self.hbm,
                    0,
                    h as u32,
                    self.pixels.as_mut_ptr(),
                    &mut bmi,
                    0,
                );

                if res == 0 {
                    return Err("Failed to get DIBits".into());
                }
                Ok(&self.pixels[..needed])
            }
        }
    }

    impl Drop for ScreenCaptureCtx {
        fn drop(&mut self) {
            unsafe {
                if self.hbm != 0 {
                    DeleteObject(self.hbm);
                }
                if self.hdc_mem != 0 {
                    DeleteDC(self.hdc_mem);
                }
                if self.hdc_screen != 0 {
                    ReleaseDC(0, self.hdc_screen);
                }
            }
        }
    }

    pub fn with_capture<F, R>(f: F) -> Result<R, String>
    where
        F: FnOnce(&mut ScreenCaptureCtx) -> Result<R, String>,
    {
        thread_local! {
            static CTX: std::cell::RefCell<Option<ScreenCaptureCtx>> = const { std::cell::RefCell::new(None) };
        }
        CTX.with(|cell| {
            let mut opt = cell.borrow_mut();
            if opt.is_none() {
                unsafe {
                    let hdc_screen = GetDC(0);
                    if hdc_screen == 0 {
                        return Err("Failed to get screen DC".into());
                    }
                    let hdc_mem = CreateCompatibleDC(hdc_screen);
                    if hdc_mem == 0 {
                        ReleaseDC(0, hdc_screen);
                        return Err("Failed to create compatible DC".into());
                    }
                    *opt = Some(ScreenCaptureCtx {
                        hdc_screen,
                        hdc_mem,
                        hbm: 0,
                        bm_w: 0,
                        bm_h: 0,
                        pixels: Vec::new(),
                    });
                }
            }
            f(opt.as_mut().unwrap())
        })
    }
}

#[cfg(windows)]
fn get_screen_pixel(x: i32, y: i32) -> Result<(u8, u8, u8), String> {
    win_gdi::with_capture(|ctx| {
        let color = unsafe { win_gdi::GetPixel(ctx.hdc_screen, x, y) };
        if color == 0xFFFFFFFF {
            return Err("Coordinates out of bounds".into());
        }
        let r = (color & 0xFF) as u8;
        let g = ((color >> 8) & 0xFF) as u8;
        let b = ((color >> 16) & 0xFF) as u8;
        Ok((r, g, b))
    })
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct XImageFuncs {
    create_image: *const libc::c_void,
    destroy_image: extern "C" fn(*mut XImage) -> i32,
    get_pixel: extern "C" fn(*mut XImage, i32, i32) -> libc::c_ulong,
    put_pixel: *const libc::c_void,
    sub_image: *const libc::c_void,
    add_pixel: *const libc::c_void,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct XImage {
    pub width: i32,
    pub height: i32,
    pub xoffset: i32,
    pub format: i32,
    pub data: *mut u8,
    pub byte_order: i32,
    pub bitmap_unit: i32,
    pub bitmap_bit_order: i32,
    pub bitmap_pad: i32,
    pub depth: i32,
    pub bytes_per_line: i32,
    pub bits_per_pixel: i32,
    pub red_mask: libc::c_ulong,
    pub green_mask: libc::c_ulong,
    pub blue_mask: libc::c_ulong,
    pub obdata: *mut libc::c_void,
    pub f: XImageFuncs,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct XWindowAttributes {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    border_width: i32,
    depth: i32,
    visual: *mut libc::c_void,
    root: libc::c_ulong,
    class: i32,
    bit_gravity: i32,
    win_gravity: i32,
    backing_store: i32,
    backing_planes: libc::c_ulong,
    backing_pixel: libc::c_ulong,
    save_under: i32,
    colormap: libc::c_ulong,
    map_installed: i32,
    map_state: i32,
    all_event_masks: libc::c_long,
    your_event_mask: libc::c_long,
    do_not_propagate_mask: libc::c_long,
    override_redirect: i32,
    screen: *mut libc::c_void,
}

#[cfg(target_os = "linux")]
struct X11PixelContext {
    lib: *mut libc::c_void,
    display: *mut libc::c_void,
    root: libc::c_ulong,
    xgetimage: extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        i32,
        i32,
        u32,
        u32,
        libc::c_ulong,
        i32,
    ) -> *mut XImage,
    xgetwindowattributes:
        extern "C" fn(*mut libc::c_void, libc::c_ulong, *mut XWindowAttributes) -> i32,
}

#[cfg(target_os = "linux")]
impl Drop for X11PixelContext {
    fn drop(&mut self) {
        unsafe {
            let xclose_sym = libc::dlsym(self.lib, b"XCloseDisplay\0".as_ptr() as *const i8);
            if !xclose_sym.is_null() {
                let xclosedisplay: extern "C" fn(*mut libc::c_void) -> i32 =
                    std::mem::transmute(xclose_sym);
                xclosedisplay(self.display);
            }
            libc::dlclose(self.lib);
        }
    }
}

#[cfg(target_os = "linux")]
fn with_x11_ctx<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce(&X11PixelContext) -> Result<R, String>,
{
    fix_x11_sudo_env();
    use libc::{RTLD_LAZY, dlclose, dlopen, dlsym};

    thread_local! {
        static X11_CTX: std::cell::RefCell<Option<Result<X11PixelContext, String>>> =
            const { std::cell::RefCell::new(None) };
    }

    X11_CTX.with(|ctx_cell| {
        let mut ctx_opt = ctx_cell.borrow_mut();
        if ctx_opt.is_none() {
            unsafe {
                let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const i8, RTLD_LAZY);
                if lib.is_null() {
                    let err = "Failed to load libX11.so.6".to_string();
                    *ctx_opt = Some(Err(err.clone()));
                    return Err(err);
                }
                let xopen = dlsym(lib, b"XOpenDisplay\0".as_ptr() as *const i8);
                let xgetimage = dlsym(lib, b"XGetImage\0".as_ptr() as *const i8);
                let xroot = dlsym(lib, b"XDefaultRootWindow\0".as_ptr() as *const i8);
                let xgetattr = dlsym(lib, b"XGetWindowAttributes\0".as_ptr() as *const i8);

                if xopen.is_null() || xgetimage.is_null() || xroot.is_null() || xgetattr.is_null() {
                    dlclose(lib);
                    let err = "Failed to load X11 symbols".to_string();
                    *ctx_opt = Some(Err(err.clone()));
                    return Err(err);
                }

                let xopendisplay: extern "C" fn(*const i8) -> *mut libc::c_void =
                    std::mem::transmute(xopen);
                let xdefaultrootwindow: extern "C" fn(*mut libc::c_void) -> libc::c_ulong =
                    std::mem::transmute(xroot);

                let display = xopendisplay(std::ptr::null());
                if display.is_null() {
                    dlclose(lib);
                    let err = "Failed to open X display".to_string();
                    *ctx_opt = Some(Err(err.clone()));
                    return Err(err);
                }

                let root = xdefaultrootwindow(display);
                let xgetimage_fn: extern "C" fn(
                    *mut libc::c_void,
                    libc::c_ulong,
                    i32,
                    i32,
                    u32,
                    u32,
                    libc::c_ulong,
                    i32,
                ) -> *mut XImage = std::mem::transmute(xgetimage);

                let xgetwindowattributes_fn: extern "C" fn(
                    *mut libc::c_void,
                    libc::c_ulong,
                    *mut XWindowAttributes,
                ) -> i32 = std::mem::transmute(xgetattr);

                *ctx_opt = Some(Ok(X11PixelContext {
                    lib,
                    display,
                    root,
                    xgetimage: xgetimage_fn,
                    xgetwindowattributes: xgetwindowattributes_fn,
                }));
            }
        }

        match ctx_opt.as_ref().unwrap() {
            Ok(x11) => f(x11),
            Err(e) => Err(e.clone()),
        }
    })
}

#[cfg(target_os = "linux")]
fn parse_ppm_p6(data: &[u8]) -> Result<(usize, usize, &[u8]), String> {
    let mut i = 0;
    let skip_ws_and_comments = |data: &[u8], idx: &mut usize| {
        while *idx < data.len() {
            if data[*idx] == b'#' {
                while *idx < data.len() && data[*idx] != b'\n' {
                    *idx += 1;
                }
            } else if data[*idx].is_ascii_whitespace() {
                *idx += 1;
            } else {
                break;
            }
        }
    };
    let read_token = |data: &[u8], idx: &mut usize| -> Option<String> {
        skip_ws_and_comments(data, idx);
        let start = *idx;
        while *idx < data.len() && !data[*idx].is_ascii_whitespace() && data[*idx] != b'#' {
            *idx += 1;
        }
        if *idx > start {
            Some(String::from_utf8_lossy(&data[start..*idx]).into_owned())
        } else {
            None
        }
    };

    if read_token(data, &mut i).as_deref() != Some("P6") {
        return Err("Invalid PPM header from grim".to_string());
    }
    let w: usize = read_token(data, &mut i)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "Invalid PPM width from grim".to_string())?;
    let h: usize = read_token(data, &mut i)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "Invalid PPM height from grim".to_string())?;
    let maxval: usize = read_token(data, &mut i)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "Invalid PPM maxval from grim".to_string())?;
    if maxval != 255 {
        return Err("Unsupported PPM bit depth from grim".to_string());
    }
    if i >= data.len() || !data[i].is_ascii_whitespace() {
        return Err("Malformed PPM pixel offset".to_string());
    }
    i += 1;
    let needed = w.saturating_mul(h).saturating_mul(3);
    if data.len() < i + needed {
        return Err("Truncated PPM data from grim".to_string());
    }
    Ok((w, h, &data[i..i + needed]))
}

#[cfg(target_os = "linux")]
fn capture_wayland_grim_ppm(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<Option<(usize, usize, Vec<u8>)>, String> {
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    let geom = format!("{},{} {}x{}", x, y, w, h);
    let output = build_clipboard_cmd("grim", &["-g", &geom, "-s", "1", "-t", "ppm", "-"])
        .output()
        .map_err(|e| {
            format!(
                "Wayland screen capture requires 'grim' (supported on wlroots compositors): {}",
                e
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let lower = stderr.to_lowercase();
        if lower.contains("intersect") || lower.contains("outside") {
            return Ok(None);
        }
        return Err(format!("grim failed: {}", stderr.trim()));
    }

    let (pw, ph, rgb_slice) = parse_ppm_p6(&output.stdout)?;
    Ok(Some((pw, ph, rgb_slice.to_vec())))
}

#[cfg(target_os = "linux")]
fn get_screen_pixel(x: i32, y: i32) -> Result<(u8, u8, u8), String> {
    if is_wayland_session() {
        match capture_wayland_grim_ppm(x, y, 1, 1)? {
            Some((_, _, rgb)) if rgb.len() >= 3 => return Ok((rgb[0], rgb[1], rgb[2])),
            _ => return Err("Coordinates out of bounds".into()),
        }
    }

    with_x11_ctx(|x11| unsafe {
        let mut attr: XWindowAttributes = std::mem::zeroed();
        if (x11.xgetwindowattributes)(x11.display, x11.root, &mut attr) == 0 {
            return Err("Failed to get root window attributes".into());
        }
        if x < 0 || y < 0 || x >= attr.width || y >= attr.height {
            return Err("Coordinates out of bounds".into());
        }

        let image = (x11.xgetimage)(x11.display, x11.root, x, y, 1, 1, !0, 2);
        if image.is_null() {
            return Err("Coordinates out of bounds or invalid drawable".into());
        }

        let pixel = ((*image).f.get_pixel)(image, 0, 0);

        let rm = (*image).red_mask;
        let gm = (*image).green_mask;
        let bm = (*image).blue_mask;

        let r_shift = rm.trailing_zeros();
        let r_max = rm >> r_shift;
        let r = if r_max > 0 {
            (((pixel & rm) >> r_shift) * 255 / r_max) as u8
        } else {
            0
        };

        let g_shift = gm.trailing_zeros();
        let g_max = gm >> g_shift;
        let g = if g_max > 0 {
            (((pixel & gm) >> g_shift) * 255 / g_max) as u8
        } else {
            0
        };

        let b_shift = bm.trailing_zeros();
        let b_max = bm >> b_shift;
        let b = if b_max > 0 {
            (((pixel & bm) >> b_shift) * 255 / b_max) as u8
        } else {
            0
        };

        ((*image).f.destroy_image)(image);

        Ok((r, g, b))
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn get_screen_pixel(_x: i32, _y: i32) -> Result<(u8, u8, u8), String> {
    Err("getpixel is not supported on this OS".to_string())
}

type ImgCache = Arc<Mutex<Vec<(String, Arc<CachedImage>)>>>;

#[cfg(windows)]
fn search_screen_image(
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    cached: &CachedImage,
    tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    let img_w = cached.rgba.width() as i32;
    let img_h = cached.rgba.height() as i32;
    let ordered_t_pixels = cached.ordered_template_pixels();
    if ordered_t_pixels.is_empty() || img_w <= 0 || img_h <= 0 {
        return Ok(None);
    }

    let (vx, vy, vw, vh) = get_virtual_screen_bounds()?;
    let sx = rx.max(vx);
    let sy = ry.max(vy);
    let ex = (rx + rw).min(vx + vw);
    let ey = (ry + rh).min(vy + vh);
    let sw = ex - sx;
    let sh = ey - sy;

    if sw < img_w || sh < img_h || sw <= 0 || sh <= 0 {
        return Ok(None);
    }

    win_gdi::with_capture(|ctx| {
        let pixels = ctx.capture(sx, sy, sw, sh)?;
        let mut ordered_t_offsets = Vec::with_capacity(ordered_t_pixels.len());
        for tp in ordered_t_pixels {
            ordered_t_offsets.push((tp.1 * sw + tp.0, tp.2, tp.3, tp.4));
        }

        let tp0 = ordered_t_offsets[0];
        for row in 0..=(sh - img_h) {
            let row_offset = row * sw;
            for col in 0..=(sw - img_w) {
                let s_idx0 = (row_offset + col + tp0.0) as usize;
                let p0 = pixels[s_idx0];
                let sb0 = (p0 & 0xFF) as u8;
                let sg0 = ((p0 >> 8) & 0xFF) as u8;
                let sr0 = ((p0 >> 16) & 0xFF) as u8;

                if sr0.abs_diff(tp0.1) > tol
                    || sg0.abs_diff(tp0.2) > tol
                    || sb0.abs_diff(tp0.3) > tol
                {
                    continue;
                }

                let mut matches = true;
                for tp in ordered_t_offsets.iter().skip(1) {
                    let s_idx = (row_offset + col + tp.0) as usize;
                    let p = pixels[s_idx];
                    let sb = (p & 0xFF) as u8;
                    let sg = ((p >> 8) & 0xFF) as u8;
                    let sr = ((p >> 16) & 0xFF) as u8;

                    if sr.abs_diff(tp.1) > tol || sg.abs_diff(tp.2) > tol || sb.abs_diff(tp.3) > tol
                    {
                        matches = false;
                        break;
                    }
                }
                if matches {
                    return Ok(Some((sx + col, sy + row)));
                }
            }
        }
        Ok(None)
    })
}

#[cfg(target_os = "linux")]
fn search_screen_image(
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    cached: &CachedImage,
    tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    let img_w = cached.rgba.width() as i32;
    let img_h = cached.rgba.height() as i32;
    let ordered_t_pixels = cached.ordered_template_pixels();
    if ordered_t_pixels.is_empty() || img_w <= 0 || img_h <= 0 || rw < img_w || rh < img_h {
        return Ok(None);
    }

    if is_wayland_session() {
        let Some((sw_u, sh_u, rgb)) = capture_wayland_grim_ppm(rx, ry, rw, rh)? else {
            return Ok(None);
        };
        let sw = sw_u as i32;
        let sh = sh_u as i32;
        if sw < img_w || sh < img_h {
            return Ok(None);
        }

        let mut ordered_t_offsets = Vec::with_capacity(ordered_t_pixels.len());
        for tp in ordered_t_pixels {
            ordered_t_offsets.push((((tp.1 * sw + tp.0) * 3) as usize, tp.2, tp.3, tp.4));
        }

        let tp0 = ordered_t_offsets[0];
        for row in 0..=(sh - img_h) {
            let row_byte = (row * sw * 3) as usize;
            for col in 0..=(sw - img_w) {
                let base_idx = row_byte + (col as usize) * 3;
                let idx0 = base_idx + tp0.0;
                if rgb[idx0].abs_diff(tp0.1) > tol
                    || rgb[idx0 + 1].abs_diff(tp0.2) > tol
                    || rgb[idx0 + 2].abs_diff(tp0.3) > tol
                {
                    continue;
                }

                let mut matches = true;
                for tp in ordered_t_offsets.iter().skip(1) {
                    let idx = base_idx + tp.0;
                    if rgb[idx].abs_diff(tp.1) > tol
                        || rgb[idx + 1].abs_diff(tp.2) > tol
                        || rgb[idx + 2].abs_diff(tp.3) > tol
                    {
                        matches = false;
                        break;
                    }
                }
                if matches {
                    return Ok(Some((rx + col, ry + row)));
                }
            }
        }
        return Ok(None);
    }

    with_x11_ctx(|x11| unsafe {
        let mut attr: XWindowAttributes = std::mem::zeroed();
        if (x11.xgetwindowattributes)(x11.display, x11.root, &mut attr) == 0 {
            return Err("Failed to get root window attributes".into());
        }

        let screen_w = attr.width;
        let screen_h = attr.height;
        let sx = rx.max(0);
        let sy = ry.max(0);
        let ex = (rx + rw).min(screen_w);
        let ey = (ry + rh).min(screen_h);
        let sw = ex - sx;
        let sh = ey - sy;

        if sw < img_w || sh < img_h || sw <= 0 || sh <= 0 {
            return Ok(None);
        }

        let image = (x11.xgetimage)(x11.display, x11.root, sx, sy, sw as u32, sh as u32, !0, 2);
        if image.is_null() {
            return Err("Failed to get image from X11".into());
        }

        let rm = (*image).red_mask;
        let gm = (*image).green_mask;
        let bm = (*image).blue_mask;

        let r_shift = rm.trailing_zeros();
        let r_max = rm >> r_shift;
        let g_shift = gm.trailing_zeros();
        let g_max = gm >> g_shift;
        let b_shift = bm.trailing_zeros();
        let b_max = bm >> b_shift;

        let data_ptr = (*image).data as *const u8;
        let bpl = (*image).bytes_per_line;
        let bpp = (*image).bits_per_pixel;
        let fast32 = bpp == 32 && (*image).byte_order == 0;
        let get_pixel_fn = (*image).f.get_pixel;

        let mut ordered_t_offsets = Vec::with_capacity(ordered_t_pixels.len());
        for tp in ordered_t_pixels {
            ordered_t_offsets.push((tp.1 * bpl + tp.0 * 4, tp.0, tp.1, tp.2, tp.3, tp.4));
        }

        let tp0 = ordered_t_offsets[0];

        for row in 0..=(sh - img_h) {
            let row_bpl = row * bpl;
            for col in 0..=(sw - img_w) {
                let p0 = if fast32 {
                    let offset = (row_bpl + col * 4 + tp0.0) as isize;
                    std::ptr::read_unaligned(data_ptr.offset(offset) as *const u32) as libc::c_ulong
                } else {
                    (get_pixel_fn)(image, col + tp0.1, row + tp0.2)
                };

                let sr0 = if r_max > 0 {
                    (((p0 & rm) >> r_shift) * 255 / r_max) as u8
                } else {
                    0
                };
                let sg0 = if g_max > 0 {
                    (((p0 & gm) >> g_shift) * 255 / g_max) as u8
                } else {
                    0
                };
                let sb0 = if b_max > 0 {
                    (((p0 & bm) >> b_shift) * 255 / b_max) as u8
                } else {
                    0
                };

                if sr0.abs_diff(tp0.3) > tol
                    || sg0.abs_diff(tp0.4) > tol
                    || sb0.abs_diff(tp0.5) > tol
                {
                    continue;
                }

                let mut matches = true;
                for tp in ordered_t_offsets.iter().skip(1) {
                    let p = if fast32 {
                        let offset = (row_bpl + col * 4 + tp.0) as isize;
                        std::ptr::read_unaligned(data_ptr.offset(offset) as *const u32)
                            as libc::c_ulong
                    } else {
                        (get_pixel_fn)(image, col + tp.1, row + tp.2)
                    };

                    let sr = if r_max > 0 {
                        (((p & rm) >> r_shift) * 255 / r_max) as u8
                    } else {
                        0
                    };
                    let sg = if g_max > 0 {
                        (((p & gm) >> g_shift) * 255 / g_max) as u8
                    } else {
                        0
                    };
                    let sb = if b_max > 0 {
                        (((p & bm) >> b_shift) * 255 / b_max) as u8
                    } else {
                        0
                    };

                    if sr.abs_diff(tp.3) > tol || sg.abs_diff(tp.4) > tol || sb.abs_diff(tp.5) > tol
                    {
                        matches = false;
                        break;
                    }
                }
                if matches {
                    ((*image).f.destroy_image)(image);
                    return Ok(Some((sx + col, sy + row)));
                }
            }
        }
        ((*image).f.destroy_image)(image);
        Ok(None)
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn search_screen_image(
    _rx: i32,
    _ry: i32,
    _rw: i32,
    _rh: i32,
    _cached: &CachedImage,
    _tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    Err("imgsearch is not supported on this OS".to_string())
}

#[cfg(windows)]
fn search_screen_pixels(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    tr: u8,
    tg: u8,
    tb: u8,
    tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    if w <= 0 || h <= 0 {
        return Ok(None);
    }

    let (vx, vy, vw, vh) = get_virtual_screen_bounds()?;
    let sx = x.max(vx);
    let sy = y.max(vy);
    let ex = (x + w).min(vx + vw);
    let ey = (y + h).min(vy + vh);
    let sw = ex - sx;
    let sh = ey - sy;

    if sw <= 0 || sh <= 0 {
        return Ok(None);
    }

    win_gdi::with_capture(|ctx| {
        let pixels = ctx.capture(sx, sy, sw, sh)?;
        for row in 0..sh {
            let row_offset = (row * sw) as usize;
            for col in 0..sw {
                let p = pixels[row_offset + col as usize];
                let b = (p & 0xFF) as u8;
                let g = ((p >> 8) & 0xFF) as u8;
                let r = ((p >> 16) & 0xFF) as u8;

                if r.abs_diff(tr) <= tol && g.abs_diff(tg) <= tol && b.abs_diff(tb) <= tol {
                    return Ok(Some((sx + col, sy + row)));
                }
            }
        }
        Ok(None)
    })
}

#[cfg(target_os = "linux")]
fn search_screen_pixels(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    tr: u8,
    tg: u8,
    tb: u8,
    tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    if w <= 0 || h <= 0 {
        return Ok(None);
    }

    if is_wayland_session() {
        let Some((sw_u, sh_u, rgb)) = capture_wayland_grim_ppm(x, y, w, h)? else {
            return Ok(None);
        };
        let sw = sw_u as i32;
        let sh = sh_u as i32;
        for row in 0..sh {
            let row_byte = (row * sw * 3) as usize;
            for col in 0..sw {
                let idx = row_byte + (col as usize) * 3;
                if rgb[idx].abs_diff(tr) <= tol
                    && rgb[idx + 1].abs_diff(tg) <= tol
                    && rgb[idx + 2].abs_diff(tb) <= tol
                {
                    return Ok(Some((x + col, y + row)));
                }
            }
        }
        return Ok(None);
    }

    with_x11_ctx(|x11| unsafe {
        let mut attr: XWindowAttributes = std::mem::zeroed();
        if (x11.xgetwindowattributes)(x11.display, x11.root, &mut attr) == 0 {
            return Err("Failed to get root window attributes".into());
        }

        let screen_w = attr.width;
        let screen_h = attr.height;

        let start_x = x.max(0);
        let start_y = y.max(0);
        let end_x = (x + w).min(screen_w);
        let end_y = (y + h).min(screen_h);

        let actual_w = end_x - start_x;
        let actual_h = end_y - start_y;

        if actual_w <= 0 || actual_h <= 0 {
            return Ok(None);
        }

        let image = (x11.xgetimage)(
            x11.display,
            x11.root,
            start_x,
            start_y,
            actual_w as u32,
            actual_h as u32,
            !0,
            2,
        );
        if image.is_null() {
            return Err("Failed to get image from X11".into());
        }

        let rm = (*image).red_mask;
        let gm = (*image).green_mask;
        let bm = (*image).blue_mask;

        let r_shift = rm.trailing_zeros();
        let r_max = rm >> r_shift;
        let g_shift = gm.trailing_zeros();
        let g_max = gm >> g_shift;
        let b_shift = bm.trailing_zeros();
        let b_max = bm >> b_shift;

        let mut found = None;

        let data_ptr = (*image).data as *const u8;
        let bpl = (*image).bytes_per_line;
        let bpp = (*image).bits_per_pixel;
        let fast32 = bpp == 32 && (*image).byte_order == 0;
        let get_pixel_fn = (*image).f.get_pixel;

        for row in 0..actual_h {
            for col in 0..actual_w {
                let pixel = if fast32 {
                    let offset = (row * bpl + col * 4) as isize;
                    std::ptr::read_unaligned(data_ptr.offset(offset) as *const u32) as libc::c_ulong
                } else {
                    (get_pixel_fn)(image, col, row)
                };

                let r = if r_max > 0 {
                    (((pixel & rm) >> r_shift) * 255 / r_max) as u8
                } else {
                    0
                };
                let g = if g_max > 0 {
                    (((pixel & gm) >> g_shift) * 255 / g_max) as u8
                } else {
                    0
                };
                let b = if b_max > 0 {
                    (((pixel & bm) >> b_shift) * 255 / b_max) as u8
                } else {
                    0
                };

                if r.abs_diff(tr) <= tol && g.abs_diff(tg) <= tol && b.abs_diff(tb) <= tol {
                    found = Some((start_x + col, start_y + row));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }

        ((*image).f.destroy_image)(image);
        Ok(found)
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn search_screen_pixels(
    _x: i32,
    _y: i32,
    _w: i32,
    _h: i32,
    _tr: u8,
    _tg: u8,
    _tb: u8,
    _tol: u8,
) -> Result<Option<(i32, i32)>, String> {
    Err("pixelsearch is not supported on this OS".to_string())
}

#[cfg(windows)]
fn snip_screen_rgba(x: i32, y: i32, w: i32, h: i32) -> Result<image::RgbaImage, String> {
    if w <= 0 || h <= 0 {
        return Err("Width and height must be positive".to_string());
    }

    win_gdi::with_capture(|ctx| {
        let pixels = ctx.capture(x, y, w, h)?;
        let mut rgba_data = vec![0u8; (w as usize) * (h as usize) * 4];

        for (i, chunk) in rgba_data.chunks_exact_mut(4).enumerate() {
            let p = pixels[i];
            chunk[0] = ((p >> 16) & 0xFF) as u8;
            chunk[1] = ((p >> 8) & 0xFF) as u8;
            chunk[2] = (p & 0xFF) as u8;
            chunk[3] = 255;
        }

        image::RgbaImage::from_raw(w as u32, h as u32, rgba_data)
            .ok_or_else(|| "Failed to construct image buffer".to_string())
    })
}

#[cfg(target_os = "linux")]
fn snip_screen_rgba(x: i32, y: i32, w: i32, h: i32) -> Result<image::RgbaImage, String> {
    if w <= 0 || h <= 0 {
        return Err("Width and height must be positive".to_string());
    }

    if is_wayland_session() {
        let mut rgba_data = vec![0u8; (w as usize) * (h as usize) * 4];
        for chunk in rgba_data.chunks_exact_mut(4) {
            chunk[3] = 255;
        }

        if let Some((pw, ph, rgb)) = capture_wayland_grim_ppm(x, y, w, h)? {
            let copy_w = pw.min(w as usize);
            let copy_h = ph.min(h as usize);
            for row in 0..copy_h {
                for col in 0..copy_w {
                    let src_idx = (row * pw + col) * 3;
                    let dst_idx = (row * (w as usize) + col) * 4;
                    rgba_data[dst_idx] = rgb[src_idx];
                    rgba_data[dst_idx + 1] = rgb[src_idx + 1];
                    rgba_data[dst_idx + 2] = rgb[src_idx + 2];
                }
            }
        }

        return image::RgbaImage::from_raw(w as u32, h as u32, rgba_data)
            .ok_or_else(|| "Failed to construct image buffer".to_string());
    }

    with_x11_ctx(|x11| unsafe {
        let mut attr: XWindowAttributes = std::mem::zeroed();
        if (x11.xgetwindowattributes)(x11.display, x11.root, &mut attr) == 0 {
            return Err("Failed to get root window attributes".into());
        }

        let screen_w = attr.width;
        let screen_h = attr.height;

        let src_x = x.max(0);
        let src_y = y.max(0);
        let src_w = (x + w).min(screen_w) - src_x;
        let src_h = (y + h).min(screen_h) - src_y;

        let mut rgba_data = vec![0u8; (w as usize) * (h as usize) * 4];
        for chunk in rgba_data.chunks_exact_mut(4) {
            chunk[3] = 255;
        }

        if src_w > 0 && src_h > 0 {
            let image = (x11.xgetimage)(
                x11.display,
                x11.root,
                src_x,
                src_y,
                src_w as u32,
                src_h as u32,
                !0,
                2,
            );
            if image.is_null() {
                return Err("Failed to get image from X11".into());
            }

            let rm = (*image).red_mask;
            let gm = (*image).green_mask;
            let bm = (*image).blue_mask;

            let r_shift = rm.trailing_zeros();
            let r_max = rm >> r_shift;
            let g_shift = gm.trailing_zeros();
            let g_max = gm >> g_shift;
            let b_shift = bm.trailing_zeros();
            let b_max = bm >> b_shift;

            let data_ptr = (*image).data as *const u8;
            let bpl = (*image).bytes_per_line;
            let bpp = (*image).bits_per_pixel;
            let fast32 = bpp == 32 && (*image).byte_order == 0;
            let get_pixel_fn = (*image).f.get_pixel;

            let dst_start_x = src_x - x;
            let dst_start_y = src_y - y;

            if fast32 {
                for row in 0..src_h {
                    let dst_row = dst_start_y + row;
                    let row_offset = row * bpl;

                    for col in 0..src_w {
                        let dst_col = dst_start_x + col;
                        let offset = (row_offset + col * 4) as isize;
                        let pixel = std::ptr::read_unaligned(data_ptr.offset(offset) as *const u32)
                            as libc::c_ulong;

                        let out_idx = ((dst_row * w + dst_col) * 4) as usize;
                        rgba_data[out_idx] = if r_max > 0 {
                            (((pixel & rm) >> r_shift) * 255 / r_max) as u8
                        } else {
                            0
                        };
                        rgba_data[out_idx + 1] = if g_max > 0 {
                            (((pixel & gm) >> g_shift) * 255 / g_max) as u8
                        } else {
                            0
                        };
                        rgba_data[out_idx + 2] = if b_max > 0 {
                            (((pixel & bm) >> b_shift) * 255 / b_max) as u8
                        } else {
                            0
                        };
                    }
                }
            } else {
                for row in 0..src_h {
                    let dst_row = dst_start_y + row;

                    for col in 0..src_w {
                        let dst_col = dst_start_x + col;
                        let pixel = (get_pixel_fn)(image, col, row);

                        let out_idx = ((dst_row * w + dst_col) * 4) as usize;
                        rgba_data[out_idx] = if r_max > 0 {
                            (((pixel & rm) >> r_shift) * 255 / r_max) as u8
                        } else {
                            0
                        };
                        rgba_data[out_idx + 1] = if g_max > 0 {
                            (((pixel & gm) >> g_shift) * 255 / g_max) as u8
                        } else {
                            0
                        };
                        rgba_data[out_idx + 2] = if b_max > 0 {
                            (((pixel & bm) >> b_shift) * 255 / b_max) as u8
                        } else {
                            0
                        };
                    }
                }
            }

            ((*image).f.destroy_image)(image);
        }

        image::RgbaImage::from_raw(w as u32, h as u32, rgba_data)
            .ok_or_else(|| "Failed to construct image buffer".to_string())
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn snip_screen_rgba(_x: i32, _y: i32, _w: i32, _h: i32) -> Result<image::RgbaImage, String> {
    Err("snipbase is not supported on this OS".to_string())
}

pub fn snip_screen_png(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
    let rgba = snip_screen_rgba(x, y, w, h)?;
    encode_rgba_png(rgba.as_raw(), rgba.width(), rgba.height())
}

#[cfg(windows)]
fn set_mouse_pos(x: i32, y: i32, relative: bool) -> Result<(), String> {
    if relative {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_MOUSE, MOUSEEVENTF_MOVE, SendInput,
        };
        unsafe {
            let mut input: INPUT = std::mem::zeroed();
            input.r#type = INPUT_MOUSE;
            input.Anonymous.mi.dx = x;
            input.Anonymous.mi.dy = y;
            input.Anonymous.mi.dwFlags = MOUSEEVENTF_MOVE;
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
        Ok(())
    } else {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;
        unsafe {
            if SetCursorPos(x, y) != 0 {
                Ok(())
            } else {
                Err("Failed to set absolute cursor position".to_string())
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn set_mouse_pos(x: i32, y: i32, relative: bool) -> Result<(), String> {
    if relative {
        if let Ok(fd) = get_or_create_uinput() {
            let mut evs: Vec<libc::input_event> = Vec::with_capacity(3);
            macro_rules! add_ev {
                ($type:expr, $code:expr, $val:expr) => {
                    let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
                    ev.type_ = $type;
                    ev.code = $code;
                    ev.value = $val;
                    evs.push(ev);
                };
            }
            if x != 0 {
                add_ev!(2, 0, x);
            }
            if y != 0 {
                add_ev!(2, 1, y);
            }
            add_ev!(0, 0, 0);
            unsafe {
                libc::write(
                    fd,
                    evs.as_ptr() as *const libc::c_void,
                    evs.len() * std::mem::size_of::<libc::input_event>(),
                );
            }
            return Ok(());
        }

        if is_wayland_session() {
            if let Ok(output) = std::process::Command::new("ydotool")
                .args(["mousemove", "-x", &x.to_string(), "-y", &y.to_string()])
                .output()
            {
                if output.status.success() {
                    return Ok(());
                }
            }
            Err("Failed to set relative mouse pos. Run with sudo or install ydotool.".to_string())
        } else {
            fix_x11_sudo_env();
            if let Ok(output) = std::process::Command::new("xdotool")
                .args(["mousemove_relative", "--", &x.to_string(), &y.to_string()])
                .output()
            {
                if output.status.success() {
                    return Ok(());
                }
            }
            Err("Failed to set relative mouse pos. Run with sudo or install xdotool.".to_string())
        }
    } else {
        if is_wayland_session() {
            if let Ok(output) = std::process::Command::new("ydotool")
                .args(["mousemove", "-a", &x.to_string(), &y.to_string()])
                .output()
            {
                if output.status.success() {
                    return Ok(());
                }
            }
            return Err("Absolute cursor positioning on Wayland requires ydotool".to_string());
        }

        use libc::{RTLD_LAZY, c_void, dlclose, dlopen, dlsym};
        unsafe {
            fix_x11_sudo_env();
            let libx11 = dlopen(b"libX11.so.6\0".as_ptr() as *const i8, RTLD_LAZY);
            if !libx11.is_null() {
                let xopen_sym = dlsym(libx11, b"XOpenDisplay\0".as_ptr() as *const i8);
                let xwarp_sym = dlsym(libx11, b"XWarpPointer\0".as_ptr() as *const i8);
                let xflush_sym = dlsym(libx11, b"XFlush\0".as_ptr() as *const i8);
                let xclose_sym = dlsym(libx11, b"XCloseDisplay\0".as_ptr() as *const i8);
                let xroot_sym = dlsym(libx11, b"XDefaultRootWindow\0".as_ptr() as *const i8);

                if !xopen_sym.is_null()
                    && !xwarp_sym.is_null()
                    && !xflush_sym.is_null()
                    && !xclose_sym.is_null()
                    && !xroot_sym.is_null()
                {
                    let xopendisplay: extern "C" fn(*const i8) -> *mut c_void =
                        std::mem::transmute(xopen_sym);
                    let xwarppointer: extern "C" fn(
                        *mut c_void,
                        libc::c_ulong,
                        libc::c_ulong,
                        i32,
                        i32,
                        u32,
                        u32,
                        i32,
                        i32,
                    ) -> i32 = std::mem::transmute(xwarp_sym);
                    let xflush: extern "C" fn(*mut c_void) -> i32 = std::mem::transmute(xflush_sym);
                    let xclosedisplay: extern "C" fn(*mut c_void) -> i32 =
                        std::mem::transmute(xclose_sym);
                    let xdefaultrootwindow: extern "C" fn(*mut c_void) -> libc::c_ulong =
                        std::mem::transmute(xroot_sym);

                    let display = xopendisplay(std::ptr::null());
                    if !display.is_null() {
                        let root = xdefaultrootwindow(display);
                        xwarppointer(display, 0, root, 0, 0, 0, 0, x, y);
                        xflush(display);
                        xclosedisplay(display);
                        dlclose(libx11);
                        return Ok(());
                    }
                }
                dlclose(libx11);
            }
        }

        fix_x11_sudo_env();
        std::process::Command::new("xdotool")
            .arg("mousemove")
            .arg(x.to_string())
            .arg(y.to_string())
            .output()
            .map_err(|e| format!("Failed to run xdotool (is it installed?): {}", e))?;
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn set_mouse_pos(_x: i32, _y: i32, _relative: bool) -> Result<(), String> {
    Err("Setting mouse position is not supported on this OS".to_string())
}

#[cfg(windows)]
fn simulate_scroll(num: i32) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_MOUSE, MOUSEEVENTF_WHEEL, SendInput,
    };
    unsafe {
        let mut input: INPUT = std::mem::zeroed();
        input.r#type = INPUT_MOUSE;
        input.Anonymous.mi.mouseData = (num * 120) as u32;
        input.Anonymous.mi.dwFlags = MOUSEEVENTF_WHEEL;
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn simulate_scroll(num: i32) -> Result<(), String> {
    let fd = get_or_create_uinput()?;
    let mut evs: Vec<libc::input_event> = Vec::with_capacity(2);
    macro_rules! add_ev {
        ($type:expr, $code:expr, $val:expr) => {
            let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
            ev.type_ = $type;
            ev.code = $code;
            ev.value = $val;
            evs.push(ev);
        };
    }
    add_ev!(2, 8, num);
    add_ev!(0, 0, 0);

    unsafe {
        libc::write(
            fd,
            evs.as_ptr() as *const libc::c_void,
            evs.len() * std::mem::size_of::<libc::input_event>(),
        );
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn simulate_scroll(_num: i32) -> Result<(), String> {
    Err("Scrolling is not supported on this OS".to_string())
}

#[cfg(windows)]
fn system_beep(freq: u32, duration: u32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn Beep(dwFreq: u32, dwDuration: u32) -> i32;
    }
    unsafe {
        Beep(freq, duration);
    }
}

#[cfg(target_os = "linux")]
fn system_beep(freq: u32, duration: u32) {
    let dur_sec = duration as f32 / 1000.0;

    if std::process::Command::new("play")
        .args([
            "-n",
            "-c1",
            "synth",
            &dur_sec.to_string(),
            "sine",
            &freq.to_string(),
        ])
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }

    let lavfi = format!("sine=frequency={}:duration={}", freq, dur_sec);
    if std::process::Command::new("ffplay")
        .args(["-f", "lavfi", "-i", &lavfi, "-autoexit", "-nodisp"])
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }

    if std::process::Command::new("beep")
        .args(["-f", &freq.to_string(), "-l", &duration.to_string()])
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }

    print!("\x07");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::thread::sleep(std::time::Duration::from_millis(duration as u64));
}

#[cfg(not(any(windows, target_os = "linux")))]
fn system_beep(_freq: u32, duration: u32) {
    print!("\x07");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::thread::sleep(std::time::Duration::from_millis(duration as u64));
}

pub struct Environment {
    pub scopes: Vec<Arc<Mutex<HashMap<String, (Value, bool)>>>>,
}

impl Environment {
    pub fn new() -> Self {
        let mut env = Self {
            scopes: vec![Arc::new(Mutex::new(HashMap::new()))],
        };
        for name in ["Key", "Color", "Background", "Modifier", "Image"] {
            env.define(name.to_string(), Value::BuiltinEnum(name.to_string()), true)
                .unwrap();
        }
        env
    }

    pub fn push(&mut self) {
        self.scopes.push(Arc::new(Mutex::new(HashMap::new())));
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    pub fn define(&mut self, name: String, val: Value, is_const: bool) -> Result<(), String> {
        let mut last_scope = self.scopes.last().unwrap().lock().unwrap();
        if last_scope.contains_key(&name) {
            return Err(format!(
                "Variable '{}' is already defined in this scope",
                name
            ));
        }
        last_scope.insert(name, (val, is_const));
        Ok(())
    }

    pub fn assign(&mut self, name: &str, val: Value) -> Result<(), String> {
        for scope_arc in self.scopes.iter().rev() {
            let mut scope = scope_arc.lock().unwrap();
            if let Some((slot, is_const)) = scope.get_mut(name) {
                if *is_const {
                    return Err(format!("Cannot modify constant '{}'", name));
                }
                *slot = val;
                return Ok(());
            }
        }
        Err(format!("Undefined variable '{}'", name))
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        for scope_arc in self.scopes.iter().rev() {
            let scope = scope_arc.lock().unwrap();
            if let Some((val, _)) = scope.get(name) {
                return Some(val.clone());
            }
        }
        None
    }
}

static RNG_SEED_COUNTER: AtomicU64 = AtomicU64::new(1);

fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

fn fresh_rng_seed() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seq = RNG_SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
    let raw = now.as_secs() ^ (now.subsec_nanos() as u64).wrapping_shl(32) ^ seq;
    splitmix64(raw)
}

fn stmts_declare_vars(stmts: &[Stmt]) -> bool {
    stmts
        .iter()
        .any(|s| matches!(s, Stmt::Let(..) | Stmt::Const(..) | Stmt::Fn(..)))
}

fn is_valid_output_tag(tag: &str) -> bool {
    if let Some(rest) = tag.strip_prefix("Color:") {
        crate::theme::themecore::parse_color(rest).is_ok()
    } else if let Some(rest) = tag.strip_prefix("Background:") {
        crate::theme::themecore::parse_color(rest).is_ok()
    } else if let Some(rest) = tag.strip_prefix("Modifier:") {
        matches!(
            rest,
            "None" | "Bold" | "Dim" | "Italic" | "Underline" | "Reverse" | "Strikethrough"
        )
    } else {
        false
    }
}

fn advance_through_tags(line: &str, mut byte_pos: usize) -> usize {
    while byte_pos < line.len() && line.as_bytes()[byte_pos] == b'{' {
        if let Some(close_rel) = line[byte_pos + 1..].find('}') {
            let tag = &line[byte_pos + 1..byte_pos + 1 + close_rel];
            if is_valid_output_tag(tag) {
                byte_pos += close_rel + 2;
                continue;
            }
        }
        break;
    }
    byte_pos
}

fn locate_caret_byte_pos(line: &mut String, target_col: usize) -> usize {
    let mut visual_idx = 0usize;
    let mut byte_pos = 0usize;

    while byte_pos < line.len() {
        byte_pos = advance_through_tags(line, byte_pos);
        if byte_pos >= line.len() || visual_idx == target_col {
            break;
        }
        let ch = line[byte_pos..].chars().next().unwrap();
        byte_pos += ch.len_utf8();
        visual_idx += 1;
    }

    if visual_idx < target_col {
        let pad = target_col - visual_idx;
        line.reserve(pad);
        for _ in 0..pad {
            line.push(' ');
        }
        return line.len();
    }

    byte_pos
}

fn parse_coord(val: &Value, func_name: &str, arg_label: &str, line: usize) -> Result<i32, String> {
    if let Value::Number(n) = val {
        if !n.is_finite() {
            return Err(format!(
                "Line {}: '{}' {} must be finite",
                line, func_name, arg_label
            ));
        }
        Ok(n.floor().clamp(i32::MIN as f64, i32::MAX as f64) as i32)
    } else {
        Err(format!(
            "Line {}: '{}' {} must be a number",
            line, func_name, arg_label
        ))
    }
}

fn extract_color_rgb(
    val: &Value,
    func_name: &str,
    arg_pos: Option<usize>,
    allow_bg: bool,
    line: usize,
) -> Result<(u8, u8, u8), String> {
    if let Value::EnumVariant(enum_name, variant, _) = val {
        let valid_enum = enum_name == "Color" || (allow_bg && enum_name == "Background");
        if valid_enum {
            if let Ok(c) = crate::theme::themecore::parse_color(variant) {
                if let Some(rgb) = c.to_rgb() {
                    return Ok(rgb);
                }
                return Err(format!(
                    "Line {}: '{}' color '{}' has no RGB components",
                    line, func_name, variant
                ));
            }
            return Err(format!(
                "Line {}: Invalid color variant '{}'",
                line, variant
            ));
        }
    }
    if let Some(pos) = arg_pos {
        Err(format!(
            "Line {}: '{}' expects a Color enum for argument {}",
            line, func_name, pos
        ))
    } else {
        Err(format!(
            "Line {}: '{}' expects a Color enum",
            line, func_name
        ))
    }
}

fn search_image_pixels(
    haystack: &image::RgbaImage,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    tr: u8,
    tg: u8,
    tb: u8,
    tol: u8,
) -> Option<(i32, i32)> {
    let img_w = haystack.width() as i32;
    let img_h = haystack.height() as i32;
    let sx = rx.max(0);
    let sy = ry.max(0);
    let ex = ((rx as i64) + (rw as i64)).min(img_w as i64) as i32;
    let ey = ((ry as i64) + (rh as i64)).min(img_h as i64) as i32;

    if ex <= sx || ey <= sy {
        return None;
    }

    let raw = haystack.as_raw();
    let stride = haystack.width() as usize;
    for row in sy..ey {
        let row_off = (row as usize) * stride;
        for col in sx..ex {
            let idx = (row_off + col as usize) * 4;
            if raw[idx + 3] == 0 {
                continue;
            }
            if raw[idx].abs_diff(tr) <= tol
                && raw[idx + 1].abs_diff(tg) <= tol
                && raw[idx + 2].abs_diff(tb) <= tol
            {
                return Some((col, row));
            }
        }
    }
    None
}

fn search_image_in_image(
    haystack: &image::RgbaImage,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    needle: &CachedImage,
    tol: u8,
) -> Option<(i32, i32)> {
    let n_w = needle.rgba.width() as i32;
    let n_h = needle.rgba.height() as i32;
    let ordered_t_pixels = needle.ordered_template_pixels();
    if ordered_t_pixels.is_empty() || n_w <= 0 || n_h <= 0 {
        return None;
    }

    let img_w = haystack.width() as i32;
    let img_h = haystack.height() as i32;
    let sx = rx.max(0);
    let sy = ry.max(0);
    let ex = ((rx as i64) + (rw as i64)).min(img_w as i64) as i32;
    let ey = ((ry as i64) + (rh as i64)).min(img_h as i64) as i32;
    let sw = ex - sx;
    let sh = ey - sy;

    if sw < n_w || sh < n_h {
        return None;
    }

    let raw = haystack.as_raw();
    let stride = haystack.width() as usize;
    let mut ordered_offsets = Vec::with_capacity(ordered_t_pixels.len());
    for tp in ordered_t_pixels {
        ordered_offsets.push((
            ((tp.1 as usize) * stride + (tp.0 as usize)) * 4,
            tp.2,
            tp.3,
            tp.4,
        ));
    }

    let tp0 = ordered_offsets[0];
    for row in sy..=(ey - n_h) {
        let row_off = (row as usize) * stride;
        for col in sx..=(ex - n_w) {
            let base = (row_off + (col as usize)) * 4;
            let idx0 = base + tp0.0;
            if raw[idx0 + 3] == 0
                || raw[idx0].abs_diff(tp0.1) > tol
                || raw[idx0 + 1].abs_diff(tp0.2) > tol
                || raw[idx0 + 2].abs_diff(tp0.3) > tol
            {
                continue;
            }

            let mut matches = true;
            for tp in ordered_offsets.iter().skip(1) {
                let idx = base + tp.0;
                if raw[idx + 3] == 0
                    || raw[idx].abs_diff(tp.1) > tol
                    || raw[idx + 1].abs_diff(tp.2) > tol
                    || raw[idx + 2].abs_diff(tp.3) > tol
                {
                    matches = false;
                    break;
                }
            }
            if matches {
                return Some((col, row));
            }
        }
    }
    None
}

pub struct Interpreter {
    pub output: Arc<Mutex<Vec<String>>>,
    pub errors: Arc<Mutex<Vec<String>>>,
    pub caret: Arc<Mutex<(usize, usize)>>,
    tx: SyncSender<crate::EngineMessage>,
    input_rx: Receiver<String>,
    pub should_exit: bool,
    pub env: Environment,
    cancel_token: Arc<AtomicBool>,
    focus_token: Arc<AtomicBool>,
    display_size: Arc<AtomicU32>,
    rng_state: u64,
    macro_rel_path: String,
    pub try_depth: usize,
    last_output_time: std::time::Instant,
    start_time: std::time::Instant,
    img_cache: ImgCache,
}

#[derive(PartialEq)]
pub enum Signal {
    Empty,
    Break,
    Continue,
    Return(Value),
}

fn compare_values(a: &Value, b: &Value, line: usize) -> Result<std::cmp::Ordering, String> {
    match (a, b) {
        (Value::Number(na), Value::Number(nb)) => na
            .partial_cmp(nb)
            .ok_or_else(|| format!("Line {}: Cannot sort list containing NaN", line)),
        (Value::String(sa), Value::String(sb)) => Ok(sa.cmp(sb)),
        (Value::Bool(ba), Value::Bool(bb)) => Ok(ba.cmp(bb)),
        _ => Err(format!(
            "Line {}: Cannot sort list with mixed or unsupported element types",
            line
        )),
    }
}

impl Interpreter {
    pub fn new(
        tx: SyncSender<crate::EngineMessage>,
        input_rx: Receiver<String>,
        cancel_token: Arc<AtomicBool>,
        focus_token: Arc<AtomicBool>,
        display_size: Arc<AtomicU32>,
        macro_rel_path: String,
    ) -> Self {
        #[cfg(target_os = "linux")]
        if !is_wayland_session() {
            fix_x11_sudo_env();
        }

        let now = std::time::Instant::now();
        Self {
            output: Arc::new(Mutex::new(Vec::new())),
            errors: Arc::new(Mutex::new(Vec::new())),
            caret: Arc::new(Mutex::new((0, 0))),
            tx,
            input_rx,
            should_exit: false,
            env: Environment::new(),
            cancel_token,
            focus_token,
            display_size,
            rng_state: fresh_rng_seed(),
            macro_rel_path,
            try_depth: 0,
            last_output_time: now,
            start_time: now,
            img_cache: Arc::new(Mutex::new(Vec::with_capacity(16))),
        }
    }

    fn next_rand_u64(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        splitmix64(self.rng_state)
    }

    fn cache_insert_image(&self, b64: &str, rgba: image::RgbaImage) -> Arc<CachedImage> {
        let arc = Arc::new(CachedImage::from_rgba(rgba));
        let mut cache = self.img_cache.lock().unwrap();
        if let Some(pos) = cache
            .iter()
            .position(|(k, _)| k.len() == b64.len() && k == b64)
        {
            let entry = cache.remove(pos);
            cache.push(entry);
            return cache.last().unwrap().1.clone();
        }
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push((b64.to_string(), arc.clone()));
        arc
    }

    fn get_or_decode_image(&self, b64: &str, line: usize) -> Result<Arc<CachedImage>, String> {
        {
            let mut cache = self.img_cache.lock().unwrap();
            if let Some(pos) = cache
                .iter()
                .position(|(k, _)| k.len() == b64.len() && k == b64)
            {
                let entry = cache.remove(pos);
                let arc = entry.1.clone();
                cache.push(entry);
                return Ok(arc);
            }
        }
        let decoded = decode_base64(b64).map_err(|e| format!("Line {}: {}", line, e))?;
        let img = image::load_from_memory(&decoded)
            .map_err(|e| format!("Line {}: Failed to load image: {}", line, e))?;
        Ok(self.cache_insert_image(b64, img.to_rgba8()))
    }

    fn get_image_rgba(&self, data: &ImageData, line: usize) -> Result<Arc<CachedImage>, String> {
        if let Some(cached) = data.rgba.get() {
            return Ok(cached.clone());
        }
        let b64 = data
            .b64
            .get()
            .ok_or_else(|| format!("Line {}: Empty image", line))?;
        let cached = self.get_or_decode_image(b64, line)?;
        let _ = data.rgba.set(cached.clone());
        Ok(cached)
    }

    fn write_to_output(&mut self, text: &str) {
        let mut out = self.output.lock().unwrap();
        let mut caret = self.caret.lock().unwrap();

        while out.len() <= caret.1 {
            out.push(String::new());
        }
        let mut byte_pos = locate_caret_byte_pos(&mut out[caret.1], caret.0);

        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\n' {
                caret.0 = 0;
                caret.1 += 1;
                while out.len() <= caret.1 {
                    out.push(String::new());
                }
                byte_pos = locate_caret_byte_pos(&mut out[caret.1], 0);
                continue;
            }

            let line = &mut out[caret.1];

            if c == '{' {
                let mut lookahead = chars.clone();
                let mut tag = String::new();
                let mut valid = false;
                while let Some(nc) = lookahead.next() {
                    if nc == '}' {
                        valid = true;
                        break;
                    }
                    tag.push(nc);
                }

                if valid && is_valid_output_tag(&tag) {
                    let full_tag = format!("{{{}}}", tag);
                    line.insert_str(byte_pos, &full_tag);
                    byte_pos += full_tag.len();
                    for _ in 0..=tag.len() {
                        chars.next();
                    }
                    continue;
                }
            }

            byte_pos = advance_through_tags(line, byte_pos);
            if byte_pos < line.len() {
                let existing = line[byte_pos..].chars().next().unwrap();
                let mut buf = [0; 4];
                let rep = c.encode_utf8(&mut buf);
                let end = byte_pos + existing.len_utf8();
                line.replace_range(byte_pos..end, rep);
                byte_pos += rep.len();
            } else {
                line.push(c);
                byte_pos = line.len();
            }
            caret.0 += 1;
        }
    }

    fn parse_range_args(
        &self,
        eval_args: &[(Option<String>, Value)],
        func_name: &str,
        line: usize,
    ) -> Result<(f64, f64, f64), String> {
        let (start, stop, step) = match eval_args.len() {
            1 => {
                if let Value::Number(stop) = eval_args[0].1 {
                    (0.0, stop, 1.0)
                } else {
                    return Err(format!("Line {}: '{}' expects numbers", line, func_name));
                }
            }
            2 => {
                if let (Value::Number(start), Value::Number(stop)) =
                    (&eval_args[0].1, &eval_args[1].1)
                {
                    (*start, *stop, 1.0)
                } else {
                    return Err(format!("Line {}: '{}' expects numbers", line, func_name));
                }
            }
            3 => {
                if let (Value::Number(start), Value::Number(stop), Value::Number(step)) =
                    (&eval_args[0].1, &eval_args[1].1, &eval_args[2].1)
                {
                    if *step == 0.0 {
                        return Err(format!(
                            "Line {}: '{}' step cannot be zero",
                            line, func_name
                        ));
                    }
                    (*start, *stop, *step)
                } else {
                    return Err(format!("Line {}: '{}' expects numbers", line, func_name));
                }
            }
            _ => {
                return Err(format!(
                    "Line {}: '{}' expects 1 to 3 arguments",
                    line, func_name
                ));
            }
        };

        if !start.is_finite() || !stop.is_finite() || !step.is_finite() {
            return Err(format!(
                "Line {}: '{}' arguments must be finite numbers",
                line, func_name
            ));
        }

        Ok((start, stop, step))
    }

    fn exec_match_block(&mut self, stmts: &[Stmt]) -> Result<Value, String> {
        let pushed = stmts_declare_vars(stmts);
        if pushed {
            self.env.push();
        }
        let mut last_val = Value::Nil;

        for stmt in stmts {
            if self.should_exit || self.cancel_token.load(Ordering::Relaxed) {
                self.should_exit = true;
                break;
            }
            if let Stmt::Expr(expr) = stmt {
                last_val = self.eval_expr(expr)?;
                continue;
            }

            last_val = Value::Nil;
            match self.execute_stmt(stmt) {
                Ok(Signal::Break) => {
                    if pushed {
                        self.env.pop();
                    }
                    return Err("Cannot use 'break' inside a match expression block".into());
                }
                Ok(Signal::Continue) => {
                    if pushed {
                        self.env.pop();
                    }
                    return Err("Cannot use 'continue' inside a match expression block".into());
                }
                Ok(Signal::Return(_)) => {
                    if pushed {
                        self.env.pop();
                    }
                    return Err("Cannot use 'return' inside a match expression block".into());
                }
                Ok(Signal::Empty) => continue,
                Err(err) => {
                    if pushed {
                        self.env.pop();
                    }
                    return Err(err);
                }
            }
        }

        if pushed {
            self.env.pop();
        }
        Ok(last_val)
    }

    fn send_output(&mut self, force: bool) {
        if !force && self.last_output_time.elapsed() < std::time::Duration::from_millis(16) {
            return;
        }
        self.last_output_time = std::time::Instant::now();

        let mut out_lock = self.output.lock().unwrap();
        let err_lock = self.errors.lock().unwrap();
        let mut caret = self.caret.lock().unwrap();

        if out_lock.len() > 1000 {
            let excess = out_lock.len() - 1000;
            out_lock.drain(0..excess);
            caret.1 = caret.1.saturating_sub(excess);
        }

        while out_lock.len() <= caret.1 {
            out_lock.push(String::new());
        }

        let mut res = out_lock.clone();

        let mut cx = caret.0;
        let mut cy = caret.1;

        if !err_lock.is_empty() {
            if res.last().map(|s| s.is_empty()).unwrap_or(false) {
                res.pop();
            }

            res.push("Runtime Errors:".to_string());
            res.extend(err_lock.iter().cloned());

            cx = 0;
            cy = res.len().saturating_sub(1);
        }

        drop(caret);
        drop(out_lock);
        drop(err_lock);

        if self
            .tx
            .send(crate::EngineMessage::Output(res, cx, cy))
            .is_err()
        {
            self.should_exit = true;
            self.cancel_token.store(true, Ordering::Relaxed);
        }
    }

    pub fn exec(&mut self, stmts: &[Stmt]) {
        let _ = self.exec_block(stmts);
        self.send_output(true);
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Signal, String> {
        let pushed = stmts_declare_vars(stmts);
        if pushed {
            self.env.push();
        }
        let mut res = Ok(Signal::Empty);

        for stmt in stmts {
            if self.should_exit || self.cancel_token.load(Ordering::Relaxed) {
                self.should_exit = true;
                break;
            }
            match self.execute_stmt(stmt) {
                Ok(Signal::Break) => {
                    res = Ok(Signal::Break);
                    break;
                }
                Ok(Signal::Continue) => {
                    res = Ok(Signal::Continue);
                    break;
                }
                Ok(Signal::Return(val)) => {
                    res = Ok(Signal::Return(val));
                    break;
                }
                Ok(Signal::Empty) => continue,
                Err(err) => {
                    if self.try_depth > 0 {
                        if pushed {
                            self.env.pop();
                        }
                        return Err(err);
                    } else {
                        self.errors.lock().unwrap().push(err);
                        self.should_exit = true;
                        self.cancel_token.store(true, Ordering::Relaxed);
                        res = Ok(Signal::Empty);
                        break;
                    }
                }
            }
        }

        if pushed {
            self.env.pop();
        }
        res
    }

    fn assign_expr(&mut self, target: &Expr, value: Value) -> Result<(), String> {
        match target {
            Expr::Ident(name, line) => self
                .env
                .assign(name, value)
                .map_err(|e| format!("Line {}: {}", line, e)),
            Expr::Index(left, index_expr, line) => {
                let left_val = self.eval_expr(left)?;
                let index_val = self.eval_expr(index_expr)?;
                if let Value::List(vec_arc) = &left_val {
                    if let Value::Number(n) = index_val {
                        if n < 0.0 {
                            return Err(format!("Line {}: List index cannot be negative", line));
                        }
                        if n.fract() != 0.0 {
                            return Err(format!("Line {}: List index must be an integer", line));
                        }
                        let idx = n as usize;
                        let mut vec = vec_arc.lock().unwrap();
                        if idx < vec.len() {
                            vec[idx] = value;
                            Ok(())
                        } else {
                            Err(format!("Line {}: Index out of bounds", line))
                        }
                    } else {
                        Err(format!("Line {}: List index must be a number", line))
                    }
                } else if let Value::Dict(map_arc) = &left_val {
                    map_arc.lock().unwrap().insert(index_val, value);
                    Ok(())
                } else if let Value::String(_) = &left_val {
                    Err(format!(
                        "Line {}: Strings are immutable and cannot be modified by index",
                        line
                    ))
                } else {
                    Err(format!("Line {}: Cannot index into non-list/dict", line))
                }
            }
            _ => Err("Invalid assignment target".to_string()),
        }
    }

    fn apply_method(
        &mut self,
        val: &mut Value,
        method: &str,
        args: Vec<Value>,
        line: usize,
    ) -> Result<(Value, bool), String> {
        if method == "clone" {
            if args.len() != 0 {
                return Err(format!("Line {}: 'clone' expects 0 arguments", line));
            }
            return match val {
                Value::List(vec_arc) => Ok((
                    Value::List(Arc::new(Mutex::new(vec_arc.lock().unwrap().clone()))),
                    false,
                )),
                Value::Dict(map_arc) => Ok((
                    Value::Dict(Arc::new(Mutex::new(map_arc.lock().unwrap().clone()))),
                    false,
                )),
                _ => Ok((val.clone(), false)),
            };
        }

        if method == "tostr" {
            if args.len() != 0 {
                return Err(format!("Line {}: 'tostr' expects 0 arguments", line));
            }
            if let Value::Image(img) = val {
                return Ok((Value::String(img.get_b64().to_string()), false));
            }
            if let Value::EnumVariant(enum_name, variant, _) = val {
                if enum_name == "Image" {
                    return Ok((Value::String(variant.clone()), false));
                } else if enum_name == "Color" || enum_name == "Background" {
                    let mut s = variant.clone();
                    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
                        s = s.to_lowercase();
                    }
                    return Ok((Value::String(s), false));
                } else {
                    return Ok((Value::String(variant.clone()), false));
                }
            }
            return Ok((Value::String(val.to_string()), false));
        }

        if method == "tonum" {
            if args.len() != 0 {
                return Err(format!("Line {}: 'tonum' expects 0 arguments", line));
            }
            match val {
                Value::Number(n) => return Ok((Value::Number(*n), false)),
                Value::String(s) => {
                    return match s.trim().parse::<f64>() {
                        Ok(num) => Ok((Value::Number(num), false)),
                        Err(_) => Ok((Value::Nil, false)),
                    };
                }
                Value::Bool(b) => return Ok((Value::Number(if *b { 1.0 } else { 0.0 }), false)),
                _ => return Err(format!("Line {}: Cannot convert value to number", line)),
            }
        }

        if let Value::List(vec_arc) = val {
            let mut vec = vec_arc.lock().unwrap();
            match method {
                "len" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'len' expects 0 arguments", line));
                    }
                    Ok((Value::Number(vec.len() as f64), false))
                }
                "append" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'append' expects 1 argument", line));
                    }
                    vec.push(args[0].clone());
                    Ok((Value::List(vec_arc.clone()), true))
                }
                "clear" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'clear' expects 0 arguments", line));
                    }
                    vec.clear();
                    Ok((Value::List(vec_arc.clone()), true))
                }
                "count" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'count' expects 1 argument", line));
                    }
                    let target = &args[0];
                    let count = vec.iter().filter(|&x| x == target).count();
                    Ok((Value::Number(count as f64), false))
                }
                "extend" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'extend' expects 1 argument", line));
                    }
                    if let Value::List(other_arc) = &args[0] {
                        vec.extend(other_arc.lock().unwrap().clone());
                        Ok((Value::List(vec_arc.clone()), true))
                    } else {
                        Err(format!("Line {}: 'extend' expects a list", line))
                    }
                }
                "index" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'index' expects 1 argument", line));
                    }
                    if let Some(pos) = vec.iter().position(|x| x == &args[0]) {
                        Ok((Value::Number(pos as f64), false))
                    } else {
                        Ok((Value::Nil, false))
                    }
                }
                "insert" => {
                    if args.len() != 2 {
                        return Err(format!("Line {}: 'insert' expects 2 arguments", line));
                    }
                    let element = args[0].clone();
                    if let Value::Number(pos) = args[1] {
                        if pos < 0.0 {
                            return Err(format!("Line {}: Position cannot be negative", line));
                        }
                        if pos.fract() != 0.0 {
                            return Err(format!("Line {}: Position must be an integer", line));
                        }
                        let idx = pos as usize;
                        if idx <= vec.len() {
                            vec.insert(idx, element);
                            Ok((Value::List(vec_arc.clone()), true))
                        } else {
                            Err(format!("Line {}: Index out of bounds", line))
                        }
                    } else {
                        Err(format!("Line {}: Position must be a number", line))
                    }
                }
                "pop" => {
                    if args.len() == 0 {
                        if let Some(popped) = vec.pop() {
                            Ok((popped, true))
                        } else {
                            Err(format!("Line {}: pop from empty list", line))
                        }
                    } else if args.len() == 1 {
                        if let Value::Number(pos) = args[0] {
                            if pos < 0.0 {
                                return Err(format!("Line {}: Position cannot be negative", line));
                            }
                            if pos.fract() != 0.0 {
                                return Err(format!("Line {}: Position must be an integer", line));
                            }
                            let idx = pos as usize;
                            if idx < vec.len() {
                                Ok((vec.remove(idx), true))
                            } else {
                                Err(format!("Line {}: Index out of bounds", line))
                            }
                        } else {
                            Err(format!("Line {}: Position must be a number", line))
                        }
                    } else {
                        Err(format!("Line {}: 'pop' expects 0 or 1 argument", line))
                    }
                }
                "remove" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'remove' expects 1 argument", line));
                    }
                    if let Some(pos) = vec.iter().position(|x| x == &args[0]) {
                        vec.remove(pos);
                    }
                    Ok((Value::List(vec_arc.clone()), true))
                }
                "reverse" => {
                    if !args.is_empty() {
                        return Err(format!("Line {}: 'reverse' expects 0 arguments", line));
                    }
                    vec.reverse();
                    Ok((Value::List(vec_arc.clone()), true))
                }
                "sort" => {
                    if args.len() > 1 {
                        return Err(format!("Line {}: 'sort' expects 0 or 1 argument", line));
                    }
                    let desc = if args.len() == 1 {
                        if let Value::Bool(b) = args[0] {
                            b
                        } else {
                            return Err(format!(
                                "Line {}: 'sort' descending flag must be a boolean",
                                line
                            ));
                        }
                    } else {
                        false
                    };

                    if let Some(first) = vec.first() {
                        if let Value::Number(n) = first {
                            if n.is_nan() {
                                return Err(format!(
                                    "Line {}: Cannot sort list containing NaN",
                                    line
                                ));
                            }
                        }
                        for item in vec.iter().skip(1) {
                            let _ = compare_values(first, item, line)?;
                        }
                    }

                    vec.sort_by(|a, b| {
                        let ord = compare_values(a, b, line).unwrap_or(std::cmp::Ordering::Equal);
                        if desc { ord.reverse() } else { ord }
                    });
                    Ok((Value::List(vec_arc.clone()), true))
                }
                _ => Err(format!("Line {}: Undefined list method '{}'", line, method)),
            }
        } else if let Value::Dict(map_arc) = val {
            let mut map = map_arc.lock().unwrap();
            match method {
                "len" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'len' expects 0 arguments", line));
                    }
                    Ok((Value::Number(map.len() as f64), false))
                }
                "clear" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'clear' expects 0 arguments", line));
                    }
                    map.clear();
                    Ok((Value::Dict(map_arc.clone()), true))
                }
                "get" => {
                    if args.len() != 1 && args.len() != 2 {
                        return Err(format!("Line {}: 'get' expects 1 or 2 arguments", line));
                    }
                    if let Some(v) = map.get(&args[0]) {
                        Ok((v.clone(), false))
                    } else if args.len() == 2 {
                        Ok((args[1].clone(), false))
                    } else {
                        Ok((Value::Nil, false))
                    }
                }
                "keys" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'keys' expects 0 arguments", line));
                    }
                    let keys: Vec<Value> = map.keys().cloned().collect();
                    Ok((Value::List(Arc::new(Mutex::new(keys))), false))
                }
                "values" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'values' expects 0 arguments", line));
                    }
                    let vals: Vec<Value> = map.values().cloned().collect();
                    Ok((Value::List(Arc::new(Mutex::new(vals))), false))
                }
                "pop" => {
                    if args.len() == 0 {
                        let key = map.keys().next().cloned();
                        if let Some(k) = key {
                            let v = map.remove(&k).unwrap();
                            Ok((Value::List(Arc::new(Mutex::new(vec![k, v]))), true))
                        } else {
                            Err(format!("Line {}: pop from empty dict", line))
                        }
                    } else if args.len() == 1 {
                        if let Some(v) = map.remove(&args[0]) {
                            Ok((v, true))
                        } else {
                            Err(format!("Line {}: KeyError", line))
                        }
                    } else {
                        Err(format!("Line {}: 'pop' expects 0 or 1 argument", line))
                    }
                }
                "update" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'update' expects 1 argument", line));
                    }
                    if let Value::Dict(other_arc) = &args[0] {
                        for (k, v) in other_arc.lock().unwrap().iter() {
                            map.insert(k.clone(), v.clone());
                        }
                        Ok((Value::Dict(map_arc.clone()), true))
                    } else {
                        Err(format!("Line {}: 'update' expects a dict", line))
                    }
                }
                "set" => {
                    if args.len() != 2 {
                        return Err(format!("Line {}: 'set' expects 2 arguments", line));
                    }
                    map.insert(args[0].clone(), args[1].clone());
                    Ok((Value::Dict(map_arc.clone()), true))
                }
                _ => Err(format!("Line {}: Undefined dict method '{}'", line, method)),
            }
        } else if let Value::String(s) = val {
            match method {
                "len" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'len' expects 0 arguments", line));
                    }
                    Ok((Value::Number(s.chars().count() as f64), false))
                }
                "capitalize" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'capitalize' expects 0 arguments", line));
                    }
                    let res = if let Some(f) = s.chars().next() {
                        f.to_uppercase().collect::<String>() + &s[f.len_utf8()..]
                    } else {
                        String::new()
                    };
                    Ok((Value::String(res), false))
                }
                "lower" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'lower' expects 0 arguments", line));
                    }
                    Ok((Value::String(s.to_lowercase()), false))
                }
                "upper" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'upper' expects 0 arguments", line));
                    }
                    Ok((Value::String(s.to_uppercase()), false))
                }
                "swapcase" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'swapcase' expects 0 arguments", line));
                    }
                    let res: String = s
                        .chars()
                        .map(|c| {
                            if c.is_lowercase() {
                                c.to_uppercase().to_string()
                            } else {
                                c.to_lowercase().to_string()
                            }
                        })
                        .collect();
                    Ok((Value::String(res), false))
                }
                "count" => {
                    if args.is_empty() {
                        Ok((Value::Number(s.chars().count() as f64), false))
                    } else if args.len() == 1 {
                        if let Value::String(sub) = &args[0] {
                            let cnt = if sub.is_empty() {
                                s.chars().count()
                            } else {
                                s.matches(sub).count()
                            };
                            Ok((Value::Number(cnt as f64), false))
                        } else {
                            Err(format!("Line {}: 'count' expects a string", line))
                        }
                    } else {
                        Err(format!("Line {}: 'count' expects 0 or 1 argument", line))
                    }
                }
                "index" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'index' expects 1 argument", line));
                    }
                    if let Value::String(sub) = &args[0] {
                        if let Some(idx) = s.find(sub) {
                            let char_idx = s[..idx].chars().count();
                            Ok((Value::Number(char_idx as f64), false))
                        } else {
                            Ok((Value::Nil, false))
                        }
                    } else {
                        Err(format!("Line {}: 'index' expects a string", line))
                    }
                }
                "trim" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'trim' expects 0 arguments", line));
                    }
                    Ok((Value::String(s.trim().to_string()), false))
                }
                "join" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'join' expects 1 argument", line));
                    }
                    if let Value::List(l_arc) = &args[0] {
                        let strings: Vec<String> = l_arc
                            .lock()
                            .unwrap()
                            .iter()
                            .map(|v| v.to_string())
                            .collect();
                        Ok((Value::String(strings.join(s)), false))
                    } else {
                        Err(format!("Line {}: 'join' expects a list", line))
                    }
                }
                "split" => {
                    if args.len() == 0 {
                        let parts: Vec<Value> = s
                            .split_whitespace()
                            .map(|p| Value::String(p.to_string()))
                            .collect();
                        Ok((Value::List(Arc::new(Mutex::new(parts))), false))
                    } else if args.len() == 1 {
                        if let Value::String(sep) = &args[0] {
                            let parts: Vec<Value> =
                                s.split(sep).map(|p| Value::String(p.to_string())).collect();
                            Ok((Value::List(Arc::new(Mutex::new(parts))), false))
                        } else {
                            Err(format!("Line {}: 'split' expects a string separator", line))
                        }
                    } else {
                        Err(format!("Line {}: 'split' expects 0 or 1 argument", line))
                    }
                }
                "replace" => {
                    if args.len() != 2 {
                        return Err(format!("Line {}: 'replace' expects 2 arguments", line));
                    }
                    if let (Value::String(old), Value::String(new)) = (&args[0], &args[1]) {
                        Ok((Value::String(s.replace(old, new)), false))
                    } else {
                        Err(format!("Line {}: 'replace' expects string arguments", line))
                    }
                }
                "startswith" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'startswith' expects 1 argument", line));
                    }
                    if let Value::String(sub) = &args[0] {
                        Ok((Value::Bool(s.starts_with(sub)), false))
                    } else {
                        Err(format!("Line {}: 'startswith' expects a string", line))
                    }
                }
                "endswith" => {
                    if args.len() != 1 {
                        return Err(format!("Line {}: 'endswith' expects 1 argument", line));
                    }
                    if let Value::String(sub) = &args[0] {
                        Ok((Value::Bool(s.ends_with(sub)), false))
                    } else {
                        Err(format!("Line {}: 'endswith' expects a string", line))
                    }
                }
                _ => Err(format!(
                    "Line {}: Undefined string method '{}'",
                    line, method
                )),
            }
        } else if let Value::Number(n_ref) = val {
            let n = *n_ref;
            match method {
                "abs" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'abs' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.abs()), false))
                }
                "neg" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'neg' expects 0 arguments", line));
                    }
                    Ok((Value::Number(-n), false))
                }
                "floor" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'floor' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.floor()), false))
                }
                "trunc" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'trunc' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.trunc()), false))
                }
                "ceil" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'ceil' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.ceil()), false))
                }
                "fract" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'fract' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.fract()), false))
                }
                "clamp" => {
                    if args.len() != 2 {
                        return Err(format!("Line {}: 'clamp' expects 2 arguments", line));
                    }
                    if let (Value::Number(min), Value::Number(max)) = (&args[0], &args[1]) {
                        Ok((Value::Number(n.clamp(*min, *max)), false))
                    } else {
                        Err(format!("Line {}: 'clamp' expects numbers", line))
                    }
                }
                "round" => {
                    if args.len() == 0 {
                        Ok((Value::Number(n.round()), false))
                    } else if args.len() == 1 {
                        if let Value::Number(places) = &args[0] {
                            let factor = 10.0_f64.powf(*places);
                            Ok((Value::Number((n * factor).round() / factor), false))
                        } else {
                            Err(format!("Line {}: 'round' expects a number", line))
                        }
                    } else {
                        Err(format!("Line {}: 'round' expects 0 or 1 argument", line))
                    }
                }
                "sqrt" => {
                    if args.len() != 0 {
                        return Err(format!("Line {}: 'sqrt' expects 0 arguments", line));
                    }
                    Ok((Value::Number(n.sqrt()), false))
                }
                _ => Err(format!(
                    "Line {}: Undefined number method '{}'",
                    line, method
                )),
            }
        } else if let Value::Image(img_data) = val {
            match method {
                "pixel" => {
                    if args.len() != 2 {
                        return Err(format!("Line {}: 'pixel' expects 2 arguments (x, y)", line));
                    }
                    let x = parse_coord(&args[0], "pixel", "x", line)?;
                    let y = parse_coord(&args[1], "pixel", "y", line)?;
                    let cached = self.get_image_rgba(img_data, line)?;
                    if x < 0
                        || y < 0
                        || (x as u32) >= cached.rgba.width()
                        || (y as u32) >= cached.rgba.height()
                    {
                        return Err(format!(
                            "Line {}: Coordinates ({}, {}) out of image bounds ({}x{})",
                            line,
                            x,
                            y,
                            cached.rgba.width(),
                            cached.rgba.height()
                        ));
                    }
                    let p = cached.rgba.get_pixel(x as u32, y as u32);
                    let hex = format!("{:02x}{:02x}{:02x}", p.0[0], p.0[1], p.0[2]);
                    Ok((Value::EnumVariant("Color".to_string(), hex, None), false))
                }
                "width" => {
                    if !args.is_empty() {
                        return Err(format!("Line {}: 'width' expects 0 arguments", line));
                    }
                    let cached = self.get_image_rgba(img_data, line)?;
                    Ok((Value::Number(cached.rgba.width() as f64), false))
                }
                "height" => {
                    if !args.is_empty() {
                        return Err(format!("Line {}: 'height' expects 0 arguments", line));
                    }
                    let cached = self.get_image_rgba(img_data, line)?;
                    Ok((Value::Number(cached.rgba.height() as f64), false))
                }
                "size" => {
                    if !args.is_empty() {
                        return Err(format!("Line {}: 'size' expects 0 arguments", line));
                    }
                    let cached = self.get_image_rgba(img_data, line)?;
                    Ok((
                        Value::List(Arc::new(Mutex::new(vec![
                            Value::Number(cached.rgba.width() as f64),
                            Value::Number(cached.rgba.height() as f64),
                        ]))),
                        false,
                    ))
                }
                "crop" => {
                    if args.len() != 4 {
                        return Err(format!(
                            "Line {}: 'crop' expects 4 arguments (x1, y1, x2, y2)",
                            line
                        ));
                    }
                    let x1 = parse_coord(&args[0], "crop", "x1", line)?;
                    let y1 = parse_coord(&args[1], "crop", "y1", line)?;
                    let x2 = parse_coord(&args[2], "crop", "x2", line)?;
                    let y2 = parse_coord(&args[3], "crop", "y2", line)?;

                    let cached = self.get_image_rgba(img_data, line)?;
                    let img_w = cached.rgba.width() as i64;
                    let img_h = cached.rgba.height() as i64;

                    let sx = (x1.min(x2) as i64).max(0);
                    let sy = (y1.min(y2) as i64).max(0);
                    let ex = (x1.max(x2) as i64 + 1).min(img_w);
                    let ey = (y1.max(y2) as i64 + 1).min(img_h);

                    let cw = ex - sx;
                    let ch = ey - sy;
                    if cw <= 0 || ch <= 0 {
                        return Err(format!(
                            "Line {}: 'crop' region is outside image bounds ({}x{})",
                            line, img_w, img_h
                        ));
                    }

                    let src_w = cached.rgba.width() as usize;
                    let src_raw = cached.rgba.as_raw();
                    let cw_u = cw as usize;
                    let ch_u = ch as usize;
                    let mut out_raw = vec![0u8; cw_u * ch_u * 4];
                    for r in 0..ch_u {
                        let src_off = (((sy as usize) + r) * src_w + (sx as usize)) * 4;
                        let dst_off = r * cw_u * 4;
                        out_raw[dst_off..dst_off + cw_u * 4]
                            .copy_from_slice(&src_raw[src_off..src_off + cw_u * 4]);
                    }

                    let out_rgba = image::RgbaImage::from_raw(cw as u32, ch as u32, out_raw)
                        .ok_or_else(|| {
                            format!("Line {}: Failed to construct cropped image", line)
                        })?;
                    Ok((
                        Value::Image(Arc::new(ImageData::from_rgba(out_rgba))),
                        false,
                    ))
                }
                "pixelsearch" => {
                    let cached = self.get_image_rgba(img_data, line)?;
                    let (sx, sy, w, h, color_val, tol_val) = match args.len() {
                        1 | 2 => (
                            0,
                            0,
                            cached.rgba.width() as i32,
                            cached.rgba.height() as i32,
                            &args[0],
                            args.get(1),
                        ),
                        5 | 6 => {
                            let x1 = parse_coord(&args[0], "pixelsearch", "x1", line)?;
                            let y1 = parse_coord(&args[1], "pixelsearch", "y1", line)?;
                            let x2 = parse_coord(&args[2], "pixelsearch", "x2", line)?;
                            let y2 = parse_coord(&args[3], "pixelsearch", "y2", line)?;
                            let w = (x1 as i64 - x2 as i64)
                                .abs()
                                .saturating_add(1)
                                .min(i32::MAX as i64) as i32;
                            let h = (y1 as i64 - y2 as i64)
                                .abs()
                                .saturating_add(1)
                                .min(i32::MAX as i64) as i32;
                            (x1.min(x2), y1.min(y2), w, h, &args[4], args.get(5))
                        }
                        _ => {
                            return Err(format!(
                                "Line {}: 'pixelsearch' expects 5 or 6 arguments (or 1 or 2 for full image)",
                                line
                            ));
                        }
                    };

                    let (tr, tg, tb) =
                        extract_color_rgb(color_val, "pixelsearch", None, false, line)?;
                    let tol = match tol_val {
                        Some(Value::Number(n)) if n.is_finite() => n.clamp(0.0, 255.0) as u8,
                        Some(_) => {
                            return Err(format!(
                                "Line {}: 'pixelsearch' tolerance must be a finite number",
                                line
                            ));
                        }
                        None => 0u8,
                    };

                    match search_image_pixels(&cached.rgba, sx, sy, w, h, tr, tg, tb, tol) {
                        Some((fx, fy)) => Ok((
                            Value::List(Arc::new(Mutex::new(vec![
                                Value::Number(fx as f64),
                                Value::Number(fy as f64),
                            ]))),
                            false,
                        )),
                        None => Ok((Value::Nil, false)),
                    }
                }
                "imgsearch" => {
                    let haystack = self.get_image_rgba(img_data, line)?;
                    let (sx, sy, w, h, needle_val, tol_val) = match args.len() {
                        1 | 2 => (
                            0,
                            0,
                            haystack.rgba.width() as i32,
                            haystack.rgba.height() as i32,
                            &args[0],
                            args.get(1),
                        ),
                        5 | 6 => {
                            let x1 = parse_coord(&args[0], "imgsearch", "x1", line)?;
                            let y1 = parse_coord(&args[1], "imgsearch", "y1", line)?;
                            let x2 = parse_coord(&args[2], "imgsearch", "x2", line)?;
                            let y2 = parse_coord(&args[3], "imgsearch", "y2", line)?;
                            let w = (x1 as i64 - x2 as i64)
                                .abs()
                                .saturating_add(1)
                                .min(i32::MAX as i64) as i32;
                            let h = (y1 as i64 - y2 as i64)
                                .abs()
                                .saturating_add(1)
                                .min(i32::MAX as i64) as i32;
                            (x1.min(x2), y1.min(y2), w, h, &args[4], args.get(5))
                        }
                        _ => {
                            return Err(format!(
                                "Line {}: 'imgsearch' expects 5 or 6 arguments (or 1 or 2 for full image)",
                                line
                            ));
                        }
                    };

                    let needle_data = match needle_val {
                        Value::Image(data) => data,
                        _ => {
                            return Err(format!(
                                "Line {}: 'imgsearch' expects an Image enum",
                                line
                            ));
                        }
                    };
                    let tol = match tol_val {
                        Some(Value::Number(n)) if n.is_finite() => n.clamp(0.0, 255.0) as u8,
                        Some(_) => {
                            return Err(format!(
                                "Line {}: 'imgsearch' tolerance must be a finite number",
                                line
                            ));
                        }
                        None => 0u8,
                    };

                    let needle = self.get_image_rgba(needle_data, line)?;
                    match search_image_in_image(&haystack.rgba, sx, sy, w, h, &needle, tol) {
                        Some((fx, fy)) => Ok((
                            Value::List(Arc::new(Mutex::new(vec![
                                Value::Number(fx as f64),
                                Value::Number(fy as f64),
                            ]))),
                            false,
                        )),
                        None => Ok((Value::Nil, false)),
                    }
                }
                _ => Err(format!(
                    "Line {}: Undefined Image method '{}'",
                    line, method
                )),
            }
        } else if let Value::EnumVariant(enum_name, _, _) = val {
            if enum_name == "Color" || enum_name == "Background" {
                match method {
                    "rgb" => {
                        if !args.is_empty() {
                            return Err(format!("Line {}: 'rgb' expects 0 arguments", line));
                        }
                        let (r, g, b) = extract_color_rgb(val, "rgb", None, true, line)?;
                        Ok((
                            Value::List(Arc::new(Mutex::new(vec![
                                Value::Number(r as f64),
                                Value::Number(g as f64),
                                Value::Number(b as f64),
                            ]))),
                            false,
                        ))
                    }
                    _ => Err(format!(
                        "Line {}: Undefined {} method '{}'",
                        line, enum_name, method
                    )),
                }
            } else {
                Err(format!(
                    "Line {}: Undefined method '{}' for enum variant",
                    line, method
                ))
            }
        } else {
            Err(format!("Line {}: Method call on an invalid value", line))
        }
    }

    fn execute_stmt(&mut self, stmt: &Stmt) -> Result<Signal, String> {
        match stmt {
            Stmt::Expr(expr) => {
                self.eval_expr(expr)?;
                Ok(Signal::Empty)
            }
            Stmt::Let(name, expr, line) => {
                let val = self.eval_expr(expr)?;
                if let Err(e) = self.env.define(name.clone(), val, false) {
                    return Err(format!("Line {}: {}", line, e));
                }
                Ok(Signal::Empty)
            }
            Stmt::Const(name, expr, line) => {
                let val = self.eval_expr(expr)?;
                if let Err(e) = self.env.define(name.clone(), val, true) {
                    return Err(format!("Line {}: {}", line, e));
                }
                Ok(Signal::Empty)
            }
            Stmt::Assign(target, expr, _) => {
                let val = self.eval_expr(expr)?;
                self.assign_expr(target, val)?;
                Ok(Signal::Empty)
            }
            Stmt::AssignOp(target, op, expr, line) => {
                let right_val = self.eval_expr(expr)?;
                let left_val = self.eval_expr(target)?;
                let new_val = self.eval_binary_op(&left_val, op, &right_val, *line)?;
                self.assign_expr(target, new_val)?;
                Ok(Signal::Empty)
            }
            Stmt::If(cond, then_b, elifs, else_b) => {
                let cond_val = self.eval_expr(cond)?;
                if cond_val.is_truthy() {
                    return self.exec_block(then_b);
                }
                for (elif_cond, elif_b) in elifs {
                    let elif_val = self.eval_expr(elif_cond)?;
                    if elif_val.is_truthy() {
                        return self.exec_block(elif_b);
                    }
                }
                if let Some(e_b) = else_b {
                    return self.exec_block(e_b);
                }
                Ok(Signal::Empty)
            }
            Stmt::Loop(count_expr, body, line) => {
                let max_iterations = if let Some(expr) = count_expr {
                    let val = self.eval_expr(expr)?;
                    if let Value::Number(n) = val {
                        if n < 0.0 {
                            return Err(format!("Line {}: Loop count cannot be negative", line));
                        }
                        Some(n.trunc() as u64)
                    } else {
                        return Err(format!("Line {}: Loop count must be a number", line));
                    }
                } else {
                    None
                };

                let mut i = 0;
                loop {
                    if let Some(max) = max_iterations {
                        if i >= max {
                            break;
                        }
                    }
                    i += 1;

                    if self.should_exit || self.cancel_token.load(Ordering::Relaxed) {
                        self.should_exit = true;
                        break;
                    }
                    match self.exec_block(body)? {
                        Signal::Break => break,
                        Signal::Continue => continue,
                        Signal::Return(v) => return Ok(Signal::Return(v)),
                        Signal::Empty => continue,
                    }
                }
                Ok(Signal::Empty)
            }
            Stmt::While(cond, body) => {
                loop {
                    if self.should_exit || self.cancel_token.load(Ordering::Relaxed) {
                        self.should_exit = true;
                        break;
                    }

                    let cond_val = self.eval_expr(cond)?;
                    if !cond_val.is_truthy() {
                        break;
                    }

                    match self.exec_block(body)? {
                        Signal::Break => break,
                        Signal::Continue => continue,
                        Signal::Return(v) => return Ok(Signal::Return(v)),
                        Signal::Empty => continue,
                    }
                }
                Ok(Signal::Empty)
            }
            Stmt::For(name, expr, body, line) => {
                let iterable_val = self.eval_expr(expr)?;
                let items: Vec<Value> = match iterable_val {
                    Value::List(l) => l.lock().unwrap().clone(),
                    Value::String(s) => s.chars().map(|c| Value::String(c.to_string())).collect(),
                    Value::Dict(d) => d.lock().unwrap().keys().cloned().collect(),
                    _ => return Err(format!("Line {}: TypeError: value is not iterable", line)),
                };

                self.env.push();
                let _ = self.env.define(name.clone(), Value::Nil, false);
                for item in items {
                    if self.should_exit || self.cancel_token.load(Ordering::Relaxed) {
                        self.should_exit = true;
                        break;
                    }
                    let _ = self.env.assign(name, item);
                    let block_res = self.exec_block(body);
                    match block_res {
                        Ok(Signal::Break) => break,
                        Ok(Signal::Continue) => continue,
                        Ok(Signal::Return(v)) => {
                            self.env.pop();
                            return Ok(Signal::Return(v));
                        }
                        Ok(Signal::Empty) => continue,
                        Err(e) => {
                            self.env.pop();
                            return Err(e);
                        }
                    }
                }
                self.env.pop();
                Ok(Signal::Empty)
            }
            Stmt::Try(try_b, catch_b) => {
                self.try_depth += 1;
                let res = self.exec_block(try_b);
                self.try_depth -= 1;

                match res {
                    Ok(signal) => Ok(signal),
                    Err(_) => self.exec_block(catch_b),
                }
            }
            Stmt::Async(body, _) => {
                let async_env = Environment {
                    scopes: self.env.scopes.clone(),
                };

                let tx_clone = self.tx.clone();
                let cancel_token_clone = Arc::clone(&self.cancel_token);
                let focus_token_clone = Arc::clone(&self.focus_token);
                let display_size_clone = Arc::clone(&self.display_size);
                let body_clone = body.clone();

                let output_clone = Arc::clone(&self.output);
                let errors_clone = Arc::clone(&self.errors);
                let caret_clone = Arc::clone(&self.caret);
                let next_rng_state = fresh_rng_seed();
                let macro_rel_path_clone = self.macro_rel_path.clone();
                let start_time = self.start_time;
                let img_cache = Arc::clone(&self.img_cache);

                std::thread::spawn(move || {
                    let (_, dummy_rx) = std::sync::mpsc::channel();
                    let mut async_interp = Interpreter {
                        output: output_clone,
                        errors: errors_clone,
                        caret: caret_clone,
                        tx: tx_clone,
                        input_rx: dummy_rx,
                        should_exit: false,
                        env: async_env,
                        cancel_token: cancel_token_clone,
                        focus_token: focus_token_clone,
                        display_size: display_size_clone,
                        rng_state: next_rng_state,
                        macro_rel_path: macro_rel_path_clone,
                        try_depth: 0,
                        last_output_time: std::time::Instant::now(),
                        start_time,
                        img_cache,
                    };

                    let _ = async_interp.exec_block(&body_clone);
                    async_interp.send_output(true);
                });

                Ok(Signal::Empty)
            }
            Stmt::Break(_) => Ok(Signal::Break),
            Stmt::Continue(_) => Ok(Signal::Continue),
            Stmt::Pass(_) => Ok(Signal::Empty),
            Stmt::Fn(name, params, body, line) => {
                let func_def = Arc::new(FunctionDef {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                });
                if let Err(e) = self
                    .env
                    .define(name.clone(), Value::Function(func_def), true)
                {
                    return Err(format!("Line {}: {}", line, e));
                }
                Ok(Signal::Empty)
            }
            Stmt::Return(expr, _) => {
                let val = if let Some(e) = expr {
                    self.eval_expr(e)?
                } else {
                    Value::Nil
                };
                Ok(Signal::Return(val))
            }
        }
    }

    fn eval_binary_op(
        &mut self,
        left: &Value,
        op: &BinaryOp,
        right: &Value,
        line: usize,
    ) -> Result<Value, String> {
        match (left, right) {
            (Value::Number(ln), Value::Number(rn)) => match op {
                BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
                | BinaryOp::Shl
                | BinaryOp::Shr => {
                    if !ln.is_finite() || !rn.is_finite() {
                        return Err(format!(
                            "Line {}: Bitwise operands must be finite numbers",
                            line
                        ));
                    }
                    let a = ln.trunc() as i64;
                    let b = rn.trunc() as i64;
                    let res = match op {
                        BinaryOp::BitAnd => (a & b) as f64,
                        BinaryOp::BitOr => (a | b) as f64,
                        BinaryOp::BitXor => (a ^ b) as f64,
                        BinaryOp::Shl => {
                            if b < 0 {
                                return Err(format!("Line {}: Negative shift count", line));
                            } else if b >= 64 {
                                0.0
                            } else {
                                (a.wrapping_shl(b as u32)) as f64
                            }
                        }
                        BinaryOp::Shr => {
                            if b < 0 {
                                return Err(format!("Line {}: Negative shift count", line));
                            } else if b >= 64 {
                                if a < 0 { -1.0 } else { 0.0 }
                            } else {
                                (a >> (b as u32)) as f64
                            }
                        }
                        _ => unreachable!(),
                    };
                    Ok(Value::Number(res))
                }
                BinaryOp::Add => Ok(Value::Number(ln + rn)),
                BinaryOp::Sub => Ok(Value::Number(ln - rn)),
                BinaryOp::Mul => Ok(Value::Number(ln * rn)),
                BinaryOp::Div => {
                    if *rn == 0.0 {
                        Err(format!("Line {}: Division by zero", line))
                    } else {
                        Ok(Value::Number(ln / rn))
                    }
                }
                BinaryOp::Mod => {
                    if *rn == 0.0 {
                        Err(format!("Line {}: Modulo by zero", line))
                    } else {
                        Ok(Value::Number(ln % rn))
                    }
                }
                BinaryOp::Pow => Ok(Value::Number(ln.powf(*rn))),
                BinaryOp::EqEq => Ok(Value::Bool(ln == rn)),
                BinaryOp::NotEq => Ok(Value::Bool(ln != rn)),
                BinaryOp::Less => Ok(Value::Bool(ln < rn)),
                BinaryOp::Greater => Ok(Value::Bool(ln > rn)),
                BinaryOp::LessEq => Ok(Value::Bool(ln <= rn)),
                BinaryOp::GreaterEq => Ok(Value::Bool(ln >= rn)),
                _ => Err(format!("Line {}: Unsupported number operation", line)),
            },
            (Value::Bool(lb), Value::Bool(rb)) => match op {
                BinaryOp::EqEq => Ok(Value::Bool(lb == rb)),
                BinaryOp::NotEq => Ok(Value::Bool(lb != rb)),
                _ => Err(format!("Line {}: Unsupported boolean operation", line)),
            },
            (Value::String(ls), right) if *op == BinaryOp::Add => {
                Ok(Value::String(format!("{}{}", ls, right)))
            }
            (left, Value::String(rs)) if *op == BinaryOp::Add => {
                Ok(Value::String(format!("{}{}", left, rs)))
            }
            (Value::String(ls), Value::String(rs)) => match op {
                BinaryOp::EqEq => Ok(Value::Bool(ls == rs)),
                BinaryOp::NotEq => Ok(Value::Bool(ls != rs)),
                _ => Err(format!("Line {}: Unsupported string operation", line)),
            },
            (Value::String(ls), Value::Number(rn)) => match op {
                BinaryOp::Mul => {
                    let count = *rn as i64;
                    if count < 0 {
                        return Err(format!(
                            "Line {}: Cannot multiply string by a negative number",
                            line
                        ));
                    }
                    if count > 1_000_000 {
                        return Err(format!(
                            "Line {}: String multiplication exceeds size limit",
                            line
                        ));
                    }
                    Ok(Value::String(ls.repeat(count as usize)))
                }
                _ => Err(format!("Line {}: Unsupported string operation", line)),
            },
            (Value::Number(ln), Value::String(rs)) => match op {
                BinaryOp::Mul => {
                    let count = *ln as i64;
                    if count < 0 {
                        return Err(format!(
                            "Line {}: Cannot multiply string by a negative number",
                            line
                        ));
                    }
                    if count > 1_000_000 {
                        return Err(format!(
                            "Line {}: String multiplication exceeds size limit",
                            line
                        ));
                    }
                    Ok(Value::String(rs.repeat(count as usize)))
                }
                _ => Err(format!("Line {}: Unsupported string operation", line)),
            },
            _ => {
                if *op == BinaryOp::EqEq {
                    Ok(Value::Bool(left == right))
                } else if *op == BinaryOp::NotEq {
                    Ok(Value::Bool(left != right))
                } else {
                    Err(format!("Line {}: Unsupported operands for {:?}", line, op))
                }
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::String(s) => Ok(Value::String(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Nil => Ok(Value::Nil),
            Expr::FormatString(parts) => {
                use std::fmt::Write;
                let mut result = String::with_capacity(64);
                for part in parts {
                    match part {
                        StringPart::Text(t) => result.push_str(t),
                        StringPart::Expr(e) => {
                            let val = self.eval_expr(e)?;
                            match val {
                                Value::String(ref s) => result.push_str(s),
                                Value::Number(n) => {
                                    let _ = write!(result, "{}", n);
                                }
                                Value::Bool(b) => result.push_str(if b { "True" } else { "False" }),
                                _ => {
                                    let _ = write!(result, "{}", val);
                                }
                            }
                        }
                    }
                }
                Ok(Value::String(result))
            }
            Expr::List(items) => {
                let mut vec = Vec::with_capacity(items.len());
                for item in items {
                    vec.push(self.eval_expr(item)?);
                }
                Ok(Value::List(Arc::new(Mutex::new(vec))))
            }
            Expr::Dict(items) => {
                let mut map = HashMap::with_capacity(items.len());
                for (k_expr, v_expr) in items {
                    let k_val = self.eval_expr(k_expr)?;
                    let v_val = self.eval_expr(v_expr)?;
                    map.insert(k_val, v_val);
                }
                Ok(Value::Dict(Arc::new(Mutex::new(map))))
            }
            Expr::Ident(name, line) => {
                if let Some(val) = self.env.get(name) {
                    Ok(val)
                } else {
                    Err(format!("Line {}: Undefined variable '{}'", line, name))
                }
            }
            Expr::StaticAccess(left, prop, line) => {
                let left_val = self.eval_expr(left)?;
                if let Value::BuiltinEnum(enum_name) = left_val {
                    if enum_name == "Key" {
                        if !crate::engine::core::is_valid_key_variant(&prop) {
                            return Err(format!(
                                "Line {}: Invalid variant '{}' for enum 'Key'",
                                line, prop
                            ));
                        }
                    } else if enum_name == "Color" || enum_name == "Background" {
                        if crate::theme::themecore::parse_color(&prop).is_err() {
                            return Err(format!("Line {}: Invalid color variant '{}'", line, prop));
                        }
                    } else if enum_name == "Modifier" {
                        if !crate::engine::core::is_valid_modifier_variant(&prop) {
                            return Err(format!(
                                "Line {}: Invalid variant '{}' for enum 'Modifier'",
                                line, prop
                            ));
                        }
                    }
                    if enum_name == "Image" {
                        return Ok(Value::Image(Arc::new(ImageData::from_b64(prop.clone()))));
                    }
                    Ok(Value::EnumVariant(enum_name, prop.clone(), None))
                } else {
                    Err(format!(
                        "Line {}: Static access '::' is only supported on enums",
                        line
                    ))
                }
            }
            Expr::Index(left, index_expr, line) => {
                let left_val = self.eval_expr(left)?;
                let index_val = self.eval_expr(index_expr)?;
                if let Value::List(vec_arc) = left_val {
                    if let Value::Number(n) = index_val {
                        if n < 0.0 {
                            return Err(format!("Line {}: List index cannot be negative", line));
                        }
                        if n.fract() != 0.0 {
                            return Err(format!("Line {}: List index must be an integer", line));
                        }
                        let idx = n as usize;
                        let vec = vec_arc.lock().unwrap();
                        if idx < vec.len() {
                            Ok(vec[idx].clone())
                        } else {
                            Err(format!("Line {}: Index out of bounds", line))
                        }
                    } else {
                        Err(format!("Line {}: List index must be a number", line))
                    }
                } else if let Value::Dict(map_arc) = left_val {
                    if let Some(v) = map_arc.lock().unwrap().get(&index_val) {
                        Ok(v.clone())
                    } else {
                        Ok(Value::Nil)
                    }
                } else if let Value::String(s) = left_val {
                    if let Value::Number(n) = index_val {
                        if !n.is_finite() || n.fract() != 0.0 {
                            return Err(format!("Line {}: String index must be an integer", line));
                        }
                        if n < 0.0 {
                            return Err(format!("Line {}: String index cannot be negative", line));
                        }
                        let idx = n as usize;
                        if let Some(ch) = s.chars().nth(idx) {
                            Ok(Value::String(ch.to_string()))
                        } else {
                            Err(format!("Line {}: String index out of bounds", line))
                        }
                    } else {
                        Err(format!("Line {}: String index must be a number", line))
                    }
                } else {
                    Err(format!(
                        "Line {}: Cannot index into non-list/dict/string",
                        line
                    ))
                }
            }
            Expr::MethodCall(left, method, args, line) => {
                let mut eval_args = Vec::with_capacity(args.len());
                for (kw_opt, arg) in args {
                    if kw_opt.is_some() {
                        return Err(format!(
                            "Line {}: keyword arguments not supported in method calls",
                            line
                        ));
                    }
                    eval_args.push(self.eval_expr(arg)?);
                }
                let mut left_val = self.eval_expr(left)?;

                if let Value::BuiltinEnum(enum_name) = &left_val {
                    if enum_name == "Key" {
                        if !crate::engine::core::is_valid_key_variant(&method) {
                            return Err(format!(
                                "Line {}: Invalid variant '{}' for enum 'Key'",
                                line, method
                            ));
                        }
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: Enum variant constructor expects exactly 1 argument",
                                line
                            ));
                        }
                        return Ok(Value::EnumVariant(
                            enum_name.clone(),
                            method.clone(),
                            Some(Box::new(eval_args[0].clone())),
                        ));
                    } else if enum_name == "Color" || enum_name == "Background" {
                        if crate::theme::themecore::parse_color(&method).is_err() {
                            return Err(format!(
                                "Line {}: Invalid color variant '{}'",
                                line, method
                            ));
                        }
                        if !eval_args.is_empty() {
                            return Err(format!(
                                "Line {}: {} variant does not take arguments",
                                line, enum_name
                            ));
                        }
                        return Ok(Value::EnumVariant(enum_name.clone(), method.clone(), None));
                    } else if enum_name == "Modifier" {
                        if !crate::engine::core::is_valid_modifier_variant(&method) {
                            return Err(format!(
                                "Line {}: Invalid variant '{}' for enum 'Modifier'",
                                line, method
                            ));
                        }
                        if !eval_args.is_empty() {
                            return Err(format!(
                                "Line {}: Modifier variant does not take arguments",
                                line
                            ));
                        }
                        return Ok(Value::EnumVariant(enum_name.clone(), method.clone(), None));
                    } else if enum_name == "Image" {
                        if !eval_args.is_empty() {
                            return Err(format!(
                                "Line {}: Image variant does not take arguments",
                                line
                            ));
                        }
                        return Ok(Value::Image(Arc::new(ImageData::from_b64(method.clone()))));
                    }
                }

                let (res, _is_mutated) =
                    self.apply_method(&mut left_val, method, eval_args, *line)?;
                Ok(res)
            }
            Expr::Not(expr, _) => {
                let val = self.eval_expr(expr)?;
                Ok(Value::Bool(!val.is_truthy()))
            }
            Expr::BitNot(expr, line) => {
                let val = self.eval_expr(expr)?;
                if let Value::Number(n) = val {
                    if !n.is_finite() {
                        return Err(format!("Line {}: Bitwise '~' operand must be finite", line));
                    }
                    Ok(Value::Number((!(n.trunc() as i64)) as f64))
                } else {
                    Err(format!("Line {}: Bitwise '~' expects a Number", line))
                }
            }
            Expr::Match(expr, branches, default_branch, _) => {
                let match_val = self.eval_expr(expr)?;
                for (pat_expr, body) in branches {
                    let pat_val = self.eval_expr(pat_expr)?;
                    if match_val == pat_val {
                        return self.exec_match_block(body);
                    }
                }
                if let Some(body) = default_branch {
                    return self.exec_match_block(body);
                }
                Ok(Value::Nil)
            }
            Expr::Binary(left, op, right, line) => {
                if *op == BinaryOp::And {
                    let l = self.eval_expr(left)?;
                    if !l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                } else if *op == BinaryOp::Or {
                    let l = self.eval_expr(left)?;
                    if l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                }

                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                self.eval_binary_op(&l, op, &r, *line)
            }
            Expr::Call(name, args, line) => {
                let mut eval_args = Vec::with_capacity(args.len());
                for (kw_opt, arg) in args {
                    eval_args.push((kw_opt.clone(), self.eval_expr(arg)?));
                }

                match name.as_str() {
                    "print" | "println" => {
                        let mut combined = String::new();
                        for (i, (_, arg)) in eval_args.iter().enumerate() {
                            if i > 0 {
                                combined.push(' ');
                            }
                            combined.push_str(&arg.to_string());
                        }

                        if name == "println" {
                            combined.push('\n');
                        }

                        self.write_to_output(&combined);
                        self.send_output(false);
                        return Ok(Value::Nil);
                    }
                    "sleep" | "sleepaccurate" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 1 argument",
                                line, name
                            ));
                        }
                        if let Value::Number(ms) = eval_args[0].1 {
                            if ms < 0.0 || !ms.is_finite() {
                                return Err(format!(
                                    "Line {}: '{}' time cannot be negative or infinite",
                                    line, name
                                ));
                            }

                            self.send_output(true);

                            let dur = std::time::Duration::from_secs_f64(ms / 1000.0);
                            let target = std::time::Instant::now() + dur;

                            loop {
                                if self.cancel_token.load(Ordering::Relaxed) {
                                    self.should_exit = true;
                                    return Ok(Value::Nil);
                                }

                                let now = std::time::Instant::now();
                                if now >= target {
                                    break;
                                }

                                let remaining = target - now;

                                if name == "sleepaccurate" {
                                    if remaining > std::time::Duration::from_millis(2) {
                                        let safe_sleep = remaining
                                            .saturating_sub(std::time::Duration::from_millis(2));
                                        let chunk =
                                            safe_sleep.min(std::time::Duration::from_millis(10));
                                        std::thread::sleep(chunk);
                                    } else {
                                        std::hint::spin_loop();
                                    }
                                } else {
                                    let chunk = remaining.min(std::time::Duration::from_millis(10));
                                    std::thread::sleep(chunk);
                                }
                            }
                            return Ok(Value::Nil);
                        } else {
                            return Err(format!("Line {}: '{}' expects a number", line, name));
                        }
                    }
                    "exit" => {
                        if eval_args.len() != 0 {
                            return Err(format!("Line {}: 'exit' expects 0 arguments", line));
                        }
                        self.should_exit = true;
                        self.cancel_token.store(true, Ordering::Relaxed);
                        return Ok(Value::Nil);
                    }
                    "range" => {
                        let (start, stop, step) =
                            self.parse_range_args(&eval_args, "range", *line)?;

                        let mut items = Vec::new();
                        let mut curr = start;
                        if step > 0.0 {
                            while curr < stop {
                                items.push(Value::Number(curr));
                                curr += step;
                            }
                        } else {
                            while curr > stop {
                                items.push(Value::Number(curr));
                                curr += step;
                            }
                        }
                        return Ok(Value::List(Arc::new(Mutex::new(items))));
                    }
                    "random" => {
                        let (start, stop, step) =
                            self.parse_range_args(&eval_args, "random", *line)?;

                        let ratio = (stop - start) / step;
                        if !ratio.is_finite() || ratio <= 0.0 {
                            return Err(format!("Line {}: 'random' empty range", line));
                        }

                        let steps = (ratio - 1e-12 * ratio.max(1.0)).ceil().max(1.0);
                        let rand_bits = self.next_rand_u64();
                        let r = (rand_bits >> 11) as f64 / (1u64 << 53) as f64;
                        let choice = (r * steps).floor().min(steps - 1.0);

                        return Ok(Value::Number(start + choice * step));
                    }
                    "input" => {
                        if !eval_args.is_empty() {
                            let prompt = eval_args[0].1.to_string();
                            self.write_to_output(&prompt);
                        }
                        self.send_output(true);

                        if self.tx.send(crate::EngineMessage::InputRequest).is_err() {
                            self.should_exit = true;
                            self.cancel_token.store(true, Ordering::Relaxed);
                            return Ok(Value::Nil);
                        }

                        let result = loop {
                            if self.cancel_token.load(Ordering::Relaxed) {
                                self.should_exit = true;
                                return Ok(Value::Nil);
                            }
                            if let Ok(line_in) = self
                                .input_rx
                                .recv_timeout(std::time::Duration::from_millis(16))
                            {
                                break line_in;
                            }
                        };

                        self.write_to_output(&result);

                        return Ok(Value::String(result));
                    }
                    "len" => {
                        if eval_args.len() != 1 {
                            return Err(format!("Line {}: 'len' expects exactly 1 argument", line));
                        }
                        match &eval_args[0].1 {
                            Value::String(s) => return Ok(Value::Number(s.chars().count() as f64)),
                            Value::List(l) => {
                                return Ok(Value::Number(l.lock().unwrap().len() as f64));
                            }
                            Value::Dict(d) => {
                                return Ok(Value::Number(d.lock().unwrap().len() as f64));
                            }
                            _ => {
                                return Err(format!(
                                    "Line {}: 'len' is not supported for this type",
                                    line
                                ));
                            }
                        }
                    }
                    "max" | "min" => {
                        if eval_args.is_empty() {
                            return Err(format!(
                                "Line {}: '{}' expects at least 1 argument",
                                line, name
                            ));
                        }

                        let items = if eval_args.len() == 1 {
                            match &eval_args[0].1 {
                                Value::List(l) => l.lock().unwrap().clone(),
                                Value::String(s) => {
                                    s.chars().map(|c| Value::String(c.to_string())).collect()
                                }
                                _ => {
                                    return Err(format!(
                                        "Line {}: '{}' argument is an empty sequence or not iterable",
                                        line, name
                                    ));
                                }
                            }
                        } else {
                            eval_args.into_iter().map(|(_, v)| v).collect()
                        };

                        if items.is_empty() {
                            return Err(format!(
                                "Line {}: '{}' argument is an empty sequence",
                                line, name
                            ));
                        }

                        let first = &items[0];
                        if let Value::Number(_) = first {
                            let mut best = if let Value::Number(n) = first {
                                *n
                            } else {
                                0.0
                            };
                            for item in items.iter().skip(1) {
                                if let Value::Number(n) = item {
                                    if name == "max" {
                                        if *n > best {
                                            best = *n;
                                        }
                                    } else {
                                        if *n < best {
                                            best = *n;
                                        }
                                    }
                                } else {
                                    return Err(format!(
                                        "Line {}: '{}' called with mixed types",
                                        line, name
                                    ));
                                }
                            }
                            return Ok(Value::Number(best));
                        } else if let Value::String(_) = first {
                            let mut best = if let Value::String(s) = first {
                                s.clone()
                            } else {
                                String::new()
                            };
                            for item in items.iter().skip(1) {
                                if let Value::String(s) = item {
                                    if name == "max" {
                                        if s > &best {
                                            best = s.clone();
                                        }
                                    } else {
                                        if s < &best {
                                            best = s.clone();
                                        }
                                    }
                                } else {
                                    return Err(format!(
                                        "Line {}: '{}' called with mixed types",
                                        line, name
                                    ));
                                }
                            }
                            return Ok(Value::String(best));
                        } else {
                            return Err(format!(
                                "Line {}: '{}' only supports numbers and strings",
                                line, name
                            ));
                        }
                    }
                    "exec" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'exec' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::String(cmd_str) = &eval_args[0].1 {
                            let mut cmd = if cfg!(target_os = "windows") {
                                let mut c = std::process::Command::new("powershell");
                                c.args(["-NoProfile", "-Command", cmd_str]);
                                c
                            } else {
                                let mut c = std::process::Command::new("sh");
                                c.args(["-c", cmd_str]);
                                c
                            };

                            #[cfg(target_os = "windows")]
                            {
                                use std::os::windows::process::CommandExt;
                                cmd.creation_flags(0x08000000);
                            }

                            match cmd.output() {
                                Ok(out) => {
                                    let mut result =
                                        String::from_utf8_lossy(&out.stdout).into_owned();
                                    let stderr = String::from_utf8_lossy(&out.stderr);
                                    if !stderr.is_empty() {
                                        if !result.is_empty() && !result.ends_with('\n') {
                                            result.push('\n');
                                        }
                                        result.push_str(&stderr);
                                    }
                                    return Ok(Value::String(result.trim_end().to_string()));
                                }
                                Err(e) => {
                                    return Err(format!(
                                        "Line {}: Failed to execute command: {}",
                                        line, e
                                    ));
                                }
                            }
                        } else {
                            return Err(format!("Line {}: 'exec' expects a string", line));
                        }
                    }
                    "onlinux" => {
                        if !eval_args.is_empty() {
                            return Err(format!("Line {}: 'onlinux' expects 0 arguments", line));
                        }
                        return Ok(Value::Bool(cfg!(target_os = "linux")));
                    }
                    "onwindows" => {
                        if !eval_args.is_empty() {
                            return Err(format!("Line {}: 'onwindows' expects 0 arguments", line));
                        }
                        return Ok(Value::Bool(cfg!(target_os = "windows")));
                    }
                    "isdown" | "isup" | "isdownfocus" | "isupfocus" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 1 argument",
                                line, name
                            ));
                        }

                        let key_str = match variant_to_key_str(&eval_args[0].1) {
                            Ok(s) => s,
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        };

                        let is_focus_cmd = name.ends_with("focus");
                        let has_macro_focus = self.focus_token.load(Ordering::Relaxed);

                        if is_focus_cmd && !has_macro_focus {
                            return Ok(Value::Bool(false));
                        }

                        let is_down = if is_focus_cmd {
                            match check_key_down_focus(&key_str) {
                                Ok(b) => b,
                                Err(e) => return Err(format!("Line {}: {}", line, e)),
                            }
                        } else {
                            match check_key_down(&key_str) {
                                Ok(b) => b,
                                Err(e) => return Err(format!("Line {}: {}", line, e)),
                            }
                        };

                        if name.starts_with("isdown") {
                            return Ok(Value::Bool(is_down));
                        } else {
                            return Ok(Value::Bool(!is_down));
                        }
                    }
                    "interrupt" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'interrupt' expects exactly 1 argument",
                                line
                            ));
                        }

                        let key_str = match variant_to_key_str(&eval_args[0].1) {
                            Ok(s) => s,
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        };

                        self.send_output(true);

                        loop {
                            if self.cancel_token.load(Ordering::Relaxed) {
                                self.should_exit = true;
                                return Ok(Value::Nil);
                            }

                            match check_key_down(&key_str) {
                                Ok(true) => break,
                                Ok(false) => {}
                                Err(e) => return Err(format!("Line {}: {}", line, e)),
                            }

                            std::thread::sleep(std::time::Duration::from_millis(10));
                        }

                        return Ok(Value::Nil);
                    }
                    "keydown" | "keyup" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 1 argument",
                                line, name
                            ));
                        }

                        let key_str = match variant_to_key_str(&eval_args[0].1) {
                            Ok(s) => s,
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        };

                        let is_down = name == "keydown";
                        if let Err(e) = simulate_key(&key_str, is_down) {
                            return Err(format!("Line {}: {}", line, e));
                        }
                        return Ok(Value::Nil);
                    }
                    "write" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'write' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::String(text) = &eval_args[0].1 {
                            if let Err(e) = simulate_write(text) {
                                return Err(format!("Line {}: {}", line, e));
                            }
                            return Ok(Value::Nil);
                        } else {
                            return Err(format!("Line {}: 'write' expects a string", line));
                        }
                    }
                    "mousex" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'mousex' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let (x, _) =
                            get_mouse_pos().map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Number(x as f64));
                    }
                    "mousey" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'mousey' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let (_, y) =
                            get_mouse_pos().map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Number(y as f64));
                    }
                    "mousedelta" => {
                        INIT_MOUSE.call_once(start_mouse_tracker);
                        if MOUSE_TRACKER_FAILED.load(Ordering::Relaxed) {
                            #[cfg(target_os = "linux")]
                            return Err(format!(
                                "Line {}: Mouse tracking failed (permission denied on /dev/input/mice and display fallback unavailable).\nRun with sudo or add user to 'input' group.",
                                line
                            ));
                            #[cfg(not(target_os = "linux"))]
                            return Err(format!(
                                "Line {}: Failed to initialize raw mouse input tracker.",
                                line
                            ));
                        }
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'mousedelta' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let dx = MOUSE_DX.swap(0, Ordering::Relaxed);
                        let dy = MOUSE_DY.swap(0, Ordering::Relaxed);
                        return Ok(Value::List(Arc::new(Mutex::new(vec![
                            Value::Number(dx as f64),
                            Value::Number(dy as f64),
                        ]))));
                    }
                    "setmouse" => {
                        if eval_args.len() < 2 || eval_args.len() > 3 {
                            return Err(format!(
                                "Line {}: 'setmouse' expects 2 or 3 arguments",
                                line
                            ));
                        }
                        let x = if let Value::Number(n) = eval_args[0].1 {
                            n as i32
                        } else {
                            return Err(format!("Line {}: 'setmouse' x must be a number", line));
                        };
                        let y = if let Value::Number(n) = eval_args[1].1 {
                            n as i32
                        } else {
                            return Err(format!("Line {}: 'setmouse' y must be a number", line));
                        };
                        let relative = if eval_args.len() == 3 {
                            if let Value::Bool(b) = eval_args[2].1 {
                                b
                            } else {
                                return Err(format!(
                                    "Line {}: 'setmouse' relative flag must be a boolean",
                                    line
                                ));
                            }
                        } else {
                            false
                        };
                        set_mouse_pos(x, y, relative)
                            .map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Nil);
                    }
                    "clear" => {
                        if eval_args.len() > 1 {
                            return Err(format!("Line {}: 'clear' expects 0 or 1 argument", line));
                        }
                        let mut do_send = true;
                        if eval_args.len() == 1 {
                            if let Value::Bool(b) = eval_args[0].1 {
                                do_send = b;
                            } else {
                                return Err(format!(
                                    "Line {}: 'clear' argument must be a boolean",
                                    line
                                ));
                            }
                        }

                        let mut out = self.output.lock().unwrap();
                        out.clear();
                        let mut caret = self.caret.lock().unwrap();
                        caret.0 = 0;
                        caret.1 = 0;
                        drop(caret);
                        drop(out);

                        if do_send {
                            self.send_output(true);
                        }
                        return Ok(Value::Nil);
                    }
                    "time" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'time' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let elapsed = self.start_time.elapsed().as_secs_f64() * 1000.0;
                        return Ok(Value::Number(elapsed));
                    }
                    "activekeys" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'activekeys' expects exactly 1 argument",
                                line
                            ));
                        }
                        let mut active = Vec::new();
                        if let Value::List(keys_arc) = &eval_args[0].1 {
                            for k in keys_arc.lock().unwrap().iter() {
                                let key_str = match variant_to_key_str(k) {
                                    Ok(s) => s,
                                    Err(e) => return Err(format!("Line {}: {}", line, e)),
                                };
                                if check_key_down(&key_str).unwrap_or(false) {
                                    active.push(k.clone());
                                }
                            }
                        } else {
                            return Err(format!(
                                "Line {}: 'activekeys' expects a list of keys",
                                line
                            ));
                        }
                        return Ok(Value::List(Arc::new(Mutex::new(active))));
                    }
                    "setcaret" => {
                        if eval_args.len() != 2 {
                            return Err(format!(
                                "Line {}: 'setcaret' expects exactly 2 arguments",
                                line
                            ));
                        }
                        let x = if let Value::Number(n) = eval_args[0].1 {
                            n.max(0.0) as usize
                        } else {
                            return Err(format!("Line {}: 'setcaret' x must be a number", line));
                        };
                        let y = if let Value::Number(n) = eval_args[1].1 {
                            n.max(0.0) as usize
                        } else {
                            return Err(format!("Line {}: 'setcaret' y must be a number", line));
                        };

                        let mut caret = self.caret.lock().unwrap();
                        caret.0 = x;
                        caret.1 = y;
                        drop(caret);

                        self.send_output(true);
                        return Ok(Value::Nil);
                    }
                    "scroll" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'scroll' expects exactly 1 argument",
                                line
                            ));
                        }
                        let num = if let Value::Number(n) = eval_args[0].1 {
                            n as i32
                        } else {
                            return Err(format!("Line {}: 'scroll' num must be a number", line));
                        };
                        simulate_scroll(num).map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Nil);
                    }
                    "getpixel" => {
                        if eval_args.len() != 2 {
                            return Err(format!(
                                "Line {}: 'getpixel' expects exactly 2 arguments",
                                line
                            ));
                        }
                        let x = if let Value::Number(n) = eval_args[0].1 {
                            n as i32
                        } else {
                            return Err(format!("Line {}: 'getpixel' x must be a number", line));
                        };
                        let y = if let Value::Number(n) = eval_args[1].1 {
                            n as i32
                        } else {
                            return Err(format!("Line {}: 'getpixel' y must be a number", line));
                        };

                        match get_screen_pixel(x, y) {
                            Ok((r, g, b)) => {
                                let hex = format!("{:02x}{:02x}{:02x}", r, g, b);
                                return Ok(Value::EnumVariant("Color".to_string(), hex, None));
                            }
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        }
                    }
                    "macrodata" => {
                        if eval_args.len() > 1 {
                            return Err(format!(
                                "Line {}: 'macrodata' expects 0 or 1 argument",
                                line
                            ));
                        }

                        if let Ok(config_dir) = crate::get_config_dir() {
                            let md_dir = config_dir.join("macrodata");
                            let mut md_file = md_dir.join(&self.macro_rel_path);
                            md_file.set_extension("nuuidata");

                            if eval_args.len() == 0 {
                                let mut map = HashMap::new();
                                if let Ok(contents) = std::fs::read_to_string(&md_file) {
                                    for md_line in contents.lines() {
                                        if let Some((k, v)) = md_line.split_once('=') {
                                            let key = k.trim().to_string();
                                            let val_str = v.trim();

                                            let val = if let Ok(n) = val_str.parse::<f64>() {
                                                Value::Number(n)
                                            } else if val_str == "True" {
                                                Value::Bool(true)
                                            } else if val_str == "False" {
                                                Value::Bool(false)
                                            } else {
                                                Value::String(val_str.to_string())
                                            };

                                            map.insert(Value::String(key), val);
                                        }
                                    }
                                }
                                return Ok(Value::Dict(Arc::new(Mutex::new(map))));
                            } else {
                                if let Value::Dict(map_arc) = &eval_args[0].1 {
                                    if let Some(parent) = md_file.parent() {
                                        let _ = std::fs::create_dir_all(parent);
                                    }
                                    let map = map_arc.lock().unwrap();
                                    if map.is_empty() {
                                        if md_file.exists() {
                                            let _ = std::fs::remove_file(md_file);
                                        }
                                    } else {
                                        let mut content = String::new();
                                        for (k, v) in map.iter() {
                                            let k_str = match k {
                                                Value::String(s) => s.clone(),
                                                _ => k.to_string(),
                                            };
                                            let v_str = match v {
                                                Value::String(s) => s.clone(),
                                                _ => v.to_string(),
                                            };
                                            content.push_str(&format!("{} = {}\n", k_str, v_str));
                                        }
                                        let _ = std::fs::write(md_file, content);
                                    }
                                    return Ok(Value::Nil);
                                } else {
                                    return Err(format!(
                                        "Line {}: 'macrodata' expects a dictionary to save",
                                        line
                                    ));
                                }
                            }
                        }
                        return Ok(Value::Nil);
                    }
                    "imgbase" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'imgbase' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::String(path) = &eval_args[0].1 {
                            let data = std::fs::read(path).map_err(|e| {
                                format!("Line {}: Failed to read image: {}", line, e)
                            })?;
                            let img = image::load_from_memory(&data).map_err(|e| {
                                format!("Line {}: Failed to decode image: {}", line, e)
                            })?;
                            let b64 = encode_base64(&data);
                            return Ok(Value::Image(Arc::new(ImageData::from_rgba_and_b64(
                                img.to_rgba8(),
                                b64,
                            ))));
                        } else {
                            return Err(format!("Line {}: 'imgbase' expects a string path", line));
                        }
                    }
                    "snipbase" => {
                        if eval_args.len() != 4 {
                            return Err(format!(
                                "Line {}: 'snipbase' expects exactly 4 arguments",
                                line
                            ));
                        }
                        let x1 = parse_coord(&eval_args[0].1, "snipbase", "x1", *line)?;
                        let y1 = parse_coord(&eval_args[1].1, "snipbase", "y1", *line)?;
                        let x2 = parse_coord(&eval_args[2].1, "snipbase", "x2", *line)?;
                        let y2 = parse_coord(&eval_args[3].1, "snipbase", "y2", *line)?;

                        let start_x = x1.min(x2);
                        let start_y = y1.min(y2);
                        let w = (x1 as i64 - x2 as i64)
                            .abs()
                            .saturating_add(1)
                            .min(i32::MAX as i64) as i32;
                        let h = (y1 as i64 - y2 as i64)
                            .abs()
                            .saturating_add(1)
                            .min(i32::MAX as i64) as i32;

                        if w <= 0 || h <= 0 {
                            return Err(format!(
                                "Line {}: 'snipbase' width and height must be > 0",
                                line
                            ));
                        }

                        let rgba = snip_screen_rgba(start_x, start_y, w, h)
                            .map_err(|e| format!("Line {}: {}", line, e))?;

                        return Ok(Value::Image(Arc::new(ImageData::from_rgba(rgba))));
                    }
                    "imgsearch" => {
                        let (start_x, start_y, w, h, needle_val, tol_val) = match eval_args.len() {
                            1 | 2 => {
                                #[cfg(windows)]
                                let (sx, sy, sw, sh) = get_virtual_screen_bounds()
                                    .map_err(|e| format!("Line {}: {}", line, e))?;
                                #[cfg(not(windows))]
                                let (sx, sy, sw, sh) = {
                                    let (sw, sh) = get_screen_size()
                                        .map_err(|e| format!("Line {}: {}", line, e))?;
                                    (0, 0, sw, sh)
                                };
                                (
                                    sx,
                                    sy,
                                    sw,
                                    sh,
                                    &eval_args[0].1,
                                    eval_args.get(1).map(|(_, v)| v),
                                )
                            }
                            5 | 6 => {
                                let x1 = parse_coord(&eval_args[0].1, "imgsearch", "x1", *line)?;
                                let y1 = parse_coord(&eval_args[1].1, "imgsearch", "y1", *line)?;
                                let x2 = parse_coord(&eval_args[2].1, "imgsearch", "x2", *line)?;
                                let y2 = parse_coord(&eval_args[3].1, "imgsearch", "y2", *line)?;
                                let sw = (x1 as i64 - x2 as i64)
                                    .abs()
                                    .saturating_add(1)
                                    .min(i32::MAX as i64)
                                    as i32;
                                let sh = (y1 as i64 - y2 as i64)
                                    .abs()
                                    .saturating_add(1)
                                    .min(i32::MAX as i64)
                                    as i32;
                                (
                                    x1.min(x2),
                                    y1.min(y2),
                                    sw,
                                    sh,
                                    &eval_args[4].1,
                                    eval_args.get(5).map(|(_, v)| v),
                                )
                            }
                            _ => {
                                return Err(format!(
                                    "Line {}: 'imgsearch' expects 1, 2, 5, or 6 arguments",
                                    line
                                ));
                            }
                        };

                        let img_data = if let Value::Image(data) = needle_val {
                            data
                        } else {
                            return Err(format!(
                                "Line {}: 'imgsearch' expects an Image enum",
                                line
                            ));
                        };

                        let tol = match tol_val {
                            Some(Value::Number(n)) => {
                                if !n.is_finite() {
                                    return Err(format!(
                                        "Line {}: 'imgsearch' tolerance must be finite",
                                        line
                                    ));
                                }
                                n.clamp(0.0, 255.0) as u8
                            }
                            Some(_) => {
                                return Err(format!(
                                    "Line {}: 'imgsearch' tolerance must be a number",
                                    line
                                ));
                            }
                            None => 0u8,
                        };

                        let cached = self.get_image_rgba(img_data, *line)?;

                        match search_screen_image(start_x, start_y, w, h, &cached, tol) {
                            Ok(Some((x, y))) => {
                                return Ok(Value::List(Arc::new(Mutex::new(vec![
                                    Value::Number(x as f64),
                                    Value::Number(y as f64),
                                ]))));
                            }
                            Ok(None) => return Ok(Value::Nil),
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        }
                    }
                    "pixelsearch" => {
                        let (start_x, start_y, w, h, color_val, tol_val) = match eval_args.len() {
                            1 | 2 => {
                                #[cfg(windows)]
                                let (sx, sy, sw, sh) = get_virtual_screen_bounds()
                                    .map_err(|e| format!("Line {}: {}", line, e))?;
                                #[cfg(not(windows))]
                                let (sx, sy, sw, sh) = {
                                    let (sw, sh) = get_screen_size()
                                        .map_err(|e| format!("Line {}: {}", line, e))?;
                                    (0, 0, sw, sh)
                                };
                                (
                                    sx,
                                    sy,
                                    sw,
                                    sh,
                                    &eval_args[0].1,
                                    eval_args.get(1).map(|(_, v)| v),
                                )
                            }
                            5 | 6 => {
                                let x1 = parse_coord(&eval_args[0].1, "pixelsearch", "x1", *line)?;
                                let y1 = parse_coord(&eval_args[1].1, "pixelsearch", "y1", *line)?;
                                let x2 = parse_coord(&eval_args[2].1, "pixelsearch", "x2", *line)?;
                                let y2 = parse_coord(&eval_args[3].1, "pixelsearch", "y2", *line)?;
                                let sw = (x1 as i64 - x2 as i64)
                                    .abs()
                                    .saturating_add(1)
                                    .min(i32::MAX as i64)
                                    as i32;
                                let sh = (y1 as i64 - y2 as i64)
                                    .abs()
                                    .saturating_add(1)
                                    .min(i32::MAX as i64)
                                    as i32;
                                (
                                    x1.min(x2),
                                    y1.min(y2),
                                    sw,
                                    sh,
                                    &eval_args[4].1,
                                    eval_args.get(5).map(|(_, v)| v),
                                )
                            }
                            _ => {
                                return Err(format!(
                                    "Line {}: 'pixelsearch' expects 1, 2, 5, or 6 arguments",
                                    line
                                ));
                            }
                        };

                        let (tr, tg, tb) =
                            extract_color_rgb(color_val, "pixelsearch", None, false, *line)?;

                        let tol = match tol_val {
                            Some(Value::Number(n)) => {
                                if !n.is_finite() {
                                    return Err(format!(
                                        "Line {}: 'pixelsearch' tolerance must be finite",
                                        line
                                    ));
                                }
                                n.clamp(0.0, 255.0) as u8
                            }
                            Some(_) => {
                                return Err(format!(
                                    "Line {}: 'pixelsearch' tolerance must be a number",
                                    line
                                ));
                            }
                            None => 0u8,
                        };

                        match search_screen_pixels(start_x, start_y, w, h, tr, tg, tb, tol) {
                            Ok(Some((fx, fy))) => {
                                return Ok(Value::List(Arc::new(Mutex::new(vec![
                                    Value::Number(fx as f64),
                                    Value::Number(fy as f64),
                                ]))));
                            }
                            Ok(None) => return Ok(Value::Nil),
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        }
                    }
                    "comcolor" | "compixel" => {
                        if eval_args.len() != 2 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 2 arguments",
                                line, name
                            ));
                        }

                        let color1 =
                            extract_color_rgb(&eval_args[0].1, name, Some(1), false, *line)?;
                        let color2 =
                            extract_color_rgb(&eval_args[1].1, name, Some(2), false, *line)?;

                        let dr = color1.0.abs_diff(color2.0);
                        let dg = color1.1.abs_diff(color2.1);
                        let db = color1.2.abs_diff(color2.2);
                        let diff = dr.max(dg).max(db);

                        return Ok(Value::Number(diff as f64));
                    }
                    "keypress" => {
                        if eval_args.len() < 1 || eval_args.len() > 2 {
                            return Err(format!(
                                "Line {}: 'keypress' expects 1 or 2 arguments",
                                line
                            ));
                        }

                        let key_str = match variant_to_key_str(&eval_args[0].1) {
                            Ok(s) => s,
                            Err(e) => return Err(format!("Line {}: {}", line, e)),
                        };

                        let ms = if eval_args.len() == 2 {
                            if let Value::Number(n) = eval_args[1].1 {
                                if n < 0.0 || !n.is_finite() {
                                    return Err(format!(
                                        "Line {}: 'keypress' duration cannot be negative or infinite",
                                        line
                                    ));
                                }
                                n
                            } else {
                                return Err(format!(
                                    "Line {}: 'keypress' duration must be a number",
                                    line
                                ));
                            }
                        } else {
                            50.0
                        };

                        self.send_output(true);

                        if let Err(e) = simulate_key(&key_str, true) {
                            return Err(format!("Line {}: {}", line, e));
                        }

                        let dur = std::time::Duration::from_secs_f64(ms / 1000.0);
                        let target = std::time::Instant::now() + dur;

                        loop {
                            if self.cancel_token.load(Ordering::Relaxed) {
                                self.should_exit = true;
                                let _ = simulate_key(&key_str, false);
                                return Ok(Value::Nil);
                            }

                            let now = std::time::Instant::now();
                            if now >= target {
                                break;
                            }

                            let remaining = target - now;
                            let chunk = remaining.min(std::time::Duration::from_millis(10));
                            std::thread::sleep(chunk);
                        }

                        if let Err(e) = simulate_key(&key_str, false) {
                            return Err(format!("Line {}: {}", line, e));
                        }

                        return Ok(Value::Nil);
                    }
                    "beep" => {
                        if eval_args.len() > 2 {
                            return Err(format!(
                                "Line {}: 'beep' expects 0, 1, or 2 arguments",
                                line
                            ));
                        }

                        let freq = if eval_args.len() >= 1 {
                            if let Value::Number(n) = eval_args[0].1 {
                                n.max(37.0).min(32767.0) as u32
                            } else {
                                return Err(format!(
                                    "Line {}: 'beep' frequency must be a number",
                                    line
                                ));
                            }
                        } else {
                            440
                        };

                        let dur = if eval_args.len() == 2 {
                            if let Value::Number(n) = eval_args[1].1 {
                                n.max(0.0) as u32
                            } else {
                                return Err(format!(
                                    "Line {}: 'beep' duration must be a number",
                                    line
                                ));
                            }
                        } else {
                            200
                        };

                        system_beep(freq, dur);
                        return Ok(Value::Nil);
                    }
                    "caretx" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'caretx' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let caret = self.caret.lock().unwrap();
                        return Ok(Value::Number(caret.0 as f64));
                    }
                    "carety" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'carety' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let caret = self.caret.lock().unwrap();
                        return Ok(Value::Number(caret.1 as f64));
                    }
                    "displayx" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'displayx' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let size = self.display_size.load(Ordering::Relaxed);
                        let w = (size >> 16) as usize;
                        return Ok(Value::Number(w as f64));
                    }
                    "displayy" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'displayy' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let size = self.display_size.load(Ordering::Relaxed);
                        let h = (size & 0xFFFF) as usize;
                        return Ok(Value::Number(h as f64));
                    }
                    "screenx" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'screenx' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let (x, _) =
                            get_screen_size().map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Number(x as f64));
                    }
                    "screeny" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'screeny' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let (_, y) =
                            get_screen_size().map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::Number(y as f64));
                    }
                    "focused" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'focused' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let window_name =
                            get_focused_window().map_err(|e| format!("Line {}: {}", line, e))?;
                        return Ok(Value::String(window_name));
                    }
                    "getclipboard" => {
                        if eval_args.len() != 0 {
                            return Err(format!(
                                "Line {}: 'getclipboard' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let text = crate::editor::get_clipboard().unwrap_or_default();
                        return Ok(Value::String(text));
                    }
                    "setclipboard" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'setclipboard' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::String(text) = &eval_args[0].1 {
                            crate::editor::set_clipboard(text.clone());
                            return Ok(Value::Nil);
                        } else {
                            return Err(format!("Line {}: 'setclipboard' expects a string", line));
                        }
                    }
                    "ord" => {
                        if eval_args.len() != 1 {
                            return Err(format!("Line {}: 'ord' expects exactly 1 argument", line));
                        }
                        if let Value::String(s) = &eval_args[0].1 {
                            let count = s.chars().count();
                            if count != 1 {
                                return Err(format!(
                                    "Line {}: 'ord' expected a character, but string of length {} found",
                                    line, count
                                ));
                            }
                            let c = s.chars().next().unwrap();
                            return Ok(Value::Number((c as u32) as f64));
                        } else {
                            return Err(format!("Line {}: 'ord' expects a string", line));
                        }
                    }
                    "chr" => {
                        if eval_args.len() != 1 {
                            return Err(format!("Line {}: 'chr' expects exactly 1 argument", line));
                        }
                        if let Value::Number(n) = eval_args[0].1 {
                            if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > 0x10FFFF as f64
                            {
                                return Err(format!(
                                    "Line {}: 'chr' argument must be an integer between 0 and 1114111",
                                    line
                                ));
                            }
                            let ch = char::from_u32(n as u32).ok_or_else(|| {
                                format!(
                                    "Line {}: 'chr' value {} is not a valid Unicode scalar",
                                    line, n
                                )
                            })?;
                            return Ok(Value::String(ch.to_string()));
                        } else {
                            return Err(format!("Line {}: 'chr' expects a number", line));
                        }
                    }
                    "baseencode" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'baseencode' expects exactly 1 argument",
                                line
                            ));
                        }
                        match &eval_args[0].1 {
                            Value::String(s) => {
                                return Ok(Value::String(encode_base64(s.as_bytes())));
                            }
                            Value::List(list_arc) => {
                                let guard = list_arc.lock().unwrap();
                                let mut bytes = Vec::with_capacity(guard.len());
                                for item in guard.iter() {
                                    if let Value::Number(n) = item {
                                        if !n.is_finite()
                                            || n.fract() != 0.0
                                            || *n < 0.0
                                            || *n > 255.0
                                        {
                                            return Err(format!(
                                                "Line {}: 'baseencode' byte list elements must be integers 0..255",
                                                line
                                            ));
                                        }
                                        bytes.push(*n as u8);
                                    } else {
                                        return Err(format!(
                                            "Line {}: 'baseencode' byte list elements must be numbers",
                                            line
                                        ));
                                    }
                                }
                                return Ok(Value::String(encode_base64(&bytes)));
                            }
                            _ => {
                                return Err(format!(
                                    "Line {}: 'baseencode' expects a string or byte list",
                                    line
                                ));
                            }
                        }
                    }
                    "basedecode" => {
                        if eval_args.len() < 1 || eval_args.len() > 2 {
                            return Err(format!(
                                "Line {}: 'basedecode' expects 1 or 2 arguments",
                                line
                            ));
                        }
                        let as_bytes = if eval_args.len() == 2 {
                            if let Value::Bool(b) = eval_args[1].1 {
                                b
                            } else {
                                return Err(format!(
                                    "Line {}: 'basedecode' argument 2 must be a boolean",
                                    line
                                ));
                            }
                        } else {
                            false
                        };

                        if let Value::String(s) = &eval_args[0].1 {
                            let bytes =
                                decode_base64(s).map_err(|e| format!("Line {}: {}", line, e))?;
                            if as_bytes {
                                let list: Vec<Value> =
                                    bytes.into_iter().map(|b| Value::Number(b as f64)).collect();
                                return Ok(Value::List(Arc::new(Mutex::new(list))));
                            } else {
                                let decoded_str = String::from_utf8(bytes).map_err(|_| {
                                    format!(
                                        "Line {}: 'basedecode' result is not valid UTF-8 (pass True as 2nd arg for raw byte list)",
                                        line
                                    )
                                })?;
                                return Ok(Value::String(decoded_str));
                            }
                        } else {
                            return Err(format!("Line {}: 'basedecode' expects a string", line));
                        }
                    }
                    "bitand" | "bitor" | "bitxor" | "shl" | "shr" => {
                        if eval_args.len() != 2 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 2 arguments",
                                line, name
                            ));
                        }
                        let op = match name.as_str() {
                            "bitand" => BinaryOp::BitAnd,
                            "bitor" => BinaryOp::BitOr,
                            "bitxor" => BinaryOp::BitXor,
                            "shl" => BinaryOp::Shl,
                            "shr" => BinaryOp::Shr,
                            _ => unreachable!(),
                        };
                        return self.eval_binary_op(&eval_args[0].1, &op, &eval_args[1].1, *line);
                    }
                    "bitnot" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'bitnot' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::Number(n) = eval_args[0].1 {
                            if !n.is_finite() {
                                return Err(format!(
                                    "Line {}: 'bitnot' operand must be finite",
                                    line
                                ));
                            }
                            return Ok(Value::Number((!(n.trunc() as i64)) as f64));
                        } else {
                            return Err(format!("Line {}: 'bitnot' expects a number", line));
                        }
                    }
                    "type" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'type' expects exactly 1 argument",
                                line
                            ));
                        }
                        let type_name = match &eval_args[0].1 {
                            Value::Number(_) => "Number",
                            Value::String(_) => "String",
                            Value::Bool(_) => "Bool",
                            Value::List(_) => "List",
                            Value::Dict(_) => "Dict",
                            Value::Function(_) => "Function",
                            Value::BuiltinEnum(_) => "Enum",
                            Value::EnumVariant(e, _, _) => e.as_str(),
                            Value::Image(_) => "Image",
                            Value::Nil => "None",
                        };
                        return Ok(Value::String(type_name.to_string()));
                    }
                    "sin" | "cos" | "tan" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: '{}' expects exactly 1 argument",
                                line, name
                            ));
                        }
                        if let Value::Number(n) = eval_args[0].1 {
                            if !n.is_finite() {
                                return Err(format!(
                                    "Line {}: '{}' argument must be finite",
                                    line, name
                                ));
                            }
                            let res = match name.as_str() {
                                "sin" => n.sin(),
                                "cos" => n.cos(),
                                _ => n.tan(),
                            };
                            if !res.is_finite() {
                                return Err(format!(
                                    "Line {}: '{}' result is not finite",
                                    line, name
                                ));
                            }
                            return Ok(Value::Number(res));
                        } else {
                            return Err(format!("Line {}: '{}' expects a number", line, name));
                        }
                    }
                    "hypot" => {
                        if eval_args.len() != 2 {
                            return Err(format!(
                                "Line {}: 'hypot' expects exactly 2 arguments",
                                line
                            ));
                        }
                        let a = match eval_args[0].1 {
                            Value::Number(n) if n.is_finite() => n,
                            Value::Number(_) => {
                                return Err(format!("Line {}: 'hypot' x must be finite", line));
                            }
                            _ => return Err(format!("Line {}: 'hypot' x must be a number", line)),
                        };
                        let b = match eval_args[1].1 {
                            Value::Number(n) if n.is_finite() => n,
                            Value::Number(_) => {
                                return Err(format!("Line {}: 'hypot' y must be finite", line));
                            }
                            _ => return Err(format!("Line {}: 'hypot' y must be a number", line)),
                        };
                        let res = a.hypot(b);
                        if !res.is_finite() {
                            return Err(format!("Line {}: 'hypot' result overflowed", line));
                        }
                        return Ok(Value::Number(res));
                    }
                    "log" => {
                        if eval_args.len() < 1 || eval_args.len() > 2 {
                            return Err(format!("Line {}: 'log' expects 1 or 2 arguments", line));
                        }
                        let x = match eval_args[0].1 {
                            Value::Number(n) if n.is_finite() => n,
                            Value::Number(_) => {
                                return Err(format!("Line {}: 'log' x must be finite", line));
                            }
                            _ => return Err(format!("Line {}: 'log' x must be a number", line)),
                        };
                        if x <= 0.0 {
                            return Err(format!(
                                "Line {}: 'log' domain error: x must be > 0",
                                line
                            ));
                        }
                        let res = if eval_args.len() == 2 {
                            let base = match eval_args[1].1 {
                                Value::Number(n) if n.is_finite() => n,
                                Value::Number(_) => {
                                    return Err(format!(
                                        "Line {}: 'log' base must be finite",
                                        line
                                    ));
                                }
                                _ => {
                                    return Err(format!(
                                        "Line {}: 'log' base must be a number",
                                        line
                                    ));
                                }
                            };
                            if base <= 0.0 || base == 1.0 {
                                return Err(format!(
                                    "Line {}: 'log' base must be > 0 and != 1",
                                    line
                                ));
                            }
                            x.log(base)
                        } else {
                            x.ln()
                        };
                        return Ok(Value::Number(res));
                    }
                    "epoch" => {
                        if !eval_args.is_empty() {
                            return Err(format!(
                                "Line {}: 'epoch' expects exactly 0 arguments",
                                line
                            ));
                        }
                        let ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs_f64()
                            * 1000.0;
                        return Ok(Value::Number(ms));
                    }
                    "read" => {
                        if eval_args.len() != 1 {
                            return Err(format!(
                                "Line {}: 'read' expects exactly 1 argument",
                                line
                            ));
                        }
                        if let Value::String(path) = &eval_args[0].1 {
                            let contents = std::fs::read_to_string(path).map_err(|e| {
                                format!("Line {}: Failed to read file '{}': {}", line, path, e)
                            })?;
                            return Ok(Value::String(contents));
                        } else {
                            return Err(format!("Line {}: 'read' expects a string path", line));
                        }
                    }
                    _ => {}
                }

                let func_val = if let Some(v) = self.env.get(name) {
                    v
                } else {
                    return Err(format!("Line {}: Undefined function '{}'", line, name));
                };

                if let Value::Function(func_def) = func_val {
                    let mut final_args = HashMap::new();
                    let mut positional_count = 0;

                    for (kw_opt, val) in eval_args {
                        if let Some(kw) = kw_opt {
                            if final_args.contains_key(&kw) {
                                return Err(format!(
                                    "Line {}: duplicate keyword argument '{}'",
                                    line, kw
                                ));
                            }
                            final_args.insert(kw, val);
                        } else {
                            if positional_count >= func_def.params.len() {
                                return Err(format!(
                                    "Line {}: too many positional arguments",
                                    line
                                ));
                            }
                            let param_name = &func_def.params[positional_count].name;
                            final_args.insert(param_name.clone(), val);
                            positional_count += 1;
                        }
                    }

                    for param in &func_def.params {
                        if !final_args.contains_key(&param.name) {
                            if let Some(default_expr) = &param.default {
                                let default_val = self.eval_expr(default_expr)?;
                                final_args.insert(param.name.clone(), default_val);
                            } else {
                                return Err(format!(
                                    "Line {}: missing required argument '{}'",
                                    line, param.name
                                ));
                            }
                        }
                    }

                    self.env.push();
                    for param in &func_def.params {
                        let val = final_args.remove(&param.name).unwrap();
                        let _ = self.env.define(param.name.clone(), val, false);
                    }

                    let exec_result = self.exec_block(&func_def.body);
                    self.env.pop();
                    let res = match exec_result? {
                        Signal::Return(v) => v,
                        _ => Value::Nil,
                    };
                    return Ok(res);
                } else {
                    return Err(format!("Line {}: '{}' is not callable", line, name));
                }
            }
        }
    }
}
