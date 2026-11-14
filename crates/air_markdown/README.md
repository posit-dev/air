# Air Markdown formatter

`format_source()` formats complete R blocks in a Quarto document using resolved
`RFormatOptions`. It returns `FormattedSource::Changed(String)` or
`FormattedSource::Unchanged`. Parser setup, unexpected R formatter or printer failures, and
broken internal byte ranges return `FormatError`.

The crate owns block recognition, document prefixes, cell options, safe skipping, and document
assembly. It has no knowledge of file paths, configuration discovery, or editor protocols.
Callers resolve the line-ending setting from the original document before calling it, just as
for a standalone R file.

## Parser contract

The dependency is Quarto's `tree-sitter-qmd`, pinned to
[`409c79e7cdf8226c255b59304283f7176416696e`](https://github.com/quarto-dev/q2/tree/409c79e7cdf8226c255b59304283f7176416696e/crates/tree-sitter-qmd).
Its inherited workspace uses Rust edition 2024 and the MIT license. Air builds it with Rust
1.95. The grammar uses Tree-sitter 0.26 and `tree-sitter-language` 0.1. Its build script uses
`cc` 1.2.55 or newer to compile the supplied `parser.c` and `scanner.c` as C11, with UTF-8
source enabled for MSVC. No grammar generator, Node.js, Pandoc, or `pampa` is needed at build
time or runtime. Cargo resolves the inherited settings without building other Quarto crates.
The dependency's package includes the generated parser, scanner, C headers, Rust bindings,
queries, and shared JSON resources used by those bindings.

The permanent `containers.qmd` fixture and parser-contract snapshot record exact body byte
ranges, languages, continuation prefixes, and extracted R. They cover indented executable
chunks, nested lists, block quotes, combinations, callouts, fenced divs, tabs, shorter
blank-line prefixes, and longer closing fences. Tests also
restore extracted R without formatting it, then verify that the parser extracts the same R.

The scanner's `block_continuation` ranges identify document prefixes. A continuation can span
blank lines, so extraction keeps its line endings while removing its spaces and quote
markers. Indentation in the opening delimiter is handled separately: remove up to that many
columns from each body line, using Markdown's four-column tab stops. A partially consumed tab
leaves spaces in the extracted R. These rules match Quarto's own code-body extraction.
Extracted lines borrow their text from the document and record any spaces left by a split
tab separately. Joining those lines builds one pre-sized R string, without temporary strings
for individual lines.

## Formatting and preservation

Executable `{r}` fences preserve contiguous leading `#|` option lines verbatim. A successfully
formatted block with both options and code gets exactly one blank line between them. Later
`#|` lines use ordinary R comment rules. Ordinary `r` fences and Pandoc fences whose first
class is `.r` are also eligible. Language matching ignores ASCII case and preserves headers.

The normal R parser and formatter handle each extracted program. Invalid R, missing closing
fences, unsafe prefixes, and skip-file directives leave that block unchanged. Other safe
blocks can still change. Statement suppression and resolved R settings work as in plain R.

Successfully formatted R bodies use a consistent document prefix even when the R formatter
leaves the extracted code unchanged. The final document comparison detects indentation-only
changes and returns `Unchanged` when the rebuilt document is identical to the input. Leading
cell options and fence lines retain their original prefixes.

The formatter parses the original input without making a normalized document copy. Every
body range belongs to that exact input. It returns the entire original input when parsing
reports any error or missing node, preventing line-ending changes too. The R formatter prints
the configured line ending directly, and replacement construction converts preserved cell
option endings and uses the same ending for the separator. Assembly copies finished
replacements directly and converts original document gaps, including skipped blocks, while
building one output buffer. It checks replacement ordering, bounds, UTF-8 boundaries, and
non-overlap.
The formatter trusts the R formatter and prefix restoration without reparsing the output.
Tests cover restored R, string contents, surrounding document text, and repeated formatting.

## Observed parser limits

| Input | Behavior at the pinned revision |
| --- | --- |
| Backtick fences in lists, quotes, divs, and callouts | Supported, including indentation and tabs |
| Headers such as `{r #cell echo=false}` | Supported; headers stay unchanged |
| Tilde fences | Parser errors; preserve the entire document |
| Old knitr headers such as `{r, echo=FALSE}` | Parser errors; preserve the entire document |
| Bare labels such as `{r label}` | Parser errors; use parser-supported labels such as `{r #label}` |
| Attributes with an ID after a class, such as `{.r #id}` | Parser errors; `{#id .r}` is supported |
| Fences in indented footnote continuations | Parser errors; preserve the entire document |
| Closing backticks at end of input without a newline | Parsed as body text; skip the unclosed block |
| An absent closing fence | May be accepted by the grammar; skip the unclosed block |
| CRLF blank lines with only `>` inside quoted lists | May split a code block incorrectly without a parse error; affected blocks can be skipped |

The quoted-list CRLF regression test is disabled until the parser is fixed in q2. Converting
such a document to LF can expose previously skipped R on the next formatting call.
Other limits are recorded in active regression tests. No second fence parser or patched copy
of the grammar is used. Documents ending in prose without a newline retain that ending when
blocks elsewhere are formatted.

The native parser is tested locally on ARM macOS in development and release builds. Other
release targets remain part of the later release checks in the Quarto support plan.
