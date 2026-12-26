use ropey::Rope;

use crate::{
    chars::{CharClass, char_class, is_blank, skip_backward, skip_forward},
    command::Scope,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextObject {
    Word,
    Paragraph,
    Quote(char),
    Pair { open: char, close: char },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    pub start: usize,
    pub end: usize,
    pub linewise: bool,
}

impl TextObject {
    pub fn resolve(self, scope: Scope, rope: &Rope, cursor: usize, n: usize) -> Option<TextRange> {
        match self {
            Self::Word => word(scope, rope, cursor, n),
            Self::Paragraph => paragraph(scope, rope, cursor, n),
            Self::Quote(quote) => quoted(scope, rope, cursor, quote),
            Self::Pair { open, close } => pair(scope, rope, cursor, open, close, n),
        }
    }
}

impl TextRange {
    fn charwise(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            linewise: false,
        }
    }
}

fn word(scope: Scope, rope: &Rope, cursor: usize, n: usize) -> Option<TextRange> {
    let (line_start, line_end) = line_bounds(rope, cursor);

    if cursor >= line_end {
        return None;
    }

    let run_end = |pos: usize| {
        let class = char_class(rope.char(pos));
        skip_forward(rope, pos, line_end, |c| char_class(c) == class)
    };

    let class = char_class(rope.char(cursor));
    let start = skip_backward(rope, cursor, line_start, |c| char_class(c) == class);
    let first_end = run_end(cursor);
    let mut end = first_end;

    if scope == Scope::Inside {
        for _ in 1..n {
            if end == line_end {
                break;
            }
            end = run_end(end);
        }

        return Some(TextRange::charwise(start, end));
    }

    let starts_blank = class == CharClass::Blank;
    let extra_words = if starts_blank { n } else { n - 1 };

    for _ in 0..extra_words {
        let next = skip_forward(rope, end, line_end, is_blank);

        if next == line_end {
            break;
        }
        end = run_end(next);
    }

    if !starts_blank {
        Some(include_blanks(rope, start, end, line_start, line_end))
    } else if end > first_end {
        Some(TextRange::charwise(start, end))
    } else {
        None
    }
}

fn paragraph(scope: Scope, rope: &Rope, cursor: usize, n: usize) -> Option<TextRange> {
    let ends_with_newline = rope.len_chars() > 0 && rope.char(rope.len_chars() - 1) == '\n';
    let line_count = rope.len_lines() - usize::from(ends_with_newline);
    let line = rope.char_to_line(cursor);

    if line >= line_count {
        return None;
    }

    let is_blank = |line: usize| rope.line(line).chars().all(char::is_whitespace);
    let block_end = |mut line: usize, blank: bool| {
        while line < line_count && is_blank(line) == blank {
            line += 1;
        }
        line
    };
    let block_start = |mut line: usize, blank: bool| {
        while line > 0 && is_blank(line - 1) == blank {
            line -= 1;
        }
        line
    };

    let blank = is_blank(line);
    let mut first = block_start(line, blank);
    let first_block_end = block_end(line, blank);
    let mut last = first_block_end;
    let mut last_blank = blank;
    let blocks = match scope {
        Scope::Inside => n,
        Scope::Around => n.saturating_mul(2),
    };

    for _ in 1..blocks {
        if last == line_count {
            break;
        }
        last_blank = !last_blank;
        last = block_end(last, last_blank);
    }

    if scope == Scope::Around {
        if blank && last == first_block_end {
            return None;
        }
        if !blank && !last_blank {
            first = block_start(first, true);
        }
    }

    Some(TextRange {
        start: rope.line_to_char(first),
        end: rope.line_to_char(last),
        linewise: true,
    })
}

fn quoted(scope: Scope, rope: &Rope, cursor: usize, quote: char) -> Option<TextRange> {
    let (line_start, line_end) = line_bounds(rope, cursor);
    let mut open = None;
    let mut escaped = false;

    for pos in line_start..line_end {
        let c = rope.char(pos);

        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            match open.take() {
                None => open = Some(pos),
                Some(start) if pos >= cursor => {
                    return Some(match scope {
                        Scope::Inside => TextRange::charwise(start + 1, pos),
                        Scope::Around => include_blanks(rope, start, pos + 1, line_start, line_end),
                    });
                }
                Some(_) => {}
            }
        }
    }

    None
}

fn pair(
    scope: Scope,
    rope: &Rope,
    cursor: usize,
    open: char,
    close: char,
    n: usize,
) -> Option<TextRange> {
    let mut start = find_open(rope, cursor, open, close)?;

    for _ in 1..n {
        start = find_enclosing_open(rope, start, open, close)?;
    }

    let end = find_close(rope, start, open, close)?;

    if scope == Scope::Around {
        return Some(TextRange::charwise(start, end + 1));
    }

    let inner_start = start + 1;
    let first_line_end = line_bounds(rope, inner_start).1;
    let last_line_start = line_bounds(rope, end).0;
    let content_start = rope.line_to_char(rope.char_to_line(inner_start) + 1);
    let close_is_first = skip_backward(rope, end, last_line_start, is_blank) == last_line_start;

    if inner_start == first_line_end && close_is_first && content_start < last_line_start {
        return Some(TextRange {
            start: content_start,
            end: last_line_start,
            linewise: true,
        });
    }

    Some(TextRange::charwise(inner_start, end))
}

fn find_open(rope: &Rope, cursor: usize, open: char, close: char) -> Option<usize> {
    if rope.get_char(cursor) == Some(open) {
        return Some(cursor);
    }

    find_enclosing_open(rope, cursor, open, close)
}

pub fn find_enclosing_open(rope: &Rope, pos: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;

    for (offset, c) in rope.chars_at(pos).reversed().enumerate() {
        if c == close {
            depth += 1;
        } else if c == open {
            if depth == 0 {
                return Some(pos - offset - 1);
            }
            depth -= 1;
        }
    }

    None
}

pub fn find_close(rope: &Rope, start: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;

    for (offset, c) in rope.chars_at(start).enumerate() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(start + offset);
            }
        }
    }

    None
}

fn include_blanks(
    rope: &Rope,
    start: usize,
    end: usize,
    line_start: usize,
    line_end: usize,
) -> TextRange {
    let trailing = skip_forward(rope, end, line_end, is_blank);

    if trailing > end {
        return TextRange::charwise(start, trailing);
    }

    let leading = skip_backward(rope, start, line_start, is_blank);

    if leading > line_start {
        TextRange::charwise(leading, end)
    } else {
        TextRange::charwise(start, end)
    }
}

fn line_bounds(rope: &Rope, pos: usize) -> (usize, usize) {
    let line = rope.char_to_line(pos);
    let start = rope.line_to_char(line);
    let end = start + rope.line(line).len_chars();

    (
        start,
        skip_backward(rope, end, start, |c| matches!(c, '\n' | '\r')),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARENS: TextObject = TextObject::Pair {
        open: '(',
        close: ')',
    };
    const BRACES: TextObject = TextObject::Pair {
        open: '{',
        close: '}',
    };

    fn select(object: TextObject, scope: Scope, text: &str, cursor: usize) -> Option<String> {
        let rope = Rope::from(text);

        object
            .resolve(scope, &rope, cursor, 1)
            .map(|range| rope.slice(range.start..range.end).to_string())
    }

    fn check(object: TextObject, text: &str, cursor: usize, inside: &str, around: &str) {
        assert_eq!(
            select(object, Scope::Inside, text, cursor).as_deref(),
            Some(inside)
        );
        assert_eq!(
            select(object, Scope::Around, text, cursor).as_deref(),
            Some(around)
        );
    }

    #[test]
    fn words() {
        check(TextObject::Word, "one two three\n", 5, "two", "two ");
        check(TextObject::Word, "one two\n", 5, "two", " two");
        check(TextObject::Word, "one  two\n", 3, "  ", "  two");
        check(TextObject::Word, "  one\n", 3, "one", "one");
        check(TextObject::Word, "a.b\n", 1, ".", ".");
        check(TextObject::Word, "a\nb2 c\n", 2, "b2", "b2 ");
        assert_eq!(select(TextObject::Word, Scope::Inside, "\n", 0), None);
        assert_eq!(select(TextObject::Word, Scope::Inside, "", 0), None);
    }

    #[test]
    fn paragraphs() {
        let text = "a\nb\n\nc\n";

        check(TextObject::Paragraph, text, 2, "a\nb\n", "a\nb\n\n");
        check(TextObject::Paragraph, text, 5, "c\n", "\nc\n");
        check(TextObject::Paragraph, text, 4, "\n", "\nc\n");
        assert_eq!(select(TextObject::Paragraph, Scope::Inside, text, 7), None);
        check(TextObject::Paragraph, "a\nb", 3, "a\nb", "a\nb");
    }

    #[test]
    fn quotes() {
        let quote = TextObject::Quote('"');

        check(quote, "x = \"hi\" + y\n", 6, "hi", "\"hi\" ");
        check(quote, "x = \"hi\"\n", 0, "hi", " \"hi\"");
        check(quote, "\"a\\\"b\"\n", 4, "a\\\"b", "\"a\\\"b\"");
        check(quote, "\"\"\n", 0, "", "\"\"");
        assert_eq!(select(quote, Scope::Inside, "\"hi\n", 2), None);
    }

    #[test]
    fn pairs() {
        for cursor in [1, 2, 3, 8] {
            check(PARENS, "f(a, (b))\n", cursor, "a, (b)", "(a, (b))");
        }
        check(PARENS, "f(a, (b))\n", 6, "b", "(b)");
        check(PARENS, "f()\n", 2, "", "()");
        check(BRACES, "{\n  a\n}\n", 4, "  a\n", "{\n  a\n}");
        check(BRACES, "{\r\n  a\r\n  }", 5, "  a\r\n", "{\r\n  a\r\n  }");
        check(BRACES, "{\n}\n", 0, "\n", "{\n}");
        assert_eq!(select(PARENS, Scope::Inside, "(a\n", 1), None);
        assert_eq!(select(PARENS, Scope::Inside, "a)\n", 0), None);
        assert_eq!(select(PARENS, Scope::Inside, "", 0), None);
    }
}
