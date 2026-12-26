use gpui::App;
use gpui_platform::application;

use crate::workspace::Workspace;

mod chars;
mod command;
mod command_line;
mod document;
mod editor;
mod input;
mod keybind;
mod motion;
mod selection;
mod text_object;
mod transaction;
mod ui;
mod workspace;

fn main() {
    application().run(|cx: &mut App| {
        cx.spawn(async move |cx| cx.update(Workspace::launch))
            .detach();
    });
}
