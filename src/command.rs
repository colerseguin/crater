use crate::{editor::ViewOption, text_object::TextObject};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub count: Option<usize>,
    pub action: Action,
}

impl Command {
    pub fn new(count: Option<usize>, action: Action) -> Self {
        Self { count, action }
    }

    pub fn repeat(&self) -> usize {
        self.count.unwrap_or(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move(Motion),
    Operate { operator: Operator, target: Target },
    Undo,
    Redo,
    EnterInsert,
    EnterVisual,
    OpenView(ViewOption),
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Yank,
    Change,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Motion(Motion),
    TextObject { scope: Scope, object: TextObject },
    SearchMatch(Direction),
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordForward,
    WordBackward,
    LongWordForward,
    LongWordBackward,
    WordEnd,
    LongWordEnd,
    FirstInLine,
    ParagraphForward,
    ParagraphBackward,
    LastInLine,
    LineStart,
    LineMiddle,
    LineEnd,
    FileStart,
    FileMiddle,
    FileEnd,
    Find {
        target: char,
        direction: Direction,
        till: bool,
    },
    RepeatFind {
        reverse: bool,
    },
    Search {
        reverse: bool,
    },
    MatchingBracket,
    PercentLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

impl Direction {
    pub fn reversed(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Inside,
    Around,
}
