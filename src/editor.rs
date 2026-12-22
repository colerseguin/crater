use gpui::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, KeyDownEvent, ParentElement,
    Render, Styled, WindowOptions, div, relative, rgb,
};
use std::{path::Path, rc::Rc};

use crate::{
    command::{CommandLine, KeyInput},
    document::Document,
    ui::get_theme,
};

mod editor_surface;

pub enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
}

pub struct EditorState {
    document: Document,
    cursor: usize,
    max_col: usize,
    mode: Mode,
    x_scroll: f64,
    y_scroll: f64,
}

pub struct Editor {
    state: EditorState,
    focus_handle: FocusHandle,
    cmd_line: Entity<CommandLine>,
}

impl Editor {
    pub fn new(document: Document, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let cmd_line = cx.new(|cx| CommandLine::new(cx));

        Self {
            state: EditorState::new(document),
            focus_handle,
            cmd_line,
        }
    }

    pub fn open_editor(cx: &mut App) {
        let path = std::env::args()
            .nth(1)
            .expect("Failed to load path to file");
        let document = Document::open(Path::new(&path)).expect("Failed to load document");

        let window_options = WindowOptions {
            titlebar: None,
            window_bounds: None,
            app_id: Some("crater".into()),
            window_background: gpui::WindowBackgroundAppearance::Opaque,
            kind: gpui::WindowKind::Normal,
            display_id: None,
            ..Default::default()
        };

        cx.open_window(window_options, |window, cx| {
            let editor = cx.new(|cx| Editor::new(document, cx));
            let focus_handle = editor.read(cx).focus_handle.clone();
            window.focus(&focus_handle, cx);

            editor
        })
        .expect("failed to open window");
    }
}

impl EditorState {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            mode: Mode::Normal,
            cursor: 0,
            max_col: 0,
            x_scroll: 0.0,
            y_scroll: 0.0,
        }
    }

    fn set_max_col(&mut self) {
        let line_idx = self.document.get_line_idx(self.cursor);
        let line_start = self.document.get_char_idx_at_line(line_idx);

        self.max_col = self.cursor - line_start;
    }

    pub fn move_cursor_n_graphemes_left(&mut self, n: usize) {
        self.cursor = self.document.nth_prev_grapheme_boundary(self.cursor, n);
        self.set_max_col();
    }

    pub fn move_cursor_n_graphemes_right(&mut self, n: usize) {
        self.cursor = self.document.nth_next_grapheme_boundary(self.cursor, n);
        self.set_max_col();
    }

    pub fn move_cursor_n_lines_up(&mut self, n: usize) {
        let line_idx = self.document.get_line_idx(self.cursor);

        let new_line_idx = line_idx.saturating_sub(n);

        if let Some(line) = self.document.get_line(new_line_idx) {
            let line_start_idx = self.document.get_char_idx_at_line(new_line_idx);
            let line_ending_len = line
                .chars_at(line.len_chars())
                .reversed()
                .take_while(|char| matches!(char, '\n' | '\r'))
                .count();
            let max_col = line.len_chars() - line_ending_len;

            self.cursor = line_start_idx + self.max_col.min(max_col);
        }
    }

    pub fn move_cursor_n_lines_down(&mut self, n: usize) {
        let line_idx = self.document.get_line_idx(self.cursor);

        let last_line_idx = self.document.get_lines_len().saturating_sub(1);
        let new_line_idx = last_line_idx.min(line_idx + n);

        if let Some(line) = self.document.get_line(new_line_idx) {
            let line_start_idx = self.document.get_char_idx_at_line(new_line_idx);
            let line_ending_len = line
                .chars_at(line.len_chars())
                .reversed()
                .take_while(|char| matches!(char, '\n' | '\r'))
                .count();
            let max_col = line.len_chars() - line_ending_len;

            self.cursor = line_start_idx + self.max_col.min(max_col);
        }
    }

    pub fn get_line(&self) -> usize {
        self.document.get_line_idx(self.cursor)
    }

    pub fn get_col(&self) -> usize {
        let line_idx = self.document.get_line_idx(self.cursor);
        let char_idx = self.document.get_char_idx_at_line(line_idx);

        self.cursor.saturating_sub(char_idx)
    }

    pub fn insert(&mut self, val: &str) {
        self.document.insert_at_cursor(self.cursor, val);
        self.move_cursor_n_graphemes_right(1);
    }

    pub fn remove(&mut self) {
        self.document.remove_at_cursor(self.cursor);
        self.move_cursor_n_graphemes_left(1);
    }
}

impl Render for Editor {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        let theme = get_theme();
        let mode = match self.state.mode {
            Mode::Normal => "NOR",
            Mode::Insert => "INS",
            Mode::Visual => "VIS",
            Mode::Command => "CMD",
        };
        let line = self.state.get_line() + 1;
        let col = self.state.get_col() + 1;

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                let event = KeyInput::translate(ev);

                match this.state.mode {
                    Mode::Normal => match event {
                        KeyInput::Character(str) => match str.as_str() {
                            "h" => {
                                this.state.move_cursor_n_graphemes_left(1);
                                cx.notify();
                            }
                            "l" => {
                                this.state.move_cursor_n_graphemes_right(1);
                                cx.notify();
                            }
                            "k" => {
                                this.state.move_cursor_n_lines_up(1);
                                cx.notify();
                            }
                            "j" => {
                                this.state.move_cursor_n_lines_down(1);
                                cx.notify();
                            }
                            "i" => {
                                this.state.mode = Mode::Insert;
                                cx.notify();
                            }
                            ":" => {
                                this.state.mode = Mode::Command;
                                this.cmd_line.update(cx, |cmd, _| {
                                    cmd.search_val.push(':');
                                });
                                cx.notify();
                            }
                            _ => {}
                        },
                        _ => {}
                    },
                    Mode::Insert => match event {
                        KeyInput::Character(str) => match str.as_str() {
                            _ => {
                                this.state.insert(str.as_str());
                                cx.notify();
                            }
                        },
                        KeyInput::Backspace => {
                            this.state.remove();
                            cx.notify();
                        }
                        KeyInput::Escape => {
                            this.state.mode = Mode::Normal;
                            cx.notify();
                        }
                        KeyInput::Space => {
                            this.state.insert(" ");
                            cx.notify();
                        }
                        KeyInput::Enter => {
                            this.state.insert("\n");
                            cx.notify();
                        }
                    },
                    Mode::Visual => {}
                    Mode::Command => match event {
                        KeyInput::Character(str) => {
                            this.cmd_line.update(cx, |cmd, _| {
                                cmd.search_val.push_str(str.as_str());
                            });
                            cx.notify();
                        }
                        KeyInput::Escape => {
                            this.cmd_line.update(cx, |cmd, _| {
                                cmd.search_val = "".into();
                            });
                            this.state.mode = Mode::Normal;
                            cx.notify();
                        }
                        KeyInput::Backspace => {
                            this.cmd_line.update(cx, |cmd, _| {
                                if cmd.search_val.len() == 1 {
                                    return;
                                }
                                cmd.search_val.pop();
                            });
                            cx.notify();
                        }
                        KeyInput::Enter => {
                            let command = &this.cmd_line.read(cx).search_val[1..];

                            if command == "quit" || command == "q" {
                                cx.quit();
                            }
                        }
                        _ => {}
                    },
                };
            }))
            .size_full()
            .p_2()
            .flex()
            .bg(rgb(theme.bg))
            .font_family("JetBrainsMono Nerd Font")
            .line_height(relative(1.5))
            .text_color(rgb(theme.text))
            .flex_col()
            .gap_y_1()
            .child(editor_surface::EditorSurface::new(cx.entity().clone()))
            .child(
                div()
                    .text_color(rgb(theme.status_line_text))
                    .w_full()
                    .p_1()
                    .bg(rgb(theme.status_line_bg))
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .gap_x_2()
                            .child(mode)
                            .child(self.state.document.file_name()),
                    )
                    .child(format!("{}:{}", line, col)),
            )
            .child(self.cmd_line.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str) -> EditorState {
        EditorState::new(Document::from_str(text))
    }

    #[test]
    fn left_at_start_stays_put() {
        let mut s = state("abc\n");
        s.move_cursor_n_graphemes_left(1);
        assert_eq!(s.cursor, 0);
    }

    #[test]
    fn left_moves_back_one_grapheme() {
        let mut s = state("abc\n");
        s.cursor = 2;
        s.set_max_col();
        s.move_cursor_n_graphemes_left(1);
        assert_eq!(s.cursor, 1);
    }

    #[test]
    fn right_moves_forward_n_graphemes() {
        let mut s = state("abcdef\n");
        s.move_cursor_n_graphemes_right(3);
        assert_eq!(s.cursor, 3);
    }

    #[test]
    fn right_skips_whole_grapheme_cluster() {
        let mut s = state("e\u{301}x\n");
        s.move_cursor_n_graphemes_right(1);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn left_skips_whole_grapheme_cluster() {
        let mut s = state("e\u{301}x\n");
        s.cursor = 2;
        s.set_max_col();
        s.move_cursor_n_graphemes_left(1);
        assert_eq!(s.cursor, 0);
    }

    #[test]
    fn down_keeps_column() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 2;
        s.set_max_col();
        s.move_cursor_n_lines_down(1);
        assert_eq!(s.cursor, 7);
    }

    #[test]
    fn up_keeps_column() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 7;
        s.set_max_col();
        s.move_cursor_n_lines_up(1);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn up_on_first_line_keeps_cursor_on_first_line() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 2;
        s.set_max_col();
        s.move_cursor_n_lines_up(1);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn down_clamps_to_shorter_line_without_landing_on_newline() {
        let mut s = state("abcdef\nab\n");
        s.cursor = 5;
        s.set_max_col();
        s.move_cursor_n_lines_down(1);
        assert_eq!(s.cursor, 9);
    }

    #[test]
    fn up_clamps_with_crlf() {
        let mut s = state("ab\r\nabcdef\r\n");
        s.cursor = 4 + 5;
        s.set_max_col();
        s.move_cursor_n_lines_up(1);
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn down_by_large_n_goes_to_last_line() {
        let mut s = state("a\nb\nc");
        s.move_cursor_n_lines_down(100);
        assert_eq!(s.document.get_line_idx(s.cursor), 2);
    }
}
