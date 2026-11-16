# Markdown fixture coverage

Paths below are relative to this directory. `specs/` inputs run normally. `failing/` inputs
preserve wanted output but are outside the test runner's glob.

## Original investigation

The 119 named cases share 110 inputs. Six ending variants and three identical input pairs
reuse fixtures. The original two additional regression inputs remain active.
Trailing-tab closers now format; backtick-containing backtick headers remain skipped.

The [original 119-case map](../../../plans/2026-11-15-0756-markdown-extraction-poc/FIXTURES.md)
continues to identify each original input. Those paths are relative to `specs/`, except for
these three relocations:

| Original path | Current path |
| --- | --- |
| `metadata/later_yaml.md` | `failing/metadata/later_yaml.md` |
| `metadata/second_yaml.md` | `failing/metadata/second_yaml.md` |
| `metadata/toml.md` | `failing/metadata/toml.md` |

The original map's trailing-tab skip wording is historical: `specs/fences/closer_trailing_tab.md`
now expects formatted R. The engine-option fixtures also now expect formatted R: engine
settings are preserved as text and do not change eligibility. The two extra original regressions remain at
`specs/containers/tabbed_list_continuation.md` and `specs/languages/r_dot_foo_with_options.md`.

## Conversion investigation

All 124 cases from the conversion investigation are mapped below. The standalone experiment
and its evidence were deleted at Davis’s request after coverage moved into production tests. Container rows cover bodies 0–2 (normal string, raw string, raw string
with fence markers), each with LF and CRLF. The generated test also covers body 3, an
additional raw string with fence markers, and checks string tokens independently.

| Conversion cases | Permanent check |
| --- | --- |
| Container '', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '  ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '> ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '>\t', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '> > ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '- ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '12. ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '- - ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '> - ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '- > ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '12. > ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '> 1. ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '- > - ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '> - > ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '  > ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '>   ', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| Container '>\t- ', bodies 0–2, LF/CRLF (6 cases) | `failing/containers/tabbed_quoted_list.md` |
| Container '-\t', bodies 0–2, LF/CRLF (6 cases) | `generated_prefixes_preserve_effective_r_strings` in `../src/test.rs` |
| unclosed TOML | `specs/metadata/unclosed_toml.md` |
| unclosed later YAML | `specs/metadata/unclosed_later_yaml.md` |
| later YAML ends dots | `failing/metadata/later_yaml_dots.md` |
| later YAML trailing spaces | `failing/metadata/later_yaml_spaces.md` |
| later TOML | `failing/metadata/later_toml.md` |
| metadata marker inside outer code | `specs/preservation/metadata_in_code.md` |
| metadata marker inside HTML comment | `specs/preservation/metadata_in_html.md` |
| raw TeX in later YAML | `specs/metadata/tex_value.md` |
| definition list two-space continuation | `failing/containers/definition_two_spaces.md` |
| definition list three-space continuation | `failing/containers/definition_three_spaces.md` |
| quoted definition list two-space continuation | `failing/containers/quoted_definition.md` |
| footnote opening on first line | `specs/containers/footnote_first_line.md` |
| quoted footnote | `specs/containers/quoted_footnote.md` |
| definition list opening on first line | `failing/containers/definition_first_line.md` |
| later YAML with unmatched fence example | `failing/metadata/later_yaml_unmatched_fence.md` |
| TOML with unmatched fence example | `failing/metadata/toml_unmatched_fence.md` |

## Known limits and restoration

There are 13 inactive inputs: eight unsupported metadata examples, four unsupported
definition-list examples, and one quoted-list/tab bug. The tab fixture combines all three
string bodies; the normal fixture runner supplies LF, CRLF, and mixed-ending variants when
it is restored. Its cause and minimal reproduction are in the
[local upstream issue draft](../../../plans/biome-upstream-issues/quoted-list-tab-fence.md).
No issue has been filed; add the real upstream URL here after a human files it.

The [conversion plan](../../../plans/2026-11-15-1238-convert-to-biome-markdown.md) records the
accepted costs. Unsupported metadata can expose stored examples for formatting or hide a
later independent chunk. Definition-list syntax can also hide a later chunk. Passing four-space
definition and footnote examples do not establish general support for these extensions.

After a Biome upgrade or an agreed support change, verify each wanted output directly.
Move each working input and snapshot from `failing/` to `specs/`, remove its leading explanatory
comment from input and snapshot, review the snapshot, and run its normal byte and repeat-formatting
checks. Update this map and the crate README. One fixed tab bug does not resolve unsupported
definition lists or metadata.

Before retiring the experiment, a temporary check against the production formatter matched all
124 recorded native outputs and confirmed all 13 annotated inactive inputs still differed from
their wanted snapshots. That temporary check was removed; no active test reads `failing/`.
