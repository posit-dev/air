# Simplify check: replacement line endings

**Behavior:** Keep the same Markdown output while letting the R formatter print the requested
line endings directly. Copy completed replacements without converting their endings again.

**Size:** Scoped to `format_block()`, `assemble()`, and `push_with_line_ending()` in
`crates/air_markdown/src/lib.rs`, about 100 existing production lines. The proposed change
saves roughly two production lines; tests need no new mechanism. Documentation needs to
describe where conversion happens. Excluded: the rest of the uncommitted Markdown feature,
dependencies, and existing R suppression changes. At review time, no implementation or test
changes were made, and no tests were run for this proposal.

**Verdict:** Slightly simpler. Remove the forced LF setting and the line-by-line conversion
of completed replacements. Keep conversion for original document text and cell options.
No new mechanism is needed.

| Contributor | Serves | Verdict |
| --- | --- | --- |
| Forced LF in `format_block()` | Gives assembly uniform R endings | Cut: use the caller's resolved options directly |
| Cell-option copying and separator | Preserves option text and adds a blank line | Critical: convert copied option endings with the existing helper and use the requested ending for the separator |
| Prefix restoration | Restores the surrounding quote or list on each R line | Critical: splitting on `\n` retains a preceding `\r`, so it already works with CRLF output |
| Replacement conversion in `assemble()` | Converts generated R and preserved options together | Cut: completed replacements can use `output.push_str(&replacement.text)` |
| Gap conversion and its helper | Applies the setting to prose, fences, and skipped blocks | Critical: original text may still have LF, CRLF, or mixed endings |

## Same-behavior cut

Use the existing R formatter line-ending option at `lib.rs:95`, then append completed
replacements directly at `lib.rs:141`. These are both reached from `format_source()` at
`lib.rs:35`. While building a replacement, normalize each preserved option line with
`push_with_line_ending()`, and use `options.line_ending().as_str()` for the separator.
No separate `push()` wrapper is necessary; `String::push_str()` already does the job.

This saves roughly two production lines and removes a second line-by-line walk of generated
R during assembly. It moves option-line conversion earlier without removing it. Existing
mixed-ending, option-preservation, container, string, and repeated-formatting tests should
validate the change when implemented. No timing measurements were taken.

## Approved implementation

Davis approved the change. R formatting now uses the caller's options directly. Preserved
option lines use the existing ending helper while building each replacement, and the
separator uses the requested ending. Assembly appends completed replacements with
`String::push_str()`.

**Size:** Two fewer production lines in `lib.rs`; no test changes. The README and plan now
describe the direct replacement path. No dependencies or other configuration changed.

**Verdict:** Proportionate after applying the same-behavior cut above. No new mechanisms were
added, and finished replacements no longer pass through assembly's line-ending conversion.

Validation passed: `just test -p air_markdown` (28 passed, one known q2 regression disabled),
`cargo fmt -p air_markdown --check`,
`cargo clippy -p air_markdown --all-targets -- -D warnings`, and `git diff --check`.
