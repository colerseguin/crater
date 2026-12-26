use std::collections::HashMap;

use gpui::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    ParentElement, Render, Window, div,
};

use crate::{
    command::Direction,
    input::key::{Key, KeyCode},
    ui::text_input::{GetValue, TextInput, TextKeyEvent},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandLineMode {
    Cmd,
    Search(Direction),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandLineEventOption {
    Search(String, Direction),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLineEvent(CommandLineEventOption);

impl CommandLineEvent {
    pub fn get(&self) -> CommandLineEventOption {
        self.0.clone()
    }
}

pub struct CommandOption {
    name: &'static str,
    cmd: fn(&mut Context<CommandLine>) -> (),
}

const COMMAND_LINE_OPTIONS: &[CommandOption] = &[CommandOption {
    name: "quit",
    cmd: |cx| {
        cx.quit();
    },
}];

pub struct CommandLine {
    text_input: Entity<TextInput>,
    input_focus_handle: FocusHandle,
    mode: CommandLineMode,
    commands: HashMap<&'static str, fn(&mut Context<CommandLine>)>,
}

impl EventEmitter<CommandLineEvent> for CommandLine {}

impl CommandLine {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let text_input = cx.new(|input_cx| TextInput::new(input_cx, None));
        let input_focus_handle = text_input.focus_handle(cx);

        Self {
            text_input,
            mode: CommandLineMode::Cmd,
            input_focus_handle: input_focus_handle,
            commands: COMMAND_LINE_OPTIONS
                .iter()
                .map(|opt| (opt.name, opt.cmd))
                .collect(),
        }
    }

    pub fn open(&mut self, mode: CommandLineMode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;

        self.text_input.update(cx, |input, cx| {
            let decoration = match mode {
                CommandLineMode::Cmd => ":",
                CommandLineMode::Search(Direction::Forward) => "/",
                CommandLineMode::Search(Direction::Backward) => "?",
            };

            input.clear();
            input.set_decoration(decoration.to_string());
            cx.notify();
        });

        let input_focus = self.text_input.focus_handle(cx);
        window.focus(&input_focus, cx);
    }

    pub fn run_command(&self, cx: &mut Context<CommandLine>) {
        let name = self.text_input.get_value(cx);

        if let Some(cmd) = self.commands.get(name.as_str()) {
            cmd(cx);
        }
    }
}

impl Focusable for CommandLine {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.input_focus_handle.clone()
    }
}

impl Render for CommandLine {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .on_key_down(cx.listener(|this, event, _, cx| {
                let ev = Key::normalize(event);

                match ev.code {
                    KeyCode::Enter => match this.mode {
                        CommandLineMode::Cmd => {
                            this.run_command(cx);
                            cx.emit(CommandLineEvent(CommandLineEventOption::Close));
                        }
                        CommandLineMode::Search(direction) => {
                            let val = this.text_input.get_value(cx);
                            cx.emit(CommandLineEvent(CommandLineEventOption::Search(
                                val, direction,
                            )))
                        }
                    },
                    KeyCode::Escape => {
                        cx.emit(CommandLineEvent(CommandLineEventOption::Close));
                    }
                    _ => {}
                }
            }))
            .child(self.text_input.clone())
    }
}
