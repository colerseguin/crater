use crate::{
    command::{Action, Command, Direction, Motion, Operator, Scope, Target},
    command_line::CommandLineMode,
    editor::ViewOption,
    input::key::{Key, KeyCode},
    text_object::TextObject,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserResult {
    Pending,
    Invalid,
    Complete(Command),
}

#[derive(Debug, Clone, Copy, Default)]
enum Waiting {
    #[default]
    Command,
    Goto,
    Find {
        direction: Direction,
        till: bool,
    },
    TextObject(Scope),
}

#[derive(Debug, Default)]
pub struct Parser {
    count: Option<usize>,
    operator: Option<(Operator, Option<usize>)>,
    waiting: Waiting,
}

impl std::fmt::Display for Parser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some((operator, count)) = self.operator {
            if let Some(count) = count {
                write!(f, "{count}")?;
            }

            f.write_str(match operator {
                Operator::Delete => "d",
                Operator::Yank => "y",
                Operator::Change => "c",
            })?;
        }

        if let Some(count) = self.count {
            write!(f, "{count}")?;
        }

        f.write_str(match self.waiting {
            Waiting::Command => "",
            Waiting::Goto => "g",
            Waiting::Find { direction, till } => match (direction, till) {
                (Direction::Forward, false) => "f",
                (Direction::Backward, false) => "F",
                (Direction::Forward, true) => "t",
                (Direction::Backward, true) => "T",
            },
            Waiting::TextObject(Scope::Inside) => "i",
            Waiting::TextObject(Scope::Around) => "a",
        })
    }
}

impl Parser {
    pub fn feed(&mut self, key: Key, visual: bool) -> ParserResult {
        let KeyCode::Character(c) = key.code else {
            return self.invalid();
        };

        if key.alt || key.ctrl {
            return self.feed_modified(c, key);
        }

        match std::mem::take(&mut self.waiting) {
            Waiting::Command => self.feed_command(c, visual),
            Waiting::Goto => self.feed_goto(c),
            Waiting::Find { direction, till } => self.motion(Motion::Find {
                target: c,
                direction,
                till,
            }),
            Waiting::TextObject(scope) => self.feed_text_object(c, scope),
        }
    }

    fn feed_text_object(&mut self, c: char, scope: Scope) -> ParserResult {
        let object = match c {
            'w' => TextObject::Word,
            'p' => TextObject::Paragraph,
            '"' | '\'' | '`' => TextObject::Quote(c),
            '<' | '>' => TextObject::Pair {
                open: '<',
                close: '>',
            },
            '[' | ']' => TextObject::Pair {
                open: '[',
                close: ']',
            },
            '(' | ')' | 'b' => TextObject::Pair {
                open: '(',
                close: ')',
            },
            '{' | '}' | 'B' => TextObject::Pair {
                open: '{',
                close: '}',
            },
            _ => return self.invalid(),
        };

        self.target(Target::TextObject { scope, object })
    }

    fn feed_goto(&mut self, c: char) -> ParserResult {
        match c {
            'g' => self.motion(Motion::FileStart),
            'e' => self.motion(Motion::FileEnd),
            'm' => self.motion(Motion::LineMiddle), // TODO: Middle of screen line
            'M' => self.motion(Motion::LineMiddle),
            '_' => self.motion(Motion::LastInLine),
            'n' if self.operator.is_some() => self.target(Target::SearchMatch(Direction::Forward)),
            'N' if self.operator.is_some() => self.target(Target::SearchMatch(Direction::Backward)),
            _ => self.invalid(),
        }
    }

    fn feed_command(&mut self, c: char, visual: bool) -> ParserResult {
        match c {
            '1'..='9' => self.push_digit(c),
            '0' if self.count.is_some() => self.push_digit(c),
            'i' if visual || self.operator.is_some() => {
                self.wait(Waiting::TextObject(Scope::Inside))
            }
            'a' if visual || self.operator.is_some() => {
                self.wait(Waiting::TextObject(Scope::Around))
            }
            'h' => self.motion(Motion::Left),
            'j' => self.motion(Motion::Down),
            'k' => self.motion(Motion::Up),
            'l' => self.motion(Motion::Right),
            'w' => self.motion(Motion::WordForward),
            'W' => self.motion(Motion::LongWordForward),
            'b' => self.motion(Motion::WordBackward),
            'B' => self.motion(Motion::LongWordBackward),
            'e' => self.motion(Motion::WordEnd),
            'E' => self.motion(Motion::LongWordEnd),
            '}' => self.motion(Motion::ParagraphForward),
            '{' => self.motion(Motion::ParagraphBackward),
            '0' => self.motion(Motion::LineStart),
            '^' => self.motion(Motion::FirstInLine),
            '$' => self.motion(Motion::LineEnd),
            'G' => self.motion(Motion::FileEnd),
            'g' => self.wait(Waiting::Goto),
            'f' => self.find(Direction::Forward, false),
            'F' => self.find(Direction::Backward, false),
            't' => self.find(Direction::Forward, true),
            'T' => self.find(Direction::Backward, true),
            ';' => self.motion(Motion::RepeatFind { reverse: false }),
            ',' => self.motion(Motion::RepeatFind { reverse: true }),
            'd' => self.operator(Operator::Delete),
            'c' => self.operator(Operator::Change),
            'y' => self.operator(Operator::Yank),
            'u' => self.action(Action::Undo),
            'i' => self.action(Action::EnterInsert),
            '%' => {
                if self.count.is_some() {
                    self.motion(Motion::PercentLine)
                } else {
                    self.motion(Motion::MatchingBracket)
                }
            }
            ':' => self.action(Action::OpenView(ViewOption::CmdLine(CommandLineMode::Cmd))),
            '/' => self.action(Action::OpenView(ViewOption::CmdLine(
                CommandLineMode::Search(Direction::Forward),
            ))),
            '?' => self.action(Action::OpenView(ViewOption::CmdLine(
                CommandLineMode::Search(Direction::Backward),
            ))),
            'n' => self.motion(Motion::Search { reverse: false }),
            'N' => self.motion(Motion::Search { reverse: true }),
            'p' => self.action(Action::Paste),
            _ => self.invalid(),
        }
    }

    fn operator(&mut self, operator: Operator) -> ParserResult {
        match self.operator {
            None => {
                self.operator = Some((operator, self.count.take()));
                ParserResult::Pending
            }
            Some((pending, _)) if pending == operator => self.target(Target::Line),
            Some(_) => self.invalid(),
        }
    }

    fn find(&mut self, direction: Direction, till: bool) -> ParserResult {
        self.wait(Waiting::Find { direction, till })
    }

    fn motion(&mut self, motion: Motion) -> ParserResult {
        if self.operator.is_some() {
            self.target(Target::Motion(motion))
        } else {
            self.complete(self.count, Action::Move(motion))
        }
    }

    fn target(&mut self, target: Target) -> ParserResult {
        let Some((operator, first)) = self.operator else {
            return self.invalid();
        };

        let count = match (first, self.count) {
            (Some(a), Some(b)) => Some(a.saturating_mul(b)),
            (a, b) => a.or(b),
        };

        self.complete(count, Action::Operate { operator, target })
    }

    fn wait(&mut self, waiting: Waiting) -> ParserResult {
        self.waiting = waiting;
        ParserResult::Pending
    }

    fn push_digit(&mut self, c: char) -> ParserResult {
        let digit = c as usize - '0' as usize;
        let count = self.count.unwrap_or(0);

        self.count = Some(count.saturating_mul(10).saturating_add(digit));
        ParserResult::Pending
    }

    fn feed_modified(&mut self, c: char, key: Key) -> ParserResult {
        match (c, key.ctrl, key.alt, self.waiting) {
            ('r', true, false, Waiting::Command) => self.action(Action::Redo),
            _ => self.invalid(),
        }
    }

    fn action(&mut self, action: Action) -> ParserResult {
        if self.operator.is_some() {
            self.invalid()
        } else {
            self.complete(self.count, action)
        }
    }

    fn complete(&mut self, count: Option<usize>, action: Action) -> ParserResult {
        self.reset();
        ParserResult::Complete(Command::new(count, action))
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn invalid(&mut self) -> ParserResult {
        self.reset();
        ParserResult::Invalid
    }
}
