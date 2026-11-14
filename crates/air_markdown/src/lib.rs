use std::ops::Range;

use air_r_formatter::comments_ext::CommentsExt;
use air_r_formatter::context::RFormatOptions;
use air_r_parser::RParserOptions;
use biome_formatter::CstFormatContext;
use biome_formatter::FormatOptions;
use settings::LineEnding;

use crate::parse::Block;
use crate::parse::Language;

mod parse;

#[derive(Debug, PartialEq, Eq)]
pub enum FormattedSource {
    Changed(String),
    Unchanged,
}

#[derive(Debug)]
pub enum FormatError {
    Language(tree_sitter::LanguageError),
    Parse,
    Range,
    Format(biome_formatter::FormatError),
    Print(biome_formatter::PrintError),
}

struct Replacement {
    range: Range<usize>,
    text: String,
}

pub fn format_source(
    source: &str,
    options: RFormatOptions,
) -> Result<FormattedSource, FormatError> {
    let Some(tree) = parse::parse(source)? else {
        return Ok(FormattedSource::Unchanged);
    };
    let blocks = parse::blocks(&tree, source)?;
    let mut replacements = Vec::with_capacity(blocks.len());
    for block in blocks {
        if let Some(text) = format_block(&block, &options)? {
            replacements.push(Replacement {
                range: block.body,
                text,
            });
        }
    }
    let output = assemble(source, replacements, options.line_ending().into())?;
    if output == source {
        return Ok(FormattedSource::Unchanged);
    }
    Ok(FormattedSource::Changed(output))
}

fn format_block(block: &Block, options: &RFormatOptions) -> Result<Option<String>, FormatError> {
    if block.language == Language::Other {
        return Ok(None);
    }
    let Some(lines) = &block.lines else {
        return Ok(None);
    };
    let header_len = if block.language == Language::ExecutableR {
        lines
            .iter()
            .take_while(|line| line.leading_spaces == 0 && line.text.starts_with("#|"))
            .count()
    } else {
        0
    };
    let code_start = if header_len > 0 {
        header_len
            + lines[header_len..]
                .iter()
                .take_while(|line| line.text.trim().is_empty())
                .count()
    } else {
        0
    };
    let code = parse::source(&lines[code_start..]);
    if code.trim().is_empty() {
        return Ok(None);
    }
    let parsed = air_r_parser::parse(&code, RParserOptions::default());
    if parsed.has_errors() {
        tracing::trace!(
            offset = block.body.start,
            "Skipping code block with invalid R"
        );
        return Ok(None);
    }
    let formatted = air_r_formatter::format_node(options.clone(), &parsed.syntax())
        .map_err(FormatError::Format)?;
    if formatted
        .context()
        .comments()
        .has_skip_file_directive(&parsed.tree())
    {
        tracing::trace!(
            offset = block.body.start,
            "Skipping suppressed R code block"
        );
        return Ok(None);
    }
    let formatted = formatted.print().map_err(FormatError::Print)?.into_code();
    if header_len == 0 && block.prefix.is_empty() {
        return Ok(Some(formatted));
    }
    let ending = options.line_ending();
    let mut replacement = String::with_capacity(formatted.len());
    for line in &lines[..header_len] {
        push_with_line_ending(&mut replacement, line.original, ending.into());
    }
    if header_len > 0 {
        replacement.push_str(&block.prefix);
        replacement.push_str(ending.as_str());
    }
    for line in formatted.split_inclusive('\n') {
        replacement.push_str(&block.prefix);
        replacement.push_str(line);
    }
    Ok(Some(replacement))
}

fn assemble(
    source: &str,
    replacements: Vec<Replacement>,
    ending: LineEnding,
) -> Result<String, FormatError> {
    let mut output = String::with_capacity(source.len());
    let mut end = 0;
    for replacement in replacements {
        let range = replacement.range;
        if range.start < end || range.start > range.end || source.get(range.clone()).is_none() {
            return Err(FormatError::Range);
        }
        let gap = source.get(end..range.start).ok_or(FormatError::Range)?;
        push_with_line_ending(&mut output, gap, ending);
        output.push_str(&replacement.text);
        end = range.end;
    }
    let tail = source.get(end..).ok_or(FormatError::Range)?;
    push_with_line_ending(&mut output, tail, ending);
    Ok(output)
}

fn push_with_line_ending(output: &mut String, text: &str, ending: LineEnding) {
    for line in text.split_inclusive('\n') {
        if let Some(line) = line.strip_suffix('\n') {
            output.push_str(line.strip_suffix('\r').unwrap_or(line));
            output.push_str(match ending {
                LineEnding::Lf => "\n",
                LineEnding::Crlf => "\r\n",
            });
        } else {
            output.push_str(line);
        }
    }
}

#[cfg(test)]
mod test;
