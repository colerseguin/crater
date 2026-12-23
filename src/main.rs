use gpui::App;
use gpui_platform::application;

use crate::editor::Editor;

mod action;
mod chars;
mod command;
mod document;
mod editor;
mod input;
mod keybind;
mod motion;
mod text_object;
mod transaction;
mod ui;

fn main() {
    application().run(|cx: &mut App| {
        cx.spawn(async move |cx| cx.update(Editor::open_editor))
            .detach();
    });
}
