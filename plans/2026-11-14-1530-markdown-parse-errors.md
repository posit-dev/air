# Report Markdown Parsing Errors

## Overview

When Air cannot parse a Markdown document, show a clear error instead of silently doing
nothing. Point to where parsing failed and explain that the document was left unchanged.
For a few common R Markdown chunk headers, add a short hint about supported syntax.

Use the existing Tree-sitter parser and Air's existing diagnostic tools. Both command-line
formatting commands fail on document parse errors. Editors underline the problem and list
it in Problems without showing popups.

## Checklist

- [ ] Return a parse diagnostic instead of unchanged success for a rejected document

- [ ] Find the first Tree-sitter error or missing token and preserve its source position

- [ ] Handle a reported parse failure even when recovery leaves no useful error node

- [ ] Add a local hint for common unsupported R Markdown chunk headers

- [ ] Test generic failures, header hints, and cases that must receive no hint

- [ ] Route document errors through the existing CLI diagnostic display

- [ ] Fail write and check commands, including named stdin, on document parse errors

- [ ] Publish editor diagnostics through the existing message path

- [ ] Clear editor messages after edits, successful formatting, close, and settings changes

- [ ] Extend the editor test client to receive diagnostic notifications

- [ ] Test source positions, unchanged input, CLI results, and editor message clearing

- [ ] Document error behavior and the limits of the parser's explanations

- [ ] Run focused tests and the simplify check

## Details

### The message users see

Use one primary message for a rejected document:

> Air could not format this document because its Quarto parser could not read this section.
> The document was left unchanged.

The location shows where parsing failed. It may not identify the original mistake, so do
not invent an explanation such as an expected closing token or invalid R Markdown syntax.
A valid R Markdown document can contain syntax Air's Quarto parser does not support.

Report one error per document, using the first error or missing token in source order.
This gives the user a place to start without listing errors caused by the parser's recovery.

### Shared parsing and formatting

Keep parsing, error selection, and header hints inside `crates/air_markdown/src/parse.rs`.
Callers should receive a ready-to-display diagnostic rather than inspect Tree-sitter nodes.

Reuse `biome_parser::diagnostic::ParseDiagnostic`, which supports a source range and hints.
Add a syntax-error case to `FormatError` and propagate it through `format_source()`. Keep
parser setup failures and unexpected formatter failures separate from rejected input.
Successful results remain `FormattedSource::Changed` and `FormattedSource::Unchanged`.

Use the existing parser package's `MarkdownTree::had_parse_error()` signal to include failures
that recovery can hide from the final tree. Find an `ERROR` or missing node for the location.
If the parser reports failure without a useful node, produce a document-level diagnostic.
Do not collect detailed parser logs or parse a second time just to explain the failure.

Use byte offsets in the exact source passed to the parser. Preserve zero-width locations
for missing tokens, including at the end of input. If an error covers several lines, limit
its displayed range to the first affected line. Do not rewrite or normalize input to obtain
a better error message.

Reject the whole document before extracting or formatting R. A rejected document receives
no code edits, option-separator changes, or line-ending changes.

### A small hint for familiar R Markdown headers

Add one narrowly scoped check for these common forms:

| Header | Reason for the hint |
| --- | --- |
| `{r setup}` | A traditional bare chunk label |
| `{r, echo=FALSE}` | Comma-style chunk options |
| `{r setup, include=FALSE}` | A label followed by comma-style options |

Only run the check when the selected error lies inside the opening attributes of a
parser-recognized fenced block. Inspect that opening line using simple string checks.
Require the R language token; do not confuse it with another language such as `racket`.

For a recognized form, keep the generic primary error and add:

> This looks like an unsupported R Markdown chunk header. Move the label and options into
> leading `#|` lines inside the chunk.

This is advice about a likely cause, not a second parser. If recovery cannot establish the
header context, omit the hint. Do not search the rest of the document for possible causes,
and do not add a growing list of guesses for other Markdown syntax.

The check only improves an existing parse error. It must never reject accepted documents,
change headers, or decide which blocks are formatted. Parser-supported attribute forms and
errors inside an R body must not trigger this hint.

### Command-line behavior

When Markdown files and named stdin are connected to the shared formatter, pass these
errors into the existing CLI error path. Reuse `FormatSourceError::Parse`,
`from_parse_diagnostics()`, and `print_format_diagnostics()` in `crates/air/src/`.
Attach the input path and original source so the console shows the affected line and hint.
Print user-facing errors through the existing `Console`.

| Situation | Result |
| --- | --- |
| Document parsing fails in write mode | Leave that file untouched; return `ExitStatus::Error` |
| Document parsing fails in check mode | Show the same error; return `ExitStatus::Error` |
| Named stdin cannot be parsed | Report to stderr, emit no formatted stdout, and return an error |
| Other discovered files are valid | Continue processing them using the existing command behavior |
| Markdown formatting is disabled or the file is excluded | Do not parse it or report document errors |

Reuse existing command dispatch and settings decisions. Markdown CLI and editor routing are
not yet implemented; connect these errors as those entry points are added, without creating
a separate dispatch path for diagnostics.

### Editor behavior

Show diagnostics after a whole-document formatting attempt. Return no edits when parsing
fails, publish an error with source `air`, and include the optional hint in its message.
Do not show popups or run Markdown checks continuously while the user types.

Use the existing `AuxiliaryEvent::PublishDiagnostics` path in `crates/lsp/src/main_loop.rs`.
Convert the diagnostic's source range using the document's existing line index and negotiated
UTF-8 or UTF-16 encoding. For a document-level error without a useful range, anchor the
message at the start of the document and make clear that no precise location is available.
Keep editor protocol details out of `air_markdown`.

Clear Air's Markdown formatting diagnostics when the document changes, formats successfully,
closes, or becomes ineligible through settings, exclusions, or file-kind changes. A successful
unchanged result also clears a previous error. Recheck on the next formatting attempt.
Reuse existing document events and versions; no background jobs or diagnostic cache are needed.

The editor test client currently reads only command responses. Extend it just enough to
receive diagnostic notifications as well, preserving response matching by request ID.

### Tests and completion

| Area | Cases to cover |
| --- | --- |
| Generic error | Unsupported prose or a missing token produces one clear diagnostic |
| Header hints | All three header forms above receive the hint |
| No false hints | Accepted headers, other languages, errors in bodies, and unrelated header examples |
| Uncertain recovery | A generic error remains available when no header context or useful node exists |
| Source positions | Unicode, LF, CRLF, indented containers, zero-width spans, and end of input |
| Preservation | Rejected input remains byte-for-byte unchanged |
| CLI | Write, check, named stdin, mixed valid/rejected files, and disabled or excluded input |
| Editors | Problems entry, underline, no edits, no popup, and clearing at each listed event |
| Existing formatting | Valid Markdown and standalone R keep their established behavior |

Use `just test -p air_markdown --lib` and the relevant CLI integration and LSP tests.
Snapshot the user-facing messages, and test the editor notification path rather than only
its conversion helper. Manually check the underline and Problems entry in VS Code and
Positron, including format-on-save.

Finish when every document rejected during formatting produces a visible error, the common
header hints are accurate, failed input stays untouched, and old editor messages clear.

## Non-goals and accepted costs

- Most errors receive a generic explanation; exact Quarto error codes and repair advice are not needed.

- Header advice is limited to recognizable local cases; uncertain cases keep the generic message.

- Use the existing parser dependency; no new Quarto diagnostic crates or upstream work are required.

- Invalid embedded R and parser-accepted unclosed fences keep their existing block-skipping behavior.

- Inline R formatting and general Markdown formatting are outside this error-reporting work.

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
