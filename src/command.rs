use gpui::KeyDownEvent;

pub enum KeyInput {
    Character(String),
    Backspace,
    Enter,
    Space,
    Esacpe,
}

impl KeyInput {
    pub fn translate(event: &KeyDownEvent) -> Self {
        let key = event.keystroke.key.clone();

        match key.as_str() {
            "enter" => Self::Enter,
            "backspace" => Self::Backspace,
            "escape" => Self::Esacpe,
            "space" => Self::Space,
            _ => Self::Character(key),
        }
    }
}
