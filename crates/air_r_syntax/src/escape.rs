use std::error::Error;
use std::fmt::Display;
use std::fmt::Formatter;
use std::iter::FusedIterator;

use biome_rowan::TextRange;

/// The escapes in a quoted string or backticked name, ending after the first invalid one
#[derive(Debug)]
pub struct REscapes<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> REscapes<'a> {
    /// `text` is the text between the delimiters
    pub fn new(text: &'a str) -> Self {
        Self { text, position: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.rest().chars().next()?;
        self.position += ch.len_utf8();
        Some(ch)
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.rest().as_bytes().first() == Some(&byte) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn read_escape(&mut self) -> Result<REscapeKind, REscapeErrorKind> {
        // Octal is special because we don't want to `bump()` past
        // the first character. It's part of the octal value!
        if let Some(value) = self.read_digits(8, 3) {
            return match value {
                0 => Err(REscapeErrorKind::Nul),
                1..=255 => Ok(REscapeKind::Byte(value as u8)),
                _ => Err(REscapeErrorKind::OctalOutOfRange),
            };
        }

        let Some(ch) = self.bump() else {
            return Err(REscapeErrorKind::TrailingBackslash);
        };

        match ch {
            // Hex
            'x' => self.read_hex().map(REscapeKind::Byte),

            // Unicode
            'u' => self.read_unicode(4).map(REscapeKind::Unicode),
            'U' => self.read_unicode(8).map(REscapeKind::Unicode),

            // Old escapes R supports
            'a' => Ok(REscapeKind::Simple(0x07)),
            'b' => Ok(REscapeKind::Simple(0x08)),
            'f' => Ok(REscapeKind::Simple(0x0c)),
            'v' => Ok(REscapeKind::Simple(0x0b)),

            // Explicit whitespace escapes
            'n' => Ok(REscapeKind::Simple(b'\n')),
            'r' => Ok(REscapeKind::Simple(b'\r')),
            't' => Ok(REscapeKind::Simple(b'\t')),

            // Escaping a backslash
            '\\' => Ok(REscapeKind::Simple(b'\\')),

            // Delimiters
            //
            // R strings and identifiers share the same decoder, so you
            // can escape a single quote in a double-quoted string even
            // though you don't need to. You can also escape a backtick
            // in a string, even though only identifiers need that.
            '"' => Ok(REscapeKind::Simple(b'"')),
            '\'' => Ok(REscapeKind::Simple(b'\'')),
            '`' => Ok(REscapeKind::Simple(b'`')),

            // Escaped whitespace? Unknown why R added this, but it came in
            // at the same time as escaping "physical" line breaks (see below).
            ' ' => Ok(REscapeKind::Simple(b' ')),

            // Escaped physical line breaks
            //
            // "this\
            // and that"
            //
            // The file might use LF on macOS or CRLF on Windows.
            // Like R, we normalize each line break to a single LF
            // so the string is the same on every platform.
            '\n' => Ok(REscapeKind::Simple(b'\n')),
            '\r' => {
                self.eat(b'\n');
                Ok(REscapeKind::Simple(b'\n'))
            }

            // We give up!
            _ => Err(REscapeErrorKind::Unrecognized),
        }
    }

    fn read_digits(&mut self, radix: u32, max_digits: usize) -> Option<u32> {
        let mut value = None;

        for ch in self.rest().chars().take(max_digits) {
            let Some(digit) = ch.to_digit(radix) else {
                break;
            };
            value = Some(value.unwrap_or(0) * radix + digit);
            self.position += 1;
        }

        value
    }

    fn read_hex(&mut self) -> Result<u8, REscapeErrorKind> {
        match self.read_digits(16, 2) {
            None => Err(REscapeErrorKind::MissingHexDigits),
            Some(0) => Err(REscapeErrorKind::Nul),
            Some(value) => Ok(value as u8),
        }
    }

    fn read_unicode(&mut self, max_digits: usize) -> Result<char, REscapeErrorKind> {
        let value = self.read_code_point(max_digits)?;

        if let Some(ch) = char::from_u32(value) {
            return Ok(ch);
        }

        let end = self.position;

        if let Some(low) = self.read_adjacent_code_point()
            && let Some(ch) = join_surrogates(value, low)
        {
            return Ok(ch);
        }

        self.position = end;
        Err(REscapeErrorKind::UnpairedSurrogate)
    }

    fn read_code_point(&mut self, max_digits: usize) -> Result<u32, REscapeErrorKind> {
        const MAX_CODE_POINT: u32 = char::MAX as u32;

        let braced = self.eat(b'{');
        let digits = self.read_digits(16, max_digits);
        let closed = !braced || self.eat(b'}');

        match digits {
            None => Err(REscapeErrorKind::MissingHexDigits),
            Some(_) if !closed => Err(REscapeErrorKind::MissingClosingBrace),
            Some(0) => Err(REscapeErrorKind::Nul),
            Some(value @ 1..=MAX_CODE_POINT) => Ok(value),
            Some(_) => Err(REscapeErrorKind::UnicodeOutOfRange),
        }
    }

    fn read_adjacent_code_point(&mut self) -> Option<u32> {
        if !self.eat(b'\\') {
            return None;
        }

        match self.bump()? {
            'u' => self.read_code_point(4).ok(),
            'U' => self.read_code_point(8).ok(),
            _ => None,
        }
    }
}

impl Iterator for REscapes<'_> {
    type Item = Result<REscape, REscapeError>;

    fn next(&mut self) -> Option<Self::Item> {
        let Some(offset) = self.rest().find('\\') else {
            self.position = self.text.len();
            return None;
        };

        let start = self.position + offset;
        self.position = start + 1;

        let escape = self.read_escape();

        let range = TextRange::try_from((start, self.position))
            .expect("Escape byte offsets must fit in a u32");

        match escape {
            Ok(kind) => Some(Ok(REscape { kind, range })),
            Err(kind) => {
                self.position = self.text.len();
                Some(Err(REscapeError { kind, range }))
            }
        }
    }
}

impl FusedIterator for REscapes<'_> {}

fn join_surrogates(high: u32, low: u32) -> Option<char> {
    let high = u16::try_from(high).ok()?;
    let low = u16::try_from(low).ok()?;
    char::decode_utf16([high, low]).next()?.ok()
}

/// An escape and what it stands for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct REscape {
    kind: REscapeKind,
    range: TextRange,
}

impl REscape {
    pub fn kind(&self) -> REscapeKind {
        self.kind
    }

    /// The range within the text, including the backslash
    pub fn range(&self) -> TextRange {
        self.range
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum REscapeKind {
    /// `\n`, `\\`, `\"`, or an escaped line break
    Simple(u8),
    /// `\xff` or `\377`
    Byte(u8),
    /// `\u00e9`, `\U1D11E`, or a surrogate pair like `\uD834\uDD1E`
    Unicode(char),
}

/// An invalid escape
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct REscapeError {
    kind: REscapeErrorKind,
    range: TextRange,
}

impl REscapeError {
    pub fn kind(&self) -> REscapeErrorKind {
        self.kind
    }

    /// The range within the text, including the backslash
    pub fn range(&self) -> TextRange {
        self.range
    }
}

impl Display for REscapeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.kind {
            REscapeErrorKind::TrailingBackslash => "Trailing backslash",
            REscapeErrorKind::Unrecognized => "Unrecognized escape",
            REscapeErrorKind::Nul => "Nul characters are not allowed",
            REscapeErrorKind::OctalOutOfRange => "Octal escape exceeds `\\377`",
            REscapeErrorKind::MissingHexDigits => "Expected hexadecimal digits in escape",
            REscapeErrorKind::MissingClosingBrace => "Expected a closing `}` in Unicode escape",
            REscapeErrorKind::UnicodeOutOfRange => "Unicode escape exceeds `U+10FFFF`",
            REscapeErrorKind::UnpairedSurrogate => "Unpaired surrogate in Unicode escape",
        })
    }
}

impl Error for REscapeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum REscapeErrorKind {
    TrailingBackslash,
    Unrecognized,
    Nul,
    OctalOutOfRange,
    MissingHexDigits,
    MissingClosingBrace,
    UnicodeOutOfRange,
    UnpairedSurrogate,
}

#[cfg(test)]
mod tests {
    use super::REscapeErrorKind::*;
    use super::REscapeKind::*;
    use super::*;

    fn range(start: u32, end: u32) -> TextRange {
        TextRange::new(start.into(), end.into())
    }

    #[track_caller]
    fn assert_escape(text: &str, expected: REscapeKind) {
        let mut escapes = REscapes::new(text);
        let escape = escapes.next().unwrap().unwrap();
        assert_eq!(escape.kind(), expected, "{text:?}");
        assert_eq!(&text[escape.range()], text);
        assert_eq!(escapes.next(), None);
    }

    #[track_caller]
    fn assert_error(text: &str, kind: REscapeErrorKind, range: TextRange) {
        let mut escapes = REscapes::new(text);
        let error = escapes.next().unwrap().unwrap_err();
        assert_eq!(error.kind(), kind, "{text:?}");
        assert_eq!(error.range(), range, "{text:?}");
        assert_eq!(escapes.next(), None);
    }

    #[test]
    fn simple_escapes() {
        for (text, byte) in [
            (r"\a", 7),
            (r"\b", 8),
            (r"\f", 12),
            (r"\n", b'\n'),
            (r"\r", b'\r'),
            (r"\t", b'\t'),
            (r"\v", 11),
            (r"\\", b'\\'),
            (r#"\""#, b'"'),
            (r"\'", b'\''),
            (r"\`", b'`'),
            (r"\ ", b' '),
            ("\\\n", b'\n'),
            ("\\\r\n", b'\n'),
            ("\\\r", b'\n'),
        ] {
            assert_escape(text, Simple(byte));
        }
    }

    #[test]
    fn byte_escapes() {
        for byte in 1..=u8::MAX {
            assert_escape(&format!(r"\{byte:o}"), Byte(byte));
            assert_escape(&format!(r"\x{byte:X}"), Byte(byte));
        }

        assert_escape(r"\012", Byte(b'\n'));
    }

    #[test]
    fn unicode_escapes() {
        for (text, ch) in [
            (r"\u1", '\u{1}'),
            (r"\u{a}", '\n'),
            (r"\u00e9", 'é'),
            (r"\u{FFFF}", '\u{ffff}'),
            (r"\ud7ff", '\u{d7ff}'),
            (r"\ue000", '\u{e000}'),
            (r"\U1", '\u{1}'),
            (r"\U{Ab}", '\u{ab}'),
            (r"\U0001D11E", '𝄞'),
            (r"\U{0010ffff}", '\u{10ffff}'),
        ] {
            assert_escape(text, Unicode(ch));
        }
    }

    #[test]
    fn surrogate_pairs_are_one_escape() {
        for (text, ch) in [
            (r"\uD800\uDC00", '\u{10000}'),
            (r"\uDBFF\uDFFF", '\u{10ffff}'),
            (r"\uD834\uDD1E", '𝄞'),
            (r"\u{d834}\U0000dd1E", '𝄞'),
        ] {
            assert_escape(text, Unicode(ch));
        }
    }

    #[test]
    fn unpaired_surrogates() {
        for text in [
            r"\uD800",
            r"\uDFFF",
            r"\uDC00\uD800",
            r"\uD834\uD834",
            r"\uD834\u0041",
            r"\uD834\U0001D11E",
            r"\uD834a\uDD1E",
            r"\uD834\n",
            r"\uD834\x41",
            r"\uD834\q",
            r"\uD834\u",
            "\\uD834\\",
        ] {
            assert_error(text, UnpairedSurrogate, range(0, 6));
        }
    }

    #[test]
    fn nul_escapes() {
        for text in [r"\0", r"\00", r"\000", r"\x0", r"\x00"] {
            assert_error(text, Nul, range(0, text.len() as u32));
        }

        for (prefix, max_digits) in [(r"\u", 4), (r"\U", 8)] {
            for width in 1..=max_digits {
                let digits = "0".repeat(width);
                for text in [format!("{prefix}{digits}"), format!("{prefix}{{{digits}}}")] {
                    assert_error(&text, Nul, range(0, text.len() as u32));
                }
            }
        }
    }

    #[test]
    fn invalid_escapes() {
        for (text, kind, expected) in [
            ("abc\\", TrailingBackslash, range(3, 4)),
            (r"\8", Unrecognized, range(0, 2)),
            (r"\é", Unrecognized, range(0, 3)),
            (r"\0001", Nul, range(0, 4)),
            (r"\x001", Nul, range(0, 4)),
            (r"\400", OctalOutOfRange, range(0, 4)),
            (r"\7777", OctalOutOfRange, range(0, 4)),
            (r"\x", MissingHexDigits, range(0, 2)),
            (r"\xZ", MissingHexDigits, range(0, 2)),
            (r"\u", MissingHexDigits, range(0, 2)),
            (r"\Ug", MissingHexDigits, range(0, 2)),
            (r"\u{", MissingHexDigits, range(0, 3)),
            (r"\U{}", MissingHexDigits, range(0, 4)),
            (r"\u{é}", MissingHexDigits, range(0, 3)),
            (r"\u{1", MissingClosingBrace, range(0, 4)),
            (r"\u{12Z}tail", MissingClosingBrace, range(0, 5)),
            (r"\U{0é}", MissingClosingBrace, range(0, 4)),
            (r"\u{12345}", MissingClosingBrace, range(0, 7)),
            (r"\U{000000001}", MissingClosingBrace, range(0, 11)),
            (r"\U00110000", UnicodeOutOfRange, range(0, 10)),
            (r"\U{FFFFFFFF}", UnicodeOutOfRange, range(0, 12)),
        ] {
            assert_error(text, kind, expected);
        }
    }

    #[test]
    fn skips_plain_text_and_counts_bytes() {
        let mut escapes = REscapes::new(r"é\n\x41cd\\u0041𝄞\uD834\uDD1Etail");
        for (kind, expected) in [
            (Simple(b'\n'), range(2, 4)),
            (Byte(0x41), range(4, 8)),
            (Simple(b'\\'), range(10, 12)),
            (Unicode('𝄞'), range(21, 33)),
        ] {
            let escape = escapes.next().unwrap().unwrap();
            assert_eq!(escape.kind(), kind);
            assert_eq!(escape.range(), expected);
        }
        assert_eq!(escapes.next(), None);
        assert_eq!(escapes.next(), None);
    }

    #[test]
    fn stops_at_the_first_error() {
        let mut escapes = REscapes::new(r"\nα\q\t");
        assert_eq!(escapes.next().unwrap().unwrap().kind(), Simple(b'\n'));
        let error = escapes.next().unwrap().unwrap_err();
        assert_eq!(error.kind(), Unrecognized);
        assert_eq!(error.range(), range(4, 6));
        assert_eq!(escapes.next(), None);
        assert_eq!(escapes.next(), None);
    }
}
