# Add Quarto Support to Air

## Overview

Let Air format R code blocks in Markdown, R Markdown, and Quarto from the command line and
from editors. Users opt in with `format.markdown = true`. Air keeps the surrounding document
text and applies the chosen line endings to the whole file.

## Where the branch stands

Reviewed through `2e551cb9` on `feature/q2`.

- [x] Build the Biome-based Markdown formatter and cover its output with snapshots

- [x] Match exact block prefixes and trim only the added prefix on empty output lines

- [x] Add the opt-in TOML setting, generated schema, and schema snapshot

- [x] Build the default include patterns and extension map from the effective settings

`format.markdown` is still a setting in `air.toml`. Loading it now builds two things Air
can use directly. `DefaultIncludePatterns` decides which filenames to pick up, and
`ExtensionMapping` says whether a filename uses the R or Markdown formatter. The separate
internal `Markdown` setting type was removed. `SourceLanguage` names the two formatters.

The CLI walker and named stdin already use the new include patterns. Both still run the R
formatter on everything they accept. A named `.qmd` stdin input with an R fence currently
fails with an R parse error when Markdown is enabled. The editor also still parses every open
document as R. The next step is to use the extension map in the CLI, then in the editor.

## Checklist

### 1. Finish the command line

- [x] Use `SourceLanguage` in the existing CLI formatter for paths and named stdin

- [ ] Test discovery, opt-in and force behavior, write and check, and parse errors

### 2. Finish the language server

- [x] Store the editor language ID

- [x] Resolve Markdown eligibility from current settings for each formatting request

- [x] Connect whole-document formatting and guard selections and R-only requests

- [x] Preserve Markdown line endings through document changes and formatting edits

- [ ] Test saved and unsaved tabs, settings reloads, Unicode positions, and R notebooks

### 3. Connect editors and verify the release

- [x] Update editor activation and selectors and keep Markdown indentation independent

- [x] Make project setup choose Air for Quarto on save when the folder opts in

- [ ] Investigate what needs to change for the Zed extension if anything

- [ ] Document setup, command-line behavior, and known limits

- [ ] Run workspace and editor checks and compare CLI and editor output

- [ ] Check release builds, binary size, and formatting speed, then run the simplify check

### 4. Questions Davis came up with ad-hoc

- [ ] Test `--force` with `markdown = false` behavior with `foo.qmd`

- [ ] If we format `.md` by default, `README.md` needs to be special cased if it looks generated

- [ ] Support `fmt: skip` or `fmt: off/on` html comments

- [ ] Test bulleted list GFM support

- [x] Test `include` matching folder with air integration test

## Details

### What the formatter already does

`air_markdown` takes text and resolved R options. It uses the workspace's pinned Biome parser
with initial YAML frontmatter enabled and GFM and MDX disabled. It requires real opening and
closing fences and uses their positions in the original input. [Formatter README](../crates/air_markdown/README.md)

| Input | What Air does |
| --- | --- |
| Plain `r` and executable `{r}` fences | Match ASCII case variants. Accept labels and comma options in braces. Skip Pandoc class headers such as `{.r}`. |
| Leading `#\|` lines | Preserve their text and add one blank line before nonempty code. Treat later `#\|` lines as ordinary R comments. |
| Empty or option-only bodies | Normalize the document prefix and drop extra blank lines. |
| Invalid R, missing closing fence, or inconsistent prefix | Skip the block quietly. |
| Skip-file directives | Preserve the R code. The document prefix and option separator can still change. |
| Markdown parse errors | Reject the document before formatting any blocks. |
| Unexpected R formatter or printer errors | Return an error to the caller. |

For a fence on a list item line, Air replaces the list marker with spaces to get the expected
prefix. Every body line needs that exact prefix. Blank lines can have a shortened prefix,
such as `>` in place of `>   `. When printing a blank line, Air drops trailing spaces and tabs
from the added prefix. It preserves whitespace printed by the R formatter, including whitespace
inside strings. Air subtracts the document prefix from the configured line width, counting tabs
at four-column stops. R gets at least one column for formatting.

Successful formatting keeps fence and header text, initial YAML, BOMs, surrounding prose, and
whether the document ends with a newline. It normalizes LF or CRLF across the entire document,
including skipped blocks. With `line-ending = "auto"`, any CRLF in the input selects CRLF.
The [fixture map](../crates/air_markdown/tests/FIXTURES.md) records the syntax covered by the
snapshots, repeat-formatting checks, and cases that still fail.

### Settings and the command line

```toml
[format]
markdown = true
```

The default is `false`. With the setting on, the supported suffixes are exactly `.md`, `.Rmd`,
`.rmd`, `.qmd`, and `.Qmd`. Keep the existing `.r` and `.R` behavior. Use one list of Markdown
suffixes to drive inclusion and formatter choice. Use the map's extension rules for both.
For example, treat a basename of just `.md` as unknown, since it has no `Path::extension()`.

Keep the walker, nested `air.toml` replacement rules, ignore rules, and exclusion checks.
Resolve the formatter using the same effective settings that admitted the file or stdin path.
A named stdin path can be missing from disk. Use the existing CLI source helper for both
formatters so paths and stdin share the same change detection and error handling.

| Input | Expected behavior |
| --- | --- |
| Supported Markdown with the setting on | Use the Markdown formatter, including with `--force`. |
| Supported Markdown with the setting off | Skip ordinarily. With `--force`, use the R formatter. |
| Unknown suffix, such as `.RmD` or `.txt` | Skip ordinarily. With `--force`, use the R formatter. |
| `--no-configuration` | Use factory settings, so Markdown is off. The same force rules apply. |
| Excluded input | Keep the existing behavior for paths and stdin. Skipped stdin passes through in write mode and succeeds in check mode. |

A check fails if formatting would change the output, including line endings. A skipped block
alone does not cause failure. On a Markdown parse error, use the existing console diagnostics
with the original source and path. Keep the file untouched and leave stdout empty for named
stdin. Use the nested-list parse failure from the Markdown fixtures to test this through the CLI.
Cover all five suffixes and test a nested config that turns off a parent's opt-in.

### Formatting in the editor

Use the extension map for saved Markdown documents. Use the editor's actual language ID for
unsaved Markdown, R Markdown, and Quarto tabs. Check whether the resolved map supports Markdown
before formatting an unsaved tab. Reuse the existing rule for choosing settings for unsaved
tabs, which uses the workspace when exactly one is open and falls back to Air's usual defaults
otherwise. A Markdown language ID on a saved file with an unsupported suffix never enables it.
Preserve the R language-ID fallback for `.Rprofile`, `NAMESPACE`, unsaved R, and R notebook cells.

Keep Markdown as text and parse it on a whole-document format request. Keep the existing R
parse for R documents. Apply the current exclusions and settings at request time so an open
tab picks up changes to `air.toml`. Return no edits for Markdown selections. Guard R-only
requests such as syntax and format tree views. Use Air's R settings for chunks and keep the
editor's Markdown indentation out of them. Limit R indentation updates from `syncFileSettings`
to R documents.

Keep the actual Markdown line endings when opening the document and applying changes. A single
LF/CRLF preference cannot tell Air which endings are present in a mixed file. Use the same
line-ending choice as the CLI and reuse the editor's edit helpers where they fit. Send a
whole-document replacement if changing endings requires one. Check early that VS Code and
Positron apply ending-only edits, since an editor may normalize inserted text to its current
line endings. Verify UTF-8, UTF-16, and UTF-32 positions with CRLF and non-ASCII text. Preserve
the plain R edit and notebook-cell behavior.

If formatting finds a Markdown parse error, show it in the editor's Problems view and return
no edits. Use the existing diagnostic sender with the document version. Clear the error after
an edit, successful formatting, close, or a settings change that makes the document ineligible.
Keep diagnostics tied to the formatting request.

### Editor setup and release checks

Verify the actual language IDs in VS Code and Positron before expanding activation and document
selectors. Keep the existing R notebook-cell selector. Update Zed registration where its
language support allows it. Document how to select Air for whole-document formatting and how
Quarto users can still choose the Quarto extension's cell formatter.

When Air initializes a VS Code or Positron workspace folder, select Air as the Quarto
format-on-save provider if the folder's effective settings enable Markdown. Keep the existing
Quarto provider choice when the setting is off. Have the setup command ask the running Air
server for the folder's opt-in after creating or finding the config. Resolve it through Air's
config reader so both `air.toml` and `.air.toml` work and setup can see a newly created file.
Retain the existing setup behavior with older Air binaries that cannot answer the request.

This is a folder-wide choice. A nested config can opt individual files out of Air formatting.
If Air is the selected provider, those files will get no format-on-save edits from Air.
Document how to select Quarto's provider again and that changing `air.toml` later changes
eligibility without rewriting the editor setting. Fix the fixture map's link to the removed
quoted-list issue draft when updating the docs.

Run `just test --workspace`, the existing formatting and Clippy checks, and `just gen-schema`.
Run the editor type, lint, build, and integration checks. Compare CLI and editor output for the
same settings using a document with nested R blocks, non-ASCII text, and mixed line endings.
Use the existing macOS, Linux, and Windows release builds, including ARM, and compare binary
size and representative formatting speed against the branch base.

## Non-goals and accepted costs

- Air formats fenced R bodies. Inline R, other languages, general Markdown formatting, and
  Markdown selection formatting stay outside this work.

- Custom file extensions stay outside this work. Use the existing extension map and one Biome
  parser without a second parser, a formatter registry, or an output repair loop.

- Inconsistent prefixes can leave an entire block untouched. Tabs and spaces match literally.
  Skipped blocks can still see a line-ending change, and a check can pass with skipped R code.

- Later metadata, definition lists, footnotes, math, raw TeX, and some HTML can hide chunks or
  expose fence examples. A Biome quoted-list/tab bug can hide a chunk, and another nested-list
  bug can reject a document. Keep the wanted outputs under `tests/failing/` until the formatter
  can produce them.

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
