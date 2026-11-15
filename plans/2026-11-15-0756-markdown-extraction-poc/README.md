# Markdown Extraction Investigation

## Result

Use **pulldown-cmark 0.13.6** to identify fenced code blocks and their effective contents.
Keep Air's R formatting and document assembly. Preserve quotes and ordinary lists.

Davis selected this approach after seeing the POC results. Davis also accepted skipping
footnotes, definition lists, headers containing backtick expressions, closing fences with
trailing tabs, and chunks with explicit engine overrides. Unsupported chunks remain quiet,
with trace reasons to be added in the production implementation. Keep the existing
Markdown parsing-error plan on disk; it is not part of this replacement work.

The production replacement is implemented in `crates/air_markdown`. Its permanent fixtures
and unit tests now carry the investigation's behavior and preservation checks. The old
standalone workspace, copied formatter, scanner, feature switches, and comparison script
have been retired: rerunning them against the migrated formatter would no longer reproduce
the original q2 comparison.

The results below describe the historical experiment. Keep `cases.json`, `results.json`, and
`RESULTS.md` as recorded evidence. [The fixture map](FIXTURES.md) accounts for all 119 named
cases, including six shared CRLF references and the three accepted mismatches.

## Evidence

| Check | Result |
| --- | --- |
| Original production tests before the experiment | 28 passed; one known q2 regression skipped |
| Unmodified active tests against the first permissive adapter | 25 passed; three intended behavior changes |
| Unmodified active tests against the small scanner | 18 passed; ten failed |
| Final permissive POC tests | 33 passed; none skipped |
| Named document cases | 119 |
| Permissive POC matches to the broader formatting goal | 116 of 119 |
| Small scanner matches to the same goal | 90 of 119 |
| Original q2 matches to the same goal | 71 of 119 |
| Named outputs stable after one formatting call | 119 of 119 for every candidate |
| Generated string-preservation combinations | 54 |
| Generated incomplete or mixed document inputs | 2,000; no panic or second formatting change |
| Clippy on the permissive POC, all targets, warnings denied | Passed |

The three remaining permissive-parser mismatches are accepted skips: two opening headers
containing backtick expressions and one closing fence with a trailing tab. The Rust matrix
test explicitly requires these inputs to stay unchanged. It does not silently update their
broader desired output. See [the full matrix](RESULTS.md), [inputs](cases.json), and
[exact outputs](results.json).

These are deliberately chosen examples, not a sample of real-world document frequency.
A match can mean either formatting eligible R or correctly preserving an ineligible example.
The numbers do not establish complete Pandoc compatibility or an estimated success rate.

## What was tried

### The original q2 implementation

The comparison invokes the branch's actual `air_markdown::format_source()`. It is not a
reimplementation of q2 behavior. The pinned grammar is
`409c79e7cdf8226c255b59304283f7176416696e`.

Traditional R Markdown labels and comma options reject the entire document. Unsupported
attributes, some prose constructs, tilde fences, and footnotes can also prevent independent
valid R chunks from formatting. A closer at end of input without a newline is skipped.
Quarto's current documentation explicitly permits comma-style options, so the header problem
also affects valid Quarto input.

### A small line scanner

The experimental scanner adapted Ruff's general approach: consume a whole fence before looking
for another, match marker type and sufficient length, and preserve opening header text.
It also recognizes leading YAML metadata and removes the opening fence's indentation rather
than the body's minimum indentation. That last change is deliberate: meaningful R string
spaces must survive extraction.

This is an independent experimental adapter, not Ruff's source copied verbatim. It does not
implement Ruff's suppression directives or Python console handling. It is scoped to simple
whitespace-prefixed fences. Its nested-container failures are evidence against choosing
that scope for Air, not a claim that a more elaborate scanner cannot handle containers.

The small scanner misses quoted and listed chunks. Worse, a list fence it does not recognize
can make a closing fence look like a new opener and hide a later independent R chunk. The
`list then independent chunk` case demonstrates this. Whitespace trimming alone is therefore
insufficient even if we agree to leave some nested chunks unformatted.

It also mistakes fence-looking text in HTML comments, raw HTML, display math, and raw TeX for
formatting candidates. Top-level metadata handling does not cover later YAML or TOML blocks.
Adding all of these rules would move it toward maintaining our own document parser.

### A permissive parser

The permissive adapter used fenced-block events, source offsets, and code text events.
Ordinary labels and chunk options stay uninterpreted after recognizing the R language.
This accepts complex quoted captions and R expressions without evaluating or rewriting them.

Text events identify exactly which prefixes belong to the document. A zero-width event may
supply spaces left after a partially consumed tab; the adapter records those spaces
separately. It retains the existing borrowed `Line` records and original body ranges.

The POC initially used cached version 0.13.0, then downloaded and reran against 0.13.6.
Both versions skip the tested closing fence with a trailing tab. The final manifest and
lockfile pin 0.13.6. This is a dependency limit, not an intentional Air closing-fence rule.

## Detailed findings

### Chunk headers

Plain `r` and `R`, executable braces, bare labels, comma options, quoted captions containing
braces, and option expressions work. Pandoc `.r` classes work before or after IDs and after
simple key/value attributes. The first class determines the language.

`racket`, `ruby`, `r.foo`, raw-format attributes such as `{=r}`, and an unrelated executable
language followed by `.r` do not become R. Quoted attribute values containing `.r` also do
not select R. Headers are copied from the source, never rebuilt.

CommonMark forbids backticks in backtick-fence opening info strings. Consequently, these
otherwise useful knitr headers are skipped:

~~~~text
```{r, fig.cap = `caption`}
x=1
```
~~~~

Tilde fences do not have that CommonMark restriction; the accepted limit concerns openings
that the selected parser does not recognize safely. Air should not add a second fence
parser to rescue rejected opening headers.

An explicit `engine` option can select a different language despite an R-looking header.
The POC conservatively skips any detected override, including `engine="R"`, and leading
`#| engine:` options. Its header check also skips a caption containing `engine=python`.
This is an intentional conservative false skip, recorded in the matrix. Production should
keep this rule small; it should not evaluate option expressions or resolve runtime engines.
Dynamic options, templates, and global knitr state are not resolved by this POC.

### Fences and incomplete input

Backticks, tildes, longer matching closers, and closers followed by spaces work. Real closers
at end of input work without adding a final document newline. Short, mismatched, annotated,
and form-feed-suffixed closers do not count as a valid close. Unclosed blocks stay unchanged.

An outer non-R or unlabeled code fence consumes its whole body. An R-looking example inside
it is not rediscovered. Fence-looking lines inside R raw strings are tested with a longer
outer fence. An unclosed quote chunk can stay unchanged while a later independent chunk
formats; the parser supplies the container boundary.

A trailing tab on a closer remains an accepted skip at version 0.13.6. That parser treats
the line as body content, so the adapter correctly refuses to assume it has a real closer.

### Containers and strings

The existing container output snapshot and extraction snapshot both pass unchanged.
Quotes, nested quotes, ordered and unordered lists, nested lists, quote/list combinations,
tabbed list continuations, Quarto divs, and callouts work in the tested forms.

Document indentation is taken from parser-confirmed extraction, not inferred from the
least-indented R line. New output lines use the opening container's continuation prefix;
list markers become continuation spaces. Footnotes and definition lists are recognized
as unsupported ancestors and left alone. A root-level four-space-indented example is an
indented code block, not an executable fence, and is preserved.

The 54 generated combinations cover nine container prefixes, three normal/raw string
bodies, and LF/CRLF inputs. They compare R string token text against the independently
specified original R program, before and after reconstruction. They also require the next
formatting request to return unchanged. The old quoted-list CRLF regression passes with
both LF and CRLF output settings.

### Metadata and raw content

Leading YAML, BOM-prefixed YAML, later YAML, a second YAML block, and TOML metadata preserve
fence-looking values. HTML comments, script blocks, and preformatted HTML examples remain
unchanged while an independent R chunk formats.

The parser alone does not protect fence-looking text inside the tested display-math and
raw-TeX examples. The POC adds a small source-line exclusion rule for standalone `$$`,
standalone `\[` / `\]`, and line-leading `\begin{...}` / `\end{...}` environments.
These regions are copied through rather than formatted. Same-named nested TeX environments
are counted so an inner close does not end the outer region early.

This rule ignores markers inside parser-confirmed code, HTML, and metadata regions.
Otherwise a string containing `\begin{verbatim}` could suppress later unrelated code.
Tests cover those lookalikes. Unclosed raw regions conservatively suppress the remainder.
Ordinary math or TeX without an embedded fence does not prevent later chunks from formatting.

This is a bounded exclusion rule, not a complete TeX or math parser. Same-line TeX bodies,
custom macro rules, altered Markdown extensions, and arbitrary Pandoc container combinations
have not been established. Do not extend the POC's passing cases into a general claim of
Pandoc compatibility. Keep the exclusions under review as production code is written.

### Formatting and preservation

The unchanged formatter still preserves leading `#|` options, adds the existing blank-line
separator, skips invalid or suppressed R, uses resolved R settings, and assembles checked
body replacements. Later `#|` lines remain ordinary comments. Existing table, persistent
line-break, line-ending, surrounding-text, and multiline-string tests pass.

Unrelated document syntax no longer causes whole-document rejection. The two old tests
requiring q2 errors or missing nodes to reject everything were replaced with tests requiring
a safe neighboring chunk to format. The end-of-file closer expectation was also updated.
No other original active formatter expectations were weakened.

The experiment did not trace every new skip path; the production replacement adds those reasons.
No CLI, language-server, configuration, or editor integration was added. No document R code
was executed. There are no release-performance, release-size, or cross-platform results.

## Run the permanent checks

Run from the Air repository root:

```sh
just test -p air_markdown -p air_formatter_test

just test -p air_r_formatter

cargo clippy -p air_markdown -p air_formatter_test --all-targets -- -D warnings

cargo fmt --all --check
```

Use `just test-insta -p air_markdown` or `cargo insta review` for snapshot changes. Add
`--offline` to Cargo/nextest commands when dependencies are already cached. Inputs under
`crates/air_markdown/tests/specs/` are registered individually on the next build. The
[fixture map](FIXTURES.md) links each original exploration case to its permanent input.
The original q2 and scanner results above are historical; these commands validate the
selected production implementation.

## Sources

- [Ruff's fence scanner](https://github.com/astral-sh/ruff/blob/9523a9c4b2e50e6e6610721dc55f1f4ce43a240f/crates/ruff_markdown/src/lib.rs)

- [pulldown-cmark parser and source-offset API](https://docs.rs/pulldown-cmark/0.13.6/pulldown_cmark/struct.Parser.html)

- [pulldown-cmark options](https://docs.rs/pulldown-cmark/0.13.6/pulldown_cmark/struct.Options.html)

- [Quarto's supported chunk-option syntax](https://quarto.org/docs/computations/r.html#chunk-options)

- [Pandoc metadata rules](https://pandoc.org/MANUAL.html#extension-yaml_metadata_block)

- [knitr chunk execution and engine handling](https://github.com/yihui/knitr/blob/master/R/block.R)
