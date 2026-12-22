use gpui::{Context, Entity, KeyDownEvent, ParentElement, Render, Styled, div, px, rgb};

use crate::{editor::Editor, ui::get_theme};

pub enum KeyInput {
    Character(String),
    Backspace,
    Enter,
    Space,
    Escape,
}

impl KeyInput {
    pub fn translate(event: &KeyDownEvent) -> Self {
        let key = event.keystroke.key.clone();

        match key.as_str() {
            "enter" => Self::Enter,
            "backspace" => Self::Backspace,
            "escape" => Self::Escape,
            "space" => Self::Space,
            _ => Self::Character(key),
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
