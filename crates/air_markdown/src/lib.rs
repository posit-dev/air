use std::ops::Range;

use air_r_formatter::context::RFormatOptions;
use air_r_parser::RParserOptions;
use biome_formatter::FormatOptions;
use biome_parser::diagnostic::ParseDiagnostic;
use settings::LineEnding;
use settings::LineWidth;

use crate::parse::BlockBody;

mod parse;
#[cfg(test)]
mod test;

#[derive(Debug, PartialEq, Eq)]
pub enum FormattedSource {
    Changed(String),
    Unchanged,
}

#[derive(Debug)]
pub enum FormatSourceError {
    Parse(Vec<ParseDiagnostic>),
}

struct Replacement {
    range: Range<usize>,
    text: String,
}

pub fn format_source(
    source: &str,
    options: RFormatOptions,
) -> Result<FormattedSource, FormatSourceError> {
    let block_bodies = parse::block_bodies(source)?;

    let mut replacements = Vec::with_capacity(block_bodies.len());

    for block_body in block_bodies {
        if let Some(text) = format_block_body(&block_body, &options)? {
            replacements.push(Replacement {
                range: block_body.range().clone(),
                text,
            });
        }
    }

    let output = assemble(source, replacements, options.line_ending().into());

    if output == source {
        Ok(FormattedSource::Unchanged)
    } else {
        Ok(FormattedSource::Changed(output))
    }
}

fn format_block_body(
    block_body: &BlockBody,
    options: &RFormatOptions,
) -> Result<Option<String>, FormatSourceError> {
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

    let parsed = air_r_parser::parse(&code, RParserOptions::default());

    if parsed.has_errors() {
        // Silently skip block level parse errors. Could be actionable by the
        // user, but we don't have a good way to map them to actual line numbers
        // right now (could perhaps add the opening token offset to each range
        // with `ParseDiagnostic::set_location_offset()`).
        return Ok(None);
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
    let Ok(formatted) = air_r_formatter::format_node(block_options, &parsed.syntax()) else {
        // Silently skip block level format errors, typically unactionable internal issues
        return Ok(None);
    };
    let Ok(formatted) = formatted.print() else {
        // Silently skip block level print errors, typically unactionable internal issues
        return Ok(None);
    };
    let formatted = formatted.into_code();

    // In the most common case of:
    // - No code options (`#|`)
    // - No prefix (i.e. a top-level code chunk aligned on the far left)
    // then we can just return the formatted result immediately without an extra
    // string allocation
    if n_code_option_lines == 0 && prefix.is_empty() {
        return Ok(Some(formatted));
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

    Ok(Some(out))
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
