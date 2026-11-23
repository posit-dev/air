use std::ops::Range;

use biome_rowan::AstNode;

use crate::FormatError;

/// The body of a code block
///
/// This does not include the lines containing the code block backticks
///
/// ````markdown
/// ```r
/// #| echo: false   # the body starts at the start of this line
/// 1 + 1            # the body ends at the end of this line
/// ```
/// ````
///
/// The `lines` exclude the `prefix`, i.e. leading whitespace and quote `>`
/// tokens, so they can be passed straight to the formatter.
///
/// ````markdown
/// > ```r
/// > #| echo: false   # the line will be `#| echo: false`
/// > 1 + 1            # the line will be `1 + 1`
/// > ```
/// ````
pub(crate) struct BlockBody<'a> {
    /// Range of the code block body
    range: Range<usize>,

    /// Lines of the code block body after stripping out the prefix
    lines: Vec<&'a str>,

    /// Common prefix to push before each line of the code block body after
    /// formatting
    prefix: String,
}

impl<'a> BlockBody<'a> {
    pub(crate) fn range(&self) -> &Range<usize> {
        &self.range
    }

    pub(crate) fn lines(&self) -> &[&'a str] {
        &self.lines
    }

    pub(crate) fn prefix(&self) -> &str {
        &self.prefix
    }
}

pub(crate) fn block_bodies(source: &str) -> Result<Vec<BlockBody<'_>>, FormatError> {
    let parsed = biome_markdown_parser::parse_markdown(
        source,
        biome_markdown_parser::MarkdownParserOptions::default().with_frontmatter(true),
    );

    if parsed.has_errors() {
        // Biome's markdown parser is very forgiving and rarely throws a
        // diagnostic. In theory, it can find code blocks even in the face of a
        // markdown parse error, but in our heavy testing it is pretty rare to
        // see an actual parse error from their parser (even Quarto specific
        // constructs that biome doesn't recognize don't cause a parse error),
        // so if we do see one we bail instead of trying to format a potentially
        // very broken document.
        return Err(FormatError::Parse(parsed.into_diagnostics()));
    }

    let root = parsed.syntax();
    let mut block_bodies = Vec::new();

    for fenced_code_block in root
        .descendants()
        .filter_map(biome_markdown_syntax::MdFencedCodeBlock::cast)
    {
        // A missing opening fence should be impossible, biome needs one to even
        // recognize a code block
        let opening = fenced_code_block
            .l_fence()
            .expect("A fenced code block must have an opening fence");

        let Some(closing) = fenced_code_block.r_fence() else {
            // Skip when missing a closing fence. A missing closing fence is
            // technically valid markdown, the block runs to the end of its
            // container (like a list or quote block).
            continue;
        };

        if !is_r(&fenced_code_block.info_string()) {
            // Skip when the code block isn't R
            continue;
        }

        let opening_fence_start = usize::from(opening.text_trimmed_range().start());
        let closing_fence_start = usize::from(closing.text_trimmed_range().start());

        let body_start = line_end(source, opening_fence_start);
        let body_end = line_start(source, closing_fence_start);
        let body_range = body_start..body_end;

        // From beginning of the line up to the opening fence of the code block
        // is considered the prefix we normalize all code block body lines to.
        let prefix = &source[line_start(source, opening_fence_start)..opening_fence_start];

        // If by some chance it was the very first line in the doc AND that doc
        // happens to have a BOM, we skip the BOM to avoid pushing it in front
        // of every code block body line.
        let prefix = prefix.trim_start_matches('\u{feff}');

        let indent = indentation(prefix);

        let Some(lines) = source[body_range.clone()]
            .split_inclusive('\n')
            .map(|line| extract_line(line, fenced_code_block.quote_depth(), indent))
            .collect::<Option<Vec<_>>>()
        else {
            tracing::trace!(
                offset = body_range.start,
                "Skipping code block with uncertain container prefixes"
            );
            continue;
        };

        // Replace anything besides whitespace and quotes (`>`) with a space,
        // i.e.:
        //
        // ````markdown
        // 1. ```r
        //    1+1
        //    ```
        // ````
        //
        // Has a prefix of `1. ` and we should end up with `  ` as the prefix to
        // insert before each code body line after we format it.
        let prefix = prefix
            .chars()
            .map(|ch| {
                if matches!(ch, ' ' | '\t' | '>') {
                    ch
                } else {
                    ' '
                }
            })
            .collect();

        block_bodies.push(BlockBody {
            range: body_range,
            lines,
            prefix,
        });
    }

    Ok(block_bodies)
}

fn indentation(prefix: &str) -> usize {
    let mut column = 0;
    let mut quote_end = 0;

    let prefix = prefix.as_bytes();

    for (index, byte) in prefix.iter().enumerate() {
        column += if *byte == b'\t' { 4 - column % 4 } else { 1 };

        if *byte == b'>' {
            quote_end = column + usize::from(matches!(prefix.get(index + 1), Some(b' ' | b'\t')));
        }
    }

    column.saturating_sub(quote_end)
}

fn extract_line(line: &str, quotes: usize, indent: usize) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut start = 0;
    let mut column = 0;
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
    }
    let mut remaining = indent + usize::from(quotes > 0);
    while remaining > 0 && matches!(bytes.get(start), Some(b' ' | b'\t')) {
        let width = if bytes[start] == b'\t' {
            4 - column % 4
        } else {
            1
        };
        if width > remaining {
            return None;
        }
        start += 1;
        column += width;
        remaining -= width;
    }
    line.get(start..)
}

fn is_r(info_string: &str) -> bool {
    if info_string.eq_ignore_ascii_case("r") {
        // Plain old non-executable R block like
        //
        // ```r
        // 1
        // ```
        return true;
    }

    // Executable block like `{r}`, potentially with extra attributes
    let Some(attributes) = info_string
        .strip_prefix('{')
        .and_then(|info_string| info_string.strip_suffix('}'))
    else {
        return false;
    };

    // Get first attribute, works for `{r setup}` and `{r, eval = FALSE}`
    let attribute = attributes
        .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
        .next()
        .unwrap_or("");

    if attribute.eq_ignore_ascii_case("r") {
        // Executable R block like
        //
        // ```{r}
        // 1
        // ```
        return true;
    }

    false
}

fn line_start(source: &str, offset: usize) -> usize {
    source[..offset].rfind('\n').map_or(0, |index| index + 1)
}

fn line_end(source: &str, offset: usize) -> usize {
    source[offset..]
        .find('\n')
        .map_or(source.len(), |index| offset + index + 1)
}
