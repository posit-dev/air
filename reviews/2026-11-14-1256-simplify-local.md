# Simplify check: small Rust allocation and ownership cleanups

**Behavior:** Format embedded R with the same output and skipping rules, while avoiding
unnecessary temporary strings and repeated buffer growth.

**Scope:** Current Markdown work compared with
`79602040aa1fc609f864a0a04c82aa16640e7fd2`, the merge base with `origin/main`.
This scan targets small Rust improvements like the recent capacity and ownership changes.
It does not reconsider the parser choice, accepted q2 limitation, or removal of output
verification. Configuration, command-line, and editor integration are still future work in
the plan, so their absence is not a finding here.

**Size:** Production +491/−35 across four files, including the two new Markdown modules;
tests +867 across test source, fixtures, and snapshots; current implementation docs +633
across the crate README and plan; other +114/−8 across workspace dependencies, the lockfile,
and the new crate manifest. Excluded: the earlier rationale and review documents, and this
report. Line counts include untracked files.

**Verdict:** Proportionate, with three small improvements worth applying. Together they add
about five production lines across two files and need no new mechanism or test framework.
These are allocation cleanups rather than a line-count reduction. No behavior trade-off is
needed, and no speedup has been measured.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| `lib.rs:108–121`: rebuilding an ordinary R block | Part of 162 new lines | Adds cell options and document prefixes | Shrink the work: return the existing formatted string when neither addition is needed |
| `lib.rs:110`: empty replacement buffer | Same production file | Builds replacements that need options or prefixes | Shrink buffer growth: reserve at least the known formatted R length |
| `parse.rs:122–126`: temporary repeated spaces | Part of 295 new lines | Builds the document continuation prefix | Shrink allocations: build the final prefix in one pre-sized string |
| Remaining `lib.rs` formatting, options, suppression, assembly, and ending conversion | Same 162-line file | Owns document formatting and reconstruction | Critical: retains the actual formatting rules and checked assembly |
| Remaining `parse.rs` traversal, language recognition, extraction, and boundary checks | Same 295-line file | Finds safe R bodies without guessing at document structure | Critical: hides the document rules; the extracted-R builder already reserves its exact size |
| `comments_ext.rs`, `root.rs` | +34/−35 | Reuses skip-file recognition for standalone R and embedded blocks | Critical: shares existing behavior without a second directive parser |
| Tests, fixture, and three snapshots | +867 | Covers extraction, preservation, options, strings, endings, and repeated formatting | Critical: covers the same paths the proposed changes would use |
| `Cargo.toml`, `Cargo.lock`, `air_markdown/Cargo.toml` | +114/−8 | Registers the crate and pinned parser dependency | Critical: supports the chosen parser; no Rust allocation cleanup applies here |
| README and plan | +633 | Records the supported behavior and accepted limits | Critical context; no new documentation mechanism is needed |

## Same-behavior improvements

### 1. Reuse the formatted R string for an ordinary block

At `crates/air_markdown/src/lib.rs:108`, printing has already produced an owned `String`.
When there are no leading cell options and the document prefix is empty, the subsequent
loop only copies that string into another string.

Immediately after printing, use:

```rust
if header_len == 0 && block.prefix.is_empty() {
    return Ok(Some(formatted));
}
```

This removes the second string allocation, copying, and line-by-line walk for that case.
It still produces a replacement when needed; the final document comparison continues to
decide whether anything changed. Blocks that need options or prefixes retain the existing
construction path. This adds three production lines and saves no test lines.

The production entry point is `format_source()` at `lib.rs:35`, calling `format_block()` at
`lib.rs:45`. Eligibility, empty-code, parse-error, and suppression checks all occur before
this proposed return. Ordinary fences, strings, settings, and repeated-formatting tests
already cover the affected path.

### 2. Reserve the known R output size for remaining replacements

At `crates/air_markdown/src/lib.rs:110`, replace:

```rust
let mut replacement = String::new();
```

with:

```rust
let mut replacement = String::with_capacity(formatted.len());
```

The formatted string provides a useful lower bound without another counting pass. Options
and prefixes can still require additional capacity; this does not claim to reserve the
exact final size. It avoids growing from an empty buffer while copying known R output.
The line count is unchanged, with no test lines saved.

If improvement 1 is applied, this reservation serves only blocks that need reconstruction.
Do not count its benefit again for blocks that return the formatted string directly.
The same production entry point and `format_block()` call apply.

### 3. Build the continuation prefix without a temporary spaces string

At `crates/air_markdown/src/parse.rs:126`, the current expression builds a spaces string and
then copies it into the final prefix:

```rust
let prefix = format!("{prefix}{}", " ".repeat(indent));
```

Use one final buffer instead:

```rust
let mut continuation_prefix = String::with_capacity(prefix.len() + indent);
continuation_prefix.push_str(prefix);
continuation_prefix.extend(std::iter::repeat_n(' ', indent));
```

Move it into the existing `Block` field as `prefix: continuation_prefix`. This avoids the
temporary allocation when `indent` is nonzero and reserves the known final byte size.
It adds two production lines and saves no test lines. It reuses the same `repeat_n()` style
already used for extracted R source at `parse.rs:36`.

The production call chain is `format_source()` at `lib.rs:35`, `parse::blocks()` at
`lib.rs:42`, and `block()` at `parse.rs:82`. Existing parser-contract, indentation, container,
and tab tests cover this prefix construction.

## Changes I would leave alone

- Keep the options clone at `lib.rs:95`. The formatter context owns its options
  (`air_r_formatter/src/context.rs:25`). Its optional name lists use `Arc<[String]>`
  (`settings/src/sorted_strings.rs:21`), so cloning them shares their contents. Changing
  context ownership would be much larger than this scan calls for.

- Keep the remaining range clones in parser extraction and assembly validation. A
  `Range<usize>` clone copies two numbers and allocates nothing. Changing those interfaces
  just to remove the word `clone` would not improve the work being done.

- Keep `Vec::new()` where the number of blocks, lines, or continuation ranges is unknown.
  Unlike the replacement vector, these have no exact count already available. A preliminary
  traversal or arbitrary capacity would add work or guess at the right size.

- Keep the error, missing-node, prefix, and replacement-boundary checks. Removing them is a
  different correctness discussion, not a minor ownership or allocation cleanup.

- Keep the existing local language and skip representations. Filtering all non-R blocks
  earlier or streaming replacements during traversal would change the parser contract and
  tests; neither is necessary for these three improvements.

## Validation

Read both new production modules, the changed R suppression code, the Markdown tests and
fixtures, dependency changes, and relevant ownership definitions. Ran
`cargo clippy -p air_markdown -p air_r_formatter --all-targets -- -D warnings` successfully,
along with `git diff --check`. No implementation or tests were changed, and no timing or
allocation measurements were taken.

## Approved implementation

Davis approved all three improvements. Applied the direct return for formatted R without
cell options or document prefixes, reserved the formatted R length for remaining replacement
buffers, and built continuation prefixes in one buffer sized for the final contents.

**Size:** Five added production lines across `lib.rs` and `parse.rs`; no test, dependency, or
configuration changes. The plan gained one completed checklist item and no new mechanism.

**Verdict:** Proportionate after the approved changes. The existing buffers and formatting
paths handle all three improvements; no further cuts are needed within this scope.

Validation passed: `just test -p air_markdown` (28 passed, one known q2 regression disabled),
`cargo fmt -p air_markdown --check`,
`cargo clippy -p air_markdown --all-targets -- -D warnings`, and `git diff --check`.
