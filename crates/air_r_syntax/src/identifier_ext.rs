use biome_rowan::SyntaxResult;
use biome_rowan::TextRange;
use biome_rowan::TextSize;

use crate::RIdentifier;
use crate::RInnerText;
use crate::decode::DecodeStrategy;

impl RIdentifier {
    /// The name without its backticks, if it has any
    ///
    /// `` `foo` `` and `foo` both give `foo`
    pub fn inner_text(&self) -> SyntaxResult<RInnerText> {
        let text = self.name_token()?.token_text_trimmed();

        if !text.starts_with('`') {
            return Ok(RInnerText::new(text, DecodeStrategy::WithoutEscapes));
        }

        let tick = TextSize::from(1);
        let range = TextRange::new(tick, text.len() - tick);
        Ok(RInnerText::new(
            text.slice(range),
            DecodeStrategy::WithEscapes,
        ))
    }
}

#[cfg(test)]
mod tests {
    use biome_rowan::AstNode;

    use super::*;
    use crate::RSyntaxKind::IDENT;
    use crate::RSyntaxKind::R_IDENTIFIER;
    use crate::RSyntaxNode;
    use crate::RSyntaxToken;

    fn identifier(text: &str) -> RIdentifier {
        let token = RSyntaxToken::new_detached(IDENT, text, [], []);
        let node = RSyntaxNode::new_detached(R_IDENTIFIER, [Some(token.into())]);

        RIdentifier::cast(node).expect("an identifier")
    }

    #[test]
    fn different_spellings_of_the_same_name() {
        for (source, text) in [("q", "q"), ("`q`", "q"), (r"`\x71`", r"\x71")] {
            let inner = identifier(source).inner_text().unwrap();
            assert_eq!(inner.as_str(), text);
            assert_eq!(inner.decode().as_bytes(), b"q");
        }
    }

    #[test]
    fn only_the_backticks_are_removed() {
        for (source, text) in [("``", ""), ("`  q  `", "  q  ")] {
            let inner = identifier(source).inner_text().unwrap();
            assert_eq!(inner.as_str(), text);
            assert_eq!(inner.decode().to_str(), Ok(text));
        }
    }
}
