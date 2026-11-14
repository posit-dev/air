# Simplify check: final Markdown verification

**Behavior:** Format R blocks while preserving the surrounding document and the R text its
parser reads.

**Scope:** The final `verify()` pass and the data kept for it. The rest of the current diff
and the plan were read as context; this is not a full implementation review.

**Size:** Roughly 45–60 production lines across `lib.rs` and `parse.rs`, plus a 16-line
verification rejection test. Existing extraction, string, container, and preservation tests
also use the verification data. No configuration or dependency changes are proposed.

**Verdict:** Move final verification to tests. Remove one production mechanism and roughly
45–60 production lines or move them behind the test build, while retaining test coverage.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| Output parse and comparison in `parse.rs:117` | 21 lines | Detect changed block boundaries and incorrectly restored R | Move to tests: no demonstrated formatting input requires this runtime recovery |
| Expected text, identity comparison, and supporting records | Roughly 20–35 lines | Supply the final comparison | Move test-only data to tests; drop production expected-text construction |
| Rejection call in `lib.rs:68` | 4 lines | Silently discard changes after a failed comparison | Cut with runtime verification |
| Input parsing, block eligibility, prefix extraction, and assembly bounds | Existing mechanisms | Establish the source ranges and construct the document | Critical: retain these checks |

## Needs a decision

1. Remove runtime verification and retain output reparsing and extraction checks in tests.
   This removes a second whole-document parse and extraction for changed output, as well as
   expected-code allocations. It accepts that an undiscovered reconstruction bug could reach
   the user rather than silently leaving the document unchanged. The likelihood has not been
   measured, so this is a behavior trade-off, not a proven same-behavior cut.

Valid R alone does not guarantee safe Markdown: multiline strings can contain fence-looking
lines, and incorrect document prefixes could change their interpretation. However, the current
R string formatter preserves string contents apart from line endings, and the document
formatter retains fence lines and restores structural prefixes. No concrete input was found
in this inspection where that supported path requires final runtime rejection. This was a
source review; no new tests or exhaustive search were run.

The rejection test at `src/test.rs:403` supplies manually damaged output. It establishes what
the guard rejects, not that formatting can produce those outputs. The existing string,
container, surrounding-text, and repeated-formatting tests are better evidence for the actual
contract. Keep these and run the final comparison through a test helper where appropriate.

The earlier review called final verification critical because it checked reconstruction in
the real document. That explains its purpose, but does not establish that the production
mechanism is necessary. This review revises that recommendation.

## Approved removal and implementation result

Davis approved removing the check entirely and trusting the formatter. Removed `verify()`,
its rejection test, expected-code copies, identity comparison, saved fence and container
metadata, and the exported parser constructor. `parse()` now creates its own parser.
The test-only block-source helper lives in `test.rs`. The extraction/restoration test compares
restored source directly; it does not retain a verification helper.

**Size:** Production +5/−77 across two files, tests +40/−48, and 33 removed snapshot lines.
The README and plan were updated. Dependencies and unrelated changes are unchanged.

**Verdict:** Proportionate after removing one production mechanism; no further cuts needed
within this scope. The plan gained one completed checklist item and lost the final output
verification mechanism. No mechanisms were added.

| Contributor | Size | Serves | Verdict |
| --- | --- | --- | --- |
| `lib.rs` removal and simpler block result | +4/−21 production | Format and assemble without expected-code copies or rejection | Critical: remaining work constructs the output |
| `parse.rs` removal and owned parser setup | +1/−56 production | Parse input and extract blocks without verification metadata | Critical: remaining checks establish eligible blocks and ranges |
| Test updates and smaller parser snapshot | +40/−48 tests; −33 snapshot lines | Keep extraction, restoration, and document preservation coverage | Critical: covers actual formatting behavior without the removed guard |
| README and plan updates | Documentation only | Record the accepted behavior and removed mechanism | Critical: keeps the instructions consistent with the implementation |

Validation passed: `just test -p air_markdown` (27 tests),
`cargo clippy -p air_markdown --all-targets -- -D warnings`,
`cargo fmt -p air_markdown --check`, and `git diff --check`.
