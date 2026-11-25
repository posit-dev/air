# Add Quarto Support to Air

## Overview

Expose the existing `air_markdown` formatter through Air's command line and editors.
Formatting is opt-in for `.md`, `.Rmd`, `.rmd`, `.qmd`, and `.Qmd`.
Format R bodies while preserving surrounding text apart from whole-document line endings.

## Checklist

- [x] Implement shared Biome extraction, R formatting, and document assembly

- [x] Add document snapshots, repeat-formatting checks, and focused line-ending tests

- [x] Add `format.markdown` with a false default and regenerate the schema

- [ ] Share file-kind resolution across discovery, paths, stdin, and editors

- [ ] Test nested settings, exclusions, force, no-config, and disabled support

- [ ] Connect CLI write, check, named stdin, and parse-error diagnostics

- [ ] Store editor language IDs and distinguish R parses from Markdown text

- [ ] Connect whole-document formatting and guard selection and R-only requests

- [ ] Report editor parse errors without popups and clear stale diagnostics

- [ ] Preserve editor ending information and support ending-only edits

- [ ] Update editor selectors without changing Markdown indentation settings

- [ ] Test editor changes, settings reloads, encodings, untitled files, and notebook cells

- [ ] Document setup, configuration, check behavior, and known limits

- [ ] Run workspace/editor checks, release builds, and size/performance comparisons

- [ ] Run the simplify check and confirm CLI/editor results agree

## Details

### Current formatter

`crates/air_markdown` owns extraction and reconstruction; callers supply text and resolved
R options. Biome uses the workspace pin, initial YAML support, and default non-GFM/non-MDX
parsing. Extraction requires real fence tokens and uses original source offsets.

| Case | Current behavior |
| --- | --- |
| Executable R and ordinary R | Format; recognize ASCII case variants, labels, and comma options; skip Pandoc class headers such as `{.r}` |
| Leading `#\|` options | Preserve text; normalize prefixes and leave one blank line before nonempty code |
| Later `#\|` lines and engine settings | Ordinary R comments; engine settings do not change eligibility |
| Invalid R, missing closers, or inconsistent body prefixes | Skip that block quietly |
| Markdown parse errors | Reject the whole document with Biome diagnostics before formatting any chunks |
| Skip-file directives | Preserve R code; document prefixes and option separators can still normalize |
| Empty and option-only bodies | Normalize prefixes and remove extra blank lines without adding code |
| Formatter/printer failures | Return errors; corrupt internal ranges assert or panic through slicing |

Preserve fence/header text, initial YAML, BOMs, prose spacing, and final-newline presence.
Normalize LF/CRLF throughout successful output, including skipped content. R width excludes
list/quote prefixes. Keep automatic detection unchanged: CRLF anywhere selects CRLF.
Do not reparse output or add repair loops.

Derive the body prefix from the opening fence, replacing list markers with spaces. Fences
starting on a list item line must keep working. Strip that exact prefix from each body line;
blank lines may contain only a shortened prefix. Preserve line endings and R string contents.
Use the same prefix when rebuilding the block, without measuring indentation or tab widths.

The [crate README](../crates/air_markdown/README.md) and
[fixture map](../crates/air_markdown/tests/FIXTURES.md) describe current support and gaps.
Snapshots check complete output and unchanged second formatting. Focused unit tests check
mixed endings, the quoted-list CRLF regression, and missing final newlines.

### Settings and discovery

```toml
[format]
markdown = true
```

`format.markdown` defaults to false and applies everywhere. It enables formatting R code blocks
in Markdown, R Markdown, and Quarto files with the exact suffixes `.md`, `.Rmd`, `.rmd`,
`.qmd`, and `.Qmd`. Keep existing R file recognition unchanged.

Resolve file kind once in `workspace` using each file's effective settings. Preserve nested
configuration replacement rules, ignores, and exclusions. Include the five Markdown suffixes
in discovery when enabled. When Markdown is disabled, skip these files unless the CLI uses
`--force`. Forced CLI input uses R when Markdown is disabled or the file kind is unknown.
When Markdown is enabled, `--force` still formats recognized Markdown as Markdown.
`--no-configuration` uses the disabled default.

### Command line

Route paths and `--stdin-file-path` through the shared formatter; the stdin path need not exist.
Keep reads, writes, diagnostics, and exit statuses in the CLI. Disabled or excluded Markdown
stdin passes through unchanged in write mode; retain the existing excluded-input check behavior.

Check mode fails when output would change, including ending-only changes. Skipped blocks alone
do not fail it. Markdown parse errors leave input untouched and fail write/check; named stdin
emits no formatted stdout. Use existing console diagnostics with the original source and path.

### Editors

Store the `didOpen` language ID and distinguish R parses from Markdown text. Resolve file kind
and settings on each request. Use language IDs for untitled documents and retain the existing
R fallback. A Markdown ID never enables a custom file extension or bypasses `format.markdown`.
Parse Markdown when formatting, without a second incremental parse cache.

Use `air_markdown` for whole-document requests. Return no edits for unchanged text or Markdown
selections; guard R-only inspection requests. Preserve plain R and notebook-cell behavior.
Publish Markdown parse diagnostics without popups; clear them after edits, successful formatting,
close, or settings changes that make the document ineligible. Do not add obsolete header hints.

Retain original ending information across edits. Use a whole-document replacement for ending-only
changes when needed; preserve UTF-8/16/32 positions and avoid double CRLF conversion.
Keep document indentation separate from R options and guard `syncFileSettings` accordingly.

Verify language IDs before updating VS Code/Positron activation and selectors for Markdown,
Quarto, and R Markdown, including untitled files.
Preserve Quarto's cell formatter and user defaults; review initialization's `quarto.quarto`
choice. Update existing editor guides and Zed registration where supported.

### Validation

Test CLI write/check/stdin, configuration precedence, errors, and disabled/excluded files.
Cover all five supported suffixes and reject other spellings such as `.RmD` and custom extensions.
Test editor eligibility changes, diagnostic clearing, encodings, and ending-only edits.
Add a focused Markdown parse-rejection test.
Keep document snapshots and byte-level ending checks; do not execute R chunks.

Run `just test --workspace`, `cargo fmt --all --check`, workspace Clippy with warnings denied,
and `just gen-schema`. Run existing editor type/lint/build/integration checks. Exercise existing
macOS/Linux/Windows release coverage, including ARM, and compare representative formatting time
and release binary size. Completion requires matching CLI/editor output and documented limits.

## Non-goals and accepted costs

- No general Markdown, inline R, other-language, or Markdown selection formatting.

- No custom Markdown extensions; the five supported suffixes cover the supported formats.

- Use one Biome parser; no fallback parser, Rowan adapter, or formatter registry.

- Require exact body prefixes; uneven spacing and equivalent tabs/spaces skip the whole block.
  Shortened blank prefixes remain supported without interpreting Markdown indentation rules.

- Unsupported metadata, definition lists, and footnotes can expose examples or hide chunks.

- Math/TeX fence examples have no extra protection; nine wanted cases remain inactive.

- Biome's quoted-list/tab bug can skip chunks; its nested-list bug can reject a document.

- HTML without separating blank lines can hide chunks. Passing examples imply no full dialect support.

- Invalid R and unsafe blocks can remain unformatted while check succeeds; endings may still change.

- Keep accepted gaps under `tests/failing/`; restore each only after checking its wanted output.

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
