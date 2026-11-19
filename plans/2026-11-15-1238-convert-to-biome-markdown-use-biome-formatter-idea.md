# Implementation review: Biome Markdown conversion and Quarto support

> This reviews the **code implementing** `2026-11-15-1238-convert-to-biome-markdown.md`,
> the remaining work in `2026-11-13-1934-quarto-support.md`, and the proposed tiny host formatter.

## Summary

Reviewed `feature/q2` at `1bbda75eca8d3c6daa50890285455def0c807d4f`, against its merge base
with the locally available `origin/main`: `79602040aa1fc609f864a0a04c82aa16640e7fd2`.
The working tree was clean before this review. This checkout is now on `feature/q2`.
No conclusions about the separate `feature/markdown` branch are carried into this review.

This branch implements a shared Markdown formatter using Biome's parser. It already normalizes
newlines throughout the document, including skipped content. It also already pins a Biome
revision with the embedded-formatting API. Neither newline normalization nor dependency
availability is an objection to the proposed tiny host on this branch.

No new correctness defect was found by inspection beyond the explicitly accepted parser limits.
There is one small, clear simplification. A tiny Biome host is feasible, but it replaces the
output assembly rather than the substantial extraction and prefix-handling work. There is
no demonstrated overall size reduction that makes switching clearly better than the current code.

## Proportionality

**Behavior:** format supported R chunks, preserve surrounding Markdown apart from selected
newlines and the leading-options separator, and quietly skip invalid or unsupported blocks.

**Size:** production +503/−35 across four files; tests +5,116/−18 across 265 files;
docs/evidence +6,632 across 17 files; other: manifests, lockfile, and fixture build script,
+185/−8 across four files. No files excluded. The documentation bucket includes historical
plans, review reports, and experimental evidence; the test bucket includes the crate-name
snapshot and active/inactive Markdown fixtures.

**Verdict:** proportionate, with roughly 5–10 production lines and a few test unwraps removable
by eliminating skipped block records. Replacing assembly with embedded placeholders is a
reasonable alternative, but has no established net line saving.

| Contributor | Size | Need | Verdict |
| --- | --- | --- | --- |
| `air_markdown/src/parse.rs` | +312 | Recognize R, establish boundaries, remove document prefixes, protect raw regions | Keep; shrink the optional-lines state below |
| `air_markdown/src/lib.rs` | +157 | Handle options, R formatting, prefixes, endings, checked assembly | Keep; remove the skipped-block branch with the extraction change |
| R comment helper and root rule | +34/−35 | Reuse the existing file-suppression rule | Keep; one shared rule instead of two interpretations |
| Manifests, lockfile, `air_markdown/build.rs` | +185/−8 | Supply the parser and existing fixture registration | Keep; no parser selector or second test runner |
| Snapshot builder, unit/spec tests, fixture pairs, crate-name snapshot | +5,116/−18 | Check bytes, strings, settings, reconstruction, and accepted limits | Keep; no additional test mechanism proposed |
| Plans, READMEs, issue draft, fixture maps, historical evidence/reviews | +6,632 | Record decisions and unfinished integration | Keep as review context; historical documents are not current requirements |

## Plan conformance

- **done** — Biome parser and syntax crates use the workspace's existing `8c43bc0` pin.

- **done** — Private extraction uses typed fenced blocks and original physical source lines.

- **done** — Shared formatting covers options, document prefixes, quiet skipping, whole-document
  ending normalization, and changed/unchanged results.

- **done** — Engine options are ignored as the conversion plan's later decision requires.

- **done** — The test runner keeps `tests/failing/` inactive and checks ending variants and
  repeat formatting for active fixtures. Unit tests independently check R strings and prefixes.

- **done** — The conversion plan documents the accepted metadata, definition-list, and
  quoted-list/tab gaps. These are not new findings or demands to add another parser.

- **missing, explicitly unfinished** — Configuration, extension classification, discovery,
  CLI routing, editor routing, editor ending-only edits, and release measurements remain in
  the broader Quarto plan. Their absence does not contradict the completed parser conversion.

The broader plan explicitly supersedes the earlier Tree-sitter and pulldown choices.
The retained parse-error plan is historical and unimplemented. The root
`quarto-biome-formatter-rationale.md` describes an older, broader direction; the active plan
expressly excludes its general Markdown adapter and other-language formatting.

## Findings

> To the agent acting on this review: sort out these findings before changing code. Follow "Responding to a Review" in `~/.agents/skills/plan-create/SKILL.md` (it applies to code reviews too).

- **important (simplification)** — `crates/air_markdown/src/parse.rs:20` and
  `crates/air_markdown/src/lib.rs:55`: extraction returns records for blocks it has already
  decided to skip, and formatting immediately discards them. Missing closers and raw content
  push a `Block` with `lines: None` at `parse.rs:107` and `parse.rs:115`; failed prefix
  extraction retains the same state at `parse.rs:123`. Keep the trace messages, skip these
  candidates inside extraction, and construct a block only when its lines are available.
  Then make `lines` required and remove the formatter's initial optional-lines check.
  This preserves public output and avoids storing a state the sole production caller cannot use.
  All other calls to the private extractor are tests of valid extracted blocks. Estimated
  saving is roughly 5–10 production lines and a few test unwraps. The earlier plan's optional
  lines representation should change with this cleanup.

No new correctness findings in the extraction, R formatting, or shared suppression changes
from this reading. No additional mechanism is recommended for already accepted dialect limits.

## The tiny Biome formatter proposal

### It fits this branch's newline policy

The broader plan's opening says it applies the configured ending to the whole document.
Its line-ending section also explicitly selects one ending for the document and forbids
per-chunk detection. The conversion plan retains this behavior as an accepted cost.

The implementation agrees: `crates/air_markdown/src/lib.rs:133` and `:138` normalize original
gaps and the final tail. Tests `document_endings_and_final_newline` and
`mixed_endings_in_options_skipped_blocks_and_strings` exercise this policy.
Ordinary Biome LF/CRLF normalization is compatible with it.

### The required API is already available

The workspace pins Biome to `8c43bc0b620e0db4ec841ae20756acedcead9599` (`Cargo.toml:29`).
I checked that exact cached source, in addition to the sibling Biome checkout.
Pinned Biome supplies:

- `SimpleFormatContext<RowanSource>`: `crates/biome_formatter/src/lib.rs:1092` and `:1104`.

- `FormatEmbedded`: `crates/biome_formatter/src/builders.rs:887`.

- `Formatted::format_embedded()`: `crates/biome_formatter/src/lib.rs:1208`.

- `Formatted::into_document()`: `crates/biome_formatter/src/lib.rs:1229`.

These Biome paths are relative to
`/Users/davis/.cargo/git/checkouts/biome-2319164891def0dd/8c43bc0`.

A tiny host could use one small `Format` implementation and a simple Rowan context. It would
emit original source spans between eligible R bodies and embedded placeholders for those
bodies. The callback would supply the formatted R output; a skipped block would retain its
original body. It does not need Biome's Markdown formatter, a generated set of Markdown
rules, a new syntax factory, or a comment model just to use this API.

### What that would replace

The host would replace roughly `crates/air_markdown/src/lib.rs:120–154`: 35 lines of assembly
and line-ending copying, plus the replacement type/vector bookkeeping. In exchange it needs
source-span emission, placeholder creation, context options, callback handling, and printing.
Source ranges still need to be ordered and valid; changing their representation does not
remove that responsibility.

Most of the existing work stays:

- Exact R header recognition, real closers, raw-region protection, and accepted parser limits.

- Removal of list/quote prefixes without changing R strings, including partial tabs.

- Leading `#|` handling and the one-blank-line separator.

- R parsing, independent quiet skips, file/statement suppression, and real failure handling.

- Restoration of document prefixes on every generated R line.

This is therefore a choice of output composition, not a replacement for the 312-line extractor.

### Two details to retain in the design

**Preserve complete source spans around bodies.** Biome's Markdown verbatim helper chooses
trimmed text for most nonroot nodes, and handles comments separately
(`crates/biome_markdown_formatter/src/verbatim.rs:43–63`). Calling it independently on every
child is not automatically a complete whitespace-preserving traversal. The helper's module
is also private. An Air-owned host can instead emit complete original gaps between body
ranges. It must descend far enough to reach supported nested chunks before treating a whole
container as opaque.

**Keep the existing R width and prefix rules.** The broader plan applies the configured width
to R itself, excluding document prefixes. Directly nesting an unprinted R formatting document
under host indentation or quote prefixes can change its line-breaking budget, and indentation
alone does not restore quote markers on every line of a multiline R string. Preserve per-R
printing and prefix restoration unless the replacement demonstrably meets the same rules.
Biome's own Markdown service follows the print-first approach at
`crates/biome_service/src/file_handlers/md/format_embedded_nodes.rs:270–288`.

Final-newline handling is straightforward: emit the original ending and leave automatic
trailing-newline stripping disabled. Biome's `trailing_newline=false` strips all terminal
newlines (`crates/biome_formatter/src/lib.rs:1247`); setting it true does not itself append one.
Keep the existing no-final-newline tests. Also retain the trailing lone-CR test: Biome's default
`LINE_TERMINATORS` normalization is broader than Air's existing LF/CRLF conversion. That is a
small behavior detail to preserve or explicitly decide, not a reason to reject the host.

### Recommendation

The tiny host is a valid design option. The earlier newline-based objection does not apply
to `feature/q2`, and no Biome upgrade is needed. If adopting it, keep it limited to output
composition with the existing extraction and chunk-formatting helpers.

I would keep the current assembly unless using Biome's composition API removes enough custom
code to make the result clearer. The current assembly is already small, and the API does not
eliminate the difficult rules. There is no need to introduce a full Markdown formatter crate
or a rule for every Markdown node to make the idea work.

## Coverage and limits

Read the active conversion and broader feature plans, the retained diagnostic and extraction
plans for their superseded scope, the crate README and fixture map, all production source
changes, shared snapshot/suppression changes, unit/spec runners, and the input-to-output
changes recorded by all active and inactive fixture snapshots. Historical JSON evidence and
generated lockfile/snapshot entries were treated as recorded data rather than rerun evidence.
The local upstream issue draft was read, not filed or independently reproduced.

No builds, tests, linters, type checks, or runtime formatter probes were run for this review.
The plans record an earlier passing suite; this review does not claim a fresh test result.
No implementation or existing plan was changed.
