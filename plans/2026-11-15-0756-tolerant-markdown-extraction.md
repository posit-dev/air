# Find R Chunks Without Rejecting the Whole Document

The [Biome conversion](2026-11-15-1238-convert-to-biome-markdown.md) supersedes the
pulldown-specific decisions here. This document retains historical implementation evidence.

## Overview

Replace q2-based chunk extraction with **pulldown-cmark**. Let Air format ordinary R Markdown
and Quarto chunks, including traditional labels and comma-style options, without requiring
every part of the document to pass q2 parsing. Keep quotes and ordinary lists supported.

Keep the public formatter API, R formatting, option preservation, and document assembly.
Put the replacement extraction rules in `parse.rs`. A small `lib.rs` cleanup may remove
obsolete parser errors and the old whole-document rejection path; it must not change how
eligible R bodies are formatted or assembled.

The investigation is complete. The [working POC and findings](2026-11-15-0756-markdown-extraction-poc/README.md)
record the experiments, exact inputs and outputs, known limits, and commands. Davis selected
pulldown-cmark and accepted the skipped cases listed below. Production implementation is complete.

## Checklist

### Investigation and decisions

- [x] Read the branch plans, extraction code, and formatter tests

- [x] Run the current formatter tests as a baseline

- [x] Build an isolated POC using the unchanged formatter body

- [x] Compare a small line scanner with a permissive Markdown parser

- [x] Exercise existing tests and 119 named document cases

- [x] Check 54 string-preservation combinations and 2,000 partial documents

- [x] Record working cases, failures, limits, and reproducible commands

- [x] Ask Davis about parser choice, skipped cases, and error reporting

- [x] Select pulldown-cmark and retain quotes and ordinary lists

- [x] Record the accepted skips and retain the existing error-plan document

- [x] Run the simplify check and remove unnecessary wrappers and production options

- [x] Finish POC formatting, test, and lint checks after the final cleanup

### Replace extraction

- [x] Add pulldown-cmark with only the features needed for parsing

- [x] Replace Tree-sitter traversal with source ranges and fenced-block text events

- [x] Keep original body ranges and simplify private extraction records where useful

- [x] Recognize R headers while preserving their complete original text

- [x] Handle containers, CRLF, BOM input, and partially consumed tabs

- [x] Require a real matching closer before allowing a body replacement

- [x] Leave accepted unsupported chunks and raw-content examples untouched

- [x] Add trace reasons for deliberate skips without adding user-facing warnings

- [x] Remove unused Tree-sitter dependencies and parser error variants

### Promote evidence into permanent tests

- [x] Preserve the named POC cases as small Markdown input files, one case per file

- [x] Register one test per fixture using the existing test-generation helpers

- [x] Generate neighboring input/output snapshots using the shared snapshot builder

- [x] Make snapshot fences safe for embedded Markdown and display missing final newlines safely

- [x] Keep adding a fixture sufficient to discover a new test on the next build

- [x] Keep distinct extraction checks while removing duplicated document-output snapshots

- [x] Replace whole-document q2 rejection expectations with safe-neighbor formatting tests

- [x] Test traditional labels, comma options, language lookalikes, and attribute order

- [x] Test outer examples, incomplete fences, and a final closer without a newline

- [x] Test metadata, raw content, engine overrides, and each accepted skip

- [x] Enable the quoted-list CRLF regression and retain string-preservation coverage

- [x] Preserve exact surrounding text, intended R strings, and repeated-formatting checks

### Finish the replacement

- [x] Update the crate README and the parser sections of the original Quarto support plan

- [x] Run focused Markdown and affected standalone R formatter tests with `just test`

- [x] Run workspace formatting and appropriate dependency and Rust checks

- [x] Run the simplify check on the implementation before handing it back

## Decisions agreed with Davis

| Question | Decision |
| --- | --- |
| Extraction | Use pulldown-cmark rather than the small line scanner or q2 |
| Public API | Preserve `format_source()`, options, and changed/unchanged results |
| Formatter body | Simplify private extraction records and calls when useful |
| Quotes and lists | Retain support; the POC establishes that it is practical |
| Rare unsupported chunks | Leave the accepted cases below unchanged |
| Reporting | Quiet skips, with reasons in trace logs |
| Existing parsing-error plan | Keep the document around; do not implement its q2-specific path |
| Permanent cases | Small Markdown input files, one case per test, with companion input/output snapshots |
| Snapshot tools | Reuse the existing test macros, snapshot builder, and Insta review workflow |
| Scope of this turn | Implement the selected parser and the full permanent fixture suite |

No branch, commit, rebase, or pull request is part of this work.

## Evidence behind the choice

The original formatter passes 28 active tests with one known q2 regression disabled. The
permissive adapter passes 25 of those active tests without changing expectations. Its three
initial failures are intended changes: documents no longer fail because of unrelated q2
errors, and a real closing fence at end of input can format without a final newline.
The small scanner passes only 18 of the same 28 active tests.

The final permissive POC passes 33 tests with no skips, including the old CRLF regression.
Its 119-case comparison matches the broader formatting goal in 116 cases, versus 90 for
the scanner and 71 for q2. The remaining three permissive-parser differences are accepted
skips, explicitly asserted as unchanged. Every named output is stable after one formatting
call. These selected examples establish behavior, not real-world usage frequencies.

The POC's `lib.rs` is byte-for-byte identical to production. Its string checks independently
compare the R string tokens with the intended original R program. Its generated partial
documents check that incomplete combinations do not panic or change again on a second call.

See the [full case matrix](2026-11-15-0756-markdown-extraction-poc/RESULTS.md) and
[detailed findings](2026-11-15-0756-markdown-extraction-poc/README.md) before changing the
production parser. The POC is evidence for the replacement, not a new formatter framework
to copy wholesale into production.

## Implementation details

### Keep ownership in the same place

`parse.rs` continues to own block recognition, languages, source boundaries, document
prefixes, safe extraction, and deliberate skips. `lib.rs` continues to own leading cell
options, R parsing and formatting, replacement construction, and document assembly.
Callers must not learn new rules for Markdown containers or chunk headers.

Use one extraction implementation in production. Do not keep q2 as a fallback, expose parser
selection, or carry the POC's scanner feature and comparison tools into the formatter.

Preserve the public `format_source()` signature, `FormattedSource`, and the existing R
options. Simplify private block and line records when that makes extraction clearer. The
implementation retains `Block.body`, `Block.language`, `Block.lines`, `Block.prefix`, and borrowed
`Line` fields because the formatter and extraction snapshots use them directly. `lines: None`
remains the private way to prevent an unsafe or unsupported block from formatting.

A temporary fence record holds the parser range, info string, container eligibility, and text
pieces until the closing event. It constructs a block directly, without an intermediate vector
of range records or a second extraction call. Each text piece holds its original range and
any spaces supplied for a partially consumed tab. These records hide actual extraction
complexity. Avoid a document wrapper that merely contains a vector of those records.

The historical POC retained the old two-call parsing shape to prove `lib.rs` could remain identical.
Production may simplify that private call site and remove its always-successful optional
parse result. Do not keep an artificial document-rejection branch just to avoid a few
straightforward lines changing. That cleanup must not alter the public API or formatting
functions below the extraction call.

### Use source ranges from the exact input

The POC pins pulldown-cmark **0.13.6** with default features disabled. Recheck the selected
release and compatible dependency settings when implementing. The API provides fenced-block
events, original offsets, effective code text, and container events. Enable only document
extensions that help find or exclude these regions; do not use a renderer.

Parse the original input. For a leading BOM, parse the borrowed slice after it and add the
BOM's byte length to event ranges. Do not normalize line endings before finding ranges.
Metadata recognition must preserve BOM-prefixed values and later metadata blocks too.

Use code text event ranges to remove only document prefixes. Account for empty source ranges
that supply leftover spaces after a partially consumed tab. Keep original source lines for
verbatim cell options and exact source slicing. Do not remove the body's shared indentation
as a shortcut; it may be meaningful data inside an R string.

Build continuation prefixes from the opening container and verified parser context. Restore
quote markers and list continuation spaces on newly printed lines. Retain the existing
line-ending and assembly rules. Tests must independently verify the R that gets restored.

### Recognize R without interpreting ordinary options

Traditional labeled chunks are valid CommonMark fenced blocks: their entire header is an
info string whose meaning CommonMark leaves open. Pulldown returns that string; Air assigns
R chunk meaning to it. Curly braces, labels, commas, and ordinary option values do not require
a CommonMark grammar extension. q2's additional attribute interpretation is what currently
rejects these forms. See the
[CommonMark fence rules](https://spec.commonmark.org/0.31.2/#fenced-code-blocks).

Accept ordinary R fences, executable `{r}` fences, traditional labels, comma options, and
supported Pandoc `.r` classes. Match R without regard to ASCII case. Keep opening and closing
lines byte-for-byte unchanged apart from the existing whole-document ending setting.

Recognize the complete language token, so `racket`, `r.foo`, and unrelated executable
languages with a later `.r` do not select R. For Pandoc attributes, respect the first class
and ignore class-looking text inside quoted attribute values. Raw-format attributes remain
ineligible. Do not evaluate option expressions or rebuild labels and headers.

Conservatively skip explicit engine overrides in executable headers or leading `#|` options.
The POC also skips a caption containing `engine=python`, and an override explicitly back to
R. Retain this small conservative rule rather than adding an R option evaluator. Runtime
engine changes through global settings, option templates, or other R code are not resolved.

### Require boundaries that the parser actually established

Visit parser-confirmed fenced blocks and consume other code blocks as opaque content.
Never search inside an example for more executable chunks. Verify an actual closer with
the same marker and sufficient length. A parser's end-of-block event alone is insufficient,
because an unclosed fence can also produce that event.

A valid closer at end of input is supported, and the document's absent final newline stays
absent. Empty, option-only, invalid-R, and suppressed blocks retain their current behavior.
There is no whole-document rejection merely because q2 would report an error or missing node.

Keep the original replacement-range checks and fail real internal errors. Do not add output
reparsing, automatic fence repair, or a second parser to rescue unsupported fence headers.

### Preserve raw regions rather than widening Markdown support

Parser events protect metadata, HTML, and ordinary code examples. The POC additionally found
that fence-looking text inside display math and raw TeX needs exclusion. Keep a bounded
source-line exclusion rule for the tested standalone math delimiters and line-leading TeX
environments. It must ignore marker-looking text inside actual code, HTML, and metadata.

Track matching raw-region closers and same-named nested TeX environments. If the region is
unclosed, conservatively leave its remainder alone. Skip only affected code candidates when
boundaries are available; ordinary math elsewhere must not prevent unrelated R formatting.
This is an exclusion rule for safe formatting, not a full math or TeX implementation.

Skip chunks beneath footnote or definition-list containers. Do not add recovery for their
indentation or silently treat them as top-level chunks. Keep quotes, lists, divs, and
callouts working in the established fixtures.

### Keep failure behavior honest

Unsupported or uncertain blocks are left unchanged and get trace reasons. Safe neighboring
chunks can still format. No warnings, Problems entries, or formatter errors are added merely
because a document uses a supported renderer's syntax that Air does not handle.

Actual R formatter, printer, or range failures remain errors. Invalid embedded R keeps its
existing quiet skip behavior. Check mode continues to answer whether formatting changes
safe content, rather than claiming the whole document is valid.

Keep `plans/2026-11-14-1530-markdown-parse-errors.md` unchanged for reference, as Davis asked.
Its q2-specific diagnostics and editor publication work are not requirements of this plan.
The broader feature's CLI, discovery, settings, and editor work stays in the original
Quarto support plan and should use the replacement formatter when that work resumes.

### Keep the cases as readable fixture files

Preserve the named POC examples in `crates/air_markdown/tests/specs/`, grouped by behavior.
Use one small `.md` input per case and a neighboring `.md.snap` containing the complete
input and formatted output, following the R formatter's existing Insta naming convention.
The Markdown file is the actual document passed to `format_source()`, with no test-only
wrapper language or case separators.

For example:

```text
tests/specs/
  headers/
    rmarkdown_label_options.md
    rmarkdown_label_options.md.snap
  containers/
    quoted_list.md
    quoted_list.md.snap
  preservation/
    outer_code_example.md
    outer_code_example.md.snap
```

Keep the POC's named behaviors, including deliberate skips and unsafe-looking examples.
Use descriptive stable names rather than numbered JSON records. The JSON comparison files
remain investigation evidence, not the permanent test authoring format. No named behavior
should disappear when moving the cases; identify any shared input used for ending variants
rather than silently dropping those variants.

Reuse `tests_macros::gen_tests!` to register separately named tests so nextest can list and
filter a single case. A small test runner reads the source, calls `format_source()`, and
passes the original input and resulting output to
`air_formatter_test::snapshot_builder::SnapshotBuilder`. Use `SnapshotOutput` and the
existing options display where helpful. Do not adapt the Markdown document into the R
syntax-tree-based `SpecSnapshot` abstraction just to reuse the display builder.

The runner also formats the output again and requires `Unchanged`. Keep skipped examples
as snapshots too: showing identical input and output makes the intended limit reviewable.
Use the current `just test` and `just test-insta` / `cargo insta review` workflows. Reuse the
parser corpus's small build-script pattern to watch the fixture directory, since adding a
new file must trigger test registration without requiring someone to touch Rust source.

The shared snapshot builder currently uses fixed triple-backtick display fences. Markdown
inputs contain their own fences, so those outer display fences must be longer than any
backtick run in the section being displayed. Extend the existing builder rather than
creating a second renderer for Markdown tests. Ordinary R snapshots should keep their
current appearance when three backticks remain sufficient. Add a focused shared-helper test
for nested fences. Display a missing final newline safely without changing the actual input
bytes or placing a closing display fence directly against the example's last line.

Snapshots make document changes easy to review, but are not the only correctness check.
Keep byte-level CRLF, mixed-ending, BOM, and final-newline checks, along with the independent
R string-value assertions and generated partial-document checks. Generate ending variants
from a reference where practical; repository checkout normalization must not erase their
coverage. Use dedicated assertions for invisible byte differences rather than trusting a
rendered snapshot to reveal them. No new per-fixture settings format is needed for the POC
cases; existing Rust settings tests continue to cover non-default options.

## Validation and completion

Run the POC using the commands in its README. Preserve its named document behaviors in the
fixture suite and retain generated checks where they protect strings or partial input. Do
not copy the standalone workspace, JSON comparison outputs, duplicated formatter source,
or competing scanner into production.

Reuse the individual spec inputs for extraction, restoration, and surrounding-text checks.
Let the spec snapshots own complete document-output checks. Remove duplicate unit snapshots
and fixture copies. Add assertions for each accepted skip and a safe neighboring chunk. Require exact header and
surrounding-text preservation, intended string token values, consistent LF/CRLF behavior,
and no changes on the next formatting request.

Use `just test -p air_markdown --lib`, then the relevant `air_r_formatter` tests if shared R
code changes. Run workspace formatting and appropriate Clippy/dependency checks. Do not run
CLI or editor tests for routing that this replacement does not add. The original feature
plan still owns later integration, release-target, release-size, and performance checks.

The replacement is complete when traditional R Markdown chunks format, current quote and
list behavior is retained, accepted cases skip safely, q2 is no longer needed for extraction,
and the formatter's public contract and reconstruction behavior remain intact.

## Non-goals and accepted costs

Davis accepted these limits after the POC:

- Leave chunks in footnotes and definition lists unchanged; their container rules are deferred.

- Leave backtick-containing opening headers that the parser cannot safely recognize unchanged.

- Leave chunks with trailing tabs on their closing fences unchanged at the selected parser version.

- Leave explicit engine overrides unchanged, including overrides back to R and conservative
  matches inside option values; do not evaluate option expressions or runtime knitr state.

- Skip unsupported chunks quietly, with trace reasons; do not implement q2-specific document errors.

The existing scope also remains bounded:

- Format R bodies and the existing cell-option separator; general Markdown formatting is excluded.

- Preserve quotes and ordinary lists; do not replace them with a top-level-only scanner.

- Use bounded raw-content exclusions; full Pandoc, TeX, math, or custom renderer compatibility
  has not been established and is outside this replacement.

- An unclosed raw region can leave the rest of the document unformatted to avoid editing examples.

- Preserve existing whole-document line-ending behavior; skipped bodies can still have endings
  normalized when the surrounding document is assembled.

- Keep inline R, selection formatting, new public settings, and parser-selection options out.

## Initial implementation validation

- `just test -p air_markdown -p air_formatter_test -p air_r_formatter --offline`:
  200 passed; one existing ignored R scratchpad remained skipped.

- `cargo clippy -p air_markdown -p air_formatter_test --all-targets --offline -- -D warnings`:
  passed.

- `cargo fmt --all --check`, `git diff --check`, and dependency inspection: passed.
  pulldown-cmark resolves to 0.13.6 with its renderer/default features disabled; q2 and
  Tree-sitter are absent from the workspace lockfile.

- All 119 recorded inputs and accepted outputs were compared with the permanent snapshots.
  The [fixture map](2026-11-15-0756-markdown-extraction-poc/FIXTURES.md) accounts for every case.

- A temporary added fixture appeared as its own nextest test on the next build without any
  Rust source changes. The probe was removed afterward.

- The original container and parser-contract snapshots remain unchanged. Two R snapshots
  changed only to put closing display fences after examples without a final newline.

- The copied experimental formatter, scanner, parser switches, and comparison script were
  retired after their coverage moved into the permanent suite. Written findings and case
  evidence remain available. The old Markdown-error plan is unchanged.

## Initial implementation simplify check

**Behavior:** Format safe R chunks in Markdown, R Markdown, and Quarto while preserving the
agreed unsupported examples and surrounding document text.

**Base:** `79602040aa1fc609f864a0a04c82aa16640e7fd2` (the branch's split from `origin/main`).
The comparison includes the branch's earlier formatter and shared suppression work.

**Size:** About +560/−35 production lines across four files; +4,446/−18 test lines across
235 files; about 4,850 documentation/evidence lines; other: manifests, lockfile, and fixture
watching, +85/−8 across four files. Excluded: historical review reports, the original Rowan
rationale, and the retained Markdown-error plan.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| `air_markdown/src/parse.rs` and `src/lib.rs` | About 525 lines | Recognizes safe bodies, formats R, and assembles checked edits | Critical; intermediate extraction vector and optional parse result removed |
| `air_r_formatter/src/comments_ext.rs` and `r/auxiliary/root.rs` | +34/−35 lines | Shares existing file suppression behavior with Markdown | Critical; existing directive parsing is reused |
| Manifests and lockfile | +82/−8 lines | Supplies one parser and existing test helpers | Critical; no alternate parser or renderer features |
| Shared snapshot builder | +53/−14 test lines | Displays nested fences and absent final newlines safely | Critical; one shared writer replaces three copies |
| Fixture runner and 113 input/snapshot pairs | 3,436 test lines | Preserves all 119 named cases with byte and repeat checks | Critical; six ending variants share inputs |
| Existing unit tests and extraction evidence | +957/−4 test lines | Checks ranges, string values, options, settings, and partial input | Critical; repeated string-token collection is shared |
| `air_markdown/build.rs` | Three lines | Registers newly added fixtures on the next build | Critical; uses the existing corpus-watching pattern |

**Verdict:** Proportionate after the same-behavior cuts. No scope decisions remain.

Same-behavior cuts made:

- Construct blocks directly at fenced-block closing events instead of storing an intermediate
  range vector and converting it in another call. Together with removing the artificial
  optional parse result, this saves roughly 60 production lines from the experimental adapter.
  The only formatter entry point is `format_source()` in `air_markdown/src/lib.rs`; its one
  extraction call now goes directly to `parse::blocks()`.

- Remove duplicate TeX-opening parsing and its unnecessary `unwrap`, saving about six
  production lines. The raw-region rules remain bounded and unchanged.

- Reuse the existing snapshot builder and test-registration macro. One shared code-display
  writer replaces the three repeated fence-writing sequences, saving about six test lines.

- Share R string-token collection between preservation tests, saving about 15 test lines.
  Use the existing formatting helper's second-call check in generated partial-input tests.

- Retire the standalone experiment rather than maintaining another formatter copy, scanner,
  dispatch flags, and a comparison against a q2 formatter that no longer exists in this tree.


## Test cleanup requested by Davis

Davis subsequently asked to remove `tests/fixtures/` and keep only nonduplicated tests.
This cleanup supersedes the initial test counts and snapshot-retention decision above.

- Removed the combined container fixture and both old unit snapshots. Extraction, restoration,
  and surrounding-text checks now reuse individual inputs from `tests/specs/`.

- Removed 11 overlapping unit tests, merged the quoted-list ending checks, and shared one
  input/snapshot for each of three identical fixture pairs.

- Retained distinct byte-range, string-value, settings, suppression, partial-input, and
  preservation checks. The generated string test now includes the distinct leading-newline
  raw string from the removed overlapping string test, for 72 combinations.

- Kept two distinct regression inputs for tabbed list continuations and non-R headers with
  options. The suite has 112 input/snapshot pairs; the original 119 named exploration cases
  map to 110 of those inputs without losing their accepted behavior.

- Removed the now-unused direct `insta` test dependency from `air_markdown`.

- Validation: `just test -p air_markdown --offline` passed all 134 tests. Formatting,
  whitespace, and focused Clippy checks passed. All 119 original case inputs and accepted
  outputs still match their retained snapshots.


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
