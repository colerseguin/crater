use gpui::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, KeyDownEvent, ParentElement,
    Render, Styled, WindowOptions, div, relative, rgb,
};
use std::path::Path;

use crate::{
    action::{Action, Command, Direction, Motion, Operator, Target},
    command::{CommandLine, KeyInput},
    document::Document,
    keybind::handle_key_event,
    transaction::{self, Transaction},
    ui::get_theme,
};

mod editor_surface;

pub enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
}

pub enum PendingCallback {
    Find((Direction, bool)),
    Goto,
}

pub struct EditorState {
    pub document: Document,
    pub cursor: usize,
    max_col: usize,
    pub mode: Mode,
    x_scroll: f64,
    y_scroll: f64,
    count: Option<String>,
    pub pending_callback: Option<PendingCallback>,
    pending: Option<(Operator, Option<usize>)>,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
}

pub struct Editor {
    pub state: EditorState,
    focus_handle: FocusHandle,
    pub cmd_line: Entity<CommandLine>,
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
            count: None,
            pending_callback: None,
            pending: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    fn resolve_motion(&self, motion: Motion, n: usize) -> Option<usize> {
        match motion {
            Motion::Left => Some(self.document.nth_prev_grapheme_boundary(self.cursor, n)),
            Motion::Right => Some(self.document.nth_next_grapheme_boundary(self.cursor, n)),
            Motion::LineStart => Some(self.document.get_char_idx_at_line(self.get_line())),
            Motion::LineEnd => Some(self.document.get_char_at_end_of_line(self.get_line())),
            Motion::FirstInLine => Some(
                self.document
                    .get_first_non_blank_char_in_line(self.get_line()),
            ),
            Motion::FileEnd => Some(self.document.get_last_line_idx()),
            Motion::FileStart => Some(0),
            Motion::Find {
                target,
                direction,
                till,
            } => {
                let found = match direction {
                    Direction::Forward => {
                        self.document.find_nth_char_forward(self.cursor, target, n)
                    }
                    Direction::Backward => {
                        self.document.find_nth_char_backward(self.cursor, target, n)
                    }
                }?;

                Some(match (till, direction) {
                    (false, _) => found,
                    (true, Direction::Forward) => {
                        self.document.nth_prev_grapheme_boundary(found, 1)
                    }
                    (true, Direction::Backward) => {
                        self.document.nth_next_grapheme_boundary(found, 1)
                    }
                })
            }
            _ => None,
        }
    }

    pub fn execute(&mut self, command: Command) {
        let n = command.repeat();

        match command.action {
            Action::Move(Motion::Up) => self.move_cursor_n_lines_up(n),
            Action::Move(Motion::Down) => self.move_cursor_n_lines_down(n),
            Action::Move(motion) => {
                if let Some(target) = self.resolve_motion(motion, n) {
                    self.cursor = target;
                    self.set_max_col();
                }
            }
            Action::Operate {
                operator,
                target: Target::Motion(motion),
            } => {
                if let Some(target) = self.resolve_motion(motion, n) {
                    let start = self.cursor.min(target);
                    let mut end = self.cursor.max(target);

                    if let Motion::Find {
                        direction: Direction::Forward,
                        ..
                    } = motion
                    {
                        end = self.document.nth_next_grapheme_boundary(end, 1);
                    }

                    self.operate(operator, start, end);
                }
            }
            Action::Operate { .. } => {}
            Action::Undo => (0..n).for_each(|_| self.undo()),
            Action::Redo => (0..n).for_each(|_| self.redo()),
        }
    }

    fn operate(&mut self, operator: Operator, start: usize, end: usize) {
        match operator {
            Operator::Delete => self.delete_range(start, end),
            Operator::Change => {
                self.delete_range(start, end);
                self.mode = Mode::Insert;
            }
            Operator::Yank => {}
        }
    }

    fn delete_range(&mut self, start: usize, end: usize) {
        if start < end {
            self.apply(Transaction::delete(self.cursor, start, end));
        }
    }

    fn run(&mut self, transaction: &Transaction) -> Transaction {
        let inverse = self.document.run_transaction(transaction);
        self.cursor = transaction.cursor_after();
        self.set_max_col();

        inverse
    }

    fn apply(&mut self, transaction: Transaction) {
        let inverse = self.run(&transaction);
        self.undo.push(inverse);
        self.redo.clear();
    }

    fn undo(&mut self) {
        if let Some(transaction) = self.undo.pop() {
            let inverse = self.run(&transaction);
            self.redo.push(inverse);
        }
    }

    fn redo(&mut self) {
        if let Some(transaction) = self.redo.pop() {
            let inverse = self.run(&transaction);
            self.undo.push(inverse);
        }
    }

    pub fn insert(&mut self, val: &str) {
        self.apply(Transaction::insert(self.cursor, val));
    }

    pub fn remove(&mut self) {
        let start = self.document.nth_prev_grapheme_boundary(self.cursor, 1);
        self.delete_range(start, self.cursor);
    }

    pub fn add_to_count(&mut self, val: String) {
        if let Some(count) = self.count.clone() {
            self.count = Some(count + val.as_str());
        } else {
            self.count = Some(val);
        }
    }

    pub fn clear_count(&mut self) {
        self.count = None;
    }

    pub fn count(&self) -> &Option<String> {
        &self.count
    }

    fn take_count(&mut self) -> Option<usize> {
        self.count.take().and_then(|count| count.parse().ok())
    }

    pub fn start_operator(&mut self, operator: Operator) {
        self.pending = Some((operator, self.take_count()));
    }

    pub fn clear_pending(&mut self) {
        self.pending_callback = None;
        self.pending = None;
        self.clear_count();
    }

    pub fn run_motion(&mut self, motion: Motion) {
        let count = self.take_count();

        let command = match self.pending.take() {
            None => Command::new(count, Action::Move(motion)),
            Some((operator, first)) => {
                let count = match (first, count) {
                    (Some(a), Some(b)) => Some(a.saturating_mul(b)),
                    (a, b) => a.or(b),
                };
                let target = Target::Motion(motion);

                Command::new(count, Action::Operate { operator, target })
            }
        };

        self.execute(command);
    }

    pub fn run_action(&mut self, action: Action) {
        let count = self.take_count();
        self.pending = None;
        self.execute(Command::new(count, action));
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

    pub fn goto(&mut self, pos: usize) {
        self.cursor = pos;
        self.set_max_col();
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

                handle_key_event(event, this, cx);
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

    fn find(s: &mut EditorState, target: char, direction: Direction, till: bool) {
        s.run_motion(Motion::Find {
            target,
            direction,
            till,
        });
    }

    #[test]
    fn find_moves_onto_target() {
        let mut s = state("abcabc\n");
        find(&mut s, 'c', Direction::Forward, false);
        assert_eq!(s.cursor, 2);
        find(&mut s, 'c', Direction::Forward, false);
        assert_eq!(s.cursor, 5);
        find(&mut s, 'a', Direction::Backward, false);
        assert_eq!(s.cursor, 3);
    }

    #[test]
    fn till_stops_next_to_target() {
        let mut s = state("abcabc\n");
        find(&mut s, 'c', Direction::Forward, true);
        assert_eq!(s.cursor, 1);
        s.goto(5);
        find(&mut s, 'a', Direction::Backward, true);
        assert_eq!(s.cursor, 4);
    }

    #[test]
    fn find_without_match_stays_put() {
        for direction in [Direction::Forward, Direction::Backward] {
            for till in [false, true] {
                let mut s = state("abc\n");
                s.goto(1);
                find(&mut s, 'z', direction, till);
                assert_eq!(s.cursor, 1);
            }
        }
    }

    #[test]
    fn delete_with_find() {
        for (start, target, direction, till, expected) in [
            (0, 'c', Direction::Forward, false, "de\n"),
            (0, 'c', Direction::Forward, true, "cde\n"),
            (0, 'z', Direction::Forward, false, "abcde\n"),
            (4, 'b', Direction::Backward, false, "ae\n"),
            (4, 'b', Direction::Backward, true, "abe\n"),
        ] {
            let mut s = state("abcde\n");
            s.goto(start);
            s.start_operator(Operator::Delete);
            find(&mut s, target, direction, till);
            assert_eq!(s.document.get_line_range(0, 1), vec![expected]);
        }
    }

    #[test]
    fn find_uses_count() {
        let mut s = state("a b a b a\n");
        s.add_to_count("2".into());
        find(&mut s, 'a', Direction::Forward, false);
        assert_eq!(s.cursor, 8);
        s.add_to_count("2".into());
        find(&mut s, ' ', Direction::Backward, false);
        assert_eq!(s.cursor, 5);
        s.add_to_count("9".into());
        find(&mut s, 'a', Direction::Backward, false);
        assert_eq!(s.cursor, 5);
    }

    #[test]
    fn operator_and_motion_counts_multiply() {
        let mut s = state("abcdefgh\n");
        s.add_to_count("2".into());
        s.start_operator(Operator::Delete);
        s.add_to_count("3".into());
        s.run_motion(Motion::Right);
        assert_eq!(s.document.get_line_range(0, 1), vec!["gh\n"]);
    }

    #[test]
    fn undo_and_redo_walk_through_history() {
        let mut s = state("\n");
        s.insert("a");
        s.insert("b");

        for (action, expected) in [
            (Action::Undo, "a\n"),
            (Action::Undo, "\n"),
            (Action::Undo, "\n"),
            (Action::Redo, "a\n"),
            (Action::Redo, "ab\n"),
            (Action::Redo, "ab\n"),
            (Action::Undo, "a\n"),
        ] {
            s.run_action(action);
            assert_eq!(s.document.get_line_range(0, 1), vec![expected]);
        }
    }
}
