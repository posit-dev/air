# Extraction POC Case Results

Expected output is recorded in `cases.json`; exact outputs are in `results.json`.

A mismatch is a result to investigate, not automatically an implementation bug.

| Case | Group | q2 | Scanner | Permissive parser |
| --- | --- | --- | --- | --- |
| header r | headers | Matches | Matches | Matches |
| header R | headers | Matches | Matches | Matches |
| header {r} | headers | Matches | Matches | Matches |
| header {R} | headers | Matches | Matches | Matches |
| header {r setup} | headers | Differs | Matches | Matches |
| header {r, echo=FALSE} | headers | Differs | Matches | Matches |
| header {r setup, include=FALSE} | headers | Differs | Matches | Matches |
| header {r setup, fig.cap="A } brace", cache=TRUE} | headers | Differs | Matches | Matches |
| header {r setup, fig.width=if (TRUE) 4 else 6} | headers | Differs | Matches | Matches |
| header {r #cell echo=false} | headers | Matches | Matches | Matches |
| header {.r} | headers | Matches | Matches | Matches |
| header {.R} | headers | Matches | Matches | Matches |
| header {#id .r} | headers | Matches | Matches | Matches |
| header {.r #id} | headers | Differs | Matches | Matches |
| header {key=value .r} | headers | Differs | Matches | Matches |
| ignore  | headers | Matches | Matches | Matches |
| ignore python | headers | Matches | Matches | Matches |
| ignore {python} | headers | Matches | Matches | Matches |
| ignore {racket} | headers | Matches | Matches | Matches |
| ignore {racket .r} | headers | Matches | Matches | Matches |
| ignore {python .r} | headers | Matches | Matches | Matches |
| ignore {r.foo} | headers | Matches | Matches | Matches |
| ignore {=r} | headers | Matches | Matches | Matches |
| ignore {=r .r} | headers | Matches | Matches | Matches |
| ignore {.ruby .r} | headers | Matches | Matches | Matches |
| ignore {#r} | headers | Matches | Matches | Matches |
| ignore {echo=r} | headers | Matches | Matches | Matches |
| ignore {title="stuff .r more"} | headers | Matches | Matches | Matches |
| ignore rubbish | headers | Matches | Matches | Matches |
| ignore ruby | headers | Matches | Matches | Matches |
| fence ~~~ | boundaries | Differs | Matches | Matches |
| fence ~~~~~ | boundaries | Differs | Matches | Matches |
| fence \`\`\`\` | boundaries | Differs | Matches | Matches |
| fence \`\`\` | boundaries | Differs | Matches | Matches |
| closer '\`\`\`\`' | boundaries | Matches | Matches | Matches |
| closer '\`\`\`  ' | boundaries | Matches | Matches | Matches |
| closer '\`\`\`\t' | boundaries | Matches | Matches | Differs |
| invalid closer '\`\`' | boundaries | Matches | Matches | Matches |
| invalid closer '~~~' | boundaries | Matches | Matches | Matches |
| invalid closer '\`\`\`bad' | boundaries | Matches | Matches | Matches |
| invalid closer '\`\`\`\x0c' | boundaries | Matches | Matches | Matches |
| closer at EOF | boundaries | Differs | Matches | Matches |
| unclosed R | boundaries | Matches | Matches | Matches |
| unclosed other hides R | boundaries | Matches | Matches | Matches |
| outer example | boundaries | Matches | Matches | Matches |
| outer example with options | boundaries | Matches | Matches | Matches |
| mixed fence inside string | boundaries | Matches | Matches | Matches |
| prefix '  ' | containers | Differs | Matches | Matches |
| prefix '> ' | containers | Differs | Differs | Matches |
| prefix '> > ' | containers | Differs | Differs | Matches |
| prefix '>\t' | containers | Differs | Differs | Matches |
| prefix '    ' | containers | Matches | Matches | Matches |
| prefix '\t' | containers | Matches | Matches | Matches |
| list | containers | Differs | Differs | Matches |
| ordered | containers | Differs | Differs | Matches |
| nested list | containers | Differs | Differs | Matches |
| quote list | containers | Differs | Differs | Matches |
| list continuation | containers | Differs | Matches | Matches |
| list then independent chunk | containers | Matches | Differs | Matches |
| quoted unclosed before independent chunk | containers | Matches | Matches | Matches |
| callout | containers | Differs | Matches | Matches |
| div | containers | Differs | Matches | Matches |
| raw div | containers | Differs | Matches | Matches |
| footnote continuation | containers | Differs | Differs | Matches |
| definition list | containers | Differs | Differs | Matches |
| YAML '' | opaque content | Matches | Matches | Matches |
| YAML '\ufeff' | opaque content | Matches | Matches | Matches |
| html comment | opaque content | Matches | Differs | Matches |
| script | opaque content | Differs | Differs | Matches |
| pre | opaque content | Differs | Differs | Matches |
| math | opaque content | Matches | Differs | Matches |
| TeX verbatim | opaque content | Differs | Differs | Matches |
| TeX minted | opaque content | Differs | Differs | Matches |
| unsupported attrs | tolerance | Differs | Matches | Matches |
| indented code | tolerance | Differs | Matches | Matches |
| shortcode | tolerance | Differs | Matches | Matches |
| broken prose | tolerance | Differs | Matches | Matches |
| options preserved | formatting | Differs | Matches | Matches |
| invalid R beside valid R | formatting | Matches | Matches | Matches |
| suppressed R beside valid R | formatting | Matches | Matches | Matches |
| raw string '' | strings | Matches | Matches | Matches |
| raw string '  ' | strings | Matches | Matches | Matches |
| raw string '> ' | strings | Matches | Differs | Matches |
| split-tab string | strings | Matches | Matches | Matches |
| closer at EOF CRLF | boundaries | Differs | Matches | Matches |
| quote list CRLF | containers | Differs | Differs | Matches |
| footnote continuation CRLF | containers | Differs | Differs | Matches |
| YAML '' CRLF | opaque content | Matches | Matches | Matches |
| options preserved CRLF | formatting | Differs | Matches | Matches |
| raw string '  ' CRLF | strings | Matches | Matches | Matches |
| TeX display | opaque content | Differs | Differs | Matches |
| unclosed math | opaque content | Matches | Differs | Matches |
| unclosed TeX | opaque content | Matches | Differs | Matches |
| normal math | opaque content | Matches | Matches | Matches |
| normal TeX | opaque content | Differs | Matches | Matches |
| raw boundary inside R 'x=r"(first\n$$\nlast)"\n' | strings | Matches | Matches | Matches |
| raw boundary inside R 'x=r"(first\n\\begin{verbatim}\nlast)"\n' | strings | Matches | Matches | Matches |
| quoted math | opaque content | Matches | Matches | Matches |
| raw boundary inside metadata | opaque content | Matches | Matches | Matches |
| strict language {racket .r} | headers | Matches | Matches | Matches |
| strict language {title="stuff .r more"} | headers | Matches | Matches | Matches |
| strict language {title=".r"} | headers | Matches | Matches | Matches |
| strict language {title=" .r "} | headers | Matches | Matches | Matches |
| strict language {r, engine="python"} | headers | Matches | Matches | Matches |
| strict language {r, engine='python'} | headers | Matches | Matches | Matches |
| later YAML | opaque content | Matches | Differs | Matches |
| second YAML | opaque content | Matches | Differs | Matches |
| TeX same nested | opaque content | Differs | Differs | Matches |
| quoted TeX | opaque content | Differs | Differs | Matches |
| engine caution {r, engine="python"} | headers | Matches | Matches | Matches |
| engine caution {r, engine="R"} | headers | Matches | Matches | Matches |
| engine caution {r, "engine"="python"} | headers | Matches | Matches | Matches |
| engine caution {r, fig.cap="engine=python"} | headers | Matches | Matches | Matches |
| engine cell option | headers | Differs | Matches | Matches |
| header expression {r, fig.cap = \`caption\`} | headers | Differs | Differs | Differs |
| header expression {r, \`echo\`=FALSE} | headers | Differs | Differs | Differs |
| header expression {r, echo=FALSE}   | headers | Differs | Matches | Matches |
| raw boundary in HTML comment | opaque content | Matches | Matches | Matches |
| TOML metadata | opaque content | Differs | Differs | Matches |

| Engine | Exact matches | Stable after one format |
| --- | --- | --- |
| q2 | 71/119 | 119/119 |
| scanner | 90/119 | 119/119 |
| pulldown | 116/119 | 119/119 |
