use std::ops::Range;

use air_r_formatter::context::RFormatOptions;
use air_r_parser::RParserOptions;
use biome_formatter::FormatOptions;
use biome_parser::diagnostic::ParseDiagnostic;
use biome_rowan::TextSize;
use settings::LineEnding;
use settings::LineWidth;

use crate::parse::BlockBody;

mod parse;
#[cfg(test)]
mod test;

#[derive(Debug)]
pub enum FormattedSource {
    Changed(String),
    Unchanged,
}

#[derive(Debug)]
pub enum FormatSourceError {
    /// Failed to parse the Markdown document as a whole
    Parse(Vec<ParseDiagnostic>),
}

#[derive(Debug)]
pub enum FormatSourceBlockError {
    /// Failed to parse the block body
    Parse(FormatSourceBlockParseError),

    /// Failed to format the syntactically valid block body
    Format(biome_formatter::FormatError),

    /// Failed to print the block body's formatted result into code
    Print(biome_formatter::PrintError),
}

#[derive(Debug)]
pub struct FormatSourceBlockParseError {
    /// Parse diagnostics offset relative to the original `source`
    ///
    /// Used by `air format . --check`
    source: Vec<ParseDiagnostic>,

    /// Parse diagnostics offset relative to the `formatted` result
    ///
    /// Used by `air format .`
    formatted: Vec<ParseDiagnostic>,
}

impl FormatSourceBlockParseError {
    pub fn into_source_parse_diagnostics(self) -> Vec<ParseDiagnostic> {
        self.source
    }

    pub fn into_formatted_parse_diagnostics(self) -> Vec<ParseDiagnostic> {
        self.formatted
    }
}

pub fn format_source(
    source: &str,
    options: RFormatOptions,
) -> Result<(FormattedSource, Vec<FormatSourceBlockError>), FormatSourceError> {
    let block_bodies = parse::block_bodies(source)?;

    let replacements = block_bodies
        .iter()
        .map(|block_body| format_source_block_body(block_body, &options))
        .collect();

    Ok(assemble(
        source,
        &block_bodies,
        replacements,
        options.line_ending().into(),
    ))
}

#[derive(Debug)]
enum FormatSourceBlockBodyError {
    /// Failed to parse the block body, we don't track why yet!
    Parse,

    /// Failed to format the syntactically valid block body
    Format(biome_formatter::FormatError),

    /// Failed to print the block body's formatted result into code
    Print(biome_formatter::PrintError),
}

fn format_source_block_body(
    block_body: &BlockBody,
    options: &RFormatOptions,
) -> Result<String, FormatSourceBlockBodyError> {
    let lines = block_body.lines();

    // Leading Quarto `#|` code option lines
    let n_code_option_lines = lines
        .iter()
        .take_while(|line| line.starts_with("#|"))
        .count();

    // Blank lines between Quarto `#|` code option lines and the actual code
    let n_blank_lines_between_code_options_and_code = if n_code_option_lines > 0 {
        lines[n_code_option_lines..]
            .iter()
            .take_while(|line| line.trim().is_empty())
            .count()
    } else {
        // If there aren't any `#|` code option lines, this is left as 0
        0
    };

    // Code starts after code option lines and any blank lines after that
    let code_start_line = n_code_option_lines + n_blank_lines_between_code_options_and_code;

    let code = lines[code_start_line..].concat();

    let parse = air_r_parser::parse(&code, RParserOptions::default());

    if parse.has_errors() {
        // We will reparse relative to the original `source` and final
        // `formatted` result later on to get informative parse diagnostics
        return Err(FormatSourceBlockBodyError::Parse);
    }

    // Most lines get prepended with `prefix`. Empty lines get `prefix` without
    // any trailing whitespace to avoid adding whitespace that "trim trailing
    // whitespace" would remove anyways.
    let prefix = block_body.prefix();
    let prefix_empty_line = prefix.trim_end_matches([' ', '\t']);

    let line_width = options.line_width();

    // Dynamically adjust the user's line width by subtracting out the prefix
    // width. Should be stable because we don't mess with block indentation.
    //
    // Safety: Always within bounds because we start with a valid line width and
    // use safe bounded subtraction.
    let block_line_width = line_width
        .value()
        .saturating_sub(prefix_width(prefix))
        .max(1);
    let block_line_width = LineWidth::try_from(block_line_width)
        .expect("Block line width is guaranteed to be within the allowed range");

    let block_options = options.clone().with_line_width(block_line_width);

    // Format! Note that the code chunk comes out with the correct line ending
    // from here.
    let formatted = air_r_formatter::format_node(block_options, &parse.syntax())
        .map_err(FormatSourceBlockBodyError::Format)?;
    let formatted = formatted
        .print()
        .map_err(FormatSourceBlockBodyError::Print)?;
    let formatted = formatted.into_code();

    // In the most common case of:
    // - No code options (`#|`)
    // - No prefix (i.e. a top-level code chunk aligned on the far left)
    // then we can just return the formatted result immediately without an extra
    // string allocation
    if n_code_option_lines == 0 && prefix.is_empty() {
        return Ok(formatted);
    }

    let line_ending = options.line_ending();
    let mut out = String::with_capacity(formatted.len());

    for line in &lines[..n_code_option_lines] {
        // Push code option lines (verbatim, but with normalized prefix!)
        out.push_str(prefix);
        push_with_line_ending(&mut out, line, line_ending.into());
    }
    if n_blank_lines_between_code_options_and_code > 0 && !formatted.is_empty() {
        // Allow 0 or 1 blank lines between code options and code, trimming >1
        // blank lines back to 1 (but we must have both code options and code
        // before we push this blank line!)
        out.push_str(prefix_empty_line);
        out.push_str(line_ending.as_str());
    }
    for line in formatted.split_inclusive('\n') {
        // Push code lines with normalized prefix
        out.push_str(match line {
            "\n" | "\r\n" => prefix_empty_line,
            _ => prefix,
        });
        out.push_str(line);
    }

    Ok(out)
}

/// For parse errors, reparse with a block body that retains block indentation
/// and replaces `>` with ` `, so parse errors can map into the relevant `text`
/// document
fn reparse_block_body(text: &str, range: Range<usize>, quote_depth: usize) -> Vec<ParseDiagnostic> {
    let code = biome_markdown_syntax::html_comment_ext::normalize_quote_prefixes(
        &text[range.clone()],
        quote_depth,
    );

    let parse = air_r_parser::parse(&code, RParserOptions::default());

    let mut diagnostics = parse.into_diagnostics();

    // We expect that if the original block body had a parse error, then this one
    // will as well, otherwise something is very wrong with our formatter!
    debug_assert!(!diagnostics.is_empty());

    // Offset that shifts all errors (the main error and any hints / details) to
    // point into the source document, rather than into the smaller block body.
    // This only works because we've kept the original indentation this second
    // time around.
    let offset = TextSize::try_from(range.start)
        .expect("Markdown documents are guaranteed to fit within a `TextSize`");

    for diagnostic in &mut diagnostics {
        diagnostic.set_location_offset(offset);
    }

    diagnostics
}

fn assemble(
    source: &str,
    block_bodies: &[BlockBody],
    replacements: Vec<Result<String, FormatSourceBlockBodyError>>,
    line_ending: LineEnding,
) -> (FormattedSource, Vec<FormatSourceBlockError>) {
    let mut formatted = String::with_capacity(source.len());
    let mut errors = Vec::new();

    let mut end = 0;

    for (replacement, block_body) in replacements.into_iter().zip(block_bodies.iter()) {
        let range = block_body.range().clone();

        assert!(
            end <= range.start && range.start <= range.end,
            "Internal error: Markdown code block replacement range is corrupt."
        );

        // All non-code from the end of previous block to the start of this one
        let verbatim = &source[end..range.start];
        push_with_line_ending(&mut formatted, verbatim, line_ending);

        match replacement {
            Ok(text) => {
                // This replacement text (line endings are handled by the formatter)
                formatted.push_str(&text);
            }
            Err(error) => {
                let start = formatted.len();

                // The block body verbatim, since it had an error
                let verbatim = &source[range.clone()];
                push_with_line_ending(&mut formatted, verbatim, line_ending);

                errors.push(match error {
                    FormatSourceBlockBodyError::Parse => {
                        // For parse errors, reparse the block under the original `source`
                        // and the final `formatted` result (up to this point)
                        let quote_depth = block_body.prefix().matches('>').count();
                        FormatSourceBlockError::Parse(FormatSourceBlockParseError {
                            source: reparse_block_body(source, range.clone(), quote_depth),
                            formatted: reparse_block_body(
                                &formatted,
                                start..formatted.len(),
                                quote_depth,
                            ),
                        })
                    }
                    FormatSourceBlockBodyError::Format(error) => {
                        FormatSourceBlockError::Format(error)
                    }
                    FormatSourceBlockBodyError::Print(error) => {
                        FormatSourceBlockError::Print(error)
                    }
                });
            }
        }

        end = range.end;
    }

    // All non-code from the end of the final block to the end of the document
    let verbatim = &source[end..];
    push_with_line_ending(&mut formatted, verbatim, line_ending);

    let formatted = if formatted == source {
        FormattedSource::Unchanged
    } else {
        FormattedSource::Changed(formatted)
    };

    (formatted, errors)
}

fn push_with_line_ending(formatted: &mut String, text: &str, line_ending: LineEnding) {
    for line in text.split_inclusive('\n') {
        // Pop `\n`
        let Some(line) = line.strip_suffix('\n') else {
            // If we don't have a `\n`, this could be the final line in a
            // markdown document that is missing a trailing newline. We retain
            // that since we don't own that content!
            formatted.push_str(line);
            continue;
        };

        // Pop potential `\r`, i.e. the `\r\n` of Windows
        let line = line.strip_suffix('\r').unwrap_or(line);

        // Push line without line endings
        formatted.push_str(line);

        // Push preferred line ending
        formatted.push_str(match line_ending {
            LineEnding::Lf => "\n",
            LineEnding::Crlf => "\r\n",
        });
    }
}

/// Compute the prefix width
///
/// According to the commonmark spec, a tab is interpreted as as tab stop of 4
/// characters https://spec.commonmark.org/0.31.2/. We cross our fingers that
/// every markdown flavor we care to support also respects this.
fn prefix_width(prefix: &str) -> u16 {
    const TAB_STOP: usize = 4;

    let mut width = 0;

    for byte in prefix.bytes() {
        let increment = match byte {
            b'\t' => TAB_STOP - (width % TAB_STOP),
            _ => 1,
        };
        width += increment;
    }

    u16::try_from(width).unwrap_or(u16::MAX)
}
