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
    Parse(Vec<ParseDiagnostic>),

    /// Failed to format the syntactically valid block body
    Format(biome_formatter::FormatError),

    /// Failed to print the block body's formatted result into code
    Print(biome_formatter::PrintError),
}

struct Replacement {
    range: Range<usize>,
    text: String,
}

pub fn format_source(
    source: &str,
    options: RFormatOptions,
) -> Result<(FormattedSource, Vec<FormatSourceBlockError>), FormatSourceError> {
    let block_bodies = parse::block_bodies(source)?;

    let mut replacements = Vec::with_capacity(block_bodies.len());
    let mut errors = Vec::new();

    for block_body in block_bodies {
        match format_source_block(&block_body, &options) {
            Ok(text) => replacements.push(Replacement {
                range: block_body.range().clone(),
                text,
            }),
            Err(FormatSourceBlockError::Parse(_)) => {
                errors.push(FormatSourceBlockError::Parse(reparse_block_body(
                    source,
                    &block_body,
                )));
            }
            Err(error @ FormatSourceBlockError::Format(_)) => errors.push(error),
            Err(error @ FormatSourceBlockError::Print(_)) => errors.push(error),
        }
    }

    let output = assemble(source, replacements, options.line_ending().into());

    let content = if output == source {
        FormattedSource::Unchanged
    } else {
        FormattedSource::Changed(output)
    };

    Ok((content, errors))
}

fn format_source_block(
    block_body: &BlockBody,
    options: &RFormatOptions,
) -> Result<String, FormatSourceBlockError> {
    let lines = block_body.lines();

    let n_code_option_lines = lines
        .iter()
        .take_while(|line| line.starts_with("#|"))
        .count();

    // Skip code option lines (`#|`) and all blank lines after that
    let code_start_line = if n_code_option_lines > 0 {
        n_code_option_lines
            + lines[n_code_option_lines..]
                .iter()
                .take_while(|line| line.trim().is_empty())
                .count()
    } else {
        0
    };

    let code = lines[code_start_line..].concat();

    let parse = air_r_parser::parse(&code, RParserOptions::default());

    if parse.has_errors() {
        return Err(FormatSourceBlockError::Parse(parse.into_diagnostics()));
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
        .map_err(FormatSourceBlockError::Format)?;
    let formatted = formatted.print().map_err(FormatSourceBlockError::Print)?;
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
    if n_code_option_lines > 0 && !formatted.is_empty() {
        // Push exactly 1 blank line between code options and code
        // (but we must have both code options and code before we push this)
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
/// and replaces `>` with ` `, so parse errors can map into the original source
/// document
fn reparse_block_body(source: &str, block_body: &BlockBody) -> Vec<ParseDiagnostic> {
    let range = block_body.range();
    let quote_depth = block_body.prefix().matches('>').count();

    let code = biome_markdown_syntax::html_comment_ext::normalize_quote_prefixes(
        &source[range.clone()],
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

fn assemble(source: &str, replacements: Vec<Replacement>, line_ending: LineEnding) -> String {
    let mut output = String::with_capacity(source.len());

    let mut end = 0;

    for replacement in replacements {
        let range = replacement.range;

        assert!(
            end <= range.start && range.start <= range.end,
            "Internal error: Markdown code block replacement range is corrupt."
        );

        // All non-code from the end of previous block to the start of this one
        let verbatim = &source[end..range.start];
        push_with_line_ending(&mut output, verbatim, line_ending);

        // This replacement text (line endings are handled by the formatter)
        output.push_str(&replacement.text);

        end = range.end;
    }

    // All non-code from the end of the final block to the end of the document
    let verbatim = &source[end..];
    push_with_line_ending(&mut output, verbatim, line_ending);

    output
}

fn push_with_line_ending(output: &mut String, text: &str, line_ending: LineEnding) {
    for line in text.split_inclusive('\n') {
        // Pop `\n`
        let Some(line) = line.strip_suffix('\n') else {
            // If we don't have a `\n`, this could be the final line in a
            // markdown document that is missing a trailing newline. We retain
            // that since we don't own that content!
            output.push_str(line);
            continue;
        };

        // Pop potential `\r`, i.e. the `\r\n` of Windows
        let line = line.strip_suffix('\r').unwrap_or(line);

        // Push line without line endings
        output.push_str(line);

        // Push preferred line ending
        output.push_str(match line_ending {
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
