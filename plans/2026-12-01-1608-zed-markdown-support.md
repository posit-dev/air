# Zed: Send R Markdown, Quarto, and Markdown Files to Air

## Overview

The language-from-path PR teaches Air to format `.Rmd`, `.qmd`, and (opt-in) `.md` files. Zed
never sends those files to Air, though. The Zed extension tells Zed to use Air for one
language, `R`, in [editors/zed/extension.toml](../editors/zed/extension.toml):

```toml
[language_servers.air]
name = "Air Language Server"
languages = ["R"]
```

This plan adds the two languages that cover those files, checks the result by hand in Zed,
and updates the Zed docs. Air itself doesn't change. Its include and exclude rules already
decide what gets formatted, the same as in VS Code.

Start this after the language-from-path PR is merged.

## Checklist

### 1. Extension

- [ ] Change `languages` to `["R", "RMarkdown", "Markdown"]` in `editors/zed/extension.toml`

### 2. Check by hand in Zed

- [ ] Install `editors/zed` with `zed: install dev extension`, using a local Air build
- [ ] `.R` is still formatted on save
- [ ] `.Rmd` and `.qmd` are formatted on save, with no `air.toml`
- [ ] `.md` still goes to Prettier by default
- [ ] With Air picked as Markdown's formatter, `.md` is left alone with no `air.toml`
- [ ] With Air picked as Markdown's formatter, `.md` is formatted with `include = ["*.md"]`
- [ ] With the R extension's `r_language_server` on, find out which server formats `.Rmd`
- [ ] `"!air"` under `Markdown`'s `language_servers` stops Air starting for `.md`

### 3. Docs

- [ ] `docs/editor-zed.qmd`: add `RMarkdown` next to `R` in every settings example
- [ ] `docs/editor-zed.qmd`: the "`air` before `r_language_server`" warning covers `RMarkdown`
- [ ] `docs/editor-zed.qmd`: how to format `.md` with Air
- [ ] `docs/editor-zed.qmd`: how to stop Air starting for `.md` files
- [ ] CHANGELOG: the Zed extension now sends `.Rmd`, `.qmd`, and `.md` files to Air

## Details

### What Zed calls each file

Zed gives each file a language name based on its ending. Air can only be attached to a
language name, not to an ending.

| File                   | Zed language name | Comes from                                  |
| ---------------------- | ----------------- | ------------------------------------------- |
| `.R`, `.r`             | `R`               | The R extension (`ocsmit/zed-r`)            |
| `.Rmd`, `.rmd`, `.qmd` | `RMarkdown`       | The same R extension                        |
| `.md`                  | `Markdown`        | Built into Zed                              |

The docs already tell users to install the R extension, so `RMarkdown` is always there.

### Why no `language_ids`

`language_ids` in `extension.toml` changes the language name Zed sends to Air. Without it,
Zed sends the name in lowercase: `r`, `rmarkdown`, `markdown`. Air only reads that name for a
document with no path on disk, and Zed only sends saved files, so every document has a path.
Air picks the language from the path instead.

### Why `.md` stays opt-in in Zed

Two things keep Air away from `.md` files unless the user asks:

- **Air says no.** Without `include = ["*.md"]`, Air returns no changes for `.md`.

- **Zed picks Prettier first.** Zed's default formatter for Markdown is its built-in Prettier.
  Users have to name Air as the formatter themselves:

  ```json
  {
    "languages": {
      "Markdown": {
        "formatter": { "language_server": { "name": "air" } }
      }
    }
  }
  ```

`RMarkdown` has no Prettier setup in Zed, so Zed sends its formatting to a language server.
Which one depends on the order in `language_servers`, the same as for `R` today. That's why
the existing warning about putting `"air"` first has to cover `RMarkdown` too.

### Release order

This needs an Air release with Markdown support to ship before the extension. See the
accepted cost about old Air below.

## Non-goals and accepted costs

- **No `Quarto` in `languages`.** The only Zed Quarto extension is a small personal project
  that only adds colors. If someone has it installed, Zed may call `.qmd` files `Quarto`, and Air
  won't get them. Adding it later is a one-word change.

- **`.Rprofile`, `Rprofile.site`, and `.Qmd` aren't sent to Air.** The R extension doesn't
  claim these, so Zed treats them as plain text. Left for later.

- **Old Air on PATH reads `.Rmd`/`.md` as R.** The extension uses the Air on PATH first. Air
  0.13.0 and earlier pass every saved file, so they'd try to read Markdown as R. Usually that's
  a quiet parse error. Rarely, a Markdown file that is also valid R gets formatted as R.

- **Air starts whenever a `.md` file is opened,** even in projects with no R. It makes no
  changes there. Users can turn it off with `"!air"`. VS Code has the same cost.

---

## Plan Maintenance (for the executing agent)

- Check off items (`- [ ]` -> `- [x]`) in the same turn you finish the work. Don't save it
  for later.
- Add new items when you find more work.
- Use small edits for check-offs; the file is wrapped so each one touches one short line.
- Before the final commit, run the simplify check (`~/.agents/skills/code-simplify/SKILL.md`)
  in diff mode against the branch base. Make the cuts that don't change behavior and list them
  in your hand-off. Ask the user about the cuts that need a decision.
- Do not commit this file.
