use std::ops::Range;

use gpui::{
    Context, EventEmitter, FocusHandle, InteractiveElement, KeyDownEvent, ParentElement, Render,
    Styled, div, relative, rgb,
};

use crate::{
    command::{Action, Command, Direction, Motion, Operator, Target},
    command_line::CommandLineMode,
    document::Document,
    input::{key::Key, parser::Parser},
    keybind::handle_key_event,
    motion::Destination,
    selection::Selection,
    text_object::TextRange,
    transaction::{Edit, Transaction},
    ui::get_theme,
};

mod editor_surface;

pub enum Mode {
    Normal,
    Insert,
    Visual,
}

pub enum VisualKind {
    Charwise,
    Linewise,
    Blockwise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewOption {
    CmdLine(CommandLineMode),
    FileExplorer,
    FilePicker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenViewEvent(pub ViewOption);

impl OpenViewEvent {
    pub fn get(&self) -> ViewOption {
        self.0
    }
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
    pub cursor: Selection,
    pub max_col: usize,
    pub mode: Mode,
    x_scroll: f64,
    y_scroll: f64,
    pub parser: Parser,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    pub register: Option<Register>,
    pub last_find: Option<(char, Direction, bool)>,
    search_query: String,
    pub search_direction: Direction,
    search_results: Vec<Range<usize>>,
    search_stale: bool,
}

pub struct Editor {
    pub state: EditorState,
    focus_handle: FocusHandle,
}

impl Editor {
    pub fn new(document: Document, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();

        Self {
            state: EditorState::new(document),
            focus_handle,
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<OpenViewEvent> for Editor {}

impl EditorState {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            mode: Mode::Normal,
            cursor: Selection::new(0, 0),
            max_col: 0,
            x_scroll: 0.0,
            y_scroll: 0.0,
            parser: Parser::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            register: None,
            last_find: None,
            search_query: String::new(),
            search_direction: Direction::Forward,
            search_results: Vec::new(),
            search_stale: false,
        }
    }

    pub fn load_search_results(&mut self, val: String, direction: Direction) {
        self.search_query = val;
        self.search_direction = direction;
        self.search_stale = true;
        self.perform(Command::new(
            None,
            Action::Move(Motion::Search { reverse: false }),
        ));
    }

    fn refresh_search_results(&mut self) {
        if self.search_stale {
            self.search_results = self.document.search_fwd(&self.search_query);
            self.search_stale = false;
        }
    }

    pub fn nth_search_pos(&self, direction: Direction, n: usize) -> Option<usize> {
        let results = &self.search_results;
        let first = match direction {
            Direction::Forward => results.partition_point(|res| res.start <= self.cursor.head()),
            Direction::Backward => {
                results.partition_point(|res| res.start < self.cursor.head())
                    + results.len().saturating_sub(1)
            }
        };

        self.nth_search_result(first, direction, n)
            .map(|res| res.start)
    }

    fn nth_search_match(&self, direction: Direction, n: usize) -> Option<TextRange> {
        let results = &self.search_results;
        let first = match direction {
            Direction::Forward => results.partition_point(|res| res.end <= self.cursor.head()),
            Direction::Backward => {
                results.partition_point(|res| res.start <= self.cursor.head())
                    + results.len().saturating_sub(1)
            }
        };

        self.nth_search_result(first, direction, n)
            .map(|res| TextRange {
                start: res.start,
                end: res.end,
                linewise: false,
            })
    }

    fn nth_search_result(
        &self,
        first: usize,
        direction: Direction,
        n: usize,
    ) -> Option<&Range<usize>> {
        let len = self.search_results.len();

        if len == 0 {
            return None;
        }

        let offset = (n - 1) % len;
        let index = match direction {
            Direction::Forward => first + offset,
            Direction::Backward => first + len - offset,
        };

        self.search_results.get(index % len)
    }

    fn record_find(&mut self, action: Action) {
        if let Action::Move(motion)
        | Action::Operate {
            target: Target::Motion(motion),
            ..
        } = action
            && let Motion::Find {
                target,
                direction,
                till,
            } = motion
        {
            self.last_find = Some((target, direction, till));
        }
    }

    pub fn execute(&mut self, command: Command, cx: &mut Context<'_, Editor>) {
        if let Action::OpenView(view) = command.action {
            cx.emit(OpenViewEvent(view));
        } else {
            self.perform(command);
        }
    }

    fn perform(&mut self, command: Command) {
        let n = command.repeat();
        self.record_find(command.action);

        if let Action::Move(Motion::Search { .. })
        | Action::Operate {
            target: Target::Motion(Motion::Search { .. }) | Target::SearchMatch(_),
            ..
        } = command.action
        {
            self.refresh_search_results();
        }

        match command.action {
            Action::Move(motion) => {
                if let Some(dest) = Destination::resolve_motion(motion, self, command.count) {
                    self.cursor.set_pos(dest.pos, false);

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
                    let range = dest.to_range(&self.document, self.cursor.head());

                    self.operate(operator, range);
                }
            }
            Action::Operate {
                operator,
                target: Target::TextObject { scope, object },
            } => {
                if let Some(range) =
                    object.resolve(scope, self.document.text(), self.cursor.head(), n)
                {
                    self.operate(operator, range);
                }
            }
            Action::Operate {
                operator,
                target: Target::SearchMatch(direction),
            } => {
                if let Some(range) = self.nth_search_match(direction, n) {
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
            Action::OpenView(_) => {}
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
                self.cursor.head(),
                cursor,
            ));
        } else if !register.text.is_empty() {
            let text = register.text.repeat(n);
            let line_end = self
                .document
                .nth_next_line_pos(self.cursor.head(), 0, usize::MAX);
            let pos = self
                .document
                .nth_next_grapheme_boundary(self.cursor.head(), 1)
                .min(line_end);
            let end = pos + text.chars().count();

            self.apply(Transaction::new(
                vec![Edit::insert(pos, text)],
                self.cursor.head(),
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
            self.apply(Transaction::delete(
                self.cursor.head(),
                range.start,
                range.end,
            ));
        }
    }

    fn run(&mut self, transaction: &Transaction) -> Transaction {
        let inverse = self.document.run_transaction(transaction);
        self.search_stale = true;
        self.cursor.set_pos(transaction.cursor_after(), false);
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
        self.apply(Transaction::insert(self.cursor.head(), val));
    }

    pub fn remove(&mut self) {
        let start = self
            .document
            .nth_prev_grapheme_boundary(self.cursor.head(), 1);
        let range = TextRange {
            start,
            end: self.cursor.head(),
            linewise: false,
        };
        self.delete_range(range);
    }

    fn set_max_col(&mut self) {
        let line_idx = self.document.get_line_idx(self.cursor.head());
        let line_start = self.document.get_char_idx_at_line(line_idx);

        self.max_col = self.cursor.head() - line_start;
    }

    pub fn get_line(&self) -> usize {
        self.document.get_line_idx(self.cursor.head())
    }

    pub fn get_col(&self) -> usize {
        let line_idx = self.document.get_line_idx(self.cursor.head());
        let char_idx = self.document.get_char_idx_at_line(line_idx);

        self.cursor.head().saturating_sub(char_idx)
    }

    pub fn goto(&mut self, pos: usize) {
        self.cursor.set_pos(pos, false);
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
        };
        let line = self.state.get_line() + 1;
        let col = self.state.get_col() + 1;

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                handle_key_event(Key::normalize(ev), this, cx);
            }))
            .size_full()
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{key::KeyCode, parser::ParserResult};

    fn press(state: &mut EditorState, keys: &str) {
        for c in keys.chars() {
            let key = Key::new(KeyCode::Character(c), false, false);

            if let ParserResult::Complete(command) = state.parser.feed(key, false) {
                state.perform(command);
            }
        }
    }

    #[test]
    fn repeat_find_moves() {
        for (keys, start, expected) in [
            (";", 0, 0),
            (",", 0, 0),
            ("f.;", 0, 3),
            ("f.;;", 0, 5),
            ("f.;;,", 0, 3),
            ("f.;;,;", 0, 5),
            ("f.2;", 0, 5),
            ("f.9;", 0, 1),
            ("F.;", 6, 3),
            ("F.;,", 6, 5),
            ("t.;", 0, 2),
            ("t.;;", 0, 4),
            ("t.;;;", 0, 4),
            ("t.2;", 0, 2),
            ("t.;;,", 0, 2),
            ("T.;", 6, 4),
            ("T.;,", 6, 4),
        ] {
            let mut state = EditorState::new(Document::from_str("a.b.c.d"));
            state.goto(start);
            press(&mut state, keys);

            assert_eq!(state.cursor.head(), expected, "{keys} from {start}");
        }
    }

    #[test]
    fn repeat_find_with_operators() {
        for (keys, expected) in [
            ("df.;", "b.c.d"),
            ("df.d;", "c.d"),
            ("f.d;", "ac.d"),
            ("f.;d,", "a.c.d"),
        ] {
            let mut state = EditorState::new(Document::from_str("a.b.c.d"));
            press(&mut state, keys);

            assert_eq!(state.document.text().to_string(), expected, "{keys}");
        }
    }

    fn search(text: &str, query: &str, direction: Direction) -> EditorState {
        let mut state = EditorState::new(Document::from_str(text));
        state.load_search_results(query.to_string(), direction);
        state
    }

    #[test]
    fn search_jumps_from_cursor() {
        use Direction::{Backward, Forward};

        for (text, direction, expected) in [
            ("xfoo foo\n", Forward, 1),
            ("foo foo\n", Forward, 4),
            ("héé foo", Forward, 4),
            ("xfoo foo\n", Backward, 5),
        ] {
            assert_eq!(search(text, "foo", direction).cursor.head(), expected);
        }
    }

    #[test]
    fn search_without_match_does_nothing() {
        for query in ["zzz", ""] {
            for keys in ["n", "N", "dn", "dN", "dgn", "dgN", "cgn"] {
                let mut state = search("foo bar\n", query, Direction::Backward);
                press(&mut state, keys);

                assert_eq!(state.cursor.head(), 0);
                assert_eq!(state.document.text().to_string(), "foo bar\n");
                assert!(matches!(state.mode, Mode::Normal));
            }
        }
    }

    #[test]
    fn search_keys_match_neovim() {
        use Direction::{Backward, Forward};

        for (direction, start, keys, text, cursor) in [
            (Forward, 1, "n", "-foo-foo-foo-", 5),
            (Forward, 1, "2n", "-foo-foo-foo-", 9),
            (Forward, 1, "3n", "-foo-foo-foo-", 1),
            (Forward, 1, "N", "-foo-foo-foo-", 9),
            (Forward, 1, "2N", "-foo-foo-foo-", 5),
            (Forward, 0, "dn", "foo-foo-foo-", 0),
            (Forward, 1, "dn", "-foo-foo-", 1),
            (Forward, 2, "dn", "-ffoo-foo-", 2),
            (Forward, 2, "dN", "-oo-foo-foo-", 1),
            (Forward, 12, "dn", "--", 1),
            (Backward, 0, "n", "-foo-foo-foo-", 9),
            (Backward, 0, "N", "-foo-foo-foo-", 1),
            (Backward, 6, "n", "-foo-foo-foo-", 5),
            (Backward, 6, "dn", "-foo-oo-foo-", 5),
            (Backward, 6, "dN", "-foo-ffoo-", 6),
            (Forward, 0, "dgn", "--foo-foo-", 1),
            (Forward, 0, "dgN", "-foo-foo--", 9),
            (Forward, 0, "d2gn", "-foo--foo-", 5),
            (Forward, 0, "d2gN", "-foo--foo-", 5),
            (Forward, 2, "dgn", "--foo-foo-", 1),
            (Forward, 2, "dgN", "--foo-foo-", 1),
            (Forward, 2, "d2gN", "-foo-foo--", 9),
            (Forward, 4, "dgn", "-foo--foo-", 5),
            (Forward, 4, "dgN", "--foo-foo-", 1),
            (Forward, 12, "dgn", "--foo-foo-", 1),
            (Backward, 0, "dgn", "--foo-foo-", 1),
            (Backward, 12, "dgN", "-foo-foo--", 9),
        ] {
            let mut state = search("-foo-foo-foo-", "foo", direction);
            state.goto(start);
            press(&mut state, keys);

            assert_eq!(
                (
                    state.document.text().to_string().as_str(),
                    state.cursor.head()
                ),
                (text, cursor),
                "{keys} from {start} {direction:?}"
            );
        }
    }

    #[test]
    fn change_and_yank_search_match() {
        let mut state = search("-foo-foo-", "foo", Direction::Forward);
        press(&mut state, "ygn");
        assert_eq!(state.register.as_ref().unwrap().text, "foo");

        press(&mut state, "cgn");
        assert_eq!(state.document.text().to_string(), "--foo-");
        assert!(matches!(state.mode, Mode::Insert));
    }

    #[test]
    fn search_results_follow_edits() {
        let mut state = search("-foo-foo\n", "foo", Direction::Forward);
        state.goto(0);
        state.insert("xx");
        press(&mut state, "n");
        assert_eq!(state.cursor.head(), 3);

        press(&mut state, "d2gnn");
        assert_eq!(state.cursor.head(), 3);

        press(&mut state, "un");
        assert_eq!(state.document.text().to_string(), "xx-foo-foo\n");
        assert_eq!(state.cursor.head(), 7);
    }

    #[test]
    fn matching_bracket_with_operators() {
        for (text, start, keys, expected) in [
            ("f(a(b))c", 1, "d%", "fc"),
            ("f(a(b))c", 6, "d%", "fc"),
            ("f(a(b))c", 1, "%%d%", "fc"),
            ("f(ac", 1, "d%", "f(ac"),
            ("f(ac", 1, "c%", "f(ac"),
        ] {
            let mut state = EditorState::new(Document::from_str(text));
            state.goto(start);
            press(&mut state, keys);

            assert_eq!(state.document.text().to_string(), expected, "{keys}");
            assert!(matches!(state.mode, Mode::Normal));
        }
    }
}
