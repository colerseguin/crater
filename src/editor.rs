use gpui::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, KeyDownEvent, ParentElement,
    Render, Styled, WindowOptions, div, relative, rgb,
};
use std::path::Path;

use crate::{
    action::{Action, Command, Operator, Target},
    command::CommandLine,
    document::Document,
    input::{key::Key, parser::Parser},
    keybind::handle_key_event,
    motion::Destination,
    text_object::TextRange,
    transaction::{Edit, Transaction},
    ui::get_theme,
    ui::text_input::{OnSubmit, TextInput},
};

mod editor_surface;

pub enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
}

pub struct Register {
    pub text: String,
    pub linewise: bool,
}

impl Register {
    pub fn new(text: String, linewise: bool) -> Self {
        Self { text, linewise }
    }
}

pub struct EditorState {
    pub document: Document,
    pub cursor: usize,
    pub max_col: usize,
    pub mode: Mode,
    x_scroll: f64,
    y_scroll: f64,
    pub parser: Parser,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    pub register: Option<Register>,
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
            parser: Parser::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            register: None,
        }
    }

    pub fn execute(&mut self, command: Command) {
        let n = command.repeat();

        match command.action {
            Action::Move(motion) => {
                if let Some(dest) = Destination::resolve_motion(motion, self, command.count) {
                    self.cursor = dest.pos;

                    if !dest.keep_column {
                        self.set_max_col();
                    }
                }
            }
            Action::Operate {
                operator,
                target: Target::Motion(motion),
            } => {
                if let Some(dest) = Destination::resolve_motion(motion, self, command.count) {
                    let range = dest.to_range(&self.document, self.cursor);

                    self.operate(operator, range);
                }
            }
            Action::Operate {
                operator,
                target: Target::TextObject { scope, object },
            } => {
                if let Some(range) = object.resolve(scope, self.document.text(), self.cursor, n) {
                    self.operate(operator, range);
                }
            }
            Action::Operate {
                target: Target::Line,
                operator,
            } => {
                let line = self.get_line();
                let end_line = line.saturating_add(n).min(self.document.get_lines_len());
                let start = self.document.get_char_idx_at_line(line);
                let end = self.document.get_char_idx_at_line(end_line);

                self.operate(
                    operator,
                    TextRange {
                        start,
                        end,
                        linewise: true,
                    },
                );
            }
            Action::Undo => (0..n).for_each(|_| self.undo()),
            Action::Redo => (0..n).for_each(|_| self.redo()),
            Action::EnterInsert => self.mode = Mode::Insert,
            Action::EnterCommandLine => self.mode = Mode::Command,
            Action::EnterVisual => self.mode = Mode::Visual,
            Action::Paste => self.paste(n),
        }
    }

    fn operate(&mut self, operator: Operator, range: TextRange) {
        match operator {
            Operator::Delete => self.delete_range(range),
            Operator::Change => {
                self.delete_range(self.without_last_newline(range));
                self.goto(range.start);
                self.mode = Mode::Insert;
            }
            Operator::Yank => self.yank_range(self.without_last_newline(range)),
        }
    }

    fn paste(&mut self, n: usize) {
        let Some(register) = &self.register else {
            return;
        };

        if register.linewise {
            let lines = vec![register.text.as_str(); n].join("\n");
            let next_line = self.get_line() + 1;

            let (pos, text, cursor) = if next_line < self.document.get_lines_len() {
                let pos = self.document.get_char_idx_at_line(next_line);
                (pos, format!("{lines}\n"), pos + 1)
            } else {
                let pos = self.document.get_char_len();
                (pos, format!("\n{lines}"), pos + 1)
            };

            self.apply(Transaction::new(
                vec![Edit::insert(pos, text)],
                self.cursor,
                cursor,
            ));
        } else if !register.text.is_empty() {
            let text = register.text.repeat(n);
            let line_end = self.document.nth_next_line_pos(self.cursor, 0, usize::MAX);
            let pos = self
                .document
                .nth_next_grapheme_boundary(self.cursor, 1)
                .min(line_end);
            let end = pos + text.chars().count();

            self.apply(Transaction::new(
                vec![Edit::insert(pos, text)],
                self.cursor,
                end,
            ));
            self.goto(self.document.nth_prev_grapheme_boundary(end, 1));
        }
    }

    fn yank_range(&mut self, range: TextRange) {
        let slice = self.document.get_slice(range.start, range.end).to_string();

        self.set_register(Register::new(slice, range.linewise));
    }

    fn set_register(&mut self, register: Register) {
        self.register = Some(register);
    }

    fn without_last_newline(&self, mut range: TextRange) -> TextRange {
        if range.linewise
            && range.start < range.end
            && self.document.text().char(range.end - 1) == '\n'
        {
            range.end = self.document.nth_prev_grapheme_boundary(range.end, 1);
        }

        range
    }

    fn delete_range(&mut self, range: TextRange) {
        if range.start < range.end {
            self.apply(Transaction::delete(self.cursor, range.start, range.end));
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
        let range = TextRange {
            start,
            end: self.cursor,
            linewise: false,
        };
        self.delete_range(range);
    }

    fn set_max_col(&mut self) {
        let line_idx = self.document.get_line_idx(self.cursor);
        let line_start = self.document.get_char_idx_at_line(line_idx);

        self.max_col = self.cursor - line_start;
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

impl OnSubmit for Editor {
    fn on_submit(&mut self, val: &str) -> () {}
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

        let editor_entity = cx.entity().clone();
        let text_input = cx.new(|thing| TextInput::new(thing, editor_entity, ":".into()));

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                handle_key_event(Key::normalize(ev), this, cx);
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
                    .child(
                        div()
                            .flex()
                            .gap_x_2()
                            .child(self.state.parser.to_string())
                            .child(format!("{}:{}", line, col)),
                    ),
            )
            .child(text_input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        action::{Direction, Motion},
        input::{key::KeyCode, parser::ParserResult},
    };

    fn state(text: &str) -> EditorState {
        EditorState::new(Document::from_str(text))
    }

    #[test]
    fn left_at_start_stays_put() {
        let mut s = state("abc\n");
        press(&mut s, "h");
        assert_eq!(s.cursor, 0);
    }

    #[test]
    fn left_moves_back_one_grapheme() {
        let mut s = state("abc\n");
        s.cursor = 2;
        s.set_max_col();
        press(&mut s, "h");
        assert_eq!(s.cursor, 1);
    }

    #[test]
    fn right_moves_forward_n_graphemes() {
        let mut s = state("abcdef\n");
        press(&mut s, "3l");
        assert_eq!(s.cursor, 3);
    }

    #[test]
    fn right_skips_whole_grapheme_cluster() {
        let mut s = state("e\u{301}x\n");
        press(&mut s, "l");
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn left_skips_whole_grapheme_cluster() {
        let mut s = state("e\u{301}x\n");
        s.cursor = 2;
        s.set_max_col();
        press(&mut s, "h");
        assert_eq!(s.cursor, 0);
    }

    #[test]
    fn down_keeps_column() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 2;
        s.set_max_col();
        press(&mut s, "j");
        assert_eq!(s.cursor, 7);
    }

    #[test]
    fn up_keeps_column() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 7;
        s.set_max_col();
        press(&mut s, "k");
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn up_on_first_line_keeps_cursor_on_first_line() {
        let mut s = state("abcd\nefgh\n");
        s.cursor = 2;
        s.set_max_col();
        press(&mut s, "k");
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn down_clamps_to_shorter_line_without_landing_on_newline() {
        let mut s = state("abcdef\nab\n");
        s.cursor = 5;
        s.set_max_col();
        press(&mut s, "j");
        assert_eq!(s.cursor, 9);
    }

    #[test]
    fn up_clamps_with_crlf() {
        let mut s = state("ab\r\nabcdef\r\n");
        s.cursor = 4 + 5;
        s.set_max_col();
        press(&mut s, "k");
        assert_eq!(s.cursor, 2);
    }

    #[test]
    fn down_by_large_n_goes_to_last_line() {
        let mut s = state("a\nb\nc");
        press(&mut s, "100j");
        assert_eq!(s.document.get_line_idx(s.cursor), 2);
    }

    fn press(s: &mut EditorState, keys: &str) {
        for c in keys.chars() {
            let key = Key::new(KeyCode::Character(c), false, false);

            if let ParserResult::Complete(command) = s.parser.feed(key, false) {
                s.execute(command);
            }
        }
    }

    fn find(s: &mut EditorState, target: char, direction: Direction, till: bool) {
        s.execute(Command::new(
            None,
            Action::Move(Motion::Find {
                target,
                direction,
                till,
            }),
        ));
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
            s.execute(Command::new(
                None,
                Action::Operate {
                    operator: Operator::Delete,
                    target: Target::Motion(Motion::Find {
                        target,
                        direction,
                        till,
                    }),
                },
            ));
            assert_eq!(s.document.get_line_range(0, 1), vec![expected]);
        }
    }

    #[test]
    fn find_uses_count() {
        let mut s = state("a b a b a\n");
        press(&mut s, "2fa");
        assert_eq!(s.cursor, 8);
        press(&mut s, "2F ");
        assert_eq!(s.cursor, 5);
        press(&mut s, "9Fa");
        assert_eq!(s.cursor, 5);
    }

    #[test]
    fn operator_and_motion_counts_multiply() {
        let mut s = state("abcdefgh\n");
        press(&mut s, "2d3l");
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
            s.execute(Command::new(None, action));
            assert_eq!(s.document.get_line_range(0, 1), vec![expected]);
        }
    }

    #[test]
    fn delete_text_objects() {
        for (text, cursor, keys, expected) in [
            ("one two three\n", 5, "diw", "one  three\n"),
            ("one two three\n", 5, "daw", "one three\n"),
            ("f(a, b)\n", 3, "di(", "f()\n"),
            ("x = \"hi\"\n", 5, "di\"", "x = \"\"\n"),
            ("a\n\nb\n", 0, "dap", "b\n"),
        ] {
            let mut s = state(text);
            s.goto(cursor);
            press(&mut s, keys);
            assert_eq!(s.document.text().to_string(), expected);
        }
    }

    #[test]
    fn goto_keys() {
        for (keys, expected) in [
            ("gg", 0),
            ("G", 10),
            ("ge", 10),
            ("gm", 7),
            ("gM", 7),
            ("g_", 8),
        ] {
            let mut s = state("abcd\nefgh\n");
            s.goto(6);
            press(&mut s, keys);
            assert_eq!(s.cursor, expected, "{keys}");
        }
    }

    #[test]
    fn mode_keys() {
        let mut s = state("abc\n");
        press(&mut s, "i");
        assert!(matches!(s.mode, Mode::Insert));

        let mut s = state("abc\n");
        press(&mut s, ":");
        assert!(matches!(s.mode, Mode::Command));
    }

    #[test]
    fn parser_shows_pending_keys() {
        let mut s = state("abc\n");

        for keys in ["2", "2d", "2d3", "2d3T", "di", "da", "3g", "f", "F", "t"] {
            s.parser = Parser::default();
            press(&mut s, keys);
            assert_eq!(s.parser.to_string(), keys);
        }

        press(&mut s, "x");
        assert_eq!(s.parser.to_string(), "");
    }

    #[test]
    fn goto_line_uses_count() {
        for (keys, expected) in [
            ("5G", 8),
            ("5gg", 8),
            ("1G", 0),
            ("G", 12),
            ("gg", 0),
            ("99G", 12),
            ("99gg", 12),
        ] {
            let mut s = state("a\nb\nc\nd\ne\nf\n");
            s.goto(4);
            press(&mut s, keys);
            assert_eq!(s.cursor, expected, "{keys}");
        }
    }

    #[test]
    fn delete_with_motions() {
        for (text, cursor, keys, expected) in [
            ("a\nb\nc\n", 0, "dj", "c\n"),
            ("a\nb\nc\n", 2, "dk", "c\n"),
            ("abc\ndef\nghi\n", 1, "dj", "ghi\n"),
            ("ab\ncd\nef\n", 4, "dG", "ab\n"),
            ("ab\ncd", 0, "dG", ""),
            ("ab\ncd\n", 4, "dgg", ""),
            ("a\nb\nc\nd\n", 2, "d3G", "a\nd\n"),
            ("a\nb\nc\nd\n", 4, "d2gg", "a\nd\n"),
            ("one two\n", 0, "dw", "two\n"),
            ("one two three\n", 0, "d2w", "three\n"),
            ("one two three\n", 8, "db", "one three\n"),
            ("one two\n", 4, "d0", "two\n"),
            ("one two\n", 3, "d$", "one\n"),
        ] {
            let mut s = state(text);
            s.goto(cursor);
            press(&mut s, keys);
            assert_eq!(s.document.text().to_string(), expected, "{keys}");
            press(&mut s, "u");
            assert_eq!(s.document.text().to_string(), text, "{keys}");
        }
    }
}
