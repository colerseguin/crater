use std::{fs::File, io::Read, ops::Range, path::Path};

use anyhow::{Result, anyhow};

use encoding_rs::{CoderResult, Decoder, Encoding};
use ropey::{Rope, RopeBuilder, RopeSlice, str_utils::byte_to_char_idx};
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

use crate::{
    chars::{CharClass, char_class, is_blank, skip_backward, skip_forward},
    text_object::{find_close, find_enclosing_open},
    transaction::Transaction,
};

#[derive(Clone)]
pub struct Document {
    file_name: String,
    rope: Rope,
}

const BUF_SIZE: usize = 8192;

impl Document {
    // Create new document from a path
    pub fn open(path: &Path) -> Result<Self> {
        if path.metadata().is_ok_and(|metadata| !metadata.is_file()) {
            return Err(anyhow!("Target path is not a file"));
        };

        let file_name: String = path.file_name().map_or("Scratch".to_string(), |str| {
            str.to_str()
                .map_or("Scratch".to_string(), |name| name.to_string())
        });

        if path.exists() {
            let mut file = File::open(path)?;

            let rope = Self::rope_from_reader(&mut file)?;

            Ok(Self { rope, file_name })
        } else {
            Ok(Self {
                rope: Rope::from("\n"),
                file_name,
            })
        }
    }

    // Create a document from text
    pub fn from_str(text: &str) -> Self {
        Self {
            rope: Rope::from(text),
            file_name: "Scratch".to_string(),
        }
    }

    fn rope_from_reader(file: &mut File) -> Result<Rope> {
        let mut buffer = [0u8; BUF_SIZE];
        let mut buffer_out = [0u8; BUF_SIZE];
        let mut rope_builder = RopeBuilder::new();

        let (mut decoder, bytes_read) = Self::read_and_detect_encoding(file, None, &mut buffer)?;

        let mut buffer_slice = &buffer[..bytes_read];
        let mut is_empty = bytes_read == 0;

        let buffer_str_slice = unsafe { std::str::from_utf8_unchecked_mut(&mut buffer_out[..]) };
        let mut total_written = 0usize;

        loop {
            let mut total_read = 0usize;

            loop {
                let (result, read, written, _) = decoder.decode_to_str(
                    &buffer_slice[total_read..],
                    &mut buffer_str_slice[total_written..],
                    is_empty,
                );
                total_read += read;
                total_written += written;
                match result {
                    CoderResult::InputEmpty => break,
                    CoderResult::OutputFull => {
                        rope_builder.append(&buffer_str_slice[..total_written]);
                        total_written = 0;
                    }
                }
            }

            if is_empty {
                rope_builder.append(&buffer_str_slice[..total_written]);
                break;
            }

            let read = file.read(&mut buffer)?;
            buffer_slice = &buffer[..read];
            is_empty = read == 0;
        }
        Ok(rope_builder.finish())
    }

    fn read_and_detect_encoding(
        file: &mut File,
        encoding: Option<&'static Encoding>,
        buffer: &mut [u8],
    ) -> Result<(Decoder, usize)> {
        let bytes_read = file.read(buffer)?;
        let is_empty = bytes_read == 0;
        let (encoding, _) = encoding
            .map(|en| (en, false))
            .or_else(|| Encoding::for_bom(&buffer[..bytes_read]).map(|(en, _)| (en, true)))
            .unwrap_or_else(|| {
                let mut det = chardetng::EncodingDetector::new();
                det.feed(&buffer[..bytes_read], is_empty);
                (det.guess(None, true), false)
            });

        Ok((encoding.new_decoder(), bytes_read))
    }

    pub fn text(&self) -> &Rope {
        &self.rope
    }

    pub fn file_name(&self) -> String {
        self.file_name.clone()
    }

    pub fn get_line_idx(&self, cursor: usize) -> usize {
        self.rope.char_to_line(cursor)
    }

    pub fn get_byte_at_char(&self, cursor: usize) -> usize {
        self.rope.char_to_byte(cursor)
    }

    pub fn get_line_offset(&self, byte_idx: usize, line_idx: usize) -> usize {
        let line_idx = self.rope.line_to_byte(line_idx);

        byte_idx - line_idx
    }

    pub fn get_line<'a>(&'a self, line_idx: usize) -> Option<RopeSlice<'a>> {
        self.rope.get_line(line_idx)
    }

    pub fn nth_next_grapheme_boundary(&self, char_idx: usize, n: usize) -> usize {
        let mut byte_idx = self.rope.char_to_byte(char_idx);

        let (mut chunk, mut chunk_byte_idx, mut chunk_char_idx, _chunk_line_idx) =
            self.rope.chunk_at_byte(byte_idx);

        let mut grapheme_cursor = GraphemeCursor::new(byte_idx, self.rope.len_bytes(), true);

        for _ in 0..n {
            loop {
                match grapheme_cursor.next_boundary(chunk, chunk_byte_idx) {
                    Ok(None) => return self.rope.len_chars(),
                    Ok(Some(boundary)) => {
                        byte_idx = boundary;
                        break;
                    }
                    Err(GraphemeIncomplete::NextChunk) => {
                        chunk_byte_idx += chunk.len();
                        let (
                            next_chunk,
                            _next_chunk_byte_idx,
                            next_chunk_char_idx,
                            _next_chunk_line_idx,
                        ) = self.rope.chunk_at_byte(chunk_byte_idx);

                        chunk = next_chunk;
                        chunk_char_idx = next_chunk_char_idx;
                    }
                    Err(GraphemeIncomplete::PreContext(context_end)) => {
                        let context_chunk = self.rope.chunk_at_byte(context_end - 1).0;
                        grapheme_cursor
                            .provide_context(context_chunk, context_end - context_chunk.len());
                    }
                    _ => unreachable!("No other result should occur."),
                }
            }
        }

        let char_offset_in_chunk = byte_to_char_idx(chunk, byte_idx - chunk_byte_idx);

        chunk_char_idx + char_offset_in_chunk
    }

    pub fn nth_prev_grapheme_boundary(&self, char_idx: usize, n: usize) -> usize {
        let mut byte_idx = self.rope.char_to_byte(char_idx);

        let (mut chunk, mut chunk_byte_idx, mut chunk_char_idx, _chunk_line_idx) =
            self.rope.chunk_at_byte(byte_idx);

        let mut grapheme_cursor = GraphemeCursor::new(byte_idx, self.rope.len_bytes(), true);

        for _ in 0..n {
            loop {
                match grapheme_cursor.prev_boundary(chunk, chunk_byte_idx) {
                    Ok(None) => return 0,
                    Ok(Some(boundary)) => {
                        byte_idx = boundary;
                        break;
                    }
                    Err(GraphemeIncomplete::PrevChunk) => {
                        let (
                            prev_chunk,
                            prev_chunk_byte_idx,
                            prev_chunk_char_idx,
                            _prev_chunk_line_idx,
                        ) = self.rope.chunk_at_byte(chunk_byte_idx - 1);

                        chunk = prev_chunk;
                        chunk_byte_idx = prev_chunk_byte_idx;
                        chunk_char_idx = prev_chunk_char_idx;
                    }
                    Err(GraphemeIncomplete::PreContext(context_end)) => {
                        let context_chunk = self.rope.chunk_at_byte(context_end - 1).0;
                        grapheme_cursor
                            .provide_context(context_chunk, context_end - context_chunk.len());
                    }
                    _ => unreachable!("No other result should occur."),
                }
            }
        }

        let char_offset_in_chunk = byte_to_char_idx(chunk, byte_idx - chunk_byte_idx);

        chunk_char_idx + char_offset_in_chunk
    }

    pub fn nth_prev_line_pos(&self, cursor: usize, n: usize, col: usize) -> usize {
        let line_idx = self.get_line_idx(cursor).saturating_sub(n);

        self.get_pos_at_col(line_idx, col)
    }

    pub fn nth_next_line_pos(&self, cursor: usize, n: usize, col: usize) -> usize {
        let last_line_idx = self.get_lines_len().saturating_sub(1);
        let line_idx = self.get_line_idx(cursor).saturating_add(n);

        self.get_pos_at_col(line_idx.min(last_line_idx), col)
    }

    fn get_pos_at_col(&self, line_idx: usize, col: usize) -> usize {
        let line = self.rope.line(line_idx);
        let line_ending_len = line
            .chars_at(line.len_chars())
            .reversed()
            .take_while(|char| matches!(char, '\n' | '\r'))
            .count();
        let max_col = line.len_chars() - line_ending_len;

        self.get_char_idx_at_line(line_idx) + col.min(max_col)
    }

    pub fn get_char_idx_at_line(&self, line_idx: usize) -> usize {
        self.rope.line_to_char(line_idx)
    }

    pub fn get_lines_len(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn get_line_range(&self, start: usize, count: usize) -> Vec<String> {
        self.rope
            .lines_at(start.min(self.rope.len_lines()))
            .take(count)
            .map(|line| line.to_string())
            .collect()
    }

    pub fn run_transaction(&mut self, transaction: &Transaction) -> Transaction {
        transaction.apply(&mut self.rope)
    }

    pub fn get_first_non_blank_char_in_line(&self, line_idx: usize) -> usize {
        let line_start = self.get_char_idx_at_line(line_idx);

        self.rope
            .line(line_idx)
            .chars()
            .position(|ch| !ch.is_whitespace())
            .map_or(line_start, |offset| line_start + offset)
    }

    pub fn get_last_non_blank_char_in_line(&self, line_idx: usize) -> Option<usize> {
        let line_start = self.get_char_idx_at_line(line_idx);
        let line_end = self.get_char_idx_at_line(line_idx + 1);
        let end = skip_backward(&self.rope, line_end, line_start, is_blank);

        (end > line_start).then(|| self.nth_prev_grapheme_boundary(end, 1))
    }

    pub fn get_char_at_end_of_line(&self, line_idx: usize) -> usize {
        let line_start = self.get_char_idx_at_line(line_idx);

        self.rope
            .line(line_idx)
            .chars()
            .position(|ch| ch == '\n')
            .map_or(line_start, |offset| line_start + offset)
    }

    pub fn get_line_center_char_idx(&self, line_idx: usize) -> usize {
        let line_start = self.get_char_idx_at_line(line_idx);
        let line_len = self.rope.line(line_idx).chars().len();

        line_start + (line_len as f64 / 2.0).floor() as usize
    }

    pub fn get_center_line_char_idx(&self) -> usize {
        let len = self.rope.lines().len();

        let line_idx = (len as f64 / 2.0).floor() as usize;

        self.get_char_idx_at_line(line_idx)
    }

    pub fn get_last_line_idx(&self) -> usize {
        let last_line_idx = self.rope.len_lines() - 1;

        self.get_char_idx_at_line(last_line_idx)
    }

    pub fn get_numbered_line_pos(&self, line_number: usize) -> usize {
        let last_line_idx = self.rope.len_lines() - 1;
        let line_idx = line_number.saturating_sub(1).min(last_line_idx);

        self.get_char_idx_at_line(line_idx)
    }

    pub fn find_matching_bracket(&self, pos: usize) -> Option<usize> {
        let (offset, bracket) = self
            .rope
            .get_chars_at(pos)?
            .take_while(|c| *c != '\n')
            .enumerate()
            .find(|(_, c)| matches!(c, '(' | ')' | '[' | ']' | '{' | '}'))?;
        let start = pos + offset;

        match bracket {
            '(' => find_close(&self.rope, start, '(', ')'),
            '[' => find_close(&self.rope, start, '[', ']'),
            '{' => find_close(&self.rope, start, '{', '}'),
            ')' => find_enclosing_open(&self.rope, start, '(', ')'),
            ']' => find_enclosing_open(&self.rope, start, '[', ']'),
            _ => find_enclosing_open(&self.rope, start, '{', '}'),
        }
    }

    pub fn find_nth_char_forward(&self, pos: usize, char: char, n: usize) -> Option<usize> {
        let start = pos + 1;

        self.rope
            .get_chars_at(start)?
            .enumerate()
            .filter(|(_, c)| *c == char)
            .nth(n.saturating_sub(1))
            .map(|(offset, _)| start + offset)
    }

    pub fn find_nth_char_backward(&self, pos: usize, char: char, n: usize) -> Option<usize> {
        self.rope
            .get_chars_at(pos)?
            .reversed()
            .enumerate()
            .filter(|(_, c)| *c == char)
            .nth(n.saturating_sub(1))
            .map(|(offset, _)| pos - offset - 1)
    }

    pub fn nth_next_word(&self, pos: usize, n: usize) -> usize {
        let len = self.rope.len_chars();
        let mut pos = pos;

        for _ in 0..n {
            let Some(c) = self.rope.get_char(pos) else {
                return len;
            };
            let class = char_class(c);

            pos = skip_forward(&self.rope, pos, len, |c| char_class(c) == class);
            pos = skip_forward(&self.rope, pos, len, |c| is_blank(c));
        }

        pos
    }

    pub fn nth_next_long_word(&self, pos: usize, n: usize) -> usize {
        let len = self.rope.len_chars();
        let mut pos = pos;

        for _ in 0..n {
            pos = skip_forward(&self.rope, pos, len, |c| {
                char_class(c) == CharClass::Word || char_class(c) == CharClass::Punctuation
            });
            pos = skip_forward(&self.rope, pos, len, |c| is_blank(c));
        }
        pos
    }

    pub fn nth_next_word_end(&self, pos: usize, n: usize) -> usize {
        let len = self.rope.len_chars();
        let mut pos = pos;

        for _ in 0..n {
            let start = skip_forward(&self.rope, pos + 1, len, is_blank);
            let Some(c) = self.rope.get_char(start) else {
                break;
            };
            let class = char_class(c);

            pos = skip_forward(&self.rope, start, len, |c| char_class(c) == class) - 1;
        }

        pos
    }

    pub fn nth_next_long_word_end(&self, pos: usize, n: usize) -> usize {
        let len = self.rope.len_chars();
        let mut pos = pos;

        for _ in 0..n {
            let start = skip_forward(&self.rope, pos + 1, len, is_blank);

            if start >= len {
                break;
            }

            pos = skip_forward(&self.rope, start, len, |c| !is_blank(c)) - 1;
        }

        pos
    }

    pub fn nth_prev_word(&self, pos: usize, n: usize) -> usize {
        let mut pos = pos;

        for _ in 0..n {
            pos = skip_backward(&self.rope, pos, 0, |c| is_blank(c));

            if pos == 0 {
                return 0;
            }

            let class = char_class(self.rope.char(pos - 1));
            pos = skip_backward(&self.rope, pos, 0, |c| char_class(c) == class);
        }

        pos
    }

    pub fn nth_prev_long_word(&self, pos: usize, n: usize) -> usize {
        let mut pos = pos;

        for _ in 0..n {
            pos = skip_backward(&self.rope, pos, 0, |c| is_blank(c));

            if pos == 0 {
                return 0;
            }

            pos = skip_backward(&self.rope, pos, 0, |c| {
                char_class(c) == CharClass::Word || char_class(c) == CharClass::Punctuation
            });
        }

        pos
    }

    pub fn get_slice(&self, from: usize, to: usize) -> RopeSlice<'_> {
        self.rope.slice(from..to)
    }

    pub fn get_char_len(&self) -> usize {
        self.rope.len_chars()
    }

    fn line_is_blank(&self, line_idx: usize) -> bool {
        self.rope.line(line_idx).chars().all(char::is_whitespace)
    }

    pub fn nth_next_paragraph(&self, pos: usize, n: usize) -> usize {
        let len = self.rope.len_lines();
        let mut line = self.get_line_idx(pos);

        for _ in 0..n {
            while line < len && self.line_is_blank(line) {
                line += 1;
            }
            while line < len && !self.line_is_blank(line) {
                line += 1;
            }
        }

        self.get_char_idx_at_line(line)
    }

    pub fn nth_prev_paragraph(&self, pos: usize, n: usize) -> usize {
        let mut line = self.get_line_idx(pos);

        for _ in 0..n {
            while line > 0 && self.line_is_blank(line) {
                line -= 1;
            }
            while line > 0 && !self.line_is_blank(line) {
                line -= 1;
            }
        }

        self.get_char_idx_at_line(line)
    }

    pub fn search_fwd(&self, query: &str) -> Vec<Range<usize>> {
        if query.is_empty() {
            return Vec::new();
        }

        self.rope
            .to_string()
            .match_indices(query)
            .map(|(byte, text)| {
                let start = self.rope.byte_to_char(byte);
                start..start + text.chars().count()
            })
            .collect()
    }

    pub fn get_nth_percent_line(&self, n: usize) -> usize {
        let percentage = n.min(100) as f64 / 100.0;
        let line_count = self.rope.len_lines() as f64;

        let line = (percentage * line_count).floor() as usize;

        self.get_char_idx_at_line(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    // Create a temp file with the given bytes
    fn open_bytes(bytes: &[u8]) -> Document {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(bytes).unwrap();

        Document::open(file.path()).unwrap()
    }

    #[test]
    fn open_utf8_file() {
        let document = open_bytes("héllo\nwörld\n".as_bytes());

        assert_eq!(document.rope.to_string(), "héllo\nwörld\n");
    }

    #[test]
    fn line_offset_after_multibyte_chars() {
        let document = open_bytes("héllo\nwörld\n".as_bytes());

        // 'w' is char 6 but byte 7, because 'é' takes two bytes
        assert_eq!(document.get_byte_at_char(6), 7);
        assert_eq!(document.get_line_idx(6), 1);
        assert_eq!(document.get_line_offset(7, 1), 0);

        // 'r' comes after 'ö' on the second line
        let byte_idx = document.get_byte_at_char(8);
        assert_eq!(document.get_line_offset(byte_idx, 1), 3);
    }

    #[test]
    fn missing_file_gives_empty_rope() {
        let directory = tempfile::tempdir().unwrap();
        let document = Document::open(&directory.path().join("empty.txt")).unwrap();

        assert_eq!(document.rope.to_string(), "\n");
    }

    #[test]
    fn opening_dir_throws_error() {
        let directory = tempfile::tempdir().unwrap();
        let document = Document::open(directory.path());

        assert!(document.is_err());
    }

    #[test]
    fn find_char_forward_skips_char_at_pos() {
        let document = Document::from_str("abcabc\n");

        assert_eq!(document.find_nth_char_forward(0, 'a', 1), Some(3));
        assert_eq!(document.find_nth_char_forward(3, 'a', 1), None);
        assert_eq!(document.find_nth_char_forward(7, 'a', 1), None);
    }

    #[test]
    fn find_char_backward_finds_closest_match() {
        let document = Document::from_str("abcabc\n");

        assert_eq!(document.find_nth_char_backward(5, 'a', 1), Some(3));
        assert_eq!(document.find_nth_char_backward(3, 'a', 1), Some(0));
        assert_eq!(document.find_nth_char_backward(0, 'a', 1), None);
        assert_eq!(document.find_nth_char_backward(5, 'z', 1), None);
    }

    #[test]
    fn line_pos_keeps_column() {
        let document = Document::from_str("abcd\nefgh\nijkl\n");

        assert_eq!(document.nth_prev_line_pos(12, 1, 2), 7);
        assert_eq!(document.nth_prev_line_pos(12, 9, 2), 2);
        assert_eq!(document.nth_next_line_pos(2, 1, 2), 7);
        assert_eq!(document.nth_next_line_pos(2, 2, 2), 12);
        assert_eq!(document.nth_next_line_pos(5, usize::MAX, 2), 15);
    }

    #[test]
    fn line_pos_clamps_before_line_ending() {
        for (text, first_end, second_end) in [
            ("bar\nfoobar\n", 3, 10),
            ("bar\r\nfoobar\r\n", 3, 11),
            ("bar\nfoobar", 3, 10),
        ] {
            let document = Document::from_str(text);

            assert_eq!(document.nth_prev_line_pos(second_end, 1, 99), first_end);
            assert_eq!(document.nth_next_line_pos(0, 1, 99), second_end);
        }
    }

    #[test]
    fn matching_bracket() {
        for (text, pos, expected) in [
            ("(a)", 0, Some(2)),
            ("(a)", 2, Some(0)),
            ("f(a(b))", 0, Some(6)),
            ("f(a(b))", 1, Some(6)),
            ("f(a(b))", 5, Some(3)),
            ("f(a(b))", 6, Some(1)),
            ("{\n [x]\n}", 0, Some(7)),
            ("{\n [x]\n}", 2, Some(5)),
            ("ab\n()", 0, None),
            ("(a", 0, None),
            ("a)", 0, None),
            ("", 0, None),
        ] {
            let document = Document::from_str(text);

            assert_eq!(
                document.find_matching_bracket(pos),
                expected,
                "{text:?} from {pos}"
            );
        }
    }
}
