# Permanent fixture coverage

All 119 named exploration cases are covered by 110 distinct inputs below. Six CRLF variants
share their LF reference, and three identical case pairs share one fixture each. Two further
regression fixtures cover tabbed list continuations and a non-R header with options. The permanent runner checks LF, CRLF, and mixed input endings
against both LF and CRLF output settings for every fixture, using exact byte comparisons.
It also checks that the next formatting request makes no changes.

The closing fence with a trailing tab and the two opening headers containing backticks
are accepted skips. Their snapshots deliberately show unchanged text.

| Exploration case | Permanent fixture |
| --- | --- |
| header r | `headers/plain_r.md` |
| header R | `headers/plain_uppercase_r.md` |
| header {r} | `headers/executable_r.md` |
| header {R} | `headers/executable_uppercase_r.md` |
| header {r setup} | `headers/rmarkdown_label.md` |
| header {r, echo=FALSE} | `headers/rmarkdown_comma_options.md` |
| header {r setup, include=FALSE} | `headers/rmarkdown_label_options.md` |
| header {r setup, fig.cap="A } brace", cache=TRUE} | `headers/caption_with_brace.md` |
| header {r setup, fig.width=if (TRUE) 4 else 6} | `headers/option_expression.md` |
| header {r #cell echo=false} | `headers/quarto_cell_attributes.md` |
| header {.r} | `headers/pandoc_r_class.md` |
| header {.R} | `headers/pandoc_uppercase_r_class.md` |
| header {#id .r} | `headers/pandoc_id_before_class.md` |
| header {.r #id} | `headers/pandoc_id_after_class.md` |
| header {key=value .r} | `headers/pandoc_attribute_before_class.md` |
| ignore  | `languages/unlabeled.md` |
| ignore python | `languages/plain_python.md` |
| ignore {python} | `languages/executable_python.md` |
| ignore {racket} | `languages/racket.md` |
| ignore {racket .r} | `languages/racket_with_r_class.md` |
| ignore {python .r} | `languages/python_with_r_class.md` |
| ignore {r.foo} | `languages/r_dot_foo.md` |
| ignore {=r} | `languages/raw_r.md` |
| ignore {=r .r} | `languages/raw_r_with_class.md` |
| ignore {.ruby .r} | `languages/first_class_is_ruby.md` |
| ignore {#r} | `languages/id_only.md` |
| ignore {echo=r} | `languages/attribute_only.md` |
| ignore {title="stuff .r more"} | `languages/quoted_r_class.md` |
| ignore rubbish | `languages/rubbish.md` |
| ignore ruby | `languages/ruby.md` |
| fence ~~~ | `fences/tilde.md` |
| fence ~~~~~ | `fences/long_tilde.md` |
| fence &#96;&#96;&#96;&#96; | `fences/long_backtick.md` |
| fence &#96;&#96;&#96; | `fences/backtick.md` |
| closer '&#96;&#96;&#96;&#96;' | `fences/longer_closer.md` |
| closer '&#96;&#96;&#96;  ' | `fences/closer_trailing_spaces.md` |
| closer '&#96;&#96;&#96;\t' | `fences/closer_trailing_tab.md` |
| invalid closer '&#96;&#96;' | `fences/short_closer.md` |
| invalid closer '~~~' | `fences/mismatched_closer.md` |
| invalid closer '&#96;&#96;&#96;bad' | `fences/annotated_closer.md` |
| invalid closer '&#96;&#96;&#96;\x0c' | `fences/closer_trailing_form_feed.md` |
| closer at EOF | `fences/closer_at_eof.md` |
| unclosed R | `fences/unclosed_r.md` |
| unclosed other hides R | `preservation/unclosed_example.md` |
| outer example | `preservation/outer_example.md` |
| outer example with options | `preservation/outer_example_with_options.md` |
| mixed fence inside string | `strings/mixed_fence_markers.md` |
| prefix '  ' | `containers/indented_fence.md` |
| prefix '> ' | `containers/quote.md` |
| prefix '> > ' | `containers/nested_quote.md` |
| prefix '>\t' | `containers/tabbed_quote.md` |
| prefix '    ' | `preservation/four_space_indented_code.md` |
| prefix '\t' | `preservation/tab_indented_code.md` |
| list | `containers/list.md` |
| ordered | `containers/ordered_list.md` |
| nested list | `containers/nested_list.md` |
| quote list | `containers/quoted_list.md` |
| list continuation | `containers/list_continuation.md` |
| list then independent chunk | `containers/list_then_independent_chunk.md` |
| quoted unclosed before independent chunk | `containers/unclosed_quote_then_independent_chunk.md` |
| callout | `containers/callout.md` |
| div | `containers/div.md` |
| raw div | `containers/raw_div.md` |
| footnote continuation | `containers/footnote.md` |
| definition list | `containers/definition_list.md` |
| YAML '' | `metadata/yaml.md` |
| YAML '\ufeff' | `metadata/bom_yaml.md` |
| html comment | `preservation/html_comment.md` |
| script | `preservation/script.md` |
| pre | `preservation/pre.md` |
| math | `raw/math.md` |
| TeX verbatim | `raw/tex_verbatim.md` |
| TeX minted | `raw/tex_minted.md` |
| unsupported attrs | `preservation/unsupported_attributes.md` |
| indented code | `preservation/indented_code.md` |
| shortcode | `preservation/shortcode.md` |
| broken prose | `preservation/broken_prose.md` |
| options preserved | `options/verbatim.md` |
| invalid R beside valid R | `preservation/invalid_r.md` |
| suppressed R beside valid R | `preservation/suppressed_r.md` |
| raw string '' | `strings/raw_string.md` |
| raw string '  ' | `strings/indented_raw_string.md` |
| raw string '> ' | `strings/quoted_raw_string.md` |
| split-tab string | `strings/split_tab.md` |
| closer at EOF CRLF | `fences/closer_at_eof.md` (shared input; the runner constructs CRLF) |
| quote list CRLF | `containers/quoted_list.md` (shared input; the runner constructs CRLF) |
| footnote continuation CRLF | `containers/footnote.md` (shared input; the runner constructs CRLF) |
| YAML '' CRLF | `metadata/yaml.md` (shared input; the runner constructs CRLF) |
| options preserved CRLF | `options/verbatim.md` (shared input; the runner constructs CRLF) |
| raw string '  ' CRLF | `strings/indented_raw_string.md` (shared input; the runner constructs CRLF) |
| TeX display | `raw/tex_display.md` |
| unclosed math | `raw/unclosed_math.md` |
| unclosed TeX | `raw/unclosed_tex.md` |
| normal math | `raw/ordinary_math.md` |
| normal TeX | `raw/ordinary_tex.md` |
| raw boundary inside R 'x=r"(first\n$$\nlast)"\n' | `strings/math_boundary.md` |
| raw boundary inside R 'x=r"(first\n\\begin{verbatim}\nlast)"\n' | `strings/tex_boundary.md` |
| quoted math | `raw/quoted_math.md` |
| raw boundary inside metadata | `metadata/raw_boundary.md` |
| strict language {racket .r} | `languages/racket_with_r_class.md` (shared identical input) |
| strict language {title="stuff .r more"} | `languages/quoted_r_class.md` (shared identical input) |
| strict language {title=".r"} | `languages/quoted_class_only.md` |
| strict language {title=" .r "} | `languages/quoted_class_spaces.md` |
| strict language {r, engine="python"} | `options/engine_python.md` (shared identical input) |
| strict language {r, engine='python'} | `options/engine_single_quotes.md` |
| later YAML | `metadata/later_yaml.md` |
| second YAML | `metadata/second_yaml.md` |
| TeX same nested | `raw/nested_tex.md` |
| quoted TeX | `raw/quoted_tex.md` |
| engine caution {r, engine="python"} | `options/engine_python.md` |
| engine caution {r, engine="R"} | `options/engine_r.md` |
| engine caution {r, "engine"="python"} | `options/engine_quoted_key.md` |
| engine caution {r, fig.cap="engine=python"} | `options/engine_inside_caption.md` |
| engine cell option | `options/cell_engine.md` |
| header expression {r, fig.cap = &#96;caption&#96;} | `headers/backtick_caption.md` |
| header expression {r, &#96;echo&#96;=FALSE} | `headers/backtick_option_name.md` |
| header expression {r, echo=FALSE}   | `headers/comma_options_trailing_spaces.md` |
| raw boundary in HTML comment | `preservation/raw_boundary_in_html_comment.md` |
| TOML metadata | `metadata/toml.md` |
