use std::str::Utf8Error;

use biome_rowan::Text;
use biome_rowan::TextRange;
use biome_rowan::TextSize;
use biome_rowan::TokenText;

use crate::REscapeKind;
use crate::REscapes;

#[derive(Debug, Clone, Copy)]
pub(crate) enum DecodeStrategy {
    /// Quoted strings and backticked identifiers, where a backslash starts an
    /// escape
    WithEscapes,
    /// Raw strings, where a backslash is just a backslash, and bare identifiers,
    /// which can't contain one
    WithoutEscapes,
}

/// The bytes R stores for a string or identifier
///
/// Usually UTF-8, but not always. `"\xff"` is legal R.
#[derive(Debug, Clone)]
pub struct RDecodedBytes {
    inner: RDecodedBytesInner,
}

#[derive(Debug, Clone)]
enum RDecodedBytesInner {
    /// Nothing changed, so this shares the token's text
    Shared(TokenText),
    /// Something changed, so this owns the new bytes
    Owned(Vec<u8>),
}

impl RDecodedBytes {
    fn shared(text: TokenText) -> Self {
        Self {
            inner: RDecodedBytesInner::Shared(text),
        }
    }

    fn owned(bytes: Vec<u8>) -> Self {
        Self {
            inner: RDecodedBytesInner::Owned(bytes),
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match &self.inner {
            RDecodedBytesInner::Shared(text) => text.as_bytes(),
            RDecodedBytesInner::Owned(bytes) => bytes,
        }
    }

    pub fn to_str(&self) -> Result<&str, Utf8Error> {
        match &self.inner {
            RDecodedBytesInner::Shared(text) => Ok(text.text()),
            RDecodedBytesInner::Owned(bytes) => str::from_utf8(bytes),
        }
    }

    pub fn into_text(self) -> Result<Text, Utf8Error> {
        match self.inner {
            RDecodedBytesInner::Shared(text) => Ok(Text::from(text)),
            RDecodedBytesInner::Owned(bytes) => String::from_utf8(bytes)
                .map(Text::from)
                .map_err(|error| error.utf8_error()),
        }
    }
}

pub(crate) fn decode_with_escapes(text: TokenText) -> RDecodedBytes {
    if !text.contains('\\') {
        return decode_without_escapes(text);
    }

    let mut bytes = Vec::with_capacity(text.len().into());
    let mut position = TextSize::from(0);

    for escape in REscapes::new(&text) {
        let escape = escape.expect("Lexer should reject invalid escapes");
        let range = escape.range();

        push_text(&mut bytes, &text[TextRange::new(position, range.start())]);

        match escape.kind() {
            REscapeKind::Simple(byte) | REscapeKind::Byte(byte) => bytes.push(byte),
            REscapeKind::Unicode(ch) => {
                bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }

        position = range.end();
    }

    push_text(&mut bytes, &text[TextRange::new(position, text.len())]);
    RDecodedBytes::owned(bytes)
}

pub(crate) fn decode_without_escapes(text: TokenText) -> RDecodedBytes {
    if !text.contains('\r') {
        return RDecodedBytes::shared(text);
    }

    let mut bytes = Vec::with_capacity(text.len().into());
    push_text(&mut bytes, &text);
    RDecodedBytes::owned(bytes)
}

/// Copies `text`, turning CRLF and lone CR line endings into LF like R does
fn push_text(bytes: &mut Vec<u8>, text: &str) {
    let mut rest = text;
    while let Some((prefix, suffix)) = rest.split_once('\r') {
        bytes.extend_from_slice(prefix.as_bytes());
        bytes.push(b'\n');
        rest = suffix.strip_prefix('\n').unwrap_or(suffix);
    }
    bytes.extend_from_slice(rest.as_bytes());
}

#[cfg(test)]
mod tests {
    use biome_rowan::RawSyntaxKind;

    use super::*;

    fn token(text: &str) -> TokenText {
        TokenText::new_raw(RawSyntaxKind(0), text)
    }

    #[test]
    fn unchanged_text_shares_the_original_storage() {
        for text in ["", "α\nβ", "plain"] {
            let text = token(text);
            for decoded in [
                decode_with_escapes(text.clone()),
                decode_without_escapes(text.clone()),
            ] {
                assert_eq!(decoded.to_str(), Ok(text.text()));
                assert_eq!(decoded.as_bytes().as_ptr(), text.as_ptr());
                assert_eq!(decoded.into_text().unwrap().as_ptr(), text.as_ptr());
            }
        }

        let text = token(r"\n\q");
        let decoded = decode_without_escapes(text.clone());
        assert_eq!(decoded.as_bytes(), text.as_bytes());
        assert_eq!(decoded.as_bytes().as_ptr(), text.as_ptr());
    }

    #[test]
    fn line_endings_become_lf() {
        for (text, expected) in [("α\rβ\r\n", "α\nβ\n"), ("\r\r\n", "\n\n")] {
            for decoded in [
                decode_with_escapes(token(text)),
                decode_without_escapes(token(text)),
            ] {
                assert_eq!(decoded.to_str(), Ok(expected), "{text:?}");
            }
        }
    }

    #[test]
    fn text_without_escapes_keeps_backslashes() {
        for (text, expected) in [
            ("\\\r\n", "\\\n"),
            ("\\r\r\n", "\\r\n"),
            ("\\r\\n\r\n\\q", "\\r\\n\n\\q"),
        ] {
            assert_eq!(
                decode_without_escapes(token(text)).to_str(),
                Ok(expected),
                "{text:?}"
            );
        }
    }

    #[test]
    fn text_with_escapes() {
        for (text, expected) in [
            (r"^\\.Rbuildignore$", r"^\.Rbuildignore$"),
            (r"é\`𝄞\ \tα", "é`𝄞 \tα"),
            (r"\\u0041", r"\u0041"),
            (r"\1012\x423\718", "A2B398"),
            (r"\xAé\7λ", "\né\u{7}λ"),
            (r"\xc3\251", "é"),
            ("a\\\r\nb\r\nc\\\rd\\\n", "a\nb\nc\nd\n"),
            ("\r\n\\n\r\\t\r\n", "\n\n\n\t\n"),
            ("\\\r\r\n", "\n\n"),
            ("\\r\r\n", "\r\n"),
            (r"\r\n", "\r\n"),
            (r"\x0D\x0A", "\r\n"),
            (r"\u000D\u000A", "\r\n"),
            (r"\n\u00e9\t", "\né\t"),
            (r"\u0041B\U00000043D", "ABCD"),
            (r"π\u{d834}\U0000dd1Etail\n", "π𝄞tail\n"),
            ("\\uD834\\uDD1E\r\ntail", "𝄞\ntail"),
        ] {
            let decoded = decode_with_escapes(token(text));
            assert_eq!(decoded.to_str(), Ok(expected), "{text:?}");
            assert_eq!(decoded.as_bytes(), expected.as_bytes(), "{text:?}");
            assert_eq!(decoded.into_text().unwrap().text(), expected, "{text:?}");
        }
    }

    #[test]
    fn arbitrary_bytes_survive_decoding() {
        let decoded = decode_with_escapes(token(r"a\xe9\377z"));
        assert_eq!(decoded.as_bytes(), b"a\xe9\xffz");
        assert_eq!(decoded.to_str().unwrap_err().valid_up_to(), 1);
        assert_eq!(decoded.into_text().unwrap_err().valid_up_to(), 1);
    }

    #[test]
    #[should_panic(expected = "Lexer should reject invalid escapes")]
    fn invalid_escapes_panic() {
        decode_with_escapes(token(r"\q"));
    }
}
