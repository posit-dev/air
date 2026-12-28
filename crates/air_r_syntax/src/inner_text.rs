use biome_rowan::TokenText;

use crate::RDecodedBytes;
use crate::decode::decode_escaped;
use crate::decode::decode_verbatim;

/// The text between the delimiters of a string or name, as written in the source
#[derive(Debug, Clone)]
pub struct RInnerText {
    text: TokenText,
    kind: RInnerTextKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum RInnerTextKind {
    /// Quoted strings and backticked names, where a backslash starts an escape
    Escaped,
    /// Raw strings and bare names, where a backslash is just a backslash
    Verbatim,
}

impl RInnerText {
    pub(crate) fn new(text: TokenText, kind: RInnerTextKind) -> Self {
        Self { text, kind }
    }

    pub fn as_str(&self) -> &str {
        self.text.text()
    }

    /// The bytes R stores for this string or name
    ///
    /// # Panics
    ///
    /// If the text contains an invalid escape. The lexer never puts one in a
    /// string or name, so this only happens for a node built by hand.
    pub fn decode(self) -> RDecodedBytes {
        match self.kind {
            RInnerTextKind::Escaped => decode_escaped(self.text),
            RInnerTextKind::Verbatim => decode_verbatim(self.text),
        }
    }
}
