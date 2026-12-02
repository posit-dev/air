# Skip an R Chunk From Outside With `<!-- fmt: skip -->`

## Overview

Today, the only way to stop Air from formatting one R chunk in a `.qmd`/`.Rmd`/`.md` file is
to put `# fmt: skip file` inside the chunk. That comment then shows up in the rendered slides or
book, which is a problem for people who teach with Quarto and want a chunk to look "wrong" on
purpose.

This plan adds an HTML comment that sits *above* the chunk instead. HTML comments never show
up in rendered output.

````markdown
<!-- fmt: skip -->
```{r}
x<-c(1,2,  3)
```
````

The rule, in one line: **`<!-- fmt: skip -->` leaves the very next block alone.** If that block
is an R chunk, Air doesn't touch it. If it's anything else (prose, a Python chunk, a list), the
comment does nothing.

- **Only blank lines and other HTML comments may sit between** the skip comment and the chunk.

- **The comment must be inside the same list item or quote as the chunk.** A comment above a
  list doesn't reach a chunk inside it. Biome's tree gives us this for free: inside a list item,
  the comment and the chunk are neighbors, while a comment above the list is a neighbor of the
  list itself.

This is the same idea as `# fmt: skip` in R code, which skips the very next piece of code. It
also matches prettier's `<!-- prettier-ignore -->` and Biome's `<!-- biome-ignore format -->`.
Ruff and panache use on/off ranges instead. This plan doesn't add ranges.

## Checklist

### 1. Read the directive out of an HTML comment

- [x] Split the `fmt: <command>` part of `parse_comment_directive()` into a shared helper
- [x] Add `parse_html_comment_directive()` to the `comments` crate
- [x] Unit test it next to `test_format_directive()`

### 2. Skip the chunk in `air_markdown`

- [x] Add `comments` as a dependency of `air_markdown`
- [x] Add `is_skipped_by_html_comment()` in `parse.rs`
- [x] Call it in `block_bodies()`, right after the `is_r()` check

### 3. `air_markdown` snapshot fixtures, under `tests/specs/skip/`

- [x] `basic.md`: `{r}` and `r` chunks skipped, the chunk right after still formats
- [x] `blank_lines.md`: blank lines between the comment and the chunk
- [x] `spacing.md`: `<!--fmt:skip-->`, extra spaces, and a comment split over 3 lines
- [x] `not_directives.md`: `fmt: skip please`, `fmt skip`, comment plus text, inline in prose
- [x] `other_comment_between.md`: another HTML comment between still skips
- [x] `prose_between.md`: a paragraph between means the chunk formats
- [x] `non_r_next.md`: a Python chunk next means the later R chunk formats
- [x] `after_chunk.md`: a comment *below* a chunk, and at the end of the file, does nothing
- [x] `untouched.md`: options, extra blank lines, and messy code all stay byte for byte
- [x] `list.md`: inside a list item, and on the list marker line (`- <!-- fmt: skip -->`)
- [x] `outside_list.md`: a comment above a list doesn't reach the chunk inside it
- [x] `quote.md`: inside a quote, both one-line and split over 3 lines
- [x] `nested_quote.md`: inside `> >`, and a `>` comment doesn't reach a `> >` chunk
- [x] `callout.md`: inside a `:::` div skips, above the `:::` line doesn't
- [x] `four_space_indent.md`: a top-level comment indented 4 spaces is a code example
- [x] Update the fixture counts in `README.md`, and add a `skip/` section to `FIXTURES.md`
- [x] Describe the comment in the README's "Formatting and preservation" section

### 4. CLI integration tests, in `crates/air/tests/integration/format.rs`

- [x] `air format .` leaves a skipped `.qmd` chunk alone and formats its neighbor
- [x] `air format . --check` passes on a `.qmd` whose only messy chunk is skipped (snapshot)

### 5. LSP tests, in `crates/lsp/src/handlers_format.rs`

- [x] Formatting a `.qmd` leaves the skipped chunk alone and formats its neighbor

### 6. Docs

- [x] Add a docs bullet to the language-from-path plan

## Details

### What Biome gives us

I printed Biome's tree for about 20 small documents to check all of this.

- **A comment on its own line is its own block.** Biome calls it an `MdHtmlBlock`, and
  `AnyMdBlock::is_html_comment()` says `true` only when the block holds nothing but comments.
  So `<!-- fmt: skip --> some text` is correctly *not* a comment block.

- **The comment and the chunk are neighbors.** That holds at the top level, inside a list item,
  inside a quote, and inside a `:::` div. Between them, Biome puts small "filler" nodes: one per
  blank line (`MdNewline`), one per list indent (`MdContinuationIndent`), and one per quote
  marker (`MdQuotePrefix`).

- **A comment can end right before the chunk, with no blank line.** CommonMark says an HTML
  comment block stops at `-->`. So the "HTML swallows the next chunk" problem from
  `tests/failing/quarto/` (which happens with `<div>`) doesn't happen with comments.

- **The comment text is hidden.** Biome stores it as "trivia" (text the parser keeps but treats
  as not meaningful), not as the block's own text. `syntax().text_with_trivia()` includes it.

- **Inside a quote, a comment split over lines keeps the `>` markers.** Biome's public
  `normalize_quote_prefixes()` swaps them for spaces, and `html_comment_ranges()` then finds
  each `<!-- ... -->` in the text. Biome's own Markdown formatter uses these same two helpers
  for `biome-ignore`.

- **A top-level comment indented 4 or more spaces is a code example,** not a comment. That's
  the correct Markdown rule, and we get it for free.

### Finding the comment

`is_skipped_by_html_comment(block: &MdFencedCodeBlock) -> bool` walks *backwards* from the
chunk through its earlier neighbors:

- **Filler** (blank line, list indent, quote marker): keep walking.

- **A comment-only block:** read each comment in it. If one is `fmt: skip`, the chunk is
  skipped. If not, keep walking, so other comments between are fine.

- **Anything else**, or no more neighbors: not skipped.

Walking backwards from each R chunk, instead of forwards from each comment, means the check
only runs for R chunks, and it needs no extra list of "skipped ranges".

### Reading the directive

The `comments` crate already decides what `# fmt: skip` looks like for R. Markdown reuses those
rules, so the two can't drift apart:

- `parse_comment_directive()` keeps stripping the `#`s, then hands the rest to a new shared
  helper that reads `fmt: <command>`.

- `parse_html_comment_directive()` strips `<!--` and `-->`, trims, and hands the rest to the
  same helper.

So everything R accepts, Markdown accepts too: `<!--fmt:skip-->`, `<!--  fmt:  skip  -->`, and
a comment whose `fmt: skip` sits on its own line between `<!--` and `-->`. And everything R
rejects, Markdown rejects: `fmt: skip please`, `please fmt: skip`, `fmt : skip`.

In `air_markdown`, the match on the directive lists every kind on its own arm. Only
`FormatDirective::Skip` skips the chunk. `SkipFile` and `Table` mean nothing above a chunk, so
they're treated like any other comment.

### What "skipped" means

A skipped chunk is left exactly as written, the same as a chunk with invalid R today. That's
different from `# fmt: skip file` *inside* a chunk, which still tidies the prefix and the blank
line after `#|` options. The one thing that still changes is line endings, which follow the
document's setting like every other untouched part of the file. A skipped chunk goes down the
same path as an invalid-R chunk, and `mixed_endings_in_options_skipped_blocks_and_strings`
already covers `\r\n` on that path, so no new line-ending test is needed.

### CLI and editor

Both already call `air_markdown::format_source()`, so neither needs code changes. Their tests
only check that the skip reaches users through each path.

## Non-goals and accepted costs

- **No `<!-- fmt: off -->` / `<!-- fmt: on -->` ranges.** Air has no on/off idea anywhere
  else, and ranges raise new questions (a missing `on`, an `off` inside a list with the `on`
  outside it). Several chunks in a row each get their own comment.

- **No `<!-- fmt: skip file -->`.** It's treated like any other comment for now. `exclude` in
  `air.toml` already skips a whole file.

- **The comment only reaches its very next neighbor.** A comment above a list or a `:::` line
  doesn't reach a chunk inside it. Put the comment inside, right above the chunk.

- **No warning for a skip comment that does nothing,** such as one above a paragraph. Air
  doesn't warn about an unused `# fmt: skip` in R either.

- **A `fmt: skip` inline in a sentence does nothing.** It has to be the whole line.

---

## Plan Maintenance (for the executing agent)

- Check off items (`- [ ]` -> `- [x]`) in the same turn you finish the work. Don't save it
  for later.
- Add new items when you find more work.
- Use small edits for check-offs; the file is wrapped so each one touches one short line.
- Before the final commit, run the simplify check (`~/.agents/skills/code-simplify/SKILL.md`)
  in diff mode against the branch base. Make the cuts that don't change behavior and list them
  in your hand-off. Ask the user about the cuts that need a decision.
- Do not commit this file.
