//! Which key does what. Prompts on screen look their key up here rather than naming it,
//! so they keep naming the right key once keys can be remapped.
use bevy::prelude::*;

#[derive(Resource, Clone, Debug)]
pub struct Controls {
    /// Held to lay the tubes, and let go to fire the spread.
    pub torpedoes: KeyCode,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            torpedoes: KeyCode::KeyT,
        }
    }
}

/// A key's name as it is printed on its cap.
pub fn cap(key: KeyCode) -> String {
    let name = match key {
        KeyCode::Space => "Space",
        KeyCode::Escape => "Esc",
        KeyCode::Enter => "Enter",
        KeyCode::Tab => "Tab",
        KeyCode::Backspace => "Bksp",
        KeyCode::Backquote => "`",
        KeyCode::Minus => "-",
        KeyCode::Equal => "=",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Backslash => "\\",
        KeyCode::Semicolon => ";",
        KeyCode::Quote => "'",
        KeyCode::Comma => ",",
        KeyCode::Period => ".",
        KeyCode::Slash => "/",
        KeyCode::ShiftLeft | KeyCode::ShiftRight => "Shift",
        KeyCode::ControlLeft | KeyCode::ControlRight => "Ctrl",
        KeyCode::AltLeft | KeyCode::AltRight => "Alt",
        KeyCode::SuperLeft | KeyCode::SuperRight => "Cmd",
        KeyCode::ArrowUp => "Up",
        KeyCode::ArrowDown => "Down",
        KeyCode::ArrowLeft => "Left",
        KeyCode::ArrowRight => "Right",
        _ => {
            // KeyT, Digit4, Numpad7 and F5 print as T, 4, Num 7 and F5.
            let debug = format!("{key:?}");
            return match (debug.strip_prefix("Key"), debug.strip_prefix("Digit")) {
                (Some(letter), _) => letter.into(),
                (_, Some(digit)) => digit.into(),
                _ => debug.replace("Numpad", "Num "),
            };
        }
    };
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_name_keys_as_printed() {
        assert_eq!(cap(KeyCode::KeyT), "T");
        assert_eq!(cap(KeyCode::Digit4), "4");
        assert_eq!(cap(KeyCode::Numpad7), "Num 7");
        assert_eq!(cap(KeyCode::F5), "F5");
        assert_eq!(cap(KeyCode::Space), "Space");
        assert_eq!(cap(Controls::default().torpedoes), "T");
    }
}
