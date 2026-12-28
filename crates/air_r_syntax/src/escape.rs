use std::error::Error;
use std::fmt::Display;
use std::fmt::Formatter;
use std::iter::FusedIterator;

use biome_rowan::TextRange;

/// An escape and what it stands for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct REscape {
    range: TextRange,
    kind: REscapeKind,
}

impl REscape {
    /// The range within the text, including the backslash
    pub fn range(&self) -> TextRange {
        self.range
    }

    pub fn kind(&self) -> REscapeKind {
        self.kind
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
    range: TextRange,
    kind: REscapeErrorKind,
}

impl REscapeError {
    /// The range within the text, including the backslash
    pub fn range(&self) -> TextRange {
        self.range
    }

    pub fn kind(&self) -> REscapeErrorKind {
        self.kind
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

/// The escapes in a quoted string or backticked name, ending after the first invalid one
#[derive(Debug)]
pub struct REscapes<'a> {
    text: &'a str,
    location: usize,
}

impl<'a> REscapes<'a> {
    /// `text` is the text between the delimiters
    pub fn new(text: &'a str) -> Self {
        Self { text, location: 0 }
    }

    fn location(&self) -> usize {
        self.location
    }

    fn advance(&mut self, n: usize) {
        self.location += n;
    }

    fn advance_to_end(&mut self) {
        self.advance(self.text.len() - self.location());
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.text[self.location()..].chars().next()?;
        self.advance(ch.len_utf8());
        Some(ch)
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.text.as_bytes().get(self.location()) == Some(&byte) {
            self.advance(1);
            true
        } else {
            false
        }
    }

    fn read_escape(&mut self) -> Result<REscapeKind, REscapeErrorKind> {
        // Octal is special because we don't want to `bump()` past
        // the first character. It's part of the octal value!
        if let Some(octal) = self.read_octal() {
            return octal;
        }

        let Some(ch) = self.bump() else {
            return Err(REscapeErrorKind::TrailingBackslash);
        };

        match ch {
            // Hex
            'x' => self.read_hex(),

            // Unicode
            'u' => self
                .read_unicode(4)
                .and_then(|value| self.decode_unicode(value)),
            'U' => self
                .read_unicode(8)
                .and_then(|value| self.decode_unicode(value)),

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
        let mut any_digits = false;
        let mut value = 0;

        for ch in self.text[self.location()..].chars().take(max_digits) {
            let Some(digit) = ch.to_digit(radix) else {
                break;
            };
            any_digits = true;
            value = value * radix + digit;
            self.advance(ch.len_utf8());
        }

        if any_digits { Some(value) } else { None }
    }

    fn read_octal(&mut self) -> Option<Result<REscapeKind, REscapeErrorKind>> {
        match self.read_digits(8, 3) {
            None => None,
            Some(0) => Some(Err(REscapeErrorKind::Nul)),
            Some(value @ 1..=255) => Some(Ok(REscapeKind::Byte(value as u8))),
            Some(_) => Some(Err(REscapeErrorKind::OctalOutOfRange)),
        }
    }

    fn read_hex(&mut self) -> Result<REscapeKind, REscapeErrorKind> {
        match self.read_digits(16, 2) {
            None => Err(REscapeErrorKind::MissingHexDigits),
            Some(0) => Err(REscapeErrorKind::Nul),
            Some(value) => Ok(REscapeKind::Byte(value as u8)),
        }
    }

    fn read_unicode(&mut self, max_digits: usize) -> Result<u32, REscapeErrorKind> {
        const MAX_UNICODE_CODE_POINT: u32 = char::MAX as u32;

        let braced = self.eat(b'{');
        let digits = self.read_digits(16, max_digits);
        let closing = if braced { self.bump() } else { None };

        let value = digits.ok_or(REscapeErrorKind::MissingHexDigits)?;
        if braced && closing != Some('}') {
            return Err(REscapeErrorKind::MissingClosingBrace);
        }

        match value {
            0 => Err(REscapeErrorKind::Nul),
            1..=MAX_UNICODE_CODE_POINT => Ok(value),
            _ => Err(REscapeErrorKind::UnicodeOutOfRange),
        }
    }

    fn read_next_unicode(&mut self) -> Option<u32> {
        if !self.eat(b'\\') {
            return None;
        }

        match self.bump()? {
            'u' => self.read_unicode(4).ok(),
            'U' => self.read_unicode(8).ok(),
            _ => None,
        }
    }

    fn decode_unicode(&mut self, value: u32) -> Result<REscapeKind, REscapeErrorKind> {
        const MIN_HIGH_SURROGATE: u32 = 0xd800;
        const MAX_HIGH_SURROGATE: u32 = 0xdbff;
        const MIN_LOW_SURROGATE: u32 = 0xdc00;
        const MAX_LOW_SURROGATE: u32 = 0xdfff;
        const MIN_SUPPLEMENTARY_CODE_POINT: u32 = 0x10000;
        const SURROGATE_PAYLOAD_BITS: u32 = 10;

        if let Some(ch) = char::from_u32(value) {
            // Valid Unicode on its own
            return Ok(REscapeKind::Unicode(ch));
        }

        let mut next = Self {
            text: self.text,
            location: self.location(),
        };

        // If we've encountered a high surrogate, pair it with the
        // following low surrogate to form a Unicode scalar value.
        if let high @ MIN_HIGH_SURROGATE..=MAX_HIGH_SURROGATE = value
            && let Some(low @ MIN_LOW_SURROGATE..=MAX_LOW_SURROGATE) = next.read_next_unicode()
        {
            let scalar = MIN_SUPPLEMENTARY_CODE_POINT
                + ((high - MIN_HIGH_SURROGATE) << SURROGATE_PAYLOAD_BITS)
                + (low - MIN_LOW_SURROGATE);

            self.location = next.location();

            return Ok(REscapeKind::Unicode(char::from_u32(scalar).unwrap()));
        }

        Err(REscapeErrorKind::UnpairedSurrogate)
    }
}

impl Iterator for REscapes<'_> {
    type Item = Result<REscape, REscapeError>;

    fn next(&mut self) -> Option<Self::Item> {
        // Find next `\`, or we are done!
        let Some(offset) = self.text[self.location()..].find('\\') else {
            self.advance_to_end();
            return None;
        };

        // Move forward to `\` so we can grab its location
        self.advance(offset);
        let start = self.location();

        // Advance to the start of the escape text
        self.advance(1);

        // Okay, read it!
        let escape = self.read_escape();

        // Record range of full escape including `\`
        // (or as much as we read if there is an error)
        let range = TextRange::try_from((start, self.location()))
            .expect("Escape byte offsets must fit in a u32");

        match escape {
            Ok(kind) => Some(Ok(REscape { range, kind })),
            Err(kind) => {
                self.advance_to_end();
                Some(Err(REscapeError { range, kind }))
            }
        }
    }
}

impl FusedIterator for REscapes<'_> {}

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
            (r"\u{é}", MissingHexDigits, range(0, 5)),
            (r"\u{1", MissingClosingBrace, range(0, 4)),
            (r"\u{12Z}tail", MissingClosingBrace, range(0, 6)),
            (r"\U{0é}", MissingClosingBrace, range(0, 6)),
            (r"\u{12345}", MissingClosingBrace, range(0, 8)),
            (r"\U{000000001}", MissingClosingBrace, range(0, 12)),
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
