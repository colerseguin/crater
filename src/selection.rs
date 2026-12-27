use crate::text_object::TextRange;

pub struct Selection {
    head: usize,
    anchor: usize,
}

impl Selection {
    pub fn new(head: usize, anchor: usize) -> Self {
        Self { head, anchor }
    }

    pub fn head(&self) -> usize {
        self.head
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn set_pos(&mut self, pos: usize, extend: bool) {
        if !extend {
            self.anchor = pos;
        }

        self.head = pos;
    }

    pub fn to_range(&self, linewise: bool) -> TextRange {
        let start = self.head.min(self.anchor);
        let end = self.head.max(self.anchor);

        TextRange {
            start,
            end,
            linewise,
        }
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self { head: 0, anchor: 0 }
    }
}
