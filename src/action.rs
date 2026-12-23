use crate::text_object::TextObject;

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
    EnterCommandLine,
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
    WordEnd,
    FirstInLine,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Inside,
    Around,
}
