use std::{fs::File, io::Read, path::Path};

use anyhow::{Result, anyhow};

use encoding_rs::{CoderResult, Decoder, Encoding, UTF_8};
use ropey::{Rope, RopeBuilder};

#[derive(Clone)]
pub struct Document {
    rope: Rope,
    encoding: &'static Encoding,
    has_bom: bool,
}

const BUF_SIZE: usize = 8192;

impl Document {
    // Create new document from a path
    pub fn open(path: &Path) -> Result<Self> {
        if path.metadata().is_ok_and(|metadata| !metadata.is_file()) {
            return Err(anyhow!("Target path is not a file"));
        };

        if path.exists() {
            let mut file = File::open(path)?;

            let (rope, encoding, has_bom) = Self::rope_from_reader(&mut file)?;

            Ok(Self {
                rope,
                encoding,
                has_bom,
            })
        } else {
            Ok(Self {
                rope: Rope::from("\n"),
                encoding: UTF_8,
                has_bom: false,
            })
        }
    }

    fn rope_from_reader(file: &mut File) -> Result<(Rope, &'static Encoding, bool)> {
        let mut buffer = [0u8; BUF_SIZE];
        let mut buffer_out = [0u8; BUF_SIZE];
        let mut rope_builder = RopeBuilder::new();

        let (encoding, has_bom, mut decoder, bytes_read) =
            Self::read_and_detect_encoding(file, None, &mut buffer)?;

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
        Ok((rope_builder.finish(), encoding, has_bom))
    }

    fn read_and_detect_encoding(
        file: &mut File,
        encoding: Option<&'static Encoding>,
        buffer: &mut [u8],
    ) -> Result<(&'static Encoding, bool, Decoder, usize)> {
        let bytes_read = file.read(buffer)?;
        let is_empty = bytes_read == 0;
        let (encoding, has_bom) = encoding
            .map(|en| (en, false))
            .or_else(|| Encoding::for_bom(&buffer[..bytes_read]).map(|(en, _)| (en, true)))
            .unwrap_or_else(|| {
                let mut det = chardetng::EncodingDetector::new();
                det.feed(&buffer[..bytes_read], is_empty);
                (det.guess(None, true), false)
            });

        Ok((encoding, has_bom, encoding.new_decoder(), bytes_read))
    }

    pub fn get_lines(&self) -> Vec<String> {
        let lines: Vec<String> = self
            .rope
            .lines()
            .map(|line| String::from(line.to_string()))
            .collect();

        lines
    }
}
