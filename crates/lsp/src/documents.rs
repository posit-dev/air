use settings::LineEnding;
use tower_lsp::lsp_types;

use crate::language::LanguageId;
use crate::settings::DocumentSettings;
use aether_lsp_utils::proto::PositionEncoding;
use aether_lsp_utils::proto::from_proto;

#[derive(Clone)]
pub struct Document {
    /// The normalized current contents of the document. UTF-8 Rust string with
    /// Unix line endings.
    pub contents: String,

    /// Index of new lines and non-UTF-8 characters in `contents`. Used for converting
    /// between line/col [tower_lsp::Position]s with a specified [PositionEncoding] to
    /// [biome_text_size::TextSize] offsets.
    pub line_index: biome_line_index::LineIndex,

    /// Original line endings, before normalization to Unix line endings
    pub endings: LineEnding,

    /// Language id provided by the client
    language_id: LanguageId,

    /// Encoding used by [tower_lsp::Position] `character` offsets
    pub position_encoding: PositionEncoding,

    /// The version of the document we last synchronized with.
    /// None if the document hasn't been synchronized yet.
    pub version: Option<i32>,

    /// Settings of the document, such as indentation settings.
    pub settings: DocumentSettings,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Document").finish()
    }
}

impl Document {
    pub fn new(
        contents: String,
        version: Option<i32>,
        language_id: LanguageId,
        position_encoding: PositionEncoding,
    ) -> Self {
        // Detect existing endings
        let endings = line_ending::infer(&contents);

        // Normalize to Unix line endings
        let contents = match endings {
            LineEnding::Lf => contents,
            LineEnding::Crlf => line_ending::normalize(contents),
        };

        // TODO: Handle user requested line ending preference here
        // by potentially overwriting `endings` if the user didn't
        // select `LineEndings::Auto`, and then pass that to `LineIndex`.

        // Create line index to keep track of newline offsets
        let line_index = biome_line_index::LineIndex::new(&contents);

        Self {
            contents,
            line_index,
            endings,
            language_id,
            position_encoding,
            version,
            settings: Default::default(),
        }
    }

    pub fn language_id(&self) -> LanguageId {
        self.language_id
    }

    #[cfg(test)]
    pub fn doodle(contents: &str) -> Self {
        Self::doodle_with_language(contents, LanguageId::R)
    }

    #[cfg(test)]
    pub fn doodle_with_language(contents: &str, language_id: LanguageId) -> Self {
        Self::new(contents.into(), None, language_id, PositionEncoding::Utf8)
    }

    #[cfg(test)]
    pub fn doodle_and_range(contents: &str) -> (Self, biome_text_size::TextRange) {
        let (contents, range) = crate::test::extract_marked_range(contents);
        let doc = Self::new(contents, None, LanguageId::R, PositionEncoding::Utf8);
        (doc, range)
    }

    // --- source
    // authors = ["rust-analyzer team"]
    // license = "MIT OR Apache-2.0"
    // origin = "https://github.com/rust-lang/rust-analyzer/blob/master/crates/rust-analyzer/src/lsp/utils.rs"
    // ---
    pub fn on_did_change(
        &mut self,
        changes: Vec<lsp_types::TextDocumentContentChangeEvent>,
        new_version: i32,
    ) {
        // Check for out-of-order change notifications
        if let Some(old_version) = self.version {
            // According to the spec, versions might not be consecutive but they must be monotonically
            // increasing. If that's not the case this is a hard nope as we
            // can't maintain our state integrity. Currently panicking but in
            // principle we should shut down the LSP in an orderly fashion.
            if new_version < old_version {
                panic!(
                    "out-of-sync change notification: currently at {old_version}, got {new_version}"
                );
            }
        }

        from_proto::apply_text_changes(
            &mut self.contents,
            changes,
            &mut self.line_index,
            self.position_encoding,
        );

        // Rebuild the `line_index` after applying the final edit, and sync other fields
        self.line_index = biome_line_index::LineIndex::new(&self.contents);
        self.version = Some(new_version);
    }
}

#[cfg(test)]
mod tests {
    use biome_text_size::{TextRange, TextSize};

    use super::*;

    #[test]
    fn test_document_starts_at_0_with_leading_whitespace() {
        let document = Document::doodle("\n\n# hi there");
        let parse = air_r_parser::parse(&document.contents, Default::default());
        let root = parse.syntax();
        assert_eq!(
            root.text_range_with_trivia(),
            TextRange::new(TextSize::from(0), TextSize::from(12))
        );
    }

    #[test]
    fn test_document_position_encoding() {
        // Replace `b` after `𐐀` which is at position 5 in UTF-8
        let utf8_range = lsp_types::Range {
            start: lsp_types::Position {
                line: 0,
                character: 5,
            },
            end: lsp_types::Position {
                line: 0,
                character: 6,
            },
        };

        // `b` is at position 3 in UTF-16
        let utf16_range = lsp_types::Range {
            start: lsp_types::Position {
                line: 0,
                character: 3,
            },
            end: lsp_types::Position {
                line: 0,
                character: 4,
            },
        };

        let utf8_content_changes = vec![lsp_types::TextDocumentContentChangeEvent {
            range: Some(utf8_range),
            range_length: None,
            text: String::from("bar"),
        }];
        let utf16_content_changes = vec![lsp_types::TextDocumentContentChangeEvent {
            range: Some(utf16_range),
            range_length: None,
            text: String::from("bar"),
        }];

        let mut document = Document::new("a𐐀b".into(), None, LanguageId::R, PositionEncoding::Utf8);
        document.on_did_change(utf8_content_changes, 1);
        assert_eq!(document.contents, "a𐐀bar");

        let mut document = Document::new(
            "a𐐀b".into(),
            None,
            LanguageId::R,
            PositionEncoding::Wide(biome_line_index::WideEncoding::Utf16),
        );
        document.on_did_change(utf16_content_changes, 1);
        assert_eq!(document.contents, "a𐐀bar");
    }
}
