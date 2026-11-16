use std::ops::Range;

use biome_markdown_parser::MarkdownParserOptions;
use biome_markdown_parser::parse_markdown;
use biome_markdown_syntax::MarkdownSyntaxKind;
use biome_markdown_syntax::MdFencedCodeBlock;
use biome_rowan::AstNode;

use crate::FormatError;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Executable,
    Fenced,
}

pub(crate) struct Block<'a> {
    pub(crate) body: Range<usize>,
    pub(crate) kind: Kind,
    pub(crate) lines: Option<Vec<Line<'a>>>,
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
    let protected = root
        .descendants()
        .filter(|node| {
            matches!(
                node.kind(),
                MarkdownSyntaxKind::MD_FENCED_CODE_BLOCK
                    | MarkdownSyntaxKind::MD_INDENT_CODE_BLOCK
                    | MarkdownSyntaxKind::MD_HTML_BLOCK
                    | MarkdownSyntaxKind::MD_FRONTMATTER
            )
        })
        .map(|node| {
            let range = node.text_range_with_trivia();
            usize::from(range.start())..usize::from(range.end())
        })
        .collect::<Vec<_>>();
    let opaque = opaque_ranges(source, &protected);
    let mut blocks = Vec::new();
    for fence in root.descendants().filter_map(MdFencedCodeBlock::cast) {
        let opening = fence.l_fence().map_err(|_| FormatError::Range)?;
        let start = usize::from(opening.text_trimmed_range().start());
        let Some(kind) = kind(&fence.info_string()) else {
            tracing::trace!(
                offset = start,
                "Skipping code block without an eligible R header"
            );
            continue;
        };
        let body_start = line_end(source, start);
        let closing = fence.r_fence();
        let body_end = closing.as_ref().map_or_else(
            || usize::from(fence.syntax().text_range_with_trivia().end()),
            |token| line_start(source, usize::from(token.text_trimmed_range().start())),
        );
        let body = body_start.min(body_end)..body_end;
        let opening_prefix =
            slice(source, line_start(source, start)..start)?.trim_start_matches('\u{feff}');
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
        let mut block = Block {
            body: body.clone(),
            kind,
            lines: None,
            prefix,
        };
        if closing.is_none() {
            tracing::trace!(
                offset = body.start,
                "Skipping code block without a matching closing fence"
            );
            blocks.push(block);
            continue;
        }
        if opaque.iter().any(|range| range.contains(&body.start)) {
            tracing::trace!(
                offset = body.start,
                "Skipping code block inside raw content"
            );
            blocks.push(block);
            continue;
        }
        let indent = indentation(opening_prefix);
        block.lines = slice(source, body)?
            .split_inclusive('\n')
            .map(|original| extract_line(original, fence.quote_depth(), indent))
            .collect();
        if block.lines.is_none() {
            tracing::trace!(
                offset = block.body.start,
                "Skipping code block with uncertain container prefixes"
            );
        }
        blocks.push(block);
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

fn opaque_ranges(source: &str, protected: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut current: Option<(usize, String, String, usize)> = None;
    let mut start = 0;
    let mut index = 0;
    for line in source.split_inclusive('\n') {
        let end = start + line.len();
        let text = line.trim_matches([' ', '\t', '>', '\r', '\n']);
        if let Some((opening, closer, opener, depth)) = &mut current {
            if text == closer {
                *depth -= 1;
                if *depth == 0 {
                    ranges.push(*opening..end);
                    current = None;
                }
            } else if closer != opener && text.starts_with(opener.as_str()) {
                *depth += 1;
            }
        } else {
            while index < protected.len() && protected[index].end <= start {
                index += 1;
            }
            let inside = protected
                .get(index)
                .is_some_and(|range| range.start < end && range.end > start);
            if !inside {
                let delimiters = if text == "$$" {
                    Some((text.to_string(), text.to_string()))
                } else if text == "\\[" {
                    Some((text.to_string(), "\\]".to_string()))
                } else if let Some(rest) = text.strip_prefix("\\begin{") {
                    rest.split_once('}').and_then(|(name, _)| {
                        (!name.is_empty()
                            && name
                                .bytes()
                                .all(|byte| byte.is_ascii_alphabetic() || byte == b'*'))
                        .then(|| (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}")))
                    })
                } else {
                    None
                };
                if let Some((opener, closer)) = delimiters {
                    current = Some((start, closer, opener, 1));
                }
            }
        }
        start = end;
    }
    if let Some((opening, _, _, _)) = current {
        ranges.push(opening..source.len());
    }
    ranges
}

fn kind(header: &str) -> Option<Kind> {
    let header = header.trim_matches([' ', '\t', '\r', '\n']);
    if header.eq_ignore_ascii_case("r") {
        return Some(Kind::Fenced);
    }
    let attributes = header
        .strip_prefix('{')
        .and_then(|header| header.strip_suffix('}'))?;
    let attributes = attributes.trim_start_matches([' ', '\t']);
    let token = attributes
        .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
        .next()
        .unwrap_or("");
    if token.eq_ignore_ascii_case("r") {
        return Some(Kind::Executable);
    }
    if !(token.starts_with('#')
        || token.starts_with('.')
        || token.contains('=') && !token.starts_with('='))
    {
        return None;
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
    class
        .is_some_and(|class| class.eq_ignore_ascii_case(".r"))
        .then_some(Kind::Fenced)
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
