use crate::{
    action::{Direction, Motion},
    document::Document,
    editor::EditorState,
    text_object::TextRange,
};

pub enum MotionKind {
    Exclusive,
    Inclusive,
    Linewise,
}

pub struct Destination {
    pub pos: usize,
    pub kind: MotionKind,
    pub keep_column: bool,
}

impl Destination {
    pub fn new(pos: usize, kind: MotionKind, keep_column: bool) -> Self {
        Self {
            pos,
            kind,
            keep_column,
        }
    }

    pub fn resolve_motion(
        motion: Motion,
        editor: &EditorState,
        count: Option<usize>,
    ) -> Option<Self> {
        match motion {
            Motion::Left => Some(Self::new(
                editor
                    .document
                    .nth_prev_grapheme_boundary(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::Right => Some(Self::new(
                editor
                    .document
                    .nth_next_grapheme_boundary(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::Up => Some(Self::new(
                editor.document.nth_prev_line_pos(
                    editor.cursor,
                    count.unwrap_or(1),
                    editor.max_col,
                ),
                MotionKind::Linewise,
                true,
            )),
            Motion::Down => Some(Self::new(
                editor.document.nth_next_line_pos(
                    editor.cursor,
                    count.unwrap_or(1),
                    editor.max_col,
                ),
                MotionKind::Linewise,
                true,
            )),
            Motion::WordForward => Some(Self::new(
                editor
                    .document
                    .nth_next_word(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::WordBackward => Some(Self::new(
                editor
                    .document
                    .nth_prev_word(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LongWordForward => Some(Self::new(
                editor
                    .document
                    .nth_next_long_word(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LongWordBackward => Some(Self::new(
                editor
                    .document
                    .nth_prev_long_word(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::WordEnd => Some(Self::new(
                editor
                    .document
                    .nth_next_word_end(editor.cursor, count.unwrap_or(1)),
                MotionKind::Inclusive,
                false,
            )),
            Motion::LongWordEnd => Some(Self::new(
                editor
                    .document
                    .nth_next_long_word_end(editor.cursor, count.unwrap_or(1)),
                MotionKind::Inclusive,
                false,
            )),
            Motion::ParagraphForward => Some(Self::new(
                editor
                    .document
                    .nth_next_paragraph(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::ParagraphBackward => Some(Self::new(
                editor
                    .document
                    .nth_prev_paragraph(editor.cursor, count.unwrap_or(1)),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LineStart => Some(Self::new(
                editor.document.get_char_idx_at_line(editor.get_line()),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LineMiddle => Some(Self::new(
                editor.document.get_line_center_char_idx(editor.get_line()),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LineEnd => Some(Self::new(
                editor.document.get_char_at_end_of_line(editor.get_line()),
                MotionKind::Exclusive,
                false,
            )),
            Motion::FileStart => Some(Self::new(
                editor.document.get_numbered_line_pos(count.unwrap_or(1)),
                MotionKind::Linewise,
                false,
            )),
            Motion::FileMiddle => Some(Self::new(
                editor.document.get_center_line_char_idx(),
                MotionKind::Linewise,
                false,
            )),
            Motion::FileEnd => Some(Self::new(
                match count {
                    Some(n) => editor.document.get_numbered_line_pos(n),
                    None => editor.document.get_last_line_idx(),
                },
                MotionKind::Linewise,
                false,
            )),
            Motion::FirstInLine => Some(Self::new(
                editor
                    .document
                    .get_first_non_blank_char_in_line(editor.get_line()),
                MotionKind::Exclusive,
                false,
            )),
            Motion::LastInLine => Some(Self::new(
                editor
                    .document
                    .get_last_non_blank_char_in_line(editor.get_line())?,
                MotionKind::Inclusive,
                false,
            )),
            Motion::Find {
                target,
                direction,
                till,
            } => {
                let document = &editor.document;
                let n = count.unwrap_or(1);

                let (pos, kind) = match direction {
                    Direction::Forward => {
                        let found = document.find_nth_char_forward(editor.cursor, target, n)?;
                        let pos = if till {
                            document.nth_prev_grapheme_boundary(found, 1)
                        } else {
                            found
                        };

                        (pos, MotionKind::Inclusive)
                    }
                    Direction::Backward => {
                        let found = document.find_nth_char_backward(editor.cursor, target, n)?;
                        let pos = if till {
                            document.nth_next_grapheme_boundary(found, 1)
                        } else {
                            found
                        };

                        (pos, MotionKind::Exclusive)
                    }
                };

                Some(Self::new(pos, kind, false))
            }
        }
    }

    pub fn to_range(&self, document: &Document, cursor: usize) -> TextRange {
        let start = cursor.min(self.pos);
        let end = cursor.max(self.pos);

        match self.kind {
            MotionKind::Exclusive => TextRange {
                start,
                end,
                linewise: false,
            },
            MotionKind::Inclusive => TextRange {
                start,
                end: document.nth_next_grapheme_boundary(end, 1),
                linewise: false,
            },
            MotionKind::Linewise => TextRange {
                start: document.get_char_idx_at_line(document.get_line_idx(start)),
                end: document.get_char_idx_at_line(document.get_line_idx(end) + 1),
                linewise: true,
            },
        }
    }
}
