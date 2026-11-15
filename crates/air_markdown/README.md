# Air Markdown formatter

`format_source()` formats complete R blocks in Markdown, R Markdown, and Quarto documents
using resolved `RFormatOptions`. It returns `FormattedSource::Changed(String)` or
`FormattedSource::Unchanged`. Unexpected R formatter or printer failures and broken internal
byte ranges return `FormatError`.

The crate owns block recognition, document prefixes, cell options, safe skipping, and document
assembly. It has no knowledge of file paths, configuration discovery, or editor protocols.
Callers resolve the line-ending setting from the original document before calling it, just as
for a standalone R file.

## Extraction

The dependency is **pulldown-cmark 0.13.6**, with default features disabled. Air uses fenced
code events, source offsets, and effective text events. Metadata, footnote, definition-list,
and math extensions help recognize regions that must be preserved. No Markdown renderer,
Tree-sitter runtime, generated C parser, or external document tool is needed.

The parser reads the original input. A leading BOM is excluded from parsing and accounted
for in source offsets. Each candidate must have a real matching closing fence before its
body can be replaced. Backticks and tildes work, including longer closers and a final closer
without a newline. Outer code examples are consumed as complete blocks.

Text-event ranges identify which body prefixes belong to the document. Extracted lines borrow
their original text and retain spaces supplied by partially consumed tabs. Air does not infer
indentation from the R body: spaces inside a multiline string can be meaningful data.
Newly printed lines use the opening container's continuation prefix, with list markers
replaced by spaces. Quotes, ordinary lists, nested combinations, callouts, and fenced divs
are covered by the permanent fixtures.

Extraction tests reuse individual container inputs from `tests/specs/`. They check effective
R text, continuation prefixes, original body ranges, and extraction after restoration.

## Formatting and preservation

Executable `{r}` fences accept traditional labels and comma-style options. They preserve
contiguous leading `#|` option lines verbatim. A successfully formatted block with both options
and code gets exactly one blank line between them. Later `#|` lines use ordinary R comment
rules. Ordinary `r` fences and Pandoc fences whose first class is `.r` are also eligible.
Language matching ignores ASCII case. Headers, labels, attributes, and fence lines retain
their original text apart from the configured document line ending.

Invalid R, missing closing fences, unsupported containers, explicit engine overrides, and
skip-file directives leave that block unchanged. Safe neighboring blocks can still format.
Unrelated document syntax does not reject the whole document. Deliberate skips have trace
reasons; they do not produce user-facing warnings. Statement suppression and resolved R
settings work as in plain R.

Successfully formatted bodies use a consistent document prefix even when the extracted R
already has the requested layout. Leading cell options retain their original prefixes.
The R formatter prints the configured line ending directly. Assembly copies replacements
and converts original gaps, including skipped blocks, into one output buffer. It checks
replacement ordering, bounds, UTF-8 boundaries, and non-overlap. Documents ending without a
newline retain that ending. The formatter trusts the R formatter and prefix restoration;
tests check restored R, string values, surrounding document text, and repeated formatting.

## Accepted limits

| Input | Behavior |
| --- | --- |
| Chunks in footnotes or definition lists | Leave these chunks unchanged |
| Backtick-containing headers rejected by CommonMark | Leave these chunks unchanged |
| Closing fences with trailing tabs | Leave these chunks unchanged at the selected parser version |
| Explicit header or leading cell `engine` options | Conservatively skip, including overrides back to R |
| Option values containing an `engine=` lookalike | Conservatively skip without evaluating R expressions |
| HTML examples and metadata | Preserve their fence-looking content |
| Standalone display math and line-leading TeX environments | Exclude affected chunks from formatting |
| Unclosed raw regions | Preserve the remaining content |

Raw-content exclusions cover standalone `$$`, `\[` / `\]`, and line-leading
`\begin{...}` / `\end{...}` environments, including same-named nesting. Marker-looking
text inside parser-confirmed code, HTML, and metadata does not start an exclusion. This is a
bounded preservation rule; it does not establish full Pandoc, math, TeX, or custom-renderer
compatibility. Global knitr engine state and option expressions are not evaluated.

## Tests

Each input under `tests/specs/` has a neighboring `.md.snap` showing the full input and output.
The 112 inputs cover all 119 named exploration cases and two additional regressions. Six
CRLF cases share their LF input, and three identical case pairs share one fixture each.
Each fixture runs with LF, CRLF, and mixed input endings against both LF and CRLF output
settings, with exact byte comparisons and an unchanged second formatting result.

Unit tests independently check intended normal and raw R string values across 72 container
and ending combinations, 2,000 partial documents, BOMs, final newlines, cell options, settings,
suppression, and checked replacement ranges. The quoted-list CRLF regression is active.

Run `just test -p air_markdown` and use the existing Insta review workflow for snapshot changes.
Adding a fixture registers a separately runnable test on the next build. Shared snapshot
checks live in `air_formatter_test`. CLI, editor, cross-platform release, size, and performance
checks remain part of the broader Quarto support work.
