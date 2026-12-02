# Markdown fixture coverage

Paths below are relative to this directory. `specs/` inputs run normally. `failing/` inputs
preserve wanted output but are outside the test runner's glob.

## Markdown parse errors

Air rejects the whole document when Biome reports a Markdown parse error. The error retains
Biome's diagnostics, and no R chunks are formatted. The former focused rejection test is no
longer present; adding one remains in the Quarto feature plan.

The former `specs/strings/prefixes/list_quote_list.md` input and wanted snapshot now live at
`failing/strings/prefixes/list_quote_list.md`. Biome incorrectly reports an expected list item
after a complete closing fence when another outer list item follows. Davis reported this bug
upstream; the issue URL has not been recorded here. The fixture remains inactive until Biome
accepts it without errors. Its snapshot preserves the wanted formatting, not today's rejection.

## Unrecognized prefixes

All 25 blocks rejected because their body prefix does not match are grouped under
[specs/preservation/unrecognized_prefix/](specs/preservation/unrecognized_prefix/).
Each fixture contains one rejected block and keeps its exact source text. The single
`safe_neighbor.md` fixture also contains a recognized block that formats, proving that a
rejected prefix does not prevent a later block from formatting.

Working cases remain under `containers/`, `options/`, and `strings/prefixes/`. This includes
list-line fences and shortened blank prefixes. Mixed fixtures were split so rejected cases
no longer share snapshots with unrelated formatting checks.

## Quarto feature checks

The 23 inputs under `specs/quarto/` exercise the public Markdown formatter. Each snapshot
checks the whole output, including unchanged Quarto text, and the runner checks that formatting
again changes nothing. R chunks before and after the feature check that parsing can continue.
Container examples also put R chunks inside the container. The frontmatter example begins
with metadata and keeps its embedded example unchanged.

These are formatting checks, not Quarto rendering tests. Shortcodes are preserved without
expanding includes, reading variables, or loading extensions. The checks use the branch's
pinned Biome revision with initial frontmatter enabled and GFM and MDX disabled.

| Features | Active inputs under `specs/quarto/` |
| --- | --- |
| Built-in and custom shortcodes; multiline, escaped, and attribute forms | `shortcodes.md`, `shortcode_forms.md` |
| Heading and span attributes, small capitals, subscript, superscript, strikethrough, inline R and Python, raw inline content | `inline_extensions.md` |
| Citations, cross-references, image attributes, bibliography div | `citations_and_cross_references.md` |
| Nested callouts and div boundaries without blank lines | `nested_callouts.md`, `div_without_blank_lines.md` |
| Visible and hidden conditional content | `conditional_content.md` |
| Tabs, layout attributes, page and margin columns | `panel_tabset.md`, `layout_columns.md` |
| Figure and table divs, captions, pipe and grid tables | `figure_and_table_divs.md`, `pipe_and_grid_tables.md` |
| List tables and definition-list divs with nested R chunks | `list_table.md`, `definition_list_div.md` |
| Referenced, inline, and multi-paragraph prose footnotes | `footnotes.md` |
| Theorems and proofs | `theorems_and_proofs.md` |
| Inline and display math, equation labels, hidden macros, ordinary raw TeX | `math.md`, `raw_tex.md` |
| Raw HTML, LaTeX, and Typst fences; Mermaid and Graphviz; protected nested fence examples | `raw_blocks_and_diagrams.md` |
| Slide breaks, pauses, incremental lists, columns, speaker notes, dashboard headings and value boxes | `slides.md`, `dashboard.md` |
| HTML containing Markdown with separating blank lines | `html_markdown.md` |
| Initial YAML containing Quarto settings and an embedded fence example | `frontmatter.md` |
| Line blocks, example lists, task lists | `line_blocks_and_lists.md` |

## Task lists

GFM is disabled, so Biome reads `- [ ]` and `- [x]` as ordinary list items whose text starts
with `[ ]`. The checkbox never changes the body prefix, which still comes from the list marker
alone. The 11 `specs/containers/task_list_*.md` inputs put an R chunk inside a task item.

| Task list case | Active input under `specs/containers/` |
| --- | --- |
| Unchecked item with a continuation chunk | `task_list_continuation.md` |
| Checked item | `task_list_checked.md` |
| Chunk directly under the item text, without a blank line | `task_list_no_blank_line.md` |
| `*` marker | `task_list_star_marker.md` |
| `+` marker | `task_list_plus_marker.md` |
| Ordered marker with a three-space prefix | `task_list_ordered.md` |
| Nested task list with a four-space prefix | `task_list_nested.md` |
| Quoted task list with a shortened blank prefix | `task_list_quoted.md` |
| Two task items, each with a chunk | `task_list_between_items.md` |
| Leading `#\|` cell options | `task_list_options.md` |
| Fence after the checkbox on the marker line is prose, so it is preserved | `task_list_fence_on_marker_line.md` |

Three additional inputs under `failing/quarto/` preserve wanted output rather than accepting
the missed chunks in a passing snapshot:

| Input | Observed behavior |
| --- | --- |
| `html_followed_by_chunk.md` | A complete HTML div followed immediately by an R fence hides that chunk |
| `html_without_blank_lines.md` | HTML without separating blank lines hides both its inner R chunk and the chunk immediately after the closing tag |
| `referenced_footnote_chunk.md` | The chunk inside a referenced footnote stays unchanged; independent chunks before and after still format |

The HTML examples work when a blank line separates the HTML and the fence. The footnote
example belongs to the already documented limits on Pandoc footnotes; the older unreferenced
footnote fixtures do not establish support for ordinary referenced footnotes. The new failing
inputs contain no explanatory comments, so their exact syntax is preserved. This table records
why they are inactive.

Syntax references: [Quarto Markdown basics](https://quarto.org/docs/authoring/markdown-basics.html),
[shortcodes](https://quarto.org/docs/authoring/shortcodes.html),
[shortcode forms](https://quarto.org/docs/extensions/shortcodes.html),
[callouts](https://quarto.org/docs/authoring/callouts.html),
[conditional content](https://quarto.org/docs/authoring/conditional.html),
[cross-references](https://quarto.org/docs/authoring/cross-references.html),
[tables](https://quarto.org/docs/authoring/tables.html),
[component layout](https://quarto.org/docs/interactive/layout.html),
[dashboard layout](https://quarto.org/docs/dashboards/layout.html), and
[Pandoc Markdown inside HTML](https://pandoc.org/MANUAL.html#extension-markdown_in_html_blocks).

## HTML skip comments

The 15 inputs under `specs/skip/` check which R chunks a `<!-- fmt: skip -->` comment reaches.
A skipped chunk keeps its exact source text, and later chunks still format.

| Skip comment case | Active input under `specs/skip/` |
| --- | --- |
| `{r}` and `r` chunks are skipped, and the chunk after each one formats | `basic.md` |
| Blank lines between the comment and the chunk | `blank_lines.md` |
| No spaces, extra spaces, and a comment split over three lines | `spacing.md` |
| Comments that are not a skip directive, including `fmt: skip file`, format the chunk | `not_directives.md` |
| Another HTML comment above or below the skip comment, or on the same line | `other_comment_between.md` |
| Prose between the comment and the chunk formats the chunk | `prose_between.md` |
| A Python chunk next means the later R chunk formats | `non_r_next.md` |
| A comment below a chunk, at the end of the file, does nothing | `after_chunk.md` |
| Options, extra blank lines, and messy code are all left as written | `untouched.md` |
| Inside a list item, and on the list marker line | `list.md` |
| A comment above a list doesn't reach the chunk inside it | `outside_list.md` |
| Inside a quote, on one line and split over three lines | `quote.md` |
| Inside a nested quote, and a comment one quote level above the chunk doesn't reach it | `nested_quote.md` |
| Inside a `:::` div skips, above the `:::` line doesn't | `callout.md` |
| A top-level comment indented four spaces is a code example | `four_space_indent.md` |

## Unit test migration

The former `src/test.rs` tests were reviewed in their original order below. Formatting
examples now live beside their input/output snapshots. Header recognition already has its
own fixtures, so each formatting case does not need to repeat every header and separator
combination. The runner formats each file exactly as read and checks that formatting the
result again changes nothing. Focused tests in `src/test.rs` use explicit `\r\n` strings for
CRLF and mixed endings, so Git cannot change those test inputs.

| # | Former test | Decision and coverage |
| --- | --- | --- |
| 1 | `cell_options_preserve_text_and_normalize_separators` | Moved to [options/separators.md](specs/options/separators.md): absent, single, and repeated blank separators |
| 2 | `empty_and_option_only_blocks_remove_blank_lines` | Moved to [options/empty_blocks.md](specs/options/empty_blocks.md): empty bodies, whitespace, options, and trailing blanks |
| 3 | `option_only_blocks_normalize_document_prefixes` | [options/option_only_prefixes.md](specs/options/option_only_prefixes.md) retains the recognized quoted-list case; rejected indented, tabbed-list, and quoted cases moved to `preservation/unrecognized_prefix/*_options_only.md` |
| 4 | `invalid_blocks_keep_their_separators` | Moved to [options/invalid_r.md](specs/options/invalid_r.md), including a safe neighboring block |
| 5 | `suppressed_r_still_normalizes_option_separators` | Moved to [options/suppression.md](specs/options/suppression.md): skip-file, generated-file, and statement suppression |
| 6 | `later_options_are_r_comments` | Moved to [options/later_options.md](specs/options/later_options.md): later options follow ordinary R comment and string rules |
| 7 | `indentation_is_not_inferred_from_the_r_body` | [containers/body_indentation.md](specs/containers/body_indentation.md) retains the recognized function; [short_indentation.md](specs/preservation/unrecognized_prefix/short_indentation.md) preserves the rejected block |
| 8 | `document_endings_and_final_newline` | Moved readable examples to `preservation/{final_newline,no_line_endings,empty_document}.md`; BOM coverage already exists in [metadata/bom_yaml.md](specs/metadata/bom_yaml.md). A focused `missing_final_newline_is_preserved` unit test checks exact ending bytes |
| 9 | `resolved_r_settings_are_used` | Moved to [settings/indent_style_and_line_width.md](specs/settings/indent_style_and_line_width.md), with tab and width settings in a leading `options` comment |
| 10 | `replacement_ranges_are_checked` | Removed with `FormatError::Range`: broken internal ranges now panic through assertions and string indexing |
| 11 | `extraction_and_restoration_preserve_effective_r` | Removed duplicate internal checks. Existing `containers/` snapshots already cover all nine inputs through the public formatter |
| 12 | `parser_continuations_cover_blank_lines_and_tabs` | [containers/blank_lines_and_tabs.md](specs/containers/blank_lines_and_tabs.md) retains supported blank prefixes; [short_indentation_after_tab.md](specs/preservation/unrecognized_prefix/short_indentation_after_tab.md) holds the rejected case. The tabbed list in [preservation/surrounding_text.md](specs/preservation/surrounding_text.md) and the quoted-list blank-prefix fixture cover the remaining inputs |
| 13 | `surrounding_text_is_preserved` | Moved to [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), including Unicode and text after multiple container blocks |
| 14 | `options_on_non_r_fences_are_preserved` | Moved to [options/non_r.md](specs/options/non_r.md) |
| 15 | `tables_and_persistent_breaks_match_plain_r` | Moved to [settings/persistent_breaks_respect.md](specs/settings/persistent_breaks_respect.md) and [settings/persistent_breaks_ignore.md](specs/settings/persistent_breaks_ignore.md), with the chosen settings in leading `options` comments |
| 16 | `quoted_list_with_short_blank_prefix_and_crlf` | [containers/quoted_list_blank_prefix.md](specs/containers/quoted_list_blank_prefix.md) preserves a short blank prefix with already formatted R. A focused unit test checks the blank line between statements and the cell option separator with both CRLF and LF output |
| 17 | `mixed_endings_in_options_skipped_blocks_and_strings` | Kept as a focused unit test with explicit mixed-ending input and exact expected output for both LF and CRLF. It also checks a lone final carriage return |
| 18 | `normalizes_document_indentation_when_r_is_unchanged` | Seven rejected cases moved to `specs/preservation/unrecognized_prefix/`; [containers/ordered_list_blank.md](specs/containers/ordered_list_blank.md) retains supported shortened blank prefixes |
| 19 | `skipped_blocks_keep_uneven_document_indentation` | [preservation/uneven_skipped_prefixes.md](specs/preservation/uneven_skipped_prefixes.md) retains non-R coverage; [unrecognized_prefix/invalid_r.md](specs/preservation/unrecognized_prefix/invalid_r.md) holds the rejected R prefix |
| 20 | `partial_tabs_skip_the_chunk_and_preserve_a_safe_neighbor` | All five rejected blocks moved to [preservation/unrecognized_prefix/](specs/preservation/unrecognized_prefix/), including the one explicit `safe_neighbor.md` check |
| 21 | `indented_strings_can_contain_fence_markers` | Moved to [strings/indented_fence_markers.md](specs/strings/indented_fence_markers.md) for normal and raw strings |
| 22 | `generated_prefixes_preserve_effective_r_strings` | Recognized containers remain in `specs/strings/prefixes/`; four rejected tabbed-list string bodies moved to `specs/preservation/unrecognized_prefix/tabbed_list_*.md`. The nested list/quote/list case remains inactive |
| 23 | `generated_partial_documents_do_not_panic_or_change_twice` | Removed the 2,000-document random sweep. It was a general stress test rather than a named Markdown behavior; each real fixture still checks repeat formatting |
| 24 | `accepted_skips_preserve_a_safe_neighbor` | Added the neighbor to existing [backtick_caption.md](specs/headers/backtick_caption.md) and [backtick_option_name.md](specs/headers/backtick_option_name.md) snapshots |
| 25 | `trailing_tab_closer_and_neighbor_are_formatted` | Added the neighbor to existing [closer_trailing_tab.md](specs/fences/closer_trailing_tab.md), retaining its missing final newline |

Settings fixtures run through the same snapshot runner. A small helper reads their leading
`options` comment as TOML and resolves settings exactly as the R formatter tests do.
The complete file, including that comment, is formatted without changing the input first.
Line-ending tests keep direct assertions, since they compare exact `\r\n` and `\n` output.
No generated input variations or random-input tests remain.

## Original investigation

The 119 original cases are mapped below to current inputs, including inactive wanted outputs.
They originally shared 110 inputs; subsequent cleanup combined overlapping cases further.
The six original CRLF variants share document coverage here; focused unit tests now check
ending behavior instead of generating variants for every fixture.

Trailing-tab closers and engine-option chunks now format. Backtick-containing backtick headers
remain skipped. Body prefixes must match the opening fence's continuation prefix exactly;
shortened blank prefixes are allowed. Uneven indentation and equivalent tabs/spaces now skip
the whole block. Existing partial-tab inputs remain skipped.
Raw math/TeX examples and unsupported metadata may differ from their wanted outputs under
`failing/`; this map records coverage, not a claim that every original expectation still passes.
The two extra original regressions are covered by `specs/preservation/surrounding_text.md`
and `specs/languages/r_dot_foo_with_options.md`.

Pandoc class headers such as `{.r}` are left unchanged. Class ordering and quoted-class
variations were removed after header recognition was narrowed to `r` and `{r ...}`.
Their rows below point to the remaining shared skip coverage. Option fixtures use `{r}`
so they continue to test formatting rather than unsupported headers.

| Exploration case | Current fixture |
| --- | --- |
| header r | `specs/preservation/final_newline.md` |
| header R | `specs/headers/plain_uppercase_r.md` |
| header {r} | `specs/headers/executable_r.md` |
| header {R} | `specs/headers/executable_uppercase_r.md` |
| header {r setup} | `specs/headers/rmarkdown_label.md` |
| header {r, echo=FALSE} | `specs/headers/rmarkdown_comma_options.md` |
| header {r setup, include=FALSE} | `specs/headers/rmarkdown_label_options.md` |
| header {r setup, fig.cap="A } brace", cache=TRUE} | `specs/headers/caption_with_brace.md` |
| header {r setup, fig.width=if (TRUE) 4 else 6} | `specs/headers/option_expression.md` |
| header {r #cell echo=false} | `specs/headers/quarto_cell_attributes.md` |
| ignore {.r} | `specs/headers/pandoc_r_class.md` |
| ignore {.R} | Removed duplicate; shared skip coverage in `specs/headers/pandoc_r_class.md` |
| ignore {#id .r} | Removed duplicate; shared skip coverage in `specs/headers/pandoc_r_class.md` |
| ignore {.r #id} | Removed duplicate; shared skip coverage in `specs/headers/pandoc_r_class.md` |
| ignore {key=value .r} | Removed duplicate; shared skip coverage in `specs/headers/pandoc_r_class.md` |
| ignore  | `specs/languages/unlabeled.md` |
| ignore python | `specs/languages/plain_python.md` |
| ignore {python} | `specs/languages/executable_python.md` |
| ignore {racket} | `specs/languages/racket.md` |
| ignore {racket .r} | Removed duplicate; shared skip coverage in `specs/languages/racket.md` |
| ignore {python .r} | Removed duplicate; shared skip coverage in `specs/languages/executable_python.md` |
| ignore {r.foo} | `specs/languages/r_dot_foo.md` |
| ignore {=r} | `specs/languages/raw_r.md` |
| ignore {=r .r} | Removed duplicate; shared skip coverage in `specs/languages/raw_r.md` |
| ignore {.ruby .r} | Removed duplicate; shared skip coverage in `specs/headers/pandoc_r_class.md` |
| ignore {#r} | `specs/languages/id_only.md` |
| ignore {echo=r} | `specs/languages/attribute_only.md` |
| ignore {title="stuff .r more"} | Removed duplicate; shared skip coverage in `specs/languages/attribute_only.md` |
| ignore rubbish | `specs/languages/rubbish.md` |
| ignore ruby | `specs/languages/ruby.md` |
| fence ~~~ | `specs/fences/tilde.md` |
| fence ~~~~~ | `specs/fences/long_tilde.md` |
| fence &#96;&#96;&#96;&#96; | `specs/fences/long_backtick.md` |
| fence &#96;&#96;&#96; | `specs/containers/div.md` |
| closer '&#96;&#96;&#96;&#96;' | `specs/fences/longer_closer.md` |
| closer '&#96;&#96;&#96;  ' | `specs/fences/closer_trailing_spaces.md` |
| closer '&#96;&#96;&#96;\t' | `specs/fences/closer_trailing_tab.md` |
| invalid closer '&#96;&#96;' | `specs/fences/short_closer.md` |
| invalid closer '~~~' | `specs/fences/mismatched_closer.md` |
| invalid closer '&#96;&#96;&#96;bad' | `specs/fences/annotated_closer.md` |
| invalid closer '&#96;&#96;&#96;\x0c' | `specs/fences/closer_trailing_form_feed.md` |
| closer at EOF | `specs/fences/closer_at_eof.md` |
| unclosed R | `specs/fences/unclosed_r.md` |
| unclosed other hides R | `specs/preservation/unclosed_example.md` |
| outer example | `specs/preservation/outer_example.md` |
| outer example with options | `specs/preservation/outer_example_with_options.md` |
| mixed fence inside string | `specs/strings/prefixes/top_level.md` |
| prefix '  ' | `specs/preservation/surrounding_text.md` |
| prefix '> ' | `specs/preservation/surrounding_text.md` |
| prefix '> > ' | `specs/preservation/surrounding_text.md` |
| prefix '>\t' | `specs/strings/prefixes/tabbed_quote.md` |
| prefix '    ' | `specs/preservation/four_space_indented_code.md` |
| prefix '\t' | `specs/preservation/tab_indented_code.md` |
| list | `specs/preservation/surrounding_text.md` |
| ordered | `specs/preservation/surrounding_text.md` |
| nested list | `specs/preservation/surrounding_text.md` |
| quote list | `specs/strings/prefixes/quoted_list.md` |
| list continuation | `specs/containers/list_continuation.md` |
| list then independent chunk | `specs/containers/list_then_independent_chunk.md` |
| quoted unclosed before independent chunk | `specs/containers/unclosed_quote_then_independent_chunk.md` |
| callout | `specs/containers/callout.md` |
| div | `specs/containers/div.md` |
| raw div | `specs/containers/raw_div.md` |
| footnote continuation | `specs/containers/footnote.md` |
| definition list | `specs/containers/definition_list.md` |
| YAML '' | `specs/metadata/yaml.md` |
| YAML '\ufeff' | `specs/metadata/bom_yaml.md` |
| html comment | `specs/preservation/html_comment.md` |
| script | `specs/preservation/script.md` |
| pre | `specs/preservation/pre.md` |
| math | `failing/raw/math.md` |
| TeX verbatim | `failing/raw/tex_verbatim.md` |
| TeX minted | `failing/raw/tex_minted.md` |
| unsupported attrs | `specs/preservation/unsupported_attributes.md` |
| indented code | `specs/preservation/indented_code.md` |
| shortcode | `specs/preservation/shortcode.md` |
| broken prose | `specs/preservation/broken_prose.md` |
| options preserved | `specs/options/separators.md` |
| invalid R beside valid R | `specs/preservation/invalid_r.md` |
| suppressed R beside valid R | `specs/preservation/suppressed_r.md` |
| raw string '' | `specs/strings/prefixes/top_level.md` |
| raw string '  ' | `specs/strings/prefixes/indented.md` |
| raw string '> ' | `specs/strings/prefixes/quote.md` |
| split-tab string | `specs/preservation/unrecognized_prefix/tab_in_string.md` and `tab_in_raw_string.md` |
| closer at EOF CRLF | `specs/fences/closer_at_eof.md` (original CRLF variant; see focused ending tests) |
| quote list CRLF | `specs/strings/prefixes/quoted_list.md` (original CRLF variant; see focused ending tests) |
| footnote continuation CRLF | `specs/containers/footnote.md` (original CRLF variant; see focused ending tests) |
| YAML '' CRLF | `specs/metadata/yaml.md` (original CRLF variant; see focused ending tests) |
| options preserved CRLF | `specs/options/separators.md` (original CRLF variant; see focused ending tests) |
| raw string '  ' CRLF | `specs/strings/prefixes/indented.md` (original CRLF variant; see focused ending tests) |
| TeX display | `failing/raw/tex_display.md` |
| unclosed math | `failing/raw/unclosed_math.md` |
| unclosed TeX | `failing/raw/unclosed_tex.md` |
| normal math | `specs/raw/ordinary_math.md` |
| normal TeX | `specs/raw/ordinary_tex.md` |
| raw boundary inside R 'x=r"(first\n$$\nlast)"\n' | `specs/strings/math_boundary.md` |
| raw boundary inside R 'x=r"(first\n\\begin{verbatim}\nlast)"\n' | `specs/strings/tex_boundary.md` |
| quoted math | `failing/raw/quoted_math.md` |
| raw boundary inside metadata | `specs/metadata/raw_boundary.md` |
| strict language {racket .r} | Removed duplicate; shared skip coverage in `specs/languages/racket.md` |
| strict language {title="stuff .r more"} | Removed duplicate; shared skip coverage in `specs/languages/attribute_only.md` |
| strict language {title=".r"} | Removed duplicate; shared skip coverage in `specs/languages/attribute_only.md` |
| strict language {title=" .r "} | Removed duplicate; shared skip coverage in `specs/languages/attribute_only.md` |
| strict language {r, engine="python"} | `specs/options/engine_python.md` (shared identical input) |
| strict language {r, engine='python'} | `specs/options/engine_single_quotes.md` |
| later YAML | `failing/metadata/later_yaml.md` |
| second YAML | `failing/metadata/second_yaml.md` |
| TeX same nested | `failing/raw/nested_tex.md` |
| quoted TeX | `failing/raw/quoted_tex.md` |
| engine caution {r, engine="python"} | `specs/options/engine_python.md` |
| engine caution {r, engine="R"} | `specs/options/engine_r.md` |
| engine caution {r, "engine"="python"} | `specs/options/engine_quoted_key.md` |
| engine caution {r, fig.cap="engine=python"} | `specs/options/engine_inside_caption.md` |
| engine cell option | `specs/options/cell_engine.md` |
| header expression {r, fig.cap = &#96;caption&#96;} | `specs/headers/backtick_caption.md` |
| header expression {r, &#96;echo&#96;=FALSE} | `specs/headers/backtick_option_name.md` |
| header expression {r, echo=FALSE}   | `specs/headers/comma_options_trailing_spaces.md` |
| raw boundary in HTML comment | `specs/preservation/raw_boundary_in_html_comment.md` |
| TOML metadata | `failing/metadata/toml.md` |

## Duplicate fixture cleanup

Before the Quarto feature checks, the active suite had 136 inputs. The following 16 inputs and their snapshots were removed
because retained fixtures cover their behavior. Paths in the first column are the former
paths under `specs/`; this table also updates references in the original investigation map.

| Removed input | Retained coverage |
| --- | --- |
| `containers/indented_fence.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same indented input and output |
| `containers/list.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same list input and output |
| `containers/nested_list.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same nested list input and output |
| `containers/nested_quote.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same nested quote input and output |
| `containers/ordered_list.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same ordered list input and output |
| `containers/quote.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same quote input and output |
| `containers/quoted_list.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same quoted list input and output |
| `containers/tabbed_list_continuation.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same tabbed list continuation input and output |
| `containers/tabbed_quote.md` | [preservation/surrounding_text.md](specs/preservation/surrounding_text.md), with the same tabbed quote input and output |
| `fences/backtick.md` | [containers/div.md](specs/containers/div.md), with the same three-backtick chunk and output |
| `headers/plain_r.md` | [preservation/final_newline.md](specs/preservation/final_newline.md), with the same plain `r` chunk and output |
| `options/verbatim.md` | [options/separators.md](specs/options/separators.md) preserves leading cell options and adds the missing blank separator; [headers/rmarkdown_label_options.md](specs/headers/rmarkdown_label_options.md) preserves header labels and options |
| `strings/raw_string.md` | The second chunk in [strings/prefixes/top_level.md](specs/strings/prefixes/top_level.md) preserves the same spaces and tabs inside a raw string, with an additional blank string line |
| `strings/indented_raw_string.md` | The second chunk in [strings/prefixes/indented.md](specs/strings/prefixes/indented.md) preserves the same raw string indentation, with an additional blank string line |
| `strings/quoted_raw_string.md` | The second chunk in [strings/prefixes/quote.md](specs/strings/prefixes/quote.md) preserves the same quoted raw string indentation, with an additional blank string line |
| `strings/mixed_fence_markers.md` | The third chunk in [strings/prefixes/top_level.md](specs/strings/prefixes/top_level.md) preserves both backtick and tilde markers inside a raw string |

Inputs with distinct syntax remain separate: BOM and non-BOM frontmatter, closing fences
at EOF, incomplete fences, header spellings, option separators, and uneven document prefixes.
Fifteen active string-prefix fixtures retain recognized containers and all four string bodies.
The four rejected tabbed-list bodies are separate fixtures under
`specs/preservation/unrecognized_prefix/`. The nested list/quote/list case remains under
`failing/strings/prefixes/list_quote_list.md`.

## Conversion investigation

All 124 cases from the conversion investigation are mapped below. The standalone experiment
and its evidence were deleted at Davis’s request after coverage moved into production tests. Container rows cover bodies 0–2 (normal string, raw string, raw string
with fence markers), originally checked with both LF and CRLF. The snapshots retain each
container and all four string bodies at the fixture's stored line endings. CRLF and mixed-ending
behavior now have focused unit tests rather than repeating a generated matrix for every
container. The full expected string text is visible in each snapshot.

| Conversion cases | Permanent check |
| --- | --- |
| Container '', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/top_level.md` |
| Container '  ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/indented.md` |
| Container '> ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/quote.md` |
| Container '>\t', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/tabbed_quote.md` |
| Container '> > ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/nested_quote.md` |
| Container '- ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/list.md` |
| Container '12. ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/ordered_list.md` |
| Container '- - ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/nested_list.md` |
| Container '> - ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/quoted_list.md` |
| Container '- > ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/list_quote.md` |
| Container '12. > ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/ordered_list_quote.md` |
| Container '> 1. ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/quote_ordered_list.md` |
| Container '- > - ', bodies 0–2, LF/CRLF (6 cases) | `failing/strings/prefixes/list_quote_list.md` |
| Container '> - > ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/quote_list_quote.md` |
| Container '  > ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/indented_quote.md` |
| Container '>   ', bodies 0–2, LF/CRLF (6 cases) | `specs/strings/prefixes/wide_quote.md` |
| Container '>\t- ', bodies 0–2, LF/CRLF (6 cases) | `failing/containers/tabbed_quoted_list.md` |
| Container '-\t', bodies 0–2, LF/CRLF (6 cases) | `specs/preservation/unrecognized_prefix/tabbed_list_*.md` |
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

There are 26 inactive inputs: eight unsupported metadata examples, four unsupported
definition-list examples, one quoted-list/tab bug, one nested-list parse-error bug, nine
raw-content examples, and the three Quarto examples described above. The tab fixture combines all three
string bodies. When restoring it, also check the quoted-list CRLF regression in
`src/test.rs`. Its cause and minimal reproduction are in the
[local upstream issue draft](../../../plans/biome-upstream-issues/quoted-list-tab-fence.md).
No issue has been filed; add the real upstream URL here after a human files it.

These are accepted limits of the current Biome-based extraction. Unsupported metadata and
math/TeX regions can expose stored examples for formatting or hide later chunks. Definition-list
syntax can also hide a later chunk. Passing definition and footnote examples do not establish
general support. Air adds no alternate parser or raw-region exclusion pass. The
[Quarto feature plan](../../../plans/2026-11-13-1934-quarto-support.md) owns remaining integration.

Exact prefix matching replaces indentation measurement and quote-marker scanning. Active
snapshots retain uneven-prefix examples as whole-block skips rather than wanted future support.
List-line fences, numbered lists, shortened blank prefixes, multiline strings, and safe
neighboring blocks retain coverage. The four tabbed-list string fixtures under
`specs/preservation/unrecognized_prefix/` check that a tab cannot substitute for the opening
line's space-plus-tab continuation prefix.

After a Biome upgrade or an agreed support change, verify each wanted output directly.
Move each working input and snapshot from `failing/` to `specs/`, remove any leading explanatory
comment from input and snapshot, review the snapshot, and run its normal repeat-formatting check
plus relevant byte-level ending tests. Update this map and the crate README. One fixed tab bug
does not resolve unsupported definition lists or metadata.

Before retiring the experiment, a temporary check against the production formatter matched all
124 recorded native outputs and confirmed all 13 annotated inactive inputs still differed from
their wanted snapshots. That temporary check was removed; no active test reads `failing/`.
