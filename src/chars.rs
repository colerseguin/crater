use ropey::Rope;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CharClass {
    Blank,
    Word,
    Punctuation,
}

pub fn skip_forward(
    rope: &Rope,
    mut pos: usize,
    max: usize,
    matches: impl Fn(char) -> bool,
) -> usize {
    while pos < max && matches(rope.char(pos)) {
        pos += 1;
    }
    pos
}

pub fn skip_backward(
    rope: &Rope,
    mut pos: usize,
    min: usize,
    matches: impl Fn(char) -> bool,
) -> usize {
    while pos > min && matches(rope.char(pos - 1)) {
        pos -= 1;
    }
    pos
}

pub fn is_blank(c: char) -> bool {
    char_class(c) == CharClass::Blank
}

pub fn char_class(c: char) -> CharClass {
    if c.is_whitespace() {
        CharClass::Blank
    } else if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else {
        CharClass::Punctuation
    }
}
