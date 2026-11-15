use std::ops::Range;

use pulldown_cmark::CodeBlockKind;
use pulldown_cmark::Event;
use pulldown_cmark::Options;
use pulldown_cmark::Parser;
use pulldown_cmark::Tag;
use pulldown_cmark::TagEnd;

use crate::FormatError;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Language {
    ExecutableR,
    R,
    Other,
}

pub(crate) struct Block<'a> {
    pub(crate) body: Range<usize>,
    pub(crate) language: Language,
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

struct Piece {
    range: Range<usize>,
    spaces: usize,
}

struct Fence {
    range: Range<usize>,
    info: String,
    pieces: Vec<Piece>,
    supported: bool,
}

impl Fence {
    fn finish(self, source: &str) -> Result<Block<'_>, FormatError> {
        let Self {
            range,
            info,
            pieces,
            supported,
        } = self;
        let (marker, count, _) =
            fence(&source[range.start..range.end]).ok_or(FormatError::Range)?;
        let body_start = line_end(source, range.start);
        let closing_start = line_start(source, range.end.saturating_sub(1));
        let closing_line = source[closing_start..range.end].trim_start_matches([' ', '\t', '>']);
        let has_closer = closing_start >= body_start
            && closing(closing_line, marker, count)
            && pieces
                .last()
                .is_none_or(|piece| piece.range.end <= closing_start);
        let body_end = if has_closer { closing_start } else { range.end };
        let body = body_start.min(body_end)..body_end;
        let opening_prefix = &source[line_start(source, range.start)..range.start];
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
        let language = language(&info);
        if language == Language::Other {
            tracing::trace!(
                offset = body.start,
                "Skipping code block without an eligible R header"
            );
        }
        let mut block = Block {
            body: body.clone(),
            language,
            prefix,
            lines: None,
        };
        if !supported {
            tracing::trace!(
                offset = body.start,
                "Skipping code block in a footnote or definition list"
            );
            return Ok(block);
        }
        if !has_closer {
            tracing::trace!(
                offset = body.start,
                "Skipping code block without a matching closing fence"
            );
            return Ok(block);
        }
        let mut lines = Vec::new();
        let mut start = body.start;
        let mut index = 0;
        for original in slice(source, body.clone())?.split_inclusive('\n') {
            let end = start + original.len();
            while index < pieces.len() && pieces[index].range.end < start {
                index += 1;
            }
            let mut text_start = end;
            let mut leading_spaces = 0;
            for piece in &pieces[index..] {
                if piece.range.start >= end {
                    break;
                }
                if piece.range.end > start || piece.range.is_empty() && piece.range.start >= start {
                    text_start = text_start.min(piece.range.start.max(start));
                    leading_spaces += piece.spaces;
                }
            }
            if text_start == end && original.ends_with('\n') {
                text_start = end - 1;
            }
            if text_start > start
                && source.as_bytes().get(text_start - 1) == Some(&b'\r')
                && source.as_bytes().get(text_start) == Some(&b'\n')
            {
                text_start -= 1;
            }
            lines.push(Line {
                original,
                text: slice(source, text_start..end)?,
                leading_spaces,
            });
            start = end;
        }
        let engine_override = block.language == Language::ExecutableR
            && lines
                .iter()
                .take_while(|line| line.leading_spaces == 0 && line.text.starts_with("#|"))
                .any(|line| line.text[2..].trim_start().starts_with("engine:"));
        if engine_override {
            tracing::trace!(
                offset = body.start,
                "Skipping code block with a cell engine override"
            );
        } else {
            block.lines = Some(lines);
        }
        Ok(block)
    }
}

pub(crate) fn blocks(source: &str) -> Result<Vec<Block<'_>>, FormatError> {
    let input = source.strip_prefix('\u{feff}').unwrap_or(source);
    let offset = source.len() - input.len();
    let options = Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
        | Options::ENABLE_DEFINITION_LIST;
    let mut blocks = Vec::new();
    let mut protected = Vec::new();
    let mut current: Option<Fence> = None;
    let mut unsupported = 0;
    for (event, range) in Parser::new_ext(input, options).into_offset_iter() {
        let range = range.start + offset..range.end + offset;
        if matches!(
            &event,
            Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_) | Tag::HtmlBlock)
        ) {
            protected.push(range.clone());
        }
        match event {
            Event::Start(Tag::FootnoteDefinition(_) | Tag::DefinitionList) => unsupported += 1,
            Event::End(TagEnd::FootnoteDefinition | TagEnd::DefinitionList) => unsupported -= 1,
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                current = Some(Fence {
                    range,
                    info: info.into_string(),
                    pieces: Vec::new(),
                    supported: unsupported == 0,
                });
            }
            Event::Text(text) => {
                if let Some(fence) = &mut current {
                    let spaces = if range.is_empty() && text.bytes().all(|byte| byte == b' ') {
                        text.len()
                    } else {
                        0
                    };
                    fence.pieces.push(Piece { range, spaces });
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(fence) = current.take() {
                    blocks.push(fence.finish(source)?);
                }
            }
            _ => {}
        }
    }
    let opaque = opaque_ranges(source, &protected);
    for block in &mut blocks {
        if opaque.iter().any(|range| range.contains(&block.body.start)) {
            tracing::trace!(
                offset = block.body.start,
                "Skipping code block inside raw content"
            );
            block.lines = None;
        }
    }
    Ok(blocks)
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

fn language(header: &str) -> Language {
    let header = header.trim_matches([' ', '\t', '\r', '\n']);
    if header.eq_ignore_ascii_case("r") {
        return Language::R;
    }
    let Some(attributes) = header
        .strip_prefix('{')
        .and_then(|header| header.strip_suffix('}'))
    else {
        return Language::Other;
    };
    let attributes = attributes.trim_start_matches([' ', '\t']);
    let token = attributes
        .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
        .next()
        .unwrap_or("");
    if token.eq_ignore_ascii_case("r") {
        if attributes.split("engine").skip(1).any(|tail| {
            tail.trim_start_matches([' ', '\t', '\'', '"'])
                .starts_with('=')
        }) {
            tracing::trace!("Skipping executable R header with an engine override");
            return Language::Other;
        }
        return Language::ExecutableR;
    }
    if !(token.starts_with('#')
        || token.starts_with('.')
        || token.contains('=') && !token.starts_with('='))
    {
        return Language::Other;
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
    if class.is_some_and(|class| class.eq_ignore_ascii_case(".r")) {
        Language::R
    } else {
        Language::Other
    }
}

fn fence(line: &str) -> Option<(u8, usize, &str)> {
    let byte = *line.as_bytes().first()?;
    if !matches!(byte, b'`' | b'~') {
        return None;
    }
    let count = line.bytes().take_while(|ch| *ch == byte).count();
    (count >= 3).then_some((byte, count, &line[count..]))
}

fn closing(line: &str, marker: u8, length: usize) -> bool {
    fence(line).is_some_and(|(byte, count, rest)| {
        byte == marker && count >= length && rest.trim_matches([' ', '\t', '\r', '\n']).is_empty()
    })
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
