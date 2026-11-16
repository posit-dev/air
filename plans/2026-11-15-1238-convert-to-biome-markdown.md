# Use Biome to find Markdown code chunks

## Overview

Replace pulldown-cmark with Biome's Markdown parser when finding R code chunks. Keep Air's
existing R formatting and original-document assembly. Continue formatting only eligible R
bodies and the separator after leading cell options; do not format surrounding Markdown.

Use the parser at Air's existing Biome revision,
`8c43bc0b620e0db4ec841ae20756acedcead9599`. The completed experiment established that this
is practical.
Its native adapter passes 129 of 134 unchanged tests. Three failures concern unsupported
metadata; two concern an obsolete expectation that trailing-tab closers must be skipped.

Davis chose native Biome behavior for definition lists and unsupported metadata, with affected
expectations preserved under `tests/failing/`. Do not add the experiment's metadata exclusion
or another parser to preserve pulldown behavior. Retire the runnable experiment after its
useful checks have moved into production tests. Davis subsequently requested deletion of the
remaining experiment README and evidence as well; that cleanup is complete.

The conversion is implemented and uncommitted on `feature/q2` at `73ef2716`. No branch creation,
commit, rebase, or pull request is authorized by this plan.

## Checklist

### Preparation and decisions

- [x] Read the active plans, branch state, implementation, and experiment results

- [x] Confirm Biome works at Air's existing pinned revision

- [x] Ask Davis about definition lists, metadata exclusions, and retiring the experiment

- [x] Record native-parser limits as accepted costs rather than build extra exclusions

- [x] Reproduce the quoted-list/tab bug using Biome's own Markdown formatter

- [x] Write one local upstream issue draft for the confirmed bug

- [x] Run the simplify check on this plan

### Replace the parser

- [x] Add Biome's Markdown parser and syntax crates at the workspace's existing revision

- [x] Add the existing Rowan dependency to `air_markdown` for typed tree access

- [x] Remove pulldown-cmark from workspace manifests and the production dependency tree

- [x] Replace extraction in `parse.rs`, folding in the experiment's unchanged shared helpers

- [x] Use real fence tokens and original source lines to establish editable body boundaries

- [x] Preserve document prefixes, partial tabs, BOMs, and exact source offsets

- [x] Keep initial YAML protection and existing code, HTML, math, and TeX exclusions

- [x] Keep unsafe-block skips quiet and restore trace reasons lost in the experiment

- [x] Preserve the public formatter API, R formatting, cell options, and assembly behavior

### Keep useful checks running

- [x] Update the trailing-tab fixture to expect formatted R and preserve its original closer

- [x] Remove only the trailing-tab case from the accepted-skips unit-test inputs

- [x] Keep the other header, suppression, and incomplete-fence checks active

- [x] Remove engine-option handling and update expectations at Davis’s subsequent request

- [x] Keep all byte, R-string, prefix, reconstruction, and repeat-formatting checks active

- [x] Extend the existing generated string checks with the additional working container forms

- [x] Keep successful metadata and footnote cases active when native Biome handles them

### Preserve known failures without running them

- [x] Move the three failing metadata input/snapshot pairs to `tests/failing/metadata/`

- [x] Add a failing quoted-list/tab fixture linked to the confirmed upstream bug draft

- [x] Add failing fixtures for the four definition-list compatibility differences

- [x] Add failing fixtures for the five additional metadata compatibility differences

- [x] Add one explanatory HTML comment of at most 72 characters per failing input

- [x] Preserve wanted output in failing snapshots instead of accepting incorrect output

- [x] Verify each marked fixture still reproduces its recorded problem

- [x] Verify no failing fixture is registered or read by an active Rust test

- [x] Account for every original and additional investigation case in the retained fixture map

### Documentation and cleanup

- [x] Update the crate README with Biome extraction, supported cases, and exact known limits

- [x] Update the broader Quarto plan and mark pulldown-specific replacement decisions historical

- [x] Document how to restore failing fixtures after a Biome upgrade or support decision

- [x] Keep the issue draft self-contained and add an upstream URL after a human files it

- [x] Retain findings and evidence, then remove the standalone experiment's runnable code

- [x] Delete the remaining experiment folder and evidence at Davis’s subsequent request

- [x] Run the implementation simplify check and remove unnecessary experiment scaffolding

### Validation

- [x] Run all active Markdown tests through the production formatter with `just test`

- [x] Run the affected shared formatter and standalone R tests

- [x] Inspect nextest's test list to verify inactive fixtures are absent

- [x] Check formatting, focused Clippy, workspace compilation, and dependency cleanup

- [x] Confirm source changes are limited to the conversion and agreed test/document updates

## Decisions agreed with Davis

| Question | Decision |
| --- | --- |
| Parser | Use Biome's native Markdown parser |
| Markdown formatting | Continue changing R bodies only, with the existing option separator |
| Biome revision | Use Air's current pin; no upgrade is needed for this conversion |
| Definition lists | Accept native-parser limits and preserve affected expectations under `failing/` |
| Later YAML and TOML | Accept native-parser limits and preserve affected expectations under `failing/` |
| Extra metadata exclusion | Do not carry the experiment's exclusion into production |
| Confirmed Biome bugs | Keep wanted behavior in inactive fixtures and prepare upstream issue drafts |
| Fixture comments | One explanatory comment per failing input, at most 72 characters, without a TODO marker |
| Experiment | Retire its runnable code; keep written findings and evidence |
| Upstream filing | Create local Markdown drafts now; filing is a separate human action |

The metadata decision is a real change in behavior, not just a test-organization choice.
Biome can expose a fence-looking example inside later YAML or TOML as a formatting candidate,
so Air can change that example. An unmatched fence there can also hide a later independent
chunk. Davis accepted documenting these limits rather than adding Air-specific parsing.

## Implementation details

### One parser and one extraction implementation

Add `biome_markdown_parser` and `biome_markdown_syntax` under workspace dependencies with the
same Git URL and revision as Air's other Biome crates. Use those workspace entries and the
existing `biome_rowan` entry in `crates/air_markdown/Cargo.toml`. Regenerate `Cargo.lock` through
Cargo and inspect the resulting change.

Do not add `biome_markdown_formatter`, `biome_service`, MDX support, parser test-rendering
features, or an embedded-language registry to the production dependency graph. The syntax
crate has its own supporting dependencies; do not claim that removing pulldown necessarily
reduces release size.

Keep extraction in `crates/air_markdown/src/parse.rs`. Combine the useful native adapter and
the unchanged helper code from the experiment there, rather than retain its `include!`, copied
formatter, feature switches, or comparison dispatch. There is no production parser selector
or pulldown fallback.

The parser-facing code continues to own languages, boundaries, prefixes, safe extraction,
and deliberate skips. `lib.rs` continues to own leading cell options, R formatting, replacement
validation, and output assembly. Callers should not acquire any new Markdown rules.

### Find boundaries in the original document

Call `parse_markdown()` on the original text with frontmatter enabled. Keep GFM and MDX modes
off unless a concrete existing fixture requires a different parser setting and that choice
is reviewed. The experiment uses the default dialect plus initial frontmatter.

Walk typed `MdFencedCodeBlock` descendants. Require a real opening token and a real optional
closing token before allowing a replacement. A lack of parser diagnostics does not prove
closure, and a missing closer is ordinary incomplete Markdown rather than an internal error.
Do not reject an entire document because unrelated Markdown has parser diagnostics.

Set the body start after the opening physical line and the body end at the start of the
closing physical line. Use the original source for both. Do not replace the content node's
entire range: in quoted blocks that range can include the quote prefix on the closing line.
Preserve both complete fence lines, including tabs, spacing, marker length, labels, and options.

Keep complete-token R recognition, Pandoc `.r` class handling, and leading `#|` rules.
Davis subsequently chose to ignore engine settings in headers and cell options entirely. Header normalization is only for recognition; copy the original
header bytes rather than serialize a normalized header.

### Extract R without changing its strings

Use source lines and parser-established container context to remove document prefixes.
Do not use `content_text()` as the R program: it retains container prefixes and changes line
endings. Do not infer document indentation from the R body's smallest shared indentation.

Keep the experiment's four-column tab accounting and the distinction between borrowed source
text and leftover spaces from a partly consumed tab. Restore a verified continuation prefix
on generated R lines. Review the small extraction helpers as production code rather than
copying the experiment without checking their assumptions.

If container information is insufficient to establish safe R text, leave that candidate alone
and trace the reason. Broken internal ranges, R formatter failures, and printer failures remain
real errors. Do not turn an unsupported container into a whole-document error or invent a fence
boundary that Biome did not establish.

Keep `format_source()`, `FormattedSource`, resolved R options, and the existing error model.
Preserve invalid-R and suppression handling, cell-option separators, whole-document line
endings, BOMs, and final-newline presence. Do not introduce runtime output reparsing or repair.

### Keep existing raw-region protections

Retain the bounded display-math and raw-TeX exclusion rules and their current limits. Protect
parser-confirmed code blocks, HTML, and initial frontmatter while looking for raw-region markers,
so lookalikes inside those regions do not suppress unrelated chunks.

Do not retain pulldown's footnote/definition-list event tracking or replace it with another
Pandoc parser. Do not include `metadata_ranges()` or its feature flag from the experiment.
Initial YAML frontmatter stays supported through Biome; later YAML and TOML have the explicit
accepted limits described below.

Restore trace messages for ineligible languages, missing closers, raw content, and uncertain
extraction. Preserve the existing quiet user-facing behavior.

## Test changes

### Keep parser improvements active

The two original trailing-tab failures are not Biome bugs. Update
`tests/specs/fences/closer_trailing_tab.md.snap` to show correctly formatted R with its closer
and tab unchanged. Remove that input from `accepted_skips_preserve_a_safe_neighbor`, keeping
all the other inputs. Add or reuse an active assertion that the tab-closed block and a valid
neighbor both format, with the expected ending behavior and an unchanged second result.

Keep backtick-containing backtick-fence headers as active skip tests: that is a CommonMark
restriction, not an upstream defect. Engine-option fixtures remain active and now expect
normal R formatting with their original header and option text preserved.

Extend the existing generated R-string tests with the additional working prefixes from the
experiment, instead of copying 102 successful generated documents into fixture files. Continue
checking intended R string tokens independently, including normal/raw strings, LF/CRLF, tabs,
short blank prefixes, and fence-looking content. Keep the existing 2,000 partial-document checks.

### Use `tests/failing/` outside the active fixture pattern

Put inactive fixtures under `crates/air_markdown/tests/failing/`, beside `tests/specs/`.
The existing `tests/specs/**/*.md` pattern then excludes them naturally. Do not modify the shared
test macro, add per-test configuration, or add a second runner merely to exclude this folder.

Move each existing input together with its companion `.md.snap`. New inactive snapshots should
show the behavior Air would want when the limitation is resolved, not record Biome's incorrect
result as the expected one. Use the comparison evidence to derive and review those outputs.

Add exactly one explanatory comment at the top of each inactive Markdown input, followed by
a blank line. Davis explicitly authorized these comments without a `TODO-DAVIS` marker.
Keep the entire comment on one line of at most 72 characters, including the HTML delimiters:

```html
<!-- Biome misparses tabs in quoted lists. -->
```

For unsupported features, say that the syntax is unsupported rather than label it a confirmed
upstream bug. Keep full plan and issue links in the retained fixture map so the comment can
stay short. When an issue is filed, add its real URL there. Do not invent issue numbers.
Check that each failing input has exactly one explanatory comment within the length limit.

Comments can affect Markdown parsing. Verify that the marked inputs still show their original
problem, and keep upstream report snippets minimal and free of Air-only annotations. Preserve
the annotation in each expected document-output snapshot.

Ensure no active unit test includes a failing fixture with `include_str!` or reads it indirectly.
Move only affected cases out of mixed groups; keep the group's working cases and assertions.
Do not solve an Air extraction defect by moving a test into this folder.

### Known inactive fixture inventory

| Group | Fixtures or evidence to preserve | Reason |
| --- | --- | --- |
| Existing metadata | `later_yaml`, `second_yaml`, `toml`, moved from `tests/specs/metadata/` | Unsupported metadata is parsed as ordinary Markdown |
| Quoted-list tab | A new `containers/tabbed_quoted_list.md` | Confirmed Biome parsing bug; link the upstream draft |
| Definition lists | Two-space continuation, three-space continuation, quoted continuation, fence on the first definition line | Unsupported Pandoc syntax; the last form can hide a safe neighbor |
| Additional metadata | YAML closed by `...`, trailing-space delimiters, later TOML, unmatched-fence example in later YAML, unmatched-fence example in TOML | Unsupported metadata; the last two can hide a safe neighbor |

This is three existing fixture moves and ten new inactive inputs. The quoted-list input should
cover the normal/raw string and fence-looking-body checks behind the six ending/body variants;
the normal fixture runner already supplies ending variants when the input is restored later.
Retain a case-to-fixture map so those variants are not silently lost.

Keep the successful four-space definition-list fixture and footnote fixtures active if they
continue to match. Their passing behavior does not establish general support for those dialect
features. Preserve the passing additional metadata probes, such as markers inside code/HTML
and ordinary unclosed metadata, using existing fixtures or focused assertions where distinct.

The complete conversion comparison had 124 additional cases. The experiment’s JSON inputs
and results were deleted at Davis’s request after useful coverage moved to production tests.
The permanent fixture map accounts for every case.
Native Biome matches current pulldown on 109 of those 124; every output is stable and none
returns a formatter error. The 15 differences comprise six quoted-list variants, four
definition-list cases, and five metadata cases. These are reference comparisons, not usage rates.

### Restoring a fixture

After a Biome update, or an explicit decision to support a currently unsupported dialect feature,
check the wanted behavior directly. Once it works, move the input and snapshot back to the
appropriate `tests/specs/` directory, remove the explanatory comment, review the snapshot,
and run its normal byte and repeat-formatting checks. Update the known-limits documentation.

Do not re-enable all inactive cases just because one upstream issue closes. Definition lists
and unsupported metadata are separate compatibility decisions, not variants of the tab bug.

## Upstream contribution

One distinct confirmed bug is currently established:

| Bug | Local issue draft | Evidence |
| --- | --- | --- |
| A tab after `>` splits a fenced block inside a quoted list | [quoted-list-tab-fence.md](biome-upstream-issues/quoted-list-tab-fence.md) | Biome's native parser and Markdown formatter reproduce the problem without Air or R |

The draft contains a plain-English description, exact Markdown input with literal tabs,
Biome's executed output, expected behavior, version/settings, and CommonMark context.
Normal strings, raw strings, and LF/CRLF manifestations share that cause and belong in one report.

Definition lists, TOML metadata, and later YAML blocks are unsupported extensions here; do not
submit them as CommonMark correctness bugs. Any request for those features should be framed
separately as a feature request, outside this conversion's required bug drafts.

The issue draft is a local artifact. No issue has been filed and no message has been sent
upstream. Before a human files it, recheck for a duplicate and reproduce on the version being
reported. Keep the tested pin distinct from current main or a released CLI version.

## Documentation and experiment retirement

Update `crates/air_markdown/README.md` and the active parser sections of the broader Quarto plan.
State that this conversion supersedes the pulldown-specific decisions in the earlier replacement
plan; retain its historical results rather than rewrite the investigation as if it used Biome.
Leave the retained Tree-sitter diagnostic plan historical and unimplemented.

Document the native-parser limits prominently. In particular, do not keep a blanket promise
that every YAML/TOML example stays untouched, or that every safe neighbor formats regardless
of unsupported surrounding syntax. Preserve the narrower guarantees for supported input.

Once production covers the working cases and known failures, remove the standalone Biome
experiment's `Cargo.toml`, `Cargo.lock`, build script, Rust source, copied test source, examples,
and generated fixture directory. Inspect those files for newer user changes before deleting.
The initial cleanup retained its README and evidence. Davis subsequently requested removing
that remaining folder too. Keep the permanent fixture map and upstream draft.

Do not retain another copy of the formatter, an alternate parser build mode, or comparison
dependencies in the production test graph. The normal production suite becomes the place to
check the conversion.

## Validation and completion

Run tests through `just test`, not `cargo test`. Relevant commands are:

```sh
just test -p air_markdown --offline

just test -p air_formatter_test -p air_r_formatter --offline

cargo nextest list -p air_markdown --message-format json --offline

cargo fmt --all --check

cargo clippy -p air_markdown --all-targets --offline -- -D warnings

cargo check --workspace --all-targets --offline

cargo tree -p air_markdown -e normal --offline

git diff --check
```

Omit `--offline` if required dependencies are not cached. Inspect the production dependency
tree and lockfile to confirm pulldown is gone and the Markdown crates use the same Biome pin.
Confirm Markdown formatter/service and optional MDX/test-rendering dependencies were not added
to the production path. Shared dependencies required by the parser itself are expected.

Before adding new checks, the original suite should have 131 active passing tests: three
metadata specs move out and the two trailing-tab assertions are corrected rather than removed.
Record the final test count and each deliberate inactive case; do not force that historical
count if distinct tests are added or consolidated. All active tests must pass.

Verify nextest does not register `tests/failing/` fixtures and active code does not read them.
Confirm newly added active inputs still register automatically. Review every snapshot change
for a real intended behavior change; do not bulk-accept failures.

The conversion is complete when the native Biome path is the sole production extractor,
supported-input preservation and R-string checks pass, known failures are clearly marked and
inactive, the upstream draft is reproducible, docs match the accepted limits, and runnable
experiment code has been retired. No CLI/editor/configuration feature work is part of this
parser conversion; the broader Quarto plan still owns that integration and release measurements.

## Non-goals and accepted costs

- General Markdown formatting, other embedded languages, inline R, and selection formatting
  remain outside this conversion.

- Definition lists are not generally supported. Their chunks may format differently or hide
  later chunks; affected wanted behavior remains recorded under `tests/failing/`.

- Later YAML and TOML metadata are not generally supported. Fence-looking stored examples may
  be formatted, and unmatched examples may hide later chunks. No Air metadata exclusion is added.

- The quoted-list/tab parser bug can leave a chunk unformatted until Biome is fixed. Air does
  not guess its missing boundary or carry a local Biome fork for this conversion.

- Initial YAML, ordinary quotes/lists, and the existing supported cases remain covered, but
  passing examples do not imply full Pandoc, Quarto, math, or TeX compatibility.

- Backticks in backtick-fence headers remain a CommonMark restriction. Engine options are
  ignored entirely; eligible R bodies can format even when an option names another engine.
  Davis explicitly chose this simpler rule.

- Existing whole-document ending normalization, including changes to skipped content, remains.
  The shared CRLF inference rule is not changed.

- An inactive fixture records wanted behavior, not working support. Removing it from the
  default run deliberately accepts the documented gap until it is reviewed and restored.

- No performance or release-size improvement is assumed. The broader feature plan retains
  the planned release measurements and cross-platform checks.

## Simplify check

**Behavior:** Use Biome to format supported R chunks while clearly preserving evidence for
the user-accepted parser and dialect limits.

**Size:** Two mechanisms: replace the existing private extractor, and add an inactive fixture
collection outside the existing test pattern. Manifest updates and the issue draft support them.
No metadata scanner, parser selector, new test runner, or public setting is added.

**Verdict:** Proportionate after removing the experimental metadata exclusion and comparison modes.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| Native Biome extraction in existing `parse.rs` | One replacement mechanism | Find supported bodies and recover their R source | Critical; keep current public boundary and original-source assembly |
| `tests/failing/` | One new test collection | Preserve wanted outputs without default execution | Critical; reuse the current glob boundary instead of changing shared macros |
| Dependency, active-test, and documentation updates | Changes to existing mechanisms | Make the selected parser and supported behavior consistent | Critical; no registry, fallback, or new configuration |
| Local bug draft | One documentation artifact | Provide a reproducible upstream contribution | Critical; one file for the shared tab/fence cause |
| Metadata exclusion and experimental build modes | Removed from the design | They preserve behavior Davis chose to leave unsupported | Cut; saves the extra exclusion and its feature switch |

Same-behavior cuts: fold copied helpers into the existing module; reuse the current fixture
pattern to exclude `tests/failing/`; extend existing generated string checks rather than add
another comparison framework. The scope-changing cut, omitting the metadata exclusion, was
explicitly accepted by Davis and is recorded above. No plan decisions remain unanswered.

## Implementation results

The conversion is complete and uncommitted on the existing branch. `lib.rs`, the public API,
R formatting, cell options, and original-document assembly were unchanged by this conversion.
The extractor is 342 lines, compared with 367 before the conversion.

- The corrected original suite passed all 131 active tests.

- The final production suite passed all 139 active tests: 116 fixture tests and 23 unit tests.
  Seven working metadata/footnote fixtures and one trailing-tab/neighbor test were added.
  Generated string checks now cover 136 container/body/ending combinations.

- A temporary production audit matched all 124 recorded native outputs and verified all 13
  annotated failing inputs still differ from their wanted snapshots. The audit was removed;
  no permanent Rust test reads the failing collection.

- Shared formatter and standalone R tests passed: 54 passed and one existing test skipped.

- Nextest's JSON list contains 139 tests and excludes every inactive fixture.

- Formatting, focused all-target Clippy with warnings denied, workspace all-target compilation,
  dependency inspection, and `git diff --check` passed offline.

- The production tree and lockfile contain no pulldown dependency. Markdown parser/syntax use
  the existing Biome pin; Markdown formatter/service, MDX, and test-rendering were not added.

- Experiment source, copied tests, examples, build script, manifests, lockfile, and generated
  fixtures were inspected for newer changes before retirement. The remaining experiment README
  and evidence were subsequently deleted at Davis’s request. No R document code was executed,
  and nothing was submitted upstream.

The [permanent fixture map](../crates/air_markdown/tests/FIXTURES.md) accounts for the original
119 cases and all 124 conversion cases, with restoration instructions for all 13 inactive inputs.
Known metadata, definition-list, and quoted-list/tab limits remain the agreed accepted costs.

## Subsequent simplifications requested by Davis

The extractor now uses `Kind::Executable` and `Kind::Fenced`; unrecognized headers return `None`
and are skipped before body boundaries or prefixes are built. All header and cell engine checks
were removed. Eligible R bodies format regardless of engine settings, while header and leading
cell-option text remain preserved. The six existing engine fixtures now assert this behavior.
The extraction result is assigned directly, removing the branch that existed only for engine
inspection. All 139 Markdown tests, formatting, and focused Clippy pass after these changes.

The simplify verdict remains proportionate: no new mechanism was added, and both engine-specific
checks were removed. The user explicitly accepted the behavior change recorded under accepted costs.

## Implementation simplify check

**Behavior:** Air uses Biome to find supported R chunks, preserves the original document around
formatted bodies, and retains wanted outputs for the agreed unsupported cases.

**Size:** Against branch base `79602040aa1fc609f864a0a04c82aa16640e7fd2`, including uncommitted
and untracked files: production +536/−35 across four files; tests +5,026/−18 across 264 files;
docs/evidence +18,531 across 34 files; other +185/−8 across four manifest/lock/build files.
These historical counts were measured before adding this results section and before Davis
requested deletion of the remaining experiment evidence; they include earlier branch work.
The large docs/evidence count includes retained JSON investigation outputs. No files were excluded.

**Verdict:** Proportionate. One private extractor and the existing fixture runner own the behavior;
there is no parser selector, metadata guard, fallback, copied formatter, or second test runner.

| Contributor | Size against branch base | Serves | Verdict |
| --- | --- | --- | --- |
| `air_markdown/src/parse.rs` and `src/lib.rs` | +502 lines | Extract safe R and assemble checked document edits | Critical; one `format_source()` entry point owns the complete operation |
| `air_r_formatter/src/comments_ext.rs` and `src/r/auxiliary/root.rs` | +34/−35 lines | Share existing file-suppression behavior | Critical; Markdown reuses the R formatter's rule rather than interpreting directives again |
| Workspace/crate manifests, lockfile, `air_markdown/build.rs` | +185/−8 lines | Resolve the pinned parser and notice fixture additions | Critical; existing build and dependency mechanisms suffice |
| Snapshot builder, unit/spec tests, crate-name snapshot, active/inactive fixtures | +5,026/−18 lines | Verify document bytes, R strings, and deliberate gaps | Critical; existing glob excludes inactive fixtures without new configuration |
| Plans, READMEs, fixture map, issue draft, retained evidence | +18,531 lines before this report | Explain limits and preserve investigation results | Critical; no retained evidence runs as production code |

The sole public entry point is `air_markdown/src/lib.rs:33`; extraction is private at
`air_markdown/src/parse.rs:46`. File suppression is shared by `format_block()` and the R root
formatter. Existing candidate skips and Biome's initial-frontmatter option already supply the
selected behavior; unsupported metadata remains an accepted cost rather than a new override.

Same-behavior cuts made:

- Folded the experiment's shared helpers into the existing extractor and removed its runnable
  package, copied formatter/tests, feature switches, and comparison dispatch. No production
  interface or test dependency was added for comparison.

- Removed the protected-range sort left over from the experiment's metadata merging. Rowan's
  descendant walk already yields source order; saves one production line and unnecessary work.

- Linked the existing 119-case map and recorded only its three relocations instead of keeping
  another full copy; saves about 105 documentation lines with the same coverage accounting.

No additional cuts need a user decision. The selected metadata and dialect costs are unchanged.
The subsequent requested cleanup removes documentation and evidence only, adds no mechanisms,
and leaves the simplify verdict unchanged.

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
