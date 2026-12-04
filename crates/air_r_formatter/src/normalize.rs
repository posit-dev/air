use air_r_syntax::RSyntaxKind::IDENT;
use air_r_syntax::RSyntaxKind::R_DOUBLE_QUOTED_STRING_LITERAL;
use air_r_syntax::RSyntaxKind::R_RAW_STRING_LITERAL;
use air_r_syntax::RSyntaxKind::R_SINGLE_QUOTED_STRING_LITERAL;
use air_r_syntax::RSyntaxToken;
use biome_formatter::Format;
use biome_formatter::FormatResult;
use biome_formatter::prelude::syntax_token_cow_slice;
use std::borrow::Cow;

use crate::RFormatter;
use crate::context::RFormatContext;
use crate::trivia::format_replaced;

/// Helper utility for formatting a normalized string literal token
pub(crate) struct FormatNormalizedStringLiteralToken<'token> {
    /// The string literal token to normalize and format
    token: &'token RSyntaxToken,
}

impl<'token> FormatNormalizedStringLiteralToken<'token> {
    pub(crate) fn new(token: &'token RSyntaxToken) -> Self {
        Self { token }
    }
}

impl Format<RFormatContext> for FormatNormalizedStringLiteralToken<'_> {
    fn fmt(&self, f: &mut RFormatter) -> FormatResult<()> {
        format_replaced(
            self.token,
            &syntax_token_cow_slice(
                normalize_string_literal_token(self.token),
                self.token,
                self.token.text_trimmed_range().start(),
            ),
        )
        .fmt(f)
    }
}

/// Helper utility for formatting a normalized identifier token
pub(crate) struct FormatNormalizedIdentifierToken<'token> {
    /// The identifier token to normalize and format
    token: &'token RSyntaxToken,
}

impl<'token> FormatNormalizedIdentifierToken<'token> {
    pub(crate) fn new(token: &'token RSyntaxToken) -> Self {
        Self { token }
    }
}

impl Format<RFormatContext> for FormatNormalizedIdentifierToken<'_> {
    fn fmt(&self, f: &mut RFormatter) -> FormatResult<()> {
        format_replaced(
            self.token,
            &syntax_token_cow_slice(
                normalize_identifier_token(self.token),
                self.token,
                self.token.text_trimmed_range().start(),
            ),
        )
        .fmt(f)
    }
}

/// Normalize string literal text, returning a [`Cow::Borrowed`] if the text was already
/// normalized
///
/// Currently the only normalization this does is to convert `\r\n` to `\n`. We may do
/// more normalization in the future (like, `quote-style`).
///
/// This function is particularly useful for multiline strings, which capture the existing
/// line ending inside the string literal token itself. We must normalize those line
/// endings to `\n` before the formatter -> printer stage, because the printer can't
/// handle other line endings and will panic on them. At the printer -> string stage at
/// the very end, the printer will replace all `\n` with the `LineEnding` requested by the
/// user.
/// https://github.com/biomejs/biome/blob/a658a294087c143b83350cbeb6b44f7a2e9afdd1/crates/biome_formatter/src/printer/mod.rs#L714-L718
///
/// https://github.com/posit-dev/air/pull/127
fn normalize_string_literal_token(token: &RSyntaxToken) -> Cow<'_, str> {
    debug_assert!(
        matches!(
            token.kind(),
            R_SINGLE_QUOTED_STRING_LITERAL | R_DOUBLE_QUOTED_STRING_LITERAL | R_RAW_STRING_LITERAL
        ),
        "Found kind {:?}",
        token.kind()
    );
    line_ending::normalize_ref(token.text_trimmed())
}

/// Normalize identifier text, returning a [`Cow::Borrowed`] if the text was already
/// normalized
///
/// The only normalization this will ever do is to convert `\r\n` to `\n`. This
/// is necessary for the same reasons described above for
/// [normalize_string_literal_token()].
///
/// It is extremely rare for an identifier to ever need normalization, but
/// backticked identifiers can span multiple lines, and if the file has CRLF
/// line endings then those need to be normalized.
///
/// https://github.com/posit-dev/air/pull/633
fn normalize_identifier_token(token: &RSyntaxToken) -> Cow<'_, str> {
    debug_assert!(
        matches!(token.kind(), IDENT),
        "Found kind {:?}",
        token.kind()
    );
    line_ending::normalize_ref(token.text_trimmed())
}
