use std::ops::Range;

use tree_sitter::Node;
use tree_sitter::Parser;
use tree_sitter::Tree;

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

pub(crate) fn parse(source: &str) -> Result<Option<Tree>, FormatError> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_qmd::LANGUAGE.into())
        .map_err(FormatError::Language)?;
    let tree = parser.parse(source, None).ok_or(FormatError::Parse)?;
    if tree.root_node().has_error() || invalid_node(tree.root_node()) {
        tracing::trace!("Skipping Markdown document with a parser error or missing node");
        return Ok(None);
    }
    Ok(Some(tree))
}

fn invalid_node(node: Node) -> bool {
    let mut cursor = node.walk();
    loop {
        let node = cursor.node();
        if node.is_error() || node.is_missing() {
            return true;
        }
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}

pub(crate) fn blocks<'a>(tree: &Tree, source: &'a str) -> Result<Vec<Block<'a>>, FormatError> {
    let mut blocks = Vec::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if node.kind() == "pandoc_code_block" {
            blocks.push(block(node, source)?);
        } else if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Ok(blocks);
            }
        }
    }
}

fn block<'a>(node: Node, source: &'a str) -> Result<Block<'a>, FormatError> {
    let mut cursor = node.walk();
    let mut delimiters = node
        .children(&mut cursor)
        .filter(|child| child.kind() == "fenced_code_block_delimiter");
    let opening = delimiters.next().ok_or(FormatError::Range)?;
    let closing = delimiters.next();
    if delimiters.next().is_some() {
        return Err(FormatError::Range);
    }
    let opener = slice(source, opening.byte_range())?;
    let fence = opener.trim_start_matches([' ', '\t']);
    let indent = columns(&opener[..opener.len() - fence.len()]);
    let body_start = line_end(source, opening.end_byte());
    let body_end = closing.map_or(node.end_byte(), |closing| {
        line_start(source, closing.start_byte())
    });
    if body_start > body_end || !fence.bytes().all(|byte| byte == b'`') || fence.len() < 3 {
        return Err(FormatError::Range);
    }
    let closer = closing
        .map(|closing| slice(source, closing.byte_range()))
        .transpose()?
        .unwrap_or("")
        .trim();
    let prefix = closing
        .map(|closing| slice(source, body_end..closing.start_byte()))
        .transpose()?
        .unwrap_or("");
    let mut continuation_prefix = String::with_capacity(prefix.len() + indent);
    continuation_prefix.push_str(prefix);
    continuation_prefix.extend(std::iter::repeat_n(' ', indent));
    let mut block = Block {
        body: body_start..body_end,
        language: language(node, source)?,
        lines: None,
        prefix: continuation_prefix,
    };
    if closing.is_none() || closer.len() < fence.len() || !closer.bytes().all(|byte| byte == b'`') {
        tracing::trace!(
            offset = body_start,
            "Skipping code block without a matching closing fence"
        );
        return Ok(block);
    }
    let mut continuations = Vec::new();
    collect_continuations(node, &mut continuations);
    block.lines = extract_lines(source, block.body.clone(), &continuations, indent)?;
    if block.lines.is_none() {
        tracing::trace!(
            offset = body_start,
            "Skipping code block with unsafe container prefixes"
        );
    }
    Ok(block)
}

fn language(node: Node, source: &str) -> Result<Language, FormatError> {
    for child in node.children(&mut node.walk()) {
        match child.kind() {
            "info_string" => {
                return Ok(
                    if slice(source, child.byte_range())?.eq_ignore_ascii_case("r") {
                        Language::R
                    } else {
                        Language::Other
                    },
                );
            }
            "attribute_specifier" => {
                for specifier in child.named_children(&mut child.walk()) {
                    match specifier.kind() {
                        "raw_specifier" => return Ok(Language::Other),
                        "language_specifier" => {
                            let text = slice(source, specifier.byte_range())?;
                            let token = text.split_ascii_whitespace().next();
                            return Ok(
                                if token.is_some_and(|token| token.eq_ignore_ascii_case("r")) {
                                    Language::ExecutableR
                                } else {
                                    Language::Other
                                },
                            );
                        }
                        "commonmark_specifier" => {
                            let class = specifier
                                .named_children(&mut specifier.walk())
                                .find(|child| child.kind() == "attribute_class");
                            if let Some(class) = class {
                                return Ok(
                                    if slice(source, class.byte_range())?.eq_ignore_ascii_case(".r")
                                    {
                                        Language::R
                                    } else {
                                        Language::Other
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(Language::Other)
}

fn collect_continuations(node: Node, ranges: &mut Vec<Range<usize>>) {
    for child in node.children(&mut node.walk()) {
        match child.kind() {
            "block_continuation" => ranges.push(child.byte_range()),
            "code_fence_content" => collect_continuations(child, ranges),
            _ => {}
        }
    }
}

fn extract_lines<'a>(
    source: &'a str,
    body: Range<usize>,
    continuations: &[Range<usize>],
    indent: usize,
) -> Result<Option<Vec<Line<'a>>>, FormatError> {
    let mut lines = Vec::new();
    let mut start = body.start;
    let mut continuation_index = 0;
    for original in slice(source, body)?.split_inclusive('\n') {
        let end = start + original.len();
        let content_end =
            end - usize::from(original.ends_with('\n')) - usize::from(original.ends_with("\r\n"));
        while continuation_index < continuations.len()
            && continuations[continuation_index].end <= start
        {
            continuation_index += 1;
        }
        let mut prefix_end = start;
        for continuation in &continuations[continuation_index..] {
            if continuation.start >= content_end {
                break;
            }
            if continuation.start > prefix_end {
                return Ok(None);
            }
            prefix_end = prefix_end.max(continuation.end.min(content_end));
        }
        if !slice(source, start..prefix_end)?
            .bytes()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'>'))
        {
            return Ok(None);
        }
        let text = slice(source, prefix_end..end)?;
        let (removed, leading_spaces) = strip_indent(text, indent);
        lines.push(Line {
            original,
            text: &text[removed..],
            leading_spaces,
        });
        start = end;
    }
    Ok(Some(lines))
}

fn columns(text: &str) -> usize {
    text.bytes().fold(0, |column, byte| {
        column + if byte == b'\t' { 4 - column % 4 } else { 1 }
    })
}

fn strip_indent(text: &str, indent: usize) -> (usize, usize) {
    let mut column = 0;
    let mut removed = 0;
    for byte in text.bytes() {
        if column >= indent {
            break;
        }
        match byte {
            b' ' => column += 1,
            b'\t' => column += 4 - column % 4,
            _ => break,
        }
        removed += 1;
    }
    (removed, column.saturating_sub(indent))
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
