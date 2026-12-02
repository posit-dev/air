# Air Markdown formatter

`format_source()` formats complete R blocks in Markdown, R Markdown, and Quarto documents
using resolved `RFormatOptions`. It returns `FormattedSource::Changed(String)` or
`FormattedSource::Unchanged`. Markdown parse errors return `FormatError::Parse` with Biome's
diagnostics before any R chunks are formatted. Unexpected R formatter or printer failures
also return `FormatError`.

The crate owns block recognition, document prefixes, cell options, safe skipping, and document
assembly. It has no knowledge of file paths, configuration discovery, or editor protocols.
Callers resolve the line-ending setting from the original document before calling it, just as
for a standalone R file.

## Extraction

Air uses Biome's Markdown parser and syntax crates at revision
`8c43bc0b620e0db4ec841ae20756acedcead9599`, matching the workspace's other Biome crates.
Initial YAML frontmatter is enabled; GFM and MDX are off. No Markdown formatter or external
document tool is needed.

The parser reads the original input, including its BOM. Opening and optional closing fence
tokens establish the body boundaries in the original physical lines. Each candidate needs a
real matching closer before its body can be replaced. Backticks and tildes work, including
longer closers, trailing tabs, and a final closer without a newline. Both complete fence lines
retain their bytes apart from the configured line ending. Outer code examples are complete blocks.

The opening fence's prefix determines the expected body prefix, with list markers replaced
by spaces. This supports fences that start on a list item line, including numbered lists.
Each body line must start with that exact prefix. Blank lines may contain a shortened prefix,
such as `>` instead of `>   `, or no prefix. Extracted lines borrow their original text and
keep their line endings.
Air does not infer indentation from the R body: spaces inside a multiline string can be data.
If any line has a different prefix, Air leaves the whole block unchanged. Prefix matching
requires the same tabs and spaces on each line.
Quotes, ordinary lists, nested combinations, callouts, and fenced divs have fixtures.

Container snapshots under `tests/specs/` show how body prefixes are removed and restored,
including when only the document indentation changes.

## Formatting and preservation

Eligible fences include executable `{r}` fences with traditional labels and comma-style
options and ordinary `r` fences. Pandoc class headers such as `{.r}` are left unchanged.
Eligible blocks preserve contiguous leading `#|` option lines verbatim.
A successfully formatted block with both options
and code gets exactly one blank line between them. Later `#|` lines use ordinary R comment
rules.
Language matching ignores ASCII case. Headers, labels, attributes, and fence lines retain
their original text apart from the configured document line ending.

Invalid R, missing closing fences, and unsupported containers leave that block unchanged.
Skip-file directives preserve the extracted R code while document prefixes and the blank line
after cell options still normalize. Safe neighboring blocks can still format when Biome
recognizes their boundaries.
An HTML `<!-- fmt: skip -->` comment leaves the next block exactly as written when that block
is an R chunk, including its options and document prefixes. Only blank lines and other HTML
comments may sit between them, and the comment must be in the same list item or quote as the
chunk. The comment follows the same `fmt: skip` rules as R comments. Examples live under
`tests/specs/skip/`.
Markdown parse errors reject the whole document, including otherwise valid R chunks.
Syntax that Biome accepts can still have different boundaries in Quarto. Block skips do not
produce user-facing warnings. Statement suppression and resolved R settings work as in plain R.

Air subtracts the document prefix from the configured line width before formatting R code.
Tabs in the prefix advance to the next four-column stop, and the R width has a minimum of one
column.

Successfully formatted bodies restore the expected document prefix even when the extracted R
already has the requested layout. For lines containing only a line ending, including the
blank line after cell options, Air drops trailing spaces and tabs from the prefix. Spaces and
tabs printed by the R formatter are preserved. Option-only blocks also normalize document
prefixes and remove their trailing blank lines.
The R formatter prints the configured line ending directly. Assembly copies replacements
and converts original gaps, including skipped blocks, into one output buffer. It trusts
parser-derived byte ranges and asserts that replacements are ordered and do not overlap.
Broken internal ranges panic. Documents ending without a newline retain that ending.
The formatter trusts the R formatter and prefix restoration;
snapshots show string values and surrounding document text, and every fixture checks repeated
formatting.

## Accepted limits

| Input | Behavior |
| --- | --- |
| Definition lists and footnotes | No general dialect support; working examples remain tested |
| Later YAML and TOML metadata | Stored fence examples may format; unmatched fences may hide later chunks |
| Quoted lists with a tab after `>` | Biome can miss a closing fence; leave that candidate unchanged |
| Repeated list items containing a quote, an inner list, and a fenced block | Biome reports false parse errors; reject the whole document |
| Backtick-containing headers rejected by CommonMark | Leave these chunks unchanged |
| Header or leading cell `engine` options | Preserve as text; format eligible bodies as R without interpreting the option |
| HTML examples and initial YAML frontmatter | Preserve their fence-looking content |
| Inconsistent prefixes, including equivalent tabs and spaces | Leave the whole block unchanged; blank lines may have shortened prefixes |
| Math and raw TeX containing fence examples | No extra protection; examples may format or hide later chunks |
| HTML without separating blank lines | Can hide inner or immediately following R chunks |

Air relies on Biome's parsed boundaries without a second parser or math/TeX exclusion pass.
Passing examples do not establish full Pandoc, Quarto, math, TeX, or custom-renderer
compatibility. Engine settings and option expressions are not evaluated. Wanted outputs for
unsupported cases remain under `tests/failing/` until support is reviewed and verified.

## Tests

Each input under `tests/specs/` has a neighboring `.md.snap` showing the full input and output.
The [fixture map](tests/FIXTURES.md) accounts for the original and conversion investigations.
There are 189 active inputs under `tests/specs/` and 26 inactive inputs under `tests/failing/`.
The [Quarto feature checks](tests/FIXTURES.md#quarto-feature-checks) cover 23 working documents
and three additional examples where HTML or a referenced footnote hides an R chunk.
The runner formats each file exactly as read, then checks that formatting the result again
returns unchanged. It does not normalize the input or create line-ending variants.

The 25 rejected-prefix fixtures live together under
[tests/specs/preservation/unrecognized_prefix/](tests/specs/preservation/unrecognized_prefix/).
Their snapshots preserve the input. Only `safe_neighbor.md` also contains a recognized block
that formats; working prefix cases remain in their formatting groups.

Fixtures can set options in a leading HTML comment marked `options`, using the same
TOML settings as `air.toml`. The comment stays in the input and output snapshots. Examples live
under `tests/specs/settings/`. Options use the same settings resolution as the R formatter tests.
Focused unit tests check mixed endings, the quoted-list CRLF regression, and missing final
newlines. A dedicated Markdown parse-rejection test remains in the feature plan.
The line-ending inputs use explicit `\r\n` strings so Git cannot change their bytes.
The [test migration map](tests/FIXTURES.md#unit-test-migration) records the decision for each
former unit test. The inactive fixtures retain wanted output for known limits; the fixture
map explains how to restore them after an upgrade or support decision.

Run `just test -p air_markdown` and use the existing Insta review workflow for snapshot changes.
Adding a fixture registers a separately runnable test on the next build. Shared snapshot
checks live in `air_formatter_test`. CLI, editor, cross-platform release, size, and performance
checks remain in the [Quarto feature plan](../../plans/2026-11-13-1934-quarto-support.md).
