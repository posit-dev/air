# Rationale: Building a Quarto Markdown Formatter on Biome

## Decision

Build an incremental Quarto Markdown (`.qmd`, and potentially `.Rmd`) source formatter by **parsing with q2's lightweight `tree-sitter-qmd` grammar**, mapping supported constructs into **Biome's Rowan syntax tree**, and treating unsupported constructs as **opaque, verbatim source regions**. Reuse Biome's Markdown formatting rules and underlying formatting machinery wherever practical. **Prioritize ordinary fenced code blocks and Quarto executable code chunks** to enable embedded-language formatting; expand the Markdown syntax subset gradually.

This is a direction for a prototype, **not yet a proven integration design**. Verify Biome's syntax-tree/factory and formatter requirements before committing to a full adapter.

## Why this approach

- **Leverage existing Quarto parsing.** q2 already maintains a Quarto-aware Tree-sitter grammar. Extending Biome's GFM parser to understand the complete Quarto/Pandoc dialect would duplicate substantial parser work.
- **Avoid the heavier semantic pipeline.** q2's `pampa` crate converts a Tree-sitter concrete syntax tree into a Pandoc-style AST and performs additional metadata/diagnostic processing. A source formatter principally needs accurate syntax boundaries and source ranges, not the entire document semantic model.
- **Reuse mature generic formatting infrastructure.** Biome provides syntax-tree tooling, a document/pretty-printing engine, Markdown formatting behavior, and integrations for several embedded languages.
- **Make incomplete support safe and useful.** Unknown Quarto constructs can initially remain byte-for-byte unchanged rather than being parsed incorrectly as GFM. New constructs can be mapped one at a time.
- **Optimize for the immediate goal.** Detecting and formatting code-block bodies is valuable even before complete Markdown formatting exists.

## Parser choice: `tree-sitter-qmd` rather than full `pampa`

`tree-sitter-qmd` depends primarily on Tree-sitter and `tree-sitter-language`, with a C compilation step for the generated grammar (`cc` as a build dependency). Its output is a concrete syntax tree with source ranges, appropriate for a source-preserving formatter.

`pampa` is valuable for complete Quarto/Pandoc semantics, but its dependency graph also includes Comrak, configuration/YAML processing, AST conversion, citations, and other infrastructure. It supports `default-features = false`, and q2's WASM QMD parser already uses that configuration, but even parser-only `pampa` is more than this use case initially requires.

**Do not assume** exact runtime, binary-size, or compile-time savings until measured. Also verify whether the grammar's syntax nodes and byte ranges expose everything needed, especially executable fences, nested divs, and chunk-option lines.

## Target architecture

```text
QMD source bytes
       |
       v
 tree-sitter-qmd
       |
       v
 Source-preserving Tree-sitter CST
       |
       v
 Incremental CST-to-Biome adapter
       |
       +--> Supported Markdown nodes --> Biome Markdown formatting rules
       |
       +--> Code fences / executable chunks --> Embedded formatter dispatch
       |
       +--> Unsupported constructs --> Opaque/verbatim syntax nodes
       |
       v
 Biome/Rowan-based formatting output
       |
       v
 Formatted QMD
```

The adapter needs to account for **every input byte**, including whitespace, comments, delimiters, and trailing newlines. Merely converting a semantic Pandoc AST to Rowan would risk losing source details.

## Initial syntax coverage

| Construct | Initial representation | Behavior |
| --- | --- | --- |
| Ordinary fenced code block (e.g. ` ```js `) | First-class code-fence node | Format body when formatter exists; preserve fence metadata |
| Executable code chunk (e.g. ` ```{r} `) | First-class executable-fence node, or shared fence node with metadata | Format body when formatter exists; preserve opening fence and chunk options |
| Headings and paragraphs | Biome-compatible syntax when safely mappable | Apply Biome formatting rules |
| Quarto fenced divs and callouts | Opaque initially, or structural container with opaque boundaries | Preserve source; support nested code chunks as coverage grows |
| Pandoc citations, attribute spans, definition lists, complex tables | Opaque initially | Preserve original bytes |
| Unknown or malformed constructs | Opaque/error fallback | Never silently reinterpret as GFM |

**Key limitation:** If a whole callout or fenced div is opaque, code chunks nested within it will not be discovered by the Biome tree formatter. Either represent the surrounding container structurally, or extract embedded code-block ranges directly from the Tree-sitter CST in the first phase.

## Embedded-code formatting policy

1. Use the QMD parser to find code-block body spans and determine language from ordinary info strings or Quarto executable-fence syntax.
2. Keep opening/closing fences, chunk labels, attributes, and `#|` chunk-option lines unchanged until explicitly supported.
3. Dispatch supported code bodies to an appropriate formatter. Biome can handle supported languages such as JavaScript/TypeScript, JSON, or CSS; **Biome is not an R or Python formatter**. Consider **Air for R** and **Ruff for Python**, with explicit integration rather than assuming Biome handles those languages.
4. Apply edits from highest byte offset to lowest when operating directly on the original source. Validate offsets and line endings; don't cross overlapping source ranges.
5. Preserve unsupported language bodies as-is.

Chunk-option handling needs care: Quarto `#|` lines can appear within code chunks but are document options rather than ordinary language code. The initial implementation should avoid passing them unmodified into a formatter that could rewrite or reject them; split/preserve those lines when safe or skip formatting that chunk until the behavior is well defined.

## Safety and correctness invariants

- **Lossless coverage:** all source bytes are represented either as mapped syntax/tokens/trivia or as verbatim ranges.
- **Opaque means verbatim:** no escaping, whitespace normalization, line wrapping, or indentation changes inside opaque regions.
- **Syntax preservation:** formatting must not change how q2 interprets the document, including fence closure, nesting, citations, and attributes.
- **Idempotence:** formatting the already formatted output produces no changes.
- **Graceful fallback:** when parsing or mapping is uncertain, leave affected text unchanged rather than guessing.
- **Stable source spans:** transformations should preserve chunk boundaries and not accidentally format Quarto metadata as language code.

Use q2's existing writer and fixtures as useful comparison material, but remember that its QMD writer is an AST serializer; a source formatter has a different goal (minimal, predictable edits).

## Alternatives considered

| Approach | Benefit | Tradeoff | Conclusion |
| --- | --- | --- | --- |
| Extend Biome's native GFM parser to fully support Quarto | Unified Biome grammar and formatting rules | Requires implementing and maintaining much of Pandoc/Quarto syntax | Not the first step |
| Use full `pampa` Pandoc AST with Biome pretty-printer | Reuses Quarto semantic model | More dependencies; potential loss of concrete syntax; custom formatting rules still needed | Less attractive initially |
| Use `tree-sitter-qmd` and incrementally map to Biome Rowan | Lightweight Quarto-aware parsing; gradually reusable Biome rules | Requires a reliable CST adapter, syntax kinds, factory compatibility, and explicit opaque handling | **Preferred longer-term architecture** |
| Extract code spans and format bodies directly | Very small scope; strong preservation properties; immediate benefit | Does not format surrounding Markdown | **Preferred first milestone** |

## Implementation sequence

### Phase 0 — Feasibility spikes

- Confirm `tree-sitter-qmd` reliably distinguishes ordinary and executable fences, supplies correct body ranges, and supports cases nested inside callouts/divs/lists.
- Verify how Biome's Markdown syntax factory, Rowan tree, formatting rules, and verbatim tokens can be extended without violating required tree shapes.
- Test three cases: a standard paragraph, a verbatim unknown block, and a Quarto executable chunk.

### Phase 1 — Embedded-formatting MVP

- Parse with `tree-sitter-qmd`.
- Extract code-body spans from the source CST, including nested locations.
- Resolve language identifiers and handle Quarto chunk-option lines conservatively.
- Format supported bodies via Biome or external formatter dispatch; apply source-range edits without altering surrounding Markdown.
- Add golden tests covering fence variants, nesting, line endings, syntax errors, and repeated formatting.

**This phase does not require full Rowan conversion.** It validates the highest-value feature and the parser's source-range fidelity.

### Phase 2 — Minimal Rowan adapter

- Map paragraphs, headings, and fenced blocks into valid Biome-compatible syntax nodes.
- Introduce explicit opaque block/inline syntax kinds and verbatim formatting behavior.
- Preserve all source text and trivia, and ensure that mixed mapped/opaque documents round-trip safely.
- Confirm formatting produces valid QMD and is idempotent.

### Phase 3 — Incremental Quarto support

- Add structural handling for fenced divs/callouts so nested content can be formatted.
- Add Pandoc-specific inline syntax, attributes, tables, and other constructs based on actual document usage.
- Decide whether to upstream applicable changes to Biome or maintain a separate extension/fork.

## Principal risks and open questions

1. **Tree-model impedance mismatch.** Tree-sitter and Biome Rowan represent nodes, trivia, and syntax validity differently. The conversion may require more custom infrastructure than initially expected.
2. **Opaque nesting.** Unknown containers can hide valuable code blocks; preserving container boundaries while formatting descendants needs explicit design.
3. **Source-range fidelity.** Confirm how `tree-sitter-qmd` represents chunk options, closing fences, whitespace, and recovered parse errors.
4. **Embedded formatting contracts.** Formatting a body must not break chunk evaluation or change the role of Quarto `#|` options; external Air/Ruff execution and availability are separate integration concerns.
5. **Formatting versus serialization.** q2's existing writer may produce semantically equivalent but extensive changes, while an editor formatter should aim for limited diffs.
6. **Build and runtime footprint.** Measure a minimal binary instead of inferring size or speed solely from Cargo manifests.
7. **Maintenance.** Depending on internal Biome syntax and formatter crates may expose the integration to upstream breaking changes.

## Final recommendation

**Use `tree-sitter-qmd` as the parsing foundation.** Start with conservative, source-range-based embedded code formatting and no general Markdown rewriting. In parallel, prototype an incremental, lossless Tree-sitter-to-Biome Rowan adapter with explicit opaque nodes. Only expand to broader Markdown formatting once that adapter demonstrably preserves source, Quarto semantics, and idempotence.

This strategy delivers the most important feature early, avoids pulling in full `pampa`, and creates a plausible path toward a robust Quarto formatter that reuses Biome without needing to reimplement the full Quarto grammar.

## Source references

- q2 Tree-sitter grammar: https://github.com/quarto-dev/q2/tree/main/crates/tree-sitter-qmd
- q2 Tree-sitter grammar dependencies: https://github.com/quarto-dev/q2/blob/main/crates/tree-sitter-qmd/Cargo.toml
- q2 `pampa` dependencies and features: https://github.com/quarto-dev/q2/blob/main/crates/pampa/Cargo.toml
- q2 QMD reader: https://github.com/quarto-dev/q2/blob/main/crates/pampa/src/readers/qmd.rs
- q2 QMD writer: https://github.com/quarto-dev/q2/blob/main/crates/pampa/src/writers/qmd.rs
- q2 QMD writer prepass: https://github.com/quarto-dev/q2/blob/main/crates/pampa/src/writers/qmd_prepass.rs
- Biome Markdown formatter: https://github.com/biomejs/biome/tree/main/crates/biome_markdown_formatter
- Biome Markdown syntax: https://github.com/biomejs/biome/tree/main/crates/biome_markdown_syntax
