# Add Quarto Support to Air

## Overview

Let Air format R code blocks inside Quarto documents, from both the command line and editors.
Use Biome’s Markdown parser to find fenced blocks and their contents, then use Air's existing R
formatter on the extracted programs. Keep the rest of the document unchanged, except for applying
the configured line ending to the whole document and enforcing one blank line between leading
cell options and code.

Make this an opt-in feature. Once enabled, recognize `.qmd`, `.md`, and `.rmd`, including
mixed-case extensions such as `.Rmd`. Allow users to map additional extensions to Markdown.
Markdown, R Markdown, and Quarto use the same extraction path, with the accepted limits in
[the conversion plan](2026-11-15-1238-convert-to-biome-markdown.md). Skip unsupported blocks
or invalid R quietly and continue formatting safe blocks, including in `air format --check`.

This is a complete embedded-R formatting feature, not a prototype or a path toward rewriting
Markdown. It takes the direct block-formatting approach from
[the rationale](../quarto-biome-formatter-rationale.md). Its proposed Rowan adapter, general
Markdown formatting, and other language formatters are outside this plan.

## Checklist

### Establish the parser contract

- [x] Pin a Quarto parser revision and verify its runtime and build dependencies

- [x] Add parser fixtures that expose exact fence, body, and container boundaries

- [x] Prove extraction and restoration for indented and nested executable blocks

- [x] Record parser gaps and resolve gaps affecting the required Quarto cases

### Add the shared document formatter

- [x] Add a shared Markdown formatter with private block extraction

- [x] Skip incomplete or unsafe candidates without rejecting unrelated Markdown

- [x] Recognize executable and ordinary R fences without rewriting their headers

- [x] Extract R while preserving document indentation and container prefixes

- [x] Preserve leading cell options and enforce one blank line before R code

- [x] Skip invalid or unsafe blocks and validate replacement boundaries

- [x] Assemble the document from original text and formatted body replacements

- [x] Remove output verification and keep parser setup inside parsing

- [x] Parse original text and apply line endings during output assembly

- [x] Print requested R endings and copy finished replacements directly

- [x] Reuse plain R output and reserve replacement and prefix buffers

- [x] Add preservation, string-value, nesting, and repeated-formatting tests

### Add configuration and file discovery

- [ ] Add the Markdown enable switch and extension mappings to `air.toml`

- [ ] Share file-kind decisions across discovery, stdin, CLI, and editors

- [ ] Apply effective settings during discovery, including nested configurations

- [ ] Regenerate the configuration schema and test invalid configuration values

### Connect the command line

- [ ] Route Markdown paths and named stdin through the shared formatter

- [ ] Preserve existing write, check, exclusion, force, and diagnostic behavior

- [ ] Test disabled support, configured extensions, skipped blocks, and exit codes

### Connect editors

- [ ] Store the real language ID and distinguish R from Markdown documents

- [ ] Route whole-document formatting through the shared Markdown formatter

- [ ] Return no Markdown selection edits and guard R-only inspection requests

- [ ] Update VS Code activation and selectors for the supported document languages

- [ ] Keep document indentation separate from embedded R formatting settings

- [ ] Test changes, configuration reloads, encodings, notebook cells, and exclusions

### Finish line endings, documentation, and release checks

- [ ] Preserve editor input ending information and emit ending-only document edits

- [ ] Document configuration, skipped blocks, checks, editor setup, and limits

- [ ] Run focused tests, workspace checks, editor checks, and release-target builds

- [ ] Measure representative document formatting time and release binary growth

- [ ] Run the simplify check and finish the completion checks below

## Details

### Decisions agreed with Davis

| Question | Decision |
| --- | --- |
| Parser | Biome Markdown at the workspace’s existing pinned revision |
| Entry points | Command line and whole-document editor formatting |
| Block forms | Executable R chunks and ordinary R example fences |
| Cell options | Preserve leading `#|` options, then exactly one blank line before code |
| Later `#|` lines | Treat as ordinary R comments |
| Unrelated Markdown errors | Keep formatting candidates whose boundaries are safe |
| Invalid R examples in a clean document | Skip broken R blocks and format safe ones |
| Feature default | Disabled until the user enables Markdown code formatting |
| Built-in extensions | Recognize md, qmd, and rmd when enabled |
| Extra extensions | Configurable mappings, inspired by Ruff |
| Custom editor extensions | Use the editor's existing file associations |
| Skipped-block reporting | Match Ruff: quiet normally, reasons available in logs |
| Check mode | Report changes to safe content; skipped examples alone do not fail |
| Line endings | Normalize the whole document using Air's existing setting and detection |
| Selection formatting | Leave Markdown selection formatting out of this work |

Keep Air's existing line-ending detection unchanged. Although its documentation describes
first-ending-wins, the current helper chooses CRLF if it appears anywhere. Correcting that
shared behavior is outside this work.

### Configuration and file-kind decisions

Use these settings:

```toml
extension = { rlit = "markdown" }

[format]
markdown-code-format = true
```

`markdown-code-format` defaults to `false`. The example's `extension` map adds `.rlit`;
`.md`, `.qmd`, and `.rmd` already work when the feature is enabled. Extension names do not
contain a leading dot and are compared without regard to ASCII case. Reject empty names,
path separators, glob syntax, unsupported target values, and conflicting keys after case
normalization. Support `markdown` as the mapping target needed by this feature; do not build
a general language-plugin registry.

Place the map at the top level because it determines how Air reads a file. Place the switch
under `[format]` because it controls formatting. A mapping classifies a file; it does not
turn formatting on. Explicit mappings take precedence over built-in extension recognition.

Represent the resolved file kind once in `workspace`, alongside effective settings, and use
that decision in all entry points. Keep unknown-kind handling separate from the Markdown
enable switch. In particular, never fall back to parsing disabled Markdown as plain R.

Extend discovery's existing include decision using the effective configuration for each
file. Mapped extensions participate in discovery without another include setting. Preserve
current exclusion rules, ancestor checks, ignore-file handling, and configuration precedence.
Test nested `air.toml` files where a child enables or disables Markdown or changes the map.
Do not assume parent and child maps merge; follow Air's existing configuration replacement
rules. Rename R-specific discovery functions where the old name becomes misleading.

The enable switch applies to explicit paths, named stdin, editor requests, and directory
walking. `--force` keeps bypassing file filters, but does not enable Markdown formatting or
change the resolved file kind. Keep the current forced-unknown-file behavior for callers
using Air to format extensionless R. `--no-config` uses the disabled default.

Ruff supplies the model for mapping extensions and adding them to discovery. Air's separate
enable switch and built-in Quarto/R Markdown extensions are deliberate Air choices.
[Ruff settings](https://docs.astral.sh/ruff/settings/#extension)

### Parser dependency and required evidence

Use Biome Markdown at `8c43bc0b620e0db4ec841ae20756acedcead9599`, matching Air's other
Biome crates. The [conversion plan](2026-11-15-1238-convert-to-biome-markdown.md) supersedes
the pulldown-specific decisions in the [earlier replacement plan](2026-11-15-0756-tolerant-markdown-extraction.md).
That plan's investigation and results remain historical. The original Tree-sitter diagnostic
plan remains historical and unimplemented.

Use typed fence nodes and their real opening/closing tokens, then original physical source
lines for body boundaries and document prefixes. Keep partially consumed tab spaces and original
cell-option lines. No fallback parser or Markdown serialization layer is added.

The crate README records extraction rules and exact limits. The permanent fixture map accounts
for the 119 original investigation cases and 124 conversion cases, including 13 inactive inputs.
Byte-level ending checks, independent R string checks, restoration checks, and 2,000 generated
partial-document checks complement the snapshots.

### Parser and shared formatter implementation evidence

The first two checklist sections are implemented in `crates/air_markdown`, using Biome.
Ordinary R Markdown labels and comma-style options, tilde fences, trailing-tab closers, and a
final closer without a newline can format. The quoted-list CRLF regression remains active.

The formatter parses original input and uses it for extraction and edit offsets. R formatting
and replacement construction use the selected line ending directly. Assembly copies finished
replacements and converts original gaps into one output buffer, without runtime output reparsing.

Initial YAML is protected. Later YAML and TOML are unsupported: stored fence examples can format,
and unmatched examples can hide a later chunk. Definition-list syntax can also expose examples
or hide later chunks. A confirmed Biome quoted-list/tab bug can leave a chunk unformatted.
Wanted outputs remain under `tests/failing/`, outside the active test glob. Working four-space
definition and footnote examples remain active without implying general dialect support.

Backtick-containing backtick headers and bounded raw-content examples
retain their quiet skip behavior. Engine settings in headers and cell options are preserved as
text and do not change eligibility. Supported independent neighbors can still format. Configuration,
CLI, editor, and release work below remains unfinished.

### Shared formatter and ownership

Add `crates/air_markdown`, used by the CLI and language server. Keep it independent of paths,
workspace discovery, editor protocols, and console output. Its input is document text and
resolved R formatting options. Its output supplies changed/unchanged text, with real internal
failures distinguished from blocks deliberately skipped. Keep block records and skip reasons
private unless a second caller actually needs them.

Start in the crate's `lib.rs`; split extraction into `parse.rs` only when its size warrants
that separation. Keep block records private. If subdirectories become necessary, use
`feature.rs` with `feature/`, rather than `feature/mod.rs`.

The parser-facing code owns language recognition, range validation, container handling, and
the rules for deciding whether a block is safe. The formatting code owns option preservation,
R formatting, replacement validation, and reconstruction. Callers must not repeat these
checks or perform their own deindentation. This hides the actual document complexity behind
a small interface; a generic document-formatting service would add little value here.

Keep plain R on the existing R parser and formatter path. Reuse their behavior rather than
adding an embedded-document mode throughout the R formatter. Do not create a multi-language
formatter dispatcher, subprocess integration, or formatter-plugin system.

### Which blocks are eligible

Recognize the actual language from parser-confirmed fence metadata, not a substring search.
Handle executable `{r}` headers, parser-supported labels and header options, ordinary `r`
info strings, and Pandoc `.r` attributes. Recognize ASCII case variants consistently. A label
or attribute containing the letter `r` does not make a block R. Raw-format attributes such as
`{=r}`, other languages, and unlabeled fences are not eligible.

Preserve opening and closing fence lines exactly, including their marker lengths, spacing,
indentation, labels, options, attributes, and trailing spaces. Recurse through real document
containers to find nested blocks. Stop at code bodies: text resembling a fence inside an
example must not be rediscovered as a nested executable chunk.

Require a real, matching closing fence for a replacement. A parser-recovered or missing
closer is insufficient. Preserve empty blocks and option-only blocks without inserting R
code or adding blank lines. Do not let the R formatter's required final newline change the
document's final newline or create an extra empty line before the closer.

### Indentation and container prefixes

Treat document indentation and R indentation as separate things. Determine the document's
prefix from the parsed container structure, fence position, and the parser's actual rules
for consuming indentation. Remove only that structural prefix before formatting R. Never
remove the smallest shared indentation from the body as a shortcut.

For example, a chunk nested in a list might carry four spaces on every body line. Those
four spaces belong to the document. Spaces after that prefix can belong to an R function,
a continued expression, or a multiline string. Air formats the extracted R and then restores
the document prefix on the generated lines. The list marker itself stays outside the edit.

Retain enough information per source line to distinguish structural prefixes from R text.
Account for quote markers, nested lists, list continuation widths, shorter blank-line
prefixes, and tabs. Markdown tab expansion follows the document parser's rules; it must not
silently use Air's configurable R tab width. New lines use a verified continuation prefix
for the same container, while opening and closing fence prefixes stay unchanged.

Require extraction followed by restoration, without R formatting, to preserve the effective
R source and all document structure. Preserve original option and fence lines. Successfully
formatted R bodies use a consistent document prefix even when their R text is unchanged.
Tests must show that the final document contains the R text Air meant to insert for each block.
A shorter-indented content line must not lose meaningful leading spaces.
Test multiline normal strings and raw strings with uneven indentation,
empty lines, tabs, and fence-looking text inside them.

Use the configured line width for the R text itself, as for a standalone R file. Document
prefixes may make physical document lines wider. Do not add a separate embedded line-width
setting or subtract container width behind the user's back.

### Chunk options and R suppression

Recognize the contiguous `#|` lines at the top of an executable R chunk as its cell-option
header, after removing only document container prefixes. Preserve those lines verbatim,
including internal spacing, `#|` continuation lines, and order. Never parse and serialize
their YAML. The header ends at the first blank line or other content.

For a successfully formatted chunk with both a header and an R body, enforce exactly one
blank line between them. Insert it when absent and reduce multiple separating blank lines
to one. Count blankness after removing document prefixes: a quoted chunk still needs its
quote continuation marker on that line. Add no other content to the separator. Copy the
option header unchanged and replace the following separator and R body together. An option-
only chunk stays unchanged; do not add a separator when there is no body.

Pass the rest of the body to Air as one R program. Any `#|` lines after the leading header
are ordinary R comments, whether they follow code, an ordinary comment, or the separator.
Do not collect them as more cell options, split the R program around them, or skip the chunk
because they occur inside an expression. Matching text inside R strings remains string
content. Ordinary R example fences use the usual R comment rules throughout.

Reuse Air's existing statement suppression and skip-file directives. Within a code block,
skip-file applies to that block, not the entire Markdown document. A skipped or invalid
chunk keeps its separator as well as its body unchanged, apart from whole-document line
endings. Keep R settings such as assignment style, persistent line breaks, skip
configuration, and table formatting working the same way they do in plain R.

Quarto documents its cell options as special comments at the top of a chunk.
[Quarto R chunks](https://quarto.org/docs/computations/r.html#code-blocks)

### Safe skipping and document assembly

Build candidate edits against one immutable source string, using byte offsets from that
exact parser input. Check ordering, bounds, UTF-8 boundaries, and non-overlap before applying
edits. Copy unchanged gaps and formatted replacement bodies into one output buffer in source
order. Do not repeatedly replace text and then reuse stale offsets.

Extract safe fenced blocks without requiring unrelated document syntax to pass a strict
whole-document parse. Quietly skip unsupported containers, unclosed fences, raw-content
examples, and invalid R while allowing safe neighbors to format.
The conversion plan owns the exact accepted limits. Do not add a fallback fence parser.

Unexpected formatter failures, printer failures, and broken internal range invariants remain
real errors. Unsupported document syntax does not add CLI warnings or editor diagnostics.

Trust the R formatter and prefix restoration after validating the input and replacement
ranges. Do not reparse the assembled document, keep expected-code copies for runtime
comparison, or add repair loops or automatic fence rewriting. Use tests to check restored
R, string contents, document preservation, and repeated formatting.

Quietly skipped blocks do not generate CLI warnings or editor popups. Record their location
and reason in trace logs. `--check` uses the same formatting result as write mode:

| Input condition | Write mode | Check mode |
| --- | --- | --- |
| Unrelated Markdown errors | Format safely recognized blocks; success | Failure only if output changes |
| Safe blocks need formatting | Write formatted output; success | No write; failure status |
| Only the options-to-code blank line needs changing | Write formatted output; success | Failure status |
| Safe blocks already formatted; another R block is invalid | No R changes; success | Success |
| Every block is skipped or unsupported | Preserve blocks; success | Success unless endings change |
| Only whole-document line endings need normalization | Write normalized output; success | Failure status |
| Configuration, I/O, or internal failure | Existing error diagnostics | Existing error diagnostics |

This means a successful check is not a document-validity check. Ruff has the same quiet-skip
behavior for invalid embedded Python, and its formatter check reports whether output would
change. [Ruff implementation](https://github.com/astral-sh/ruff/blob/main/crates/ruff_markdown/src/lib.rs),
[Ruff exit codes](https://docs.astral.sh/ruff/formatter/#exit-codes)

### Line endings and exact preservation

Select the output ending from the original whole document before any normalization, using
Air's existing helpers and settings resolution. For `auto`, retain the current rule: CRLF
if it appears anywhere, otherwise LF. Apply explicit `lf`, `crlf`, and `native` settings as
they work today.

Parse the original input and use its byte offsets for extraction and replacements. Let the
R formatter print the selected ending directly. Convert preserved cell-option endings and
use the selected ending for the separator while building each replacement. Copy completed
replacements directly and convert original gaps while assembling the output buffer. Handle
LF, CRLF, and mixed endings without a normalized input copy or a separate final conversion.
A rejected parse returns the original input unchanged. Never detect endings separately for
each chunk. The only allowed changes outside eligible R bodies are LF/CRLF conversion and
the one-blank-line separator after leading cell options. Preserve the byte-order mark, prose
whitespace, YAML, unsupported code, fences, and presence or absence of the final document
newline. Lone carriage returns are not a newly supported line-ending style.

Reuse `line_ending::infer()` without changing its rules. Do not add a shared-helper fix or
change existing plain R line-ending behavior.

Editor documents currently lose original line-ending differences when they normalize their
contents. Preserve enough original ending information to detect an ending-only change and
apply explicit ending settings correctly. A diff between two identical LF-normalized strings
cannot produce that change. Use a whole-document replacement when needed for ending-only
normalization, with the chosen output ending, rather than adding a general offset-map system.
Refresh this information when document changes arrive so a second formatting request is
unchanged. Preserve the editor's position-encoding rules and avoid converting CRLF twice.

### CLI integration

Update `commands/format/source.rs`, `paths.rs`, and `stdin.rs` to pass the resolved file kind
to the appropriate formatter. Keep filesystem reads, writes, error rendering, and process
exit decisions in the CLI layer. Continue using existing `FormattedSource` handling where
it fits. Plain R parse errors retain their existing diagnostics and behavior.

Named stdin takes its kind and settings from `--stdin-file-path`; the path need not exist.
Disabled or excluded Markdown passes stdin through unchanged in write mode. Check mode
retains the existing convention for excluded input. Test ordinary path, stdin, and check
behavior together so filters and the enable switch cannot diverge.

### Editor integration

Stop assuming every document is R. Store the language ID supplied in `didOpen`, and replace
the unconditional R parse field with a representation that distinguishes an R parse from
Markdown document text. Resolve path mappings through effective workspace settings at
request time; use the editor language ID for untitled documents and as the existing R
fallback. Explicit path mappings take precedence. A Markdown language ID does not bypass
the enable switch or turn an unmapped file extension into a newly discovered CLI file.

Retain parsed R state for existing R requests. Parse Markdown on a formatting request rather
than maintaining a second incremental parser cache. Ensure document changes and settings
reloads can change eligibility without reopening the file. Guard R-only syntax-tree and
format-tree inspection requests so they cannot assume a Markdown document has an R root.

Whole-document Markdown formatting uses `air_markdown` and existing edit conversion. Do not
create edits for unchanged text. Markdown range-formatting requests return no edits. Existing
plain R selection formatting and R notebook-cell behavior continue through their current
paths; notebook cells must not have document-prefix processing applied a second time.

For VS Code and Positron, update activation events and the language-client selector for
`markdown`, `quarto`, and the R Markdown language ID actually used by the supported extension.
Verify those IDs in the editor integration before adding them. Cover file and untitled
documents. Do not register all file types or claim ownership of Markdown grammars. A custom
extension uses the editor's file association to one of those languages.

Air's settings for formatting R must not change a whole Markdown editor's indentation or
wrapping settings. Guard `syncFileSettings` for document kinds and preserve current plain R
behavior. Keep existing `air.toml` precedence; do not introduce a second set of editor-only
Markdown enable and extension settings.

Keep Quarto's existing cell-formatting integration available. Document how to select Air as
the whole-document formatter without silently changing the user's default formatter or
removing Quarto extension functionality. Review workspace initialization, which currently
chooses `quarto.quarto`, before changing any generated editor settings. Update other editor
guides and the Zed registration where those editors already expose the relevant languages;
do not implement new editor language grammars to make this feature attach.

### Tests and completion checks

Use parser/extraction tests to show the R text Air receives, document snapshots to show the
full output, and integration tests to show real entry-point behavior. Do not only snapshot
parser trees. Construct CRLF and mixed-ending fixtures in tests so checkout conversion cannot
hide failures. Use `just test`, not `cargo test`.

| Area | Required cases |
| --- | --- |
| Fence metadata | Executable, ordinary, `.r`, attributes, labels, case variants, non-R and raw blocks |
| Fence boundaries | Backticks, tilde support check, longer closers, shorter inner fences, missing closers |
| Indentation | Top-level indentation, lists, nested lists, quotes, combinations, tabs, short blank lines |
| Containers | Callouts, fenced divs, footnotes where parsed, adjacent blocks, examples containing fences |
| R content | Functions, comments, raw and multiline strings, empty and option-only bodies, suppression |
| Options | Verbatim header, continuations, zero/one/many separator lines, option-only and skipped chunks |
| Later `#|` | Ordinary comments after code or a separator, inside expressions, and string lookalikes |
| Document errors | Unrelated Markdown errors do not reject safely recognized blocks |
| Block rejection | Bad R beside good R in a clean document, unsafe prefixes, absent optional closers |
| Preservation | YAML, Unicode, byte-order mark, unsupported languages, prose spaces, no final newline |
| Endings | LF, CRLF, both mixed orders, explicit styles, no endings, ending-only edits, skipped blocks |
| Settings | Disabled default, enable switch, maps, case conflicts, invalid values, nested config reloads |
| CLI | Discovery, explicit files, stdin, check statuses, force, no-config, ignores and exclusions |
| Editors | Open/change/close, untitled, UTF-8/16/32, no range edits, cells, settings sync, custom associations |

For every successful formatting fixture, format the output again and require no changes.
Place a valid, poorly formatted R block beside malformed prose or containers, and confirm
that unrelated Markdown errors do not prevent safe edits. Keep incomplete-fence and unsafe-prefix
checks distinct from the accepted unsupported-dialect fixtures.
Cover CLI write, stdin, check mode, and editor requests.
Assert that unchanged gaps match the input after permitted line-ending conversion, with the
option separator included in the replacement range. Require that
re-extracting changed blocks yields the intended R. Validate string token values with the
existing parser/test utilities where possible; do not execute document chunks.

Run focused tests while implementing each layer. At completion run `just test --workspace`,
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and
`just gen-schema`, reviewing generated schema changes. Run the existing TypeScript type,
lint, build, and editor integration checks in `editors/code`. Exercise the existing macOS,
Linux, and Windows build coverage, including ARM targets, for the parser dependency.
Measure representative large and many-block documents plus release binary size before and
after; investigate a material regression rather than introducing a new benchmark framework.

Completion requires working indented executable chunks, shared CLI/editor output for the
same settings, quiet safe skipping, unchanged surrounding document text, consistent endings,
idempotence, passing regression checks, and documented parser limitations. A parser probe
alone does not complete the feature. Keep all implementation work uncommitted and ask before
creating a branch.

## Non-goals and accepted costs

- No general Markdown formatting; format R bodies and the blank line after leading cell options.

- Preserve only leading `#|` cell options verbatim; later `#|` lines follow R comment rules.

- No inline R formatting; whole code blocks provide a bounded formatting unit.

- No Markdown selection formatting; whole-document formatting is the supported editor action.

- Markdown, R Markdown, and Quarto share Biome Markdown extraction, with no second fence parser.

- Unsupported dialect syntax can expose stored examples or hide safe chunks, as accepted in
  the conversion plan; unrelated supported Markdown does not reject safe chunks.

- Invalid R and unsafe blocks can stay unformatted while check succeeds.

- Trust formatted R and prefix restoration without reparsing output; tests cover document
  preservation, accepting that an undiscovered reconstruction bug could reach users.

- Line-ending conversion may change bytes outside R, including skipped chunks.

- Keep the existing CRLF-anywhere automatic detection; its documented-rule mismatch is deferred.

- Accept the bounded parser and raw-content limits recorded in the conversion plan; do not
  add an alternate parser or an R option evaluator to recover those chunks.

- Custom editor extensions need editor file associations; Air does not manage arbitrary IDs.

- No general Rowan formatting adapter, Pandoc serializer, external formatters, or formatting of other languages.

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
