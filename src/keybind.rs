use gpui::Context;

use crate::{
    command::Action,
    editor::{Editor, Mode, OpenViewEvent},
    input::{
        key::{Key, KeyCode},
        parser::ParserResult,
    },
};

pub fn handle_key_event(key: Key, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    match editor.state.mode {
        Mode::Normal => handle_key_event_in_normal(key, editor, cx),
        Mode::Insert => handle_key_event_in_insert(key, editor),
        Mode::Visual => {}
    }

    cx.notify();
}

fn handle_key_event_in_normal(key: Key, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    if let ParserResult::Complete(command) = editor.state.parser.feed(key, false) {
        editor.state.execute(command, cx);
    }
}

fn handle_key_event_in_insert(key: Key, editor: &mut Editor) {
    match key.code {
        KeyCode::Character(c) if !key.ctrl && !key.alt => {
            editor.state.insert(c.to_string().as_str())
        }
        KeyCode::Backspace => editor.state.remove(),
        KeyCode::Enter => editor.state.insert("\n"),
        KeyCode::Tab => editor.state.insert("\t"),
        KeyCode::Escape => editor.state.mode = Mode::Normal,
        _ => {}
    }
}
