use nc_parser::{KeyCode as Code, Modifiers, encode_key};
use winit::keyboard::{Key, ModifiersState, NamedKey as Named};

pub fn zoom_step(key: &Key, unshifted: &Key) -> Option<isize> {
    // Shift can produce "+" from "=" or turn the minus key into "_".
    [key, unshifted]
        .into_iter()
        .find_map(|k| match k.to_text() {
            Some("+") => Some(1),
            Some("-") => Some(-1),
            _ => None,
        })
}

pub fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let mut clean = text.replace("\r\n", "\n").replace('\r', "\n");
    clean.retain(|c| matches!(c, '\n' | '\t') || !c.is_control());
    if bracketed {
        nc_parser::encode_paste(&clean)
    } else {
        clean.replace('\n', "\r").into_bytes()
    }
}

pub fn encode(key: &Key, text: Option<&str>, state: ModifiersState, application: bool) -> Vec<u8> {
    let mods = Modifiers {
        ctrl: state.control_key(),
        alt: state.alt_key(),
        shift: state.shift_key(),
    };
    let code = match key {
        Key::Named(Named::Enter) => Code::Enter,
        Key::Named(Named::Backspace) => Code::Backspace,
        Key::Named(Named::Escape) => Code::Esc,
        Key::Named(Named::Tab) if mods.shift => Code::BackTab,
        Key::Named(Named::Tab) => Code::Tab,
        Key::Named(Named::ArrowUp) => Code::Up,
        Key::Named(Named::ArrowDown) => Code::Down,
        Key::Named(Named::ArrowLeft) => Code::Left,
        Key::Named(Named::ArrowRight) => Code::Right,
        Key::Named(Named::Home) => Code::Home,
        Key::Named(Named::End) => Code::End,
        Key::Named(Named::Insert) => Code::Insert,
        Key::Named(Named::Delete) => Code::Delete,
        Key::Named(Named::PageUp) => Code::PageUp,
        Key::Named(Named::PageDown) => Code::PageDown,
        Key::Named(Named::F1) => Code::F(1),
        Key::Named(Named::F2) => Code::F(2),
        Key::Named(Named::F3) => Code::F(3),
        Key::Named(Named::F4) => Code::F(4),
        Key::Named(Named::F5) => Code::F(5),
        Key::Named(Named::F6) => Code::F(6),
        Key::Named(Named::F7) => Code::F(7),
        Key::Named(Named::F8) => Code::F(8),
        Key::Named(Named::F9) => Code::F(9),
        Key::Named(Named::F10) => Code::F(10),
        Key::Named(Named::F11) => Code::F(11),
        Key::Named(Named::F12) => Code::F(12),
        _ => {
            let s = text.or_else(|| key.to_text()).unwrap_or_default();
            if s.is_empty() {
                return Vec::new();
            }
            let mut bytes = Vec::new();
            if mods.alt {
                bytes.push(0x1b);
            }
            if mods.ctrl && s.len() == 1 {
                bytes.push(match s.as_bytes()[0].to_ascii_uppercase() {
                    b' ' | b'2' => 0,
                    b'@'..=b'_' => s.as_bytes()[0] & 31,
                    b'?' => 127,
                    b'/' => 31,
                    other => other,
                });
            } else {
                bytes.extend_from_slice(s.as_bytes());
            }
            return bytes;
        }
    };
    let mut bytes = encode_key(code, mods);
    if application
        && mods == Modifiers::NONE
        && matches!(
            code,
            Code::Up | Code::Down | Code::Left | Code::Right | Code::Home | Code::End
        )
    {
        bytes[1] = b'O';
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_recognizes_shifted_symbols_and_dedicated_keys() {
        let key = |s: &str| Key::Character(s.into());
        assert_eq!(zoom_step(&key("+"), &key("=")), Some(1));
        assert_eq!(zoom_step(&key("_"), &key("-")), Some(-1));
        assert_eq!(zoom_step(&key("*"), &key("+")), Some(1));
        assert_eq!(zoom_step(&key("!"), &key("1")), None);
    }

    #[test]
    fn paste_normalizes_line_endings_and_cannot_close_its_own_wrapper() {
        assert_eq!(paste("a\r\nb\n", false), b"a\rb\r");
        assert_eq!(
            paste("a\r\n\x1b[201~\x03", true),
            b"\x1b[200~a\n[201~\x1b[201~"
        );
    }
    #[test]
    fn sends_whole_text_controls_and_application_keys() {
        let none = ModifiersState::empty();
        let key = Key::Character("c".into());
        assert_eq!(encode(&key, Some("éAB"), none, false), "éAB".as_bytes());
        assert_eq!(encode(&key, None, ModifiersState::CONTROL, false), [3]);
        let up = Key::Named(Named::ArrowUp);
        assert_eq!(encode(&up, None, none, false), b"\x1b[A");
        assert_eq!(encode(&up, None, none, true), b"\x1bOA");
        assert_eq!(
            encode(&up, None, ModifiersState::CONTROL, true),
            b"\x1b[1;5A"
        );
        assert_eq!(
            encode(&Key::Named(Named::Backspace), None, none, false),
            [127]
        );
    }
}
