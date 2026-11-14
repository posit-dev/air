# Simplify check: per-block replacement checks

**Behavior:** Format safe R chunks without changing their document boundaries or the R text
that Quarto reads from them.

**Scope:** The per-block probe in `air_markdown`, its parser-facing fields and argument, and
the existing final document verification. The rest of the Quarto implementation is excluded.

**Size:** About 45 production lines across two files; no permanent test changes; this report
is the only added documentation; no manifest, dependency, or script changes.

**Verdict:** Could be about 24 production lines smaller, with one added regression test.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| Standalone replacement probe in `src/lib.rs:150` | 19 lines | Reject one candidate before assembling the document | Shrink: the final verification already checks safety, and the probe can reject valid chunks |
| Parser argument and `Block.fence` / `Block.closer` fields | About 5 removable lines | Supply the standalone probe | Shrink with the probe; formatting a block no longer needs a Tree-sitter parser |
| Final verification in `src/lib.rs:188` | 21 lines | Check the actual document's fences, language, containers, and extracted R | Critical: it sees the real container prefixes and protects reconstruction correctness |

## What the two messages mean

The “unsafe replacement” branch runs when parsing the standalone probe reports an error or
missing node. The “fence collision” branch runs when that probe has a different number of
blocks, no closing fence, or different extracted text. Both describe failures of the same
additional parse, rather than two independent safety mechanisms.

Ordinary R expressions do not normally generate fence lines. A multiline ordinary or raw
string can contain backticks, but the current R string formatter preserves those contents
apart from the already-resolved line endings. This makes a new formatting-induced collision
unlikely. The final document check would also catch one if it happened.

The useful distinction is recovery granularity: the standalone probe can reject one block
and still format others. The final check rejects all changes when the assembled document
fails verification. Removing the probe retains document safety but gives up that preliminary
attempt to salvage other blocks in the unusual failure case.

## Confirmed false positive

This valid document reproduces a problem with the standalone probe:

`````markdown
  ```{r}
  x = r"(before
    ```
  after)"
  y=1
  ```
`````

The line inside the raw string has four spaces before its backticks, so the real document
does not treat it as a closing fence. Extracting R removes the opening fence's two spaces,
leaving two spaces before those backticks. The probe uses an unindented opening fence and
therefore treats the same line as a closer.

A temporary test confirmed all of the following:

- The original document parses cleanly and contains one R block.

- The per-block check rejects its replacement, so `y=1` stays unformatted.

- Reconstructing the real document with `y = 1` passes the existing final verification,
  including exact extraction of the intended R.

The temporary test was removed after the review. Production code is unchanged.

## Approved simplification

Remove the standalone probe and its parser argument and fence-only fields. Keep the final
document verification. Add the example above as a formatting regression test.

This saves about 24 production lines and removes a parser dependency from `format_block()`.
It also avoids one probe string, one parse, and one block extraction for each eligible R
block. The final check still rejects an unsafe document. The accepted cost would be leaving
the whole document unchanged in an unusual replacement failure, rather than trying to keep
other blocks' edits. Davis approved this trade-off, which is now recorded in the plan.

## Implementation result

Removed the standalone probe, its string allocation and parse, the parser argument to
`format_block()`, and the two fence-only fields. Moved final verification into `parse.rs`
and made its identity helper private. The result is 28 fewer production lines across the
two modules, with an 11-line regression test covering both ordinary and raw strings and a
neighboring R block. There are no new production mechanisms.

The final document verification remains the single replacement check. Its existing tests
still cover altered fences, changed containers, incorrect extracted R, and parse errors.
The simplification is proportionate after these cuts; no further decision is required.
