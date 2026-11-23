use std::ops::Range;

use biome_markdown_parser::MarkdownParserOptions;
use biome_markdown_parser::parse_markdown;
use biome_markdown_syntax::MdFencedCodeBlock;
use biome_rowan::AstNode;

use crate::FormatError;

pub(crate) struct Block<'a> {
    pub(crate) body: Range<usize>,
    pub(crate) lines: Vec<Line<'a>>,
    pub(crate) prefix: String,
}

pub(crate) struct Line<'a> {
    pub(crate) original: &'a str,
    pub(crate) text: &'a str,
    pub(crate) leading_spaces: usize,
}

pub(crate) fn source(lines: &[Line]) -> String {
    let capacity = lines
        .iter()
        .map(|line| line.leading_spaces + line.text.len())
        .sum();
    let mut source = String::with_capacity(capacity);
    for line in lines {
        source.extend(std::iter::repeat_n(' ', line.leading_spaces));
        source.push_str(line.text);
    }
    source
}

pub(crate) fn blocks(source: &str) -> Result<Vec<Block<'_>>, FormatError> {
    let parsed = parse_markdown(
        source,
        MarkdownParserOptions::default().with_frontmatter(true),
    );
    let root = parsed.syntax();
    let mut blocks = Vec::new();
    for fenced_code_block in root.descendants().filter_map(MdFencedCodeBlock::cast) {
        let opening = fenced_code_block
            .l_fence()
            .map_err(|_| FormatError::Range)?;
        let start = usize::from(opening.text_trimmed_range().start());
        if !is_r(&fenced_code_block.info_string()) {
            tracing::trace!(
                offset = start,
                "Skipping code block without an eligible R header"
            );
            continue;
        }
        let body_start = line_end(source, start);
        let Some(closing) = fenced_code_block.r_fence() else {
            tracing::trace!(
                offset = body_start,
                "Skipping code block without a matching closing fence"
            );
            continue;
        };
        let body_end = line_start(source, usize::from(closing.text_trimmed_range().start()));
        let body = body_start.min(body_end)..body_end;
        let opening_prefix =
            slice(source, line_start(source, start)..start)?.trim_start_matches('\u{feff}');
        let indent = indentation(opening_prefix);
        let Some(lines) = slice(source, body.clone())?
            .split_inclusive('\n')
            .map(|original| extract_line(original, fenced_code_block.quote_depth(), indent))
            .collect::<Option<Vec<_>>>()
        else {
            tracing::trace!(
                offset = body.start,
                "Skipping code block with uncertain container prefixes"
            );
            continue;
        };
        let prefix = opening_prefix
            .chars()
            .map(|ch| {
                if matches!(ch, ' ' | '\t' | '>') {
                    ch
                } else {
                    ' '
                }
            })
            .collect();
        blocks.push(Block {
            body,
            lines,
            prefix,
        });
    }
    Ok(blocks)
}

fn indentation(prefix: &str) -> usize {
    let mut column = 0;
    let mut quote_end = 0;
    let bytes = prefix.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        column += if *byte == b'\t' { 4 - column % 4 } else { 1 };
        if *byte == b'>' {
            quote_end = column + usize::from(matches!(bytes.get(index + 1), Some(b' ' | b'\t')));
        }
    }
    column.saturating_sub(quote_end)
}

fn extract_line(original: &str, quotes: usize, indent: usize) -> Option<Line<'_>> {
    let bytes = original.as_bytes();
    let mut start = 0;
    let mut column = 0;
    let mut spaces = 0;
    for _ in 0..quotes {
        while matches!(bytes.get(start), Some(b' ' | b'\t')) {
            column += if bytes[start] == b'\t' {
                4 - column % 4
            } else {
                1
            };
            start += 1;
        }
        if bytes.get(start) != Some(&b'>') {
            return None;
        }
        start += 1;
        column += 1;
        spaces = 0;
        remove_indent(bytes, &mut start, &mut column, &mut spaces, 1);
    }
    remove_indent(bytes, &mut start, &mut column, &mut spaces, indent);
    Some(Line {
        original,
        text: original.get(start..)?,
        leading_spaces: spaces,
    })
}

fn remove_indent(
    bytes: &[u8],
    start: &mut usize,
    column: &mut usize,
    spaces: &mut usize,
    mut remaining: usize,
) {
    let consumed = remaining.min(*spaces);
    *spaces -= consumed;
    remaining -= consumed;
    while remaining > 0 && matches!(bytes.get(*start), Some(b' ' | b'\t')) {
        let width = if bytes[*start] == b'\t' {
            4 - *column % 4
        } else {
            1
        };
        *start += 1;
        *column += width;
        let consumed = remaining.min(width);
        remaining -= consumed;
        *spaces += width - consumed;
    }
}

fn is_r(header: &str) -> bool {
    let header = header.trim_matches([' ', '\t', '\r', '\n']);
    if header.eq_ignore_ascii_case("r") {
        return true;
    }
    let Some(attributes) = header
        .strip_prefix('{')
        .and_then(|header| header.strip_suffix('}'))
    else {
        return false;
    };
    let attributes = attributes.trim_start_matches([' ', '\t']);
    let token = attributes
        .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
        .next()
        .unwrap_or("");
    if token.eq_ignore_ascii_case("r") {
        return true;
    }
    if !(token.starts_with('#')
        || token.starts_with('.')
        || token.contains('=') && !token.starts_with('='))
    {
        return false;
    }
    let mut quote = None;
    let mut escaped = false;
    let class = attributes
        .split(|ch: char| {
            if escaped {
                escaped = false;
                return false;
            }
            if ch == '\\' && quote.is_some() {
                escaped = true;
            } else if Some(ch) == quote {
                quote = None;
            } else if quote.is_none() && matches!(ch, '\'' | '"') {
                quote = Some(ch);
            }
            quote.is_none() && ch.is_ascii_whitespace()
        })
        .find(|token| token.starts_with('.'));
    class.is_some_and(|class| class.eq_ignore_ascii_case(".r"))
}

fn slice(source: &str, range: Range<usize>) -> Result<&str, FormatError> {
    source.get(range).ok_or(FormatError::Range)
}

fn line_start(source: &str, offset: usize) -> usize {
    source[..offset].rfind('\n').map_or(0, |index| index + 1)
}

fn line_end(source: &str, offset: usize) -> usize {
    source[offset..]
        .find('\n')
        .map_or(source.len(), |index| offset + index + 1)
}
