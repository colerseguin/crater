pub enum Operator {
    Delete,
    Change,
    Yank,
}

pub enum Object {
    Inside,
    Around,
}

pub enum Motion {
    Left(usize),
    Rigth(usize),
    Up(usize),
    Down(usize),
    LineStart,
    LineEnd,
    FileStart,
    FileEnd,
    FindNext(char),
    FindPrev(char),
}

pub struct Selection {
    start: usize,
    end: usize,
}

impl Selection {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

pub struct Transaction {
    operator: Operator,
    object: Object,
    motion: Motion,
}

impl Transaction {
    pub fn new(operator: Operator, object: Object, motion: Motion) -> Self {
        Self {
            operator,
            object,
            motion,
        }
    }
}
