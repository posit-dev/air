use biome_rowan::TokenText;

use crate::RDecodedBytes;
use crate::decode::DecodeStrategy;
use crate::decode::decode_with_escapes;
use crate::decode::decode_without_escapes;

/// The text between the delimiters of a string or identifier
#[derive(Debug, Clone)]
pub struct RInnerText {
    text: TokenText,
    decode_strategy: DecodeStrategy,
}

impl RInnerText {
    pub(crate) fn new(text: TokenText, decode_strategy: DecodeStrategy) -> Self {
        Self {
            text,
            decode_strategy,
        }
    }

    pub fn as_str(&self) -> &str {
        self.text.text()
    }

    /// The bytes R interprets this string or identifier as
    ///
    /// # Panics
    ///
    /// If the text contains an invalid escape. The lexer never puts one in a
    /// string or identifier, so this is only possible for a node built by hand.
    pub fn decode(self) -> RDecodedBytes {
        match self.decode_strategy {
            DecodeStrategy::WithEscapes => decode_with_escapes(self.text),
            DecodeStrategy::WithoutEscapes => decode_without_escapes(self.text),
        }
    }
}
