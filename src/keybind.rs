use gpui::Context;

use crate::{
    action::{Action, Direction, Motion, Operator},
    command::{KeyEvent, KeyInput},
    editor::{Editor, Mode, PendingCallback},
};

pub fn handle_key_event(event: KeyEvent, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    match editor.state.mode {
        Mode::Normal => handle_key_event_in_normal(event, editor, cx),
        Mode::Insert => handle_key_event_in_insert(event, editor, cx),
        Mode::Visual => handle_key_event_in_visual(event, editor, cx),
        Mode::Command => handle_key_event_in_command(event, editor, cx),
    }

    cx.notify();
}

fn try_parse(str: String) -> Option<String> {
    let result = str.parse::<usize>();

    match result {
        Ok(val) => Some(val.to_string()),
        _ => None,
    }
}

fn handle_key_event_in_normal(event: KeyEvent, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    if let Some(callback) = editor.state.pending_callback.take() {
        match callback {
            PendingCallback::Find((dir, till)) => match &event.event {
                KeyInput::Character(c) => {
                    let val = if event.mods.shift {
                        c.to_uppercase()
                    } else {
                        c.clone()
                    };

                    if let Some(target) = val.chars().next() {
                        editor.state.run_motion(Motion::Find {
                            target,
                            direction: dir,
                            till,
                        });
                    }
                }
                KeyInput::Space => editor.state.run_motion(Motion::Find {
                    target: ' ',
                    direction: dir,
                    till,
                }),
                _ => {}
            },
            PendingCallback::Goto => match &event.event {
                KeyInput::Character(c) => match c.as_str() {
                    "_" => editor.state.run_motion(Motion::LineEnd),
                    "m" => {
                        if event.mods.shift {
                            editor
                                .state
                                .goto(editor.state.document.get_center_line_char_idx())
                        } else {
                            editor.state.goto(
                                editor
                                    .state
                                    .document
                                    .get_line_center_char_idx(editor.state.get_line()),
                            );
                        }
                    }
                    "e" => editor.state.run_motion(Motion::FileEnd),
                    "g" => editor.state.run_motion(Motion::FileStart),
                    _ => {}
                },
                _ => {}
            },
        }

        editor.state.clear_pending();
        return;
    }

    match event.event {
        KeyInput::Character(c) => match c.as_str() {
            "h" => editor.state.run_motion(Motion::Left),
            "j" => editor.state.run_motion(Motion::Down),
            "k" => editor.state.run_motion(Motion::Up),
            "l" => editor.state.run_motion(Motion::Right),
            "0" if editor.state.count().is_none() => editor.state.run_motion(Motion::LineStart),
            "^" => editor.state.run_motion(Motion::FirstInLine),
            "$" => editor.state.run_motion(Motion::LineEnd),
            "d" if !event.mods.modified() => editor.state.start_operator(Operator::Delete),
            "u" if !event.mods.modified() => editor.state.run_action(Action::Undo),
            "r" if event.mods.control => editor.state.run_action(Action::Redo),
            "g" => editor.state.pending_callback = Some(PendingCallback::Goto),
            "f" => {
                if event.mods.shift {
                    editor.state.pending_callback =
                        Some(PendingCallback::Find((Direction::Backward, false)))
                } else {
                    editor.state.pending_callback =
                        Some(PendingCallback::Find((Direction::Forward, false)))
                }
            }
            "t" => {
                if event.mods.shift {
                    editor.state.pending_callback =
                        Some(PendingCallback::Find((Direction::Backward, true)))
                } else {
                    editor.state.pending_callback =
                        Some(PendingCallback::Find((Direction::Forward, true)))
                }
            }
            "i" => {
                editor.state.clear_pending();
                editor.state.mode = Mode::Insert;
            }
            ":" => {
                editor.state.clear_pending();
                editor.state.mode = Mode::Command;
                editor.cmd_line.update(cx, |cmd, _| {
                    cmd.search_val.push(':');
                });
            }
            _ => match try_parse(c) {
                Some(val) => editor.state.add_to_count(val),
                None => editor.state.clear_pending(),
            },
        },
        KeyInput::Escape => {
            editor.state.clear_pending();
        }
        _ => {}
    }
}

fn handle_key_event_in_insert(event: KeyEvent, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    match event.event {
        KeyInput::Character(c) => {
            let val = if event.mods.shift {
                c.to_uppercase()
            } else {
                c
            };
            editor.state.insert(val.as_str())
        }
        KeyInput::Backspace => editor.state.remove(),
        KeyInput::Enter => editor.state.insert("\n"),
        KeyInput::Space => editor.state.insert(" "),
        KeyInput::Escape => editor.state.mode = Mode::Normal,
        KeyInput::Tab => editor.state.insert("\t"),
    }
}

fn handle_key_event_in_visual(event: KeyEvent, editor: &mut Editor, cx: &mut Context<'_, Editor>) {}

fn handle_key_event_in_command(event: KeyEvent, editor: &mut Editor, cx: &mut Context<'_, Editor>) {
    match event.event {
        KeyInput::Character(c) => {
            editor.cmd_line.update(cx, |cmd, _| {
                cmd.search_val.push_str(c.as_str());
            });
        }
        KeyInput::Escape => {
            editor.cmd_line.update(cx, |cmd, _| {
                cmd.search_val = "".into();
            });
            editor.state.mode = Mode::Normal;
        }
        KeyInput::Backspace => {
            editor.cmd_line.update(cx, |cmd, _| {
                if cmd.search_val.len() == 1 {
                    return;
                }
                cmd.search_val.pop();
            });
        }
        KeyInput::Enter => {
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
