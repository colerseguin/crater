use gpui::KeyDownEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Character(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: KeyCode,
    pub ctrl: bool,
    pub alt: bool,
}

impl Key {
    pub fn new(code: KeyCode, ctrl: bool, alt: bool) -> Self {
        Self { code, ctrl, alt }
    }

    pub fn normalize(event: &KeyDownEvent) -> Self {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let ctrl = mods.control;
        let alt = mods.alt;

        let create_key = |code: KeyCode| -> Key { Key::new(code, ctrl, alt) };

        if mods.platform {
            return create_key(KeyCode::Unknown);
        }

        match key {
            "enter" => create_key(KeyCode::Enter),
            "space" => create_key(KeyCode::Character(' ')),
            "tab" => create_key(KeyCode::Tab),
            "backspace" => create_key(KeyCode::Backspace),
            "escape" => create_key(KeyCode::Escape),
            _ => {
                let text = if ctrl || alt {
                    Some(key)
                } else {
                    event.keystroke.key_char.as_deref()
                };

                let mut chars = text.unwrap_or_default().chars();

                match (chars.next(), chars.next()) {
                    (Some(c), None) if mods.shift && (ctrl || alt) => {
                        create_key(KeyCode::Character(c.to_ascii_uppercase()))
                    }
                    (Some(c), None) => create_key(KeyCode::Character(c)),
                    _ => create_key(KeyCode::Unknown),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Keystroke, Modifiers};

    fn normalize(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Key {
        Key::normalize(&KeyDownEvent {
            keystroke: Keystroke {
                modifiers,
                key: key.into(),
                key_char: key_char.map(Into::into),
            },
            is_held: false,
            prefer_character_input: false,
        })
    }

    fn plain(code: KeyCode) -> Key {
        Key::new(code, false, false)
    }

    #[test]
    fn typed_characters_use_key_char() {
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };

        for (key, key_char, modifiers, expected) in [
            ("g", "g", Modifiers::default(), 'g'),
            ("g", "G", shift, 'G'),
            ("g", "G", Modifiers::default(), 'G'),
            ("$", "$", Modifiers::default(), '$'),
            ("eacute", "é", Modifiers::default(), 'é'),
            ("space", " ", Modifiers::default(), ' '),
        ] {
            assert_eq!(
                normalize(key, Some(key_char), modifiers),
                plain(KeyCode::Character(expected))
            );
        }
    }

    #[test]
    fn named_keys() {
        for (key, expected) in [
            ("enter", KeyCode::Enter),
            ("tab", KeyCode::Tab),
            ("backspace", KeyCode::Backspace),
            ("escape", KeyCode::Escape),
            ("f5", KeyCode::Unknown),
            ("left", KeyCode::Unknown),
        ] {
            assert_eq!(normalize(key, None, Modifiers::default()), plain(expected));
        }
    }

    #[test]
    fn control_and_alt_use_key_name() {
        for (control, alt, shift, expected) in [
            (true, false, false, 'r'),
            (false, true, false, 'r'),
            (true, false, true, 'R'),
        ] {
            let modifiers = Modifiers {
                control,
                alt,
                shift,
                ..Default::default()
            };

            assert_eq!(
                normalize("r", None, modifiers),
                Key::new(KeyCode::Character(expected), control, alt)
            );
        }
    }

    #[test]
    fn platform_shortcuts_are_unknown() {
        let modifiers = Modifiers {
            platform: true,
            ..Default::default()
        };

        assert_eq!(
            normalize("d", Some("d"), modifiers),
            plain(KeyCode::Unknown)
        );
    }
}
