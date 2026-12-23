//! Keys on Windows, asked about one at a time (0.16.24).
//!
//! Push to talk and the shortcuts that work anywhere look at the keyboard eighty to a hundred and
//! twenty times a second. They asked Windows about all 256 keys each time (device_query's way), some
//! 30,000 questions a second for the two or three keys that matter: 3% of a processor core, all day.

use device_query::Keycode;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Windows' number for a key (device_query's names; `None`: one it never says is held).
pub fn number(k: &Keycode) -> Option<i32> {
    use Keycode::*;
    let vk = match k {
        F1 => VK_F1,
        F2 => VK_F2,
        F3 => VK_F3,
        F4 => VK_F4,
        F5 => VK_F5,
        F6 => VK_F6,
        F7 => VK_F7,
        F8 => VK_F8,
        F9 => VK_F9,
        F10 => VK_F10,
        F11 => VK_F11,
        F12 => VK_F12,
        F13 => VK_F13,
        F14 => VK_F14,
        F15 => VK_F15,
        F16 => VK_F16,
        F17 => VK_F17,
        F18 => VK_F18,
        F19 => VK_F19,
        F20 => VK_F20,
        Numpad0 => VK_NUMPAD0,
        Numpad1 => VK_NUMPAD1,
        Numpad2 => VK_NUMPAD2,
        Numpad3 => VK_NUMPAD3,
        Numpad4 => VK_NUMPAD4,
        Numpad5 => VK_NUMPAD5,
        Numpad6 => VK_NUMPAD6,
        Numpad7 => VK_NUMPAD7,
        Numpad8 => VK_NUMPAD8,
        Numpad9 => VK_NUMPAD9,
        NumpadAdd => VK_ADD,
        NumpadSubtract => VK_SUBTRACT,
        NumpadDivide => VK_DIVIDE,
        NumpadMultiply => VK_MULTIPLY,
        NumpadEquals => VK_OEM_NEC_EQUAL,
        NumpadDecimal => VK_DECIMAL,
        Space => VK_SPACE,
        LControl => VK_LCONTROL,
        RControl => VK_RCONTROL,
        LShift => VK_LSHIFT,
        RShift => VK_RSHIFT,
        LAlt => VK_LMENU,
        RAlt => VK_RMENU,
        LMeta => VK_LWIN,
        RMeta => VK_RWIN,
        Enter => VK_RETURN,
        Escape => VK_ESCAPE,
        Up => VK_UP,
        Down => VK_DOWN,
        Left => VK_LEFT,
        Right => VK_RIGHT,
        Backspace => VK_BACK,
        CapsLock => VK_CAPITAL,
        Tab => VK_TAB,
        Home => VK_HOME,
        End => VK_END,
        PageUp => VK_PRIOR,
        PageDown => VK_NEXT,
        Insert => VK_INSERT,
        Delete => VK_DELETE,
        Grave => VK_OEM_3,
        Minus => VK_OEM_MINUS,
        Equal => VK_OEM_PLUS,
        LeftBracket => VK_OEM_4,
        RightBracket => VK_OEM_6,
        BackSlash => VK_OEM_5,
        Semicolon => VK_OEM_1,
        Apostrophe => VK_OEM_7,
        Comma => VK_OEM_COMMA,
        Dot => VK_OEM_PERIOD,
        Slash => VK_OEM_2,
        // (A digit or a letter is its own number: "Key7", "G".)
        other => {
            let name = other.to_string();
            let c = name.strip_prefix("Key").unwrap_or(&name);
            return match c.as_bytes() {
                [b @ (b'0'..=b'9' | b'A'..=b'Z')] => Some(*b as i32),
                _ => None,
            };
        }
    };
    Some(vk.0 as i32)
}

/// Whether a key's held now, whatever program's in front.
pub fn held(number: i32) -> bool {
    // SAFETY: takes a key's number, and says how it is.
    unsafe { GetAsyncKeyState(number) as u16 & 0x8000 != 0 }
}

/// The mouse's side buttons.
pub fn side_button(forward: bool) -> bool {
    held(if forward { VK_XBUTTON2 } else { VK_XBUTTON1 }.0 as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    /// Every key device_query knows by a number Windows has, by that number: what it says is held is
    /// what's asked about.
    #[test]
    fn a_keys_number_is_windows_own() {
        for (name, vk) in [("Grave", 0xc0), ("V", 0x56), ("Key1", 0x31), ("Key0", 0x30), ("LControl", 0xa2), ("RAlt", 0xa5), ("F13", 0x7c), ("Numpad5", 0x65), ("Space", 0x20), ("CapsLock", 0x14), ("Delete", 0x2e), ("Slash", 0xbf), ("LMeta", 0x5b)] {
            assert_eq!(number(&Keycode::from_str(name).unwrap()), Some(vk), "{name}");
        }
        for name in super::super::KEY_CHOICES.iter().filter(|n| !n.starts_with("Mouse")) {
            assert!(Keycode::from_str(name).is_ok_and(|k| number(&k).is_some()), "{name} can be picked, and wouldn't be heard");
        }
        // The Mac's own keys: never held here.
        assert_eq!(number(&Keycode::Command), None);
    }
}
