use gpui::{Context, Entity, KeyDownEvent, Modifiers, ParentElement, Render, Styled, div, px, rgb};

use crate::{editor::Editor, ui::get_theme};

pub enum KeyInput {
    Character(String),
    Backspace,
    Enter,
    Space,
    Escape,
    Tab,
}

pub struct KeyEvent {
    pub event: KeyInput,
    pub mods: Modifiers,
}

impl KeyEvent {
    pub fn new(event: KeyInput, mods: Modifiers) -> Self {
        Self { event, mods }
    }
}

impl KeyInput {
    pub fn translate(event: &KeyDownEvent) -> KeyEvent {
        let key = event.keystroke.key.clone();
        let mods = event.keystroke.modifiers;

        let create_event = |key: Self| -> KeyEvent { KeyEvent::new(key, mods) };

        match key.as_str() {
            "enter" => create_event(Self::Enter),
            "backspace" => create_event(Self::Backspace),
            "escape" => create_event(Self::Escape),
            "space" => create_event(Self::Space),
            "tab" => create_event(Self::Tab),
            _ => create_event(Self::Character(key)),
        }
    }
}

pub struct CommandLine {
    pub search_val: String,
}

impl CommandLine {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            search_val: "".into(),
        }
    }
}

impl Render for CommandLine {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        let text = if self.search_val.len() == 0 {
            " ".into()
        } else {
            self.search_val.to_string()
        };

        let theme = get_theme();

        let line = if self.search_val.len() == 0 {
            div()
        } else {
            div().h_full().w(px(2.0)).bg(rgb(theme.text))
        };

        div().flex().w_full().child(text).child(line)
    }
}
