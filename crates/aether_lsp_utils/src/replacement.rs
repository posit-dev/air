//! Adapted from Ruff's MIT licensed `Replacement::between()`:
//! <https://github.com/astral-sh/ruff/blob/main/crates/ruff_server/src/edit/replacement.rs>

use biome_text_size::TextLen;
use biome_text_size::TextRange;
use biome_text_size::TextSize;

/// A single replacement that turns `source` into `modified`
///
/// Replacing [Replacement::source_range()] of `source` with
/// [Replacement::modified_range()] of `modified` produces `modified`.
///
/// Both ranges:
/// - Start at the beginning of a line
/// - End at the beginning of a line, or at the end of the text
///
/// This is important, because it ensures that a `\r\n` line ending can't ever
/// be split in half, which isn't allowed when sending back an LSP TextEdit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replacement {
    source_range: TextRange,
    modified_range: TextRange,
}

impl Replacement {
    pub fn source_range(&self) -> TextRange {
        self.source_range
    }

    pub fn modified_range(&self) -> TextRange {
        self.modified_range
    }
}

impl Replacement {
    /// Compute the [Replacement] between `source` and `modified`
    ///
    /// The way this roughly works is:
    /// - Skip over shared lines counting from the start, stop at first difference
    /// - Skip over shared lines counting from the end, stop at first difference
    ///
    /// The replacement is then made up of the lines between.
    ///
    /// This does not compute "minimal diffs", but it:
    /// - Is extremely fast
    /// - Is extremely easy to understand
    /// - Does not require an additional diff crate
    /// - Sidesteps line ending related issues we've faced in the past (#314)
    ///
    /// VS Code and Zed do their own additional diff on top of our text edit to
    /// minimize it further, so users aren't missing out on much. Neovim doesn't
    /// from what we understand, but when you are using format-on-save
    /// regularly, the edit is usually quite small anyways.
    ///
    /// Both `source_line_starts` and `modified_line_starts` can be generated
    /// from [biome_line_index::LineIndex::newlines].
    pub fn between(
        source: &str,
        source_line_starts: &[TextSize],
        modified: &str,
        modified_line_starts: &[TextSize],
    ) -> Self {
        let mut source_start = TextSize::from(0);
        let mut modified_start = TextSize::from(0);

        // Walk forward line by line, locating first different line
        for (source_line_start, modified_line_start) in source_line_starts
            .iter()
            .copied()
            .zip(modified_line_starts.iter().copied())
        {
            if source[TextRange::new(source_start, source_line_start)]
                != modified[TextRange::new(modified_start, modified_line_start)]
            {
                break;
            }
            source_start = source_line_start;
            modified_start = modified_line_start;
        }

        let mut source_end = source.text_len();
        let mut modified_end = modified.text_len();

        // Walk backwards line by line, locating first different line,
        // stopping if we've crossed `source_start` or `modified_start`
        for (source_line_start, modified_line_start) in source_line_starts
            .iter()
            .rev()
            .copied()
            .zip(modified_line_starts.iter().rev().copied())
        {
            if source_line_start < source_start || modified_line_start < modified_start {
                break;
            }
            if source[TextRange::new(source_line_start, source_end)]
                != modified[TextRange::new(modified_line_start, modified_end)]
            {
                break;
            }
            source_end = source_line_start;
            modified_end = modified_line_start;
        }

        Self {
            source_range: TextRange::new(source_start, source_end),
            modified_range: TextRange::new(modified_start, modified_end),
        }
    }
}

#[cfg(test)]
mod test {
    use biome_line_index::LineIndex;
    use biome_text_size::TextRange;

    use crate::replacement::Replacement;

    fn replacement(source: &str, modified: &str) -> Replacement {
        Replacement::between(
            source,
            &LineIndex::new(source).newlines,
            modified,
            &LineIndex::new(modified).newlines,
        )
    }

    fn apply(source: &str, modified: &str, replacement: Replacement) -> String {
        let mut out = source.to_string();
        out.replace_range(
            std::ops::Range::<usize>::from(replacement.source_range),
            &modified[replacement.modified_range],
        );
        out
    }

    #[test]
    fn identical() {
        let source = "aaaa\nbbbb\n";
        let modified = "aaaa\nbbbb\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(10.into()));
        assert_eq!(replacement.modified_range, TextRange::empty(10.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn empty_source() {
        let source = "";
        let modified = "aaaa\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(0.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(0.into(), 5.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn empty_modified() {
        let source = "aaaa\n";
        let modified = "";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::new(0.into(), 5.into()));
        assert_eq!(replacement.modified_range, TextRange::empty(0.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn delete_first_line() {
        let source = "aaaa\nbbbb\ncccc\n";
        let modified = "bbbb\ncccc\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::new(0.into(), 5.into()));
        assert_eq!(replacement.modified_range, TextRange::empty(0.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn delete_middle_line() {
        let source = "aaaa\nbbbb\ncccc\ndddd\n";
        let modified = "aaaa\nbbbb\ndddd\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(10.into(), 15.into())
        );
        assert_eq!(replacement.modified_range, TextRange::empty(10.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn delete_last_line() {
        let source = "aaaa\nbbbb\ncccc\n";
        let modified = "aaaa\nbbbb\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(10.into(), 15.into())
        );
        assert_eq!(replacement.modified_range, TextRange::empty(10.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn delete_multiple_lines() {
        let source = "aaaa\nbbbb\ncccc\ndddd\neeee\nffff\n";
        let modified = "aaaa\ncccc\ndddd\nffff\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 25.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 15.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn delete_duplicate_line() {
        let source = "aaaa\naaaa\n";
        let modified = "aaaa\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(replacement.modified_range, TextRange::empty(5.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn insert_first_line() {
        let source = "bbbb\ncccc\n";
        let modified = "aaaa\nbbbb\ncccc\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(0.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(0.into(), 5.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn insert_middle_line() {
        let source = "aaaa\ncccc\n";
        let modified = "aaaa\nbbbb\ncccc\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(5.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn insert_last_line() {
        let source = "aaaa\nbbbb\n";
        let modified = "aaaa\nbbbb\ncccc\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(10.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(10.into(), 15.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn insert_multiple_lines() {
        let source = "aaaa\ncccc\neeee\n";
        let modified = "aaaa\nbbbb\ncccc\ndddd\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 15.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 20.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn insert_duplicate_line() {
        let source = "aaaa\n";
        let modified = "aaaa\naaaa\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(5.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn replace_line() {
        let source = "aaaa\nbbbb\ncccc\n";
        let modified = "aaaa\nbbcb\ncccc\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn replace_lines_far_apart() {
        let source = "aaaa\nbbbb\ncccc\ndddd\neeee\n";
        let modified = "aaaa\nBBBB\ncccc\nDDDD\neeee\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 20.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 20.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn replace_last_line_without_trailing_newline() {
        let source = "aaaa\nbbbb";
        let modified = "aaaa\ncccc";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::new(5.into(), 9.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 9.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn remove_trailing_newline() {
        let source = "aaaa\nbbbb\n";
        let modified = "aaaa\nbbbb";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 9.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn add_trailing_newline() {
        let source = "aaaa\nbbbb";
        let modified = "aaaa\nbbbb\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::new(5.into(), 9.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn crlf_replace_line() {
        let source = "aaaa\r\nbbbb\r\ncccc\r\n";
        let modified = "aaaa\r\nbbcb\r\ncccc\r\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(6.into(), 12.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(6.into(), 12.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn crlf_insert_blank_line() {
        let source = "aaaa\r\nbbbb\r\n";
        let modified = "aaaa\r\n\r\nbbbb\r\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::empty(6.into()));
        assert_eq!(
            replacement.modified_range,
            TextRange::new(6.into(), 8.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn crlf_delete_blank_line() {
        let source = "aaaa\r\n\r\nbbbb\r\n";
        let modified = "aaaa\r\nbbbb\r\n";
        let replacement = replacement(source, modified);
        assert_eq!(replacement.source_range, TextRange::new(6.into(), 8.into()));
        assert_eq!(replacement.modified_range, TextRange::empty(6.into()));
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn lf_to_crlf_replaces_every_line() {
        let source = "aaaa\nbbbb\n";
        let modified = "aaaa\r\nbbbb\r\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(0.into(), 10.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(0.into(), 12.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn crlf_to_lf_replaces_every_line() {
        let source = "aaaa\r\nbbbb\r\n";
        let modified = "aaaa\nbbbb\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(0.into(), 12.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(0.into(), 10.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn mixed_to_crlf_replaces_only_lf_lines() {
        let source = "aaaa\r\nbbbb\ncccc\r\n";
        let modified = "aaaa\r\nbbbb\r\ncccc\r\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(6.into(), 11.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(6.into(), 12.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }

    #[test]
    fn multibyte_characters() {
        let source = "a𐐀b\nccc\n";
        let modified = "a𐐀b\nc c c\n";
        let replacement = replacement(source, modified);
        assert_eq!(
            replacement.source_range,
            TextRange::new(7.into(), 11.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(7.into(), 13.into())
        );
        assert_eq!(apply(source, modified, replacement), modified);
    }
}
