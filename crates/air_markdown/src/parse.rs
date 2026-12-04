use std::ops::Range;

use biome_rowan::AstNode;
use biome_rowan::Direction;
use comments::Directive;
use comments::FormatDirective;

use crate::FormatSourceError;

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

pub(crate) fn block_bodies(source: &str) -> Result<Vec<BlockBody<'_>>, FormatSourceError> {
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
        return Err(FormatSourceError::Parse(parsed.into_diagnostics()));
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

        if is_skipped_by_html_comment(&fenced_code_block) {
            // Skip if we see `<!--- fmt: skip --->` right before this block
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

        // Replace anything besides whitespace and quotes (`>`) with a space,
        // i.e.:
        //
        // ````markdown
        // 1. ```r
        //    1+1
        //    ```
        // ````
        //
        // has a prefix of `1. ` and instead we use `  ` as the prefix.
        let prefix: String = prefix
            .chars()
            .map(|ch| {
                if matches!(ch, ' ' | '\t' | '>') {
                    ch
                } else {
                    ' '
                }
            })
            .collect();

        // Our simple rule is that each line MUST have this `prefix` (or be a
        // complete substring of it), otherwise we refuse to format this code
        // block
        let Some(lines) = source[body_range.clone()]
            .split_inclusive('\n')
            .map(|line| strip_line_prefix(line, &prefix))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };

        block_bodies.push(BlockBody {
            range: body_range,
            lines,
            prefix,
        });
    }

    Ok(block_bodies)
}

fn strip_line_prefix<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    // If we have an exact match of the expected `prefix`, we are done!
    // Like `> 1 + 1\n` with a prefix of `> ` returning `1 + 1\n`.
    if let Some(line) = line.strip_prefix(prefix) {
        return Some(line);
    }

    // As a special but important case, blank lines may have a shortened prefix,
    // because trailing whitespace was trimmed, i.e.:
    //
    // With quotes:
    //
    // ````markdown
    // > A quote
    // >
    // > ```r
    // > 1 + 1
    // >       # Trailing whitespace trimming results in ">" not "> " on this line
    // > 2 + 2
    // > ```
    // ````
    //
    // With lists:
    //
    // ````markdown
    // - A list
    //
    //   ```r
    //   1 + 1
    //         # Trailing whitespace trimming results in "" not "   " on this line
    //   2 + 2
    //   ```
    // ````
    //
    // Our rule is that if the whole line is contained within the expected
    // `prefix`, then we treat that line as if it was exactly the `prefix`
    // followed by the line's newline characters. "Stripping" the prefix results
    // in just the newline characters being returned as the line.
    //
    // It's important that the whole line be contained within the `prefix`. There
    // are some finicky cases you can make up with multiline strings and tabs:
    //
    // ````markdown
    // - A list
    //
    //   ```r
    //   x <- "first
    // \t
    //   last"
    //   ```
    // ````
    //
    // Here the expected `prefix` is "  ", but the line in question is "\t",
    // which isn't a substring of the `prefix`. We leave this whole block
    // unchanged until the user fixes it. We aren't sure what they are trying to
    // achieve and don't want to change their string's value (though it isn't
    // clear how rmarkdown or quarto would handle this in the first place).
    let prefix_substring = line.trim_end_matches(['\r', '\n']);
    if prefix.starts_with(prefix_substring) {
        // Mock the idea of `line.strip_prefix(prefix)`, stripping as much
        // `prefix` as the `line` actually had
        return Some(&line[prefix_substring.len()..]);
    }

    // Otherwise we don't recognize this line as having the `prefix`,
    // so we fail to format the whole code block
    None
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

/// Determine if `block` is preceded by an HTML skip comment of the form:
///
/// ````md
/// <!-- fmt: skip -->
///
/// ```{r}
/// 1+1
/// ```
/// ````
///
/// Note that any meaningful content between the skip comment and the code block
/// renders the skip comment ineffective, i.e. this one doesn't apply:
///
/// ````md
/// <!-- fmt: skip -->
///
/// Some prose in between!
///
/// ```{r}
/// 1+1
/// ```
/// ````
///
/// Extra comments between are allowed:
///
/// ````md
/// <!-- fmt: skip -->
/// <!-- NOTE: Something important in between! -->
///
/// ```{r}
/// 1+1
/// ```
/// ````
///
/// This correctly skips continuation indent and quote prefix nodes, so these
/// work as you'd expect:
///
/// ````md
/// - A list
///
///   <!-- fmt: skip -->
///
///   ```{r}
///   1+1
///   ```
///
/// > A quote
/// >
/// > <!-- fmt: skip -->
/// >
/// > ```{r}
/// > 1+1
/// > ```
/// ````
fn is_skipped_by_html_comment(block: &biome_markdown_syntax::MdFencedCodeBlock) -> bool {
    // Reverse iterator of siblings of the code `block`, skipping self
    let siblings = block.syntax().siblings(Direction::Prev).skip(1);

    for sibling in siblings {
        let Some(sibling) = biome_markdown_syntax::AnyMdBlock::cast(sibling) else {
            break;
        };

        if sibling.is_newline() {
            // Newlines between are allowed
            continue;
        }
        if sibling.is_continuation_indent() {
            // Continuation indents between are allowed (for list items)
            continue;
        }
        if sibling.as_md_quote_prefix().is_some() {
            // Quote prefixes between are allowed (for quote blocks)
            continue;
        }

        if sibling.is_html_comment() {
            if has_html_skip_directive(&sibling) {
                // Ah! We've found a skip comment!
                return true;
            }

            // Comments between are allowed
            continue;
        }

        // Otherwise we've found a meaningful `sibling` node
        // that stands between our `block` and any skip comment
        // that might be before it. Immediately bail!
        break;
    }

    false
}

/// Determine if our HTML comment has a skip directive within it
///
/// This function seems a little convoluted, but matches biome's internal
/// patterns for counting `>` depth and calling these specialized helpers, so we
/// are at least doing the "standard" thing.
fn has_html_skip_directive(block: &biome_markdown_syntax::AnyMdBlock) -> bool {
    // Count the number of `>` that prefix our comment
    let quote_depth = block
        .syntax()
        .ancestors()
        .filter(|node| biome_markdown_syntax::MdQuote::can_cast(node.kind()))
        .count();

    // `into_text()` tries to avoid a string allocation if possible
    let text = block.syntax().text_with_trivia().into_text();

    // Specialized biome helper to replace `>` with ` ` so that `html_comment_ranges()`
    // can return contiguous ranges
    let text =
        biome_markdown_syntax::html_comment_ext::normalize_quote_prefixes(&text, quote_depth);

    // Ok narrow in on the exact comment content, dropping all leading or
    // trailing whitespace. Would only return >1 range with 2 comments on the
    // same line like `<!--- a --> <!-- fmt: skip -->`, which is technically
    // allowed.
    let Some(ranges) = biome_markdown_syntax::html_comment_ext::html_comment_ranges(&text) else {
        return false;
    };

    ranges.into_iter().any(|range| {
        let Some(directive) = comments::parse_html_comment_directive(&text[range]) else {
            return false;
        };
        match directive {
            Directive::Format(FormatDirective::Skip) => true,
            Directive::Format(FormatDirective::SkipFile) => false,
            Directive::Format(FormatDirective::Table) => false,
        }
    })
}

fn line_start(source: &str, offset: usize) -> usize {
    source[..offset].rfind('\n').map_or(0, |index| index + 1)
}

fn line_end(source: &str, offset: usize) -> usize {
    source[offset..]
        .find('\n')
        .map_or(source.len(), |index| offset + index + 1)
}
