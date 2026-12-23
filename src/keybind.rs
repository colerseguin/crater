use gpui::Context;

use crate::{
    action::Action,
    editor::{Editor, Mode},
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
        Mode::Command => handle_key_event_in_command(key, editor, cx),
    }

    cx.notify();
}

fn handle_key_event_in_normal(key: Key, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    if let ParserResult::Complete(command) = editor.state.parser.feed(key, false) {
        if command.action == Action::EnterCommandLine {
            editor.cmd_line.update(cx, |cmd, _| {
                cmd.search_val.push(':');
            });
        }

        editor.state.execute(command);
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

fn handle_key_event_in_command(key: Key, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    match key.code {
        KeyCode::Character(c) if !key.ctrl && !key.alt => {
            editor.cmd_line.update(cx, |cmd, _| {
                cmd.search_val.push(c);
            });
        }
        KeyCode::Escape => {
            editor.cmd_line.update(cx, |cmd, _| {
                cmd.search_val = "".into();
            });
            editor.state.mode = Mode::Normal;
        }
        KeyCode::Backspace => {
            editor.cmd_line.update(cx, |cmd, _| {
                if cmd.search_val.len() == 1 {
                    return;
                }
                cmd.search_val.pop();
            });
        }
        KeyCode::Enter => {
            let command = &editor.cmd_line.read(cx).search_val[1..];

            if command == "quit" || command == "q" {
                cx.quit();
            } else {
                editor.cmd_line.update(cx, |cmd, _| {
                    cmd.search_val = "".into();
                });
                editor.state.mode = Mode::Normal;
            }
        }
        _ => {}
    }
}
