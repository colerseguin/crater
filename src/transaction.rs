use ropey::Rope;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    start: usize,
    end: usize,
    text: String,
}

impl Edit {
    pub fn insert(pos: usize, text: impl Into<String>) -> Self {
        Self::replace(pos, pos, text)
    }

    pub fn delete(start: usize, end: usize) -> Self {
        Self::replace(start, end, "")
    }

    pub fn replace(start: usize, end: usize, text: impl Into<String>) -> Self {
        assert!(start <= end, "edit start must not be after its end");

        Self {
            start,
            end,
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    edits: Vec<Edit>,
    cursor_before: usize,
    cursor_after: usize,
}

impl Transaction {
    pub fn new(mut edits: Vec<Edit>, cursor_before: usize, cursor_after: usize) -> Self {
        edits.sort_by_key(|edit| (edit.start, edit.end));
        assert!(
            edits.windows(2).all(|pair| pair[0].end <= pair[1].start),
            "Edits can't overlap."
        );

        Self {
            edits,
            cursor_before,
            cursor_after,
        }
    }

    pub fn insert(cursor: usize, text: &str) -> Self {
        let cursor_after = cursor + text.chars().count();

        Self::new(vec![Edit::insert(cursor, text)], cursor, cursor_after)
    }

    pub fn delete(cursor: usize, start: usize, end: usize) -> Self {
        Self::new(vec![Edit::delete(start, end)], cursor, start)
    }

    pub fn cursor_after(&self) -> usize {
        self.cursor_after
    }

    pub fn apply(&self, rope: &mut Rope) -> Transaction {
        let inverse = self.invert(rope);

        for edit in self.edits.iter().rev() {
            rope.remove(edit.start..edit.end);
            rope.insert(edit.start, &edit.text);
        }

        inverse
    }

    fn invert(&self, rope: &Rope) -> Transaction {
        let mut edits = Vec::with_capacity(self.edits.len());
        let mut inserted = 0;
        let mut removed = 0;

        for edit in &self.edits {
            let start = edit.start + inserted - removed;
            let text_len = edit.text.chars().count();

            edits.push(Edit::replace(
                start,
                start + text_len,
                rope.slice(edit.start..edit.end).to_string(),
            ));

            inserted += text_len;
            removed += edit.end - edit.start;
        }

        Transaction {
            edits,
            cursor_before: self.cursor_after,
            cursor_after: self.cursor_before,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(before: &str, transaction: Transaction, after: &str) {
        let mut rope = Rope::from(before);

        let undo = transaction.apply(&mut rope);
        assert_eq!(rope.to_string(), after);

        let redo = undo.apply(&mut rope);
        assert_eq!(rope.to_string(), before);
        assert_eq!(undo.cursor_after(), transaction.cursor_before);
        assert_eq!(redo, transaction);
    }

    #[test]
    fn insert_moves_cursor_past_text() {
        let transaction = Transaction::insert(1, "éé");
        assert_eq!(transaction.cursor_after(), 3);
        check("ab", transaction, "aééb");
    }

    #[test]
    fn delete_at_end_of_file() {
        let transaction = Transaction::delete(3, 2, 3);
        assert_eq!(transaction.cursor_after(), 2);
        check("abc", transaction, "ab");
    }

    #[test]
    fn multiple_edits_use_original_positions() {
        let edits = vec![
            Edit::replace(8, 11, "3"),
            Edit::replace(0, 3, "first"),
            Edit::delete(3, 7),
        ];
        check("one two three", Transaction::new(edits, 0, 0), "first 3ee");
    }

    #[test]
    #[should_panic(expected = "overlap")]
    fn overlapping_edits_are_rejected() {
        Transaction::new(
            vec![Edit::delete(0, 3), Edit::delete(2, 4), Edit::delete(2, 4)],
            0,
            0,
        );
    }
}
