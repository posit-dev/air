# Language From Path, and `include` Instead of `markdown`

## Overview

Today, one `air.toml` switch, `markdown`, does three jobs at once. It decides which files Air
picks up, which files Air skips, and whether Air even knows `.md`/`.Rmd`/`.qmd` are Markdown.
It's off by default, and it can't express `.Rprofile`, because that's a file name, not a suffix.

This plan splits those jobs apart:

- **What language is this file?** Answered only by the file's path, from a fixed list built into
  Air. `.Rprofile` and `Rprofile.site` are R. `.R`/`.r` are R. `.md`/`.Rmd`/`.rmd`/`.qmd`/`.Qmd`
  are Markdown. Air doesn't know any other file.

- **Should Air format this file?** Answered only by include and exclude patterns. Users get a
  new `include` and `default-include`, which work just like the existing `exclude` and
  `default-exclude`.

- **Both answers are worked out together,** right where each entry point (the folder walker,
  stdin, and the LSP) decides whether to format a file. The formatter is handed a language it
  knows, and never sees an unknown file.

The `markdown` setting goes away. It never shipped, so nobody has to migrate.

What users will notice:

- **`.Rmd` and `.qmd` are formatted by default.** `air format --check` in CI will start failing
  on repos with unformatted R chunks in vignettes, `README.Rmd`, or Quarto sites. Running
  `air format .` once fixes it.

- **Plain `.md` is opt-in** with `include = ["*.md"]`.

- **Formatting only some folders** works with `default-include = false` and
  `include = ["R/**/*.[Rr]", "tests/**/*.[Rr]"]`. An `include` only matches files, so a folder
  pattern like `include = ["R/"]` is an error.

- **Opting out** of something is an exclude, for example `exclude = ["*.qmd"]`.

- **`.Rprofile` and `Rprofile.site` are formatted,** including by `air format .`.

- **`testthat/_snaps/` is always excluded,** including `.R` files from
  `expect_snapshot_file()`, which Air formats today.

- **The editor stops formatting `NAMESPACE`,** and any other file VS Code calls R but Air
  doesn't know by name. `air format NAMESPACE --force` still formats it as R.

## Checklist

Each section leaves the whole workspace building and `just test` passing. Every caller moves
onto `from_path()` before the old lookup is deleted, and the defaults only change once the
language is carried all the way to the formatter.

### 1. Language comes from the path

- [x] Add `SourceLanguage::from_path()` returning `Option`: exact file name first, then suffix
- [x] Unit test file names, every suffix, and case variants

### 2. Carry the language to the formatter

- [x] Add `DiscoveredFile { path, language }`, and return it from the walker
- [x] Write the language step out in `visit_format()`'s two `Include` arms
- [x] Rename `discover_r_file_paths()` to `discover_files()`
- [x] Pass the discovered language into `format_path()` instead of looking it up
- [x] Make `is_stdin_formattable()` return `Option<SourceLanguage>`, and pass it on
- [x] Write the same language step out in `is_stdin_formattable()`'s two `Include` arms
- [x] Write the exclude/include check and the language step out in both LSP format handlers
- [x] Drop the LSP's `language_id == "r"` include fallback

### 3. Delete the old lookup

- [x] Drop the `Unknown` arms in `source::format_source()` and both LSP format handlers
- [x] Remove `SourceLanguage::Unknown`
- [x] Delete `settings/extension.rs` and `FormatSettings::extension_mapping`

### 4. Settings

- [x] Remove `TomlOptions::markdown` and every `if markdown` branch
- [x] Merge the Markdown include list into `DEFAULT_INCLUDE_FILE_PATTERNS`, minus `**/*.md`
- [x] Add `**/.Rprofile` and `**/Rprofile.site` to `DEFAULT_INCLUDE_FILE_PATTERNS`
- [x] Merge `DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS` into `DEFAULT_EXCLUDE_FILE_PATTERNS`
- [x] Move the rooted/unrooted enum out of `ExcludePatterns` into `ConfigurationFilePatterns`
- [x] Rebuild `ExcludePatterns` as a wrapper around it
- [x] Add `IncludePatterns`, which rejects folder patterns (ending in `/`) with an error
- [x] Add `include` and `default-include` to `TomlOptions` and `FormatSettings`
- [x] Regenerate the schema with `just gen-schema` and accept the snapshot

### 5. Matching `include`

- [x] Give `any_include_matched_path()` an `include` argument, and keep it file-only
- [x] Pass `include` at all three callers: the walker, stdin, and the LSP
- [x] CLI test: `include = ["R/"]` is a hard error, and nothing is formatted

### 6. Hidden files in the walker

- [x] Stop the walker skipping hidden entries, and skip them ourselves instead
- [x] Run the hidden check before the `Exclude` match, so `--force` skips them too
- [x] `discovery.rs` test: `.Rprofile` is found, and `.quarto/notes.qmd` and `.github/script.R` aren't
- [x] `discovery.rs` test: `Exclude::Nothing` + `Include::Everything` never enters `.git/`

### 8. Editor

- [x] Format Markdown documents with Air's settings only, ignoring the editor's indent
- [x] Remove the indent TODO in `document_formatting_markdown()`
- [x] LSP test: `.qmd`, no `air.toml`, editor tab size 4, R chunk indented with 2
- [x] Make the VS Code `documentSelector` list every known kind, and drop the `.Rprofile` TODO
- [x] Confirm the project setup command needs no change now that Quarto is on by default

### 9. Remaining

#### Features

- [ ] Support `fmt: skip` or `fmt: off/on` html comments
- [ ] Investigate what needs to change for the Zed extension if anything

#### Editor

- [ ] Give unsaved tabs and notebook cells a stand-in path, like `untitled.md`
- [ ] Look up settings and run the include check on that same stand-in path
- [ ] LSP tests: untitled `markdown` skipped by default, formatted with `include = ["*.md"]`
- [ ] Drop `onLanguage:markdown` from the VS Code `activationEvents`
- [ ] Stop View Syntax Tree and View Format Tree parsing Markdown documents as R

#### Core tests

- [ ] `discovery.rs` tests for `include`, unknown files, and `--force`
- [ ] `discovery.rs` tests for `default-include: false`
- [ ] Test that built-in include patterns only match files `from_path()` knows
- [ ] `source_language.rs` test: a file named just `.md` is unknown
- [ ] Make `test_doublestar_default_patterns` actually run, in both default pattern files
- [ ] `test_include_everything_allows_non_r_files`: rename `test_qmd`, assert the language is R
- [ ] User-level `air.toml` rejects a rooted `include` (and document this?)
- [ ] Make snapshots show a missing final newline again, then re-accept them
- [ ] `discovery.rs` test: `.github/` named directly finds `script.R` inside it

#### CLI tests

- [ ] `.Rmd` and `.qmd` are formatted by default, and `.md` is skipped
- [ ] `include = ["*.md"]` formats `.md`, and `exclude = ["*.qmd"]` skips `.qmd`
- [ ] `default-include = false` with `include = ["R/**/*.[Rr]"]` formats only `R/`
- [ ] `air format .` finds `Rprofile.site`, but not files in `.quarto/`
- [ ] `--stdin-file-path notes.qmd` uses the Markdown formatter
- [ ] `--check` lists a changed `.qmd`
- [ ] `air format .` skips `tests/testthat/_snaps/*.R`
- [ ] `air format . --force` doesn't touch files in `.git/`
- [ ] `air format .Rprofile`, named directly, is formatted
- [ ] `--force notes.md` uses the Markdown formatter, and `--force notes.txt` uses R
- [ ] `include = ["*.txt"]` skips `notes.txt` quietly
- [ ] `--no-configuration` formats `.Rmd` and skips `.md`

#### LSP tests

- [ ] LSP tests: excluded `.md`, included `.md`, `.Rprofile`, and an included unknown file

#### Docs

- [ ] Add `include` and `default-include` sections to `docs/configuration.qmd`
- [ ] List the built-in include and exclude patterns in those docs
- [ ] Add `testthat/_snaps/` to `default-exclude` docs in `toml_options.rs` and configuration.qmd
- [ ] Fix `include` doc-comment examples: `R/**/*.[Rr]`, `tests/testthat/**/*.R`, `=` not `:`
- [ ] Regenerate the schema after the doc-comment fixes
- [ ] CHANGELOG: Quarto/R Markdown on by default, `.md` opt-in, `.Rprofile`, `_snaps/`
- [ ] CHANGELOG: `include`/`default-include`, setup picks Air for `[quarto]`, Markdown indent
- [ ] CHANGELOG: editor no longer formats `NAMESPACE`, `.rprofile`, or `files.associations` R
- [ ] CHANGELOG: `air format NAMESPACE --force` is the way to format `NAMESPACE` now
- [ ] Rewrite "Settings and the command line" in the Quarto plan, and drop its stale items
- [ ] `docs/editor-vscode.qmd`: `[quarto]` uses `Posit.air-vscode`, not `quarto.quarto`
- [ ] `docs/editor-vscode.qmd`: how to set Air as `[markdown]` formatter with `include = ["*.md"]`
- [ ] Neovim, Helix, Emacs, Zed docs: send Markdown and Quarto file types to Air
- [ ] Decide whether `plans/` stays on the branch at merge

## Details

### `SourceLanguage` and `from_path()`

`SourceLanguage` keeps only the languages Air can format:

```rust
#[derive(Debug, Copy, Clone)]
pub enum SourceLanguage {
    R,
    Markdown,
}
```

`SourceLanguage::from_path()` returns `Option<SourceLanguage>`, and `None` means Air doesn't
know the file. It's two `match`es, one on the whole file name and one on the suffix, with each
name and suffix on its own arm. It takes no settings, because nothing about it is configurable.

```rust
fn from_file_name(file_name: &str) -> Option<Self> {
    match file_name {
        ".Rprofile" => Some(Self::R),
        "Rprofile.site" => Some(Self::R),
        _ => None,
    }
}
```

`from_extension()` has the same shape, with arms for `r`, `R`, `md`, `rmd`, `Rmd`, `qmd`, and
`Qmd`.

Rust says a name like `.md` has no suffix, so a file named just `.md` is unknown. That matches
the Quarto plan.

### `include` and `default-include`

These mirror `exclude` and `default-exclude`:

- **`include`** adds patterns on top of the built-in list. The patterns are rooted at the folder
  holding `air.toml`, and they're unrooted for a user-level `air.toml`. They follow the same
  `.gitignore`-style rules as `exclude`, except that an `include` only ever matches files.
  `include = ["R/"]` is an error. Write `include = ["R/**/*.[Rr]"]` instead. This matches
  ruff, where `exclude` can match folders but `include` only matches files.

- **`default-include = false`** drops the built-in list.

- **Exclude always wins** over include.

- **A nested `air.toml` replaces its parent's settings,** the same as today.

The built-in include list becomes `**/*.[Rr]`, `**/*.[Rr]md`, `**/*.[Qq]md`, `**/.Rprofile`, and
`**/Rprofile.site`.

`ExcludePatterns` is currently an enum with a rooted and an unrooted variant. Move that enum
into `file_patterns.rs` as `ConfigurationFilePatterns`, the shared type for patterns that come
from an `air.toml`. Then make `ExcludePatterns` and `IncludePatterns` small wrappers around it,
the way `DefaultExcludePatterns` and `DefaultIncludePatterns` already wrap
`UnrootedFilePatterns`. `IncludePatterns::try_from_iter()` rejects any pattern ending in `/`,
with an error that names the pattern.

### Matching include patterns

`any_include_matched_path()` in `discovery.rs` gets an `include` argument next to
`default_include`. It only matches patterns. It doesn't look at languages.

- **Both `include` and `default_include` are file-only,** through `matched()`. Parent folders
  are never checked.

- **Why not folders?** If `include = ["R/"]` matched through parent folders, it would pick up
  every file under `R/`, including files Air can't format, and the language step would quietly
  throw those out. That's misleading, so folder patterns are an error instead.

- **Spotting a folder pattern is simple:** it ends in `/`. A pattern like `R` (no slash) is
  allowed, because it could also be a file named `R`. It just won't match anything under `R/`.

### Working out the language

There's no shared helper for this. Each entry point writes it out right after its include
check, the same way each already writes out its exclude and include checks with its own
`tracing::trace!` lines:

- **`Include::Matched`:** if no include pattern matches, skip the file, as today. If a pattern
  matches but `SourceLanguage::from_path()` returns `None`, log a `tracing::trace!` line naming
  the glob, and skip the file. That's the quiet skip for `include = ["*.txt"]`. Otherwise, keep
  the language.

- **`Include::Everything`** (`--force`):
  `SourceLanguage::from_path(path).unwrap_or(SourceLanguage::R)`.

Where it's written out:

- **The walker** (`visit_format()`), in both `Include` arms. It pushes
  `DiscoveredFile { path, language }`. `DiscoveredFiles` becomes
  `Vec<Result<DiscoveredFile, ignore::Error>>`, returned from `discover_files()`.
  `format_path()` in `paths.rs` takes the language as an argument.

- **Stdin** (`is_stdin_formattable()`), in both `Include` arms. It returns
  `Option<SourceLanguage>`. `None` means skip, and `Some` is passed to `format_stdin()`.

- **The LSP**, only the `Include::Matched` form, since it has no `--force`.

`source::format_source()` loses its `Unknown` arm, since an unknown file can't reach it.

### Hidden files in the walker

`builder.hidden(true)` drops `.Rprofile` before Air ever sees it. Turn it off, and skip hidden
entries in `visit_format()` ourselves:

- **Hidden folders** (any name starting with `.`) are skipped. That keeps `.git/`,
  `.Rproj.user/`, `.quarto/`, and similar folders out.

- **Hidden files** are skipped, except `.Rprofile`. A hidden file with a known suffix, like
  `.scratch.R`, is still skipped.

- **Only entries found while walking** (depth greater than 0) get this check. A path named
  directly on the command line is never skipped for being hidden, so `air format .Rprofile` and
  `air format .github/` still work.

- **The check runs before the `Exclude` match, and doesn't depend on `Exclude` or `Include`.**
  `--force` turns into `Exclude::Nothing` + `Include::Everything`, which skips the `**/.git/`
  default exclude. Today, `builder.hidden(true)` is the only thing keeping `.git/` out under
  `--force`. If the new check lived inside the `Exclude::Matched` arm, `air format . --force`
  would walk into `.git/` and treat every file there as R.

- **Tests use hidden folders that aren't default excludes,** like `.quarto/` and `.github/`.
  A `.git/` test alone would pass even without the hidden check, because `**/.git/` is already
  a default exclude. The one exception is the `--force` test, where `.git/` is exactly the
  point.

### LSP

Each format handler in `handlers_format.rs` writes the steps out itself, the same way the
walker and stdin do:

- **For a saved document,** it runs `is_document_excluded_from_formatting()`
  (`crates/lsp/src/file_patterns.rs`), which does the exclude check and then the include check.
  Then it gets the language from `SourceLanguage::from_path()`.

- **For a document with no path,** it gets the language from the editor's language name
  (`LanguageId::source_language()` in `crates/lsp/src/language.rs`).

- **`None` means `Ok(None)`.** That covers `include = ["*.txt"]` and unknown language names.

- **The `language_id == "r"` fallback is gone.** A saved file is formatted only if its path
  passes the include check and `from_path()` knows it.

The stand-in path work below changes the path-less case:

- **Every document has a path.** A saved document uses its real path. An unsaved tab or a
  notebook cell gets a stand-in path, picked from the editor's language name: `r` gives
  `untitled.R`, `markdown` gives `untitled.md`, and `quarto` gives `untitled.qmd`. Any other
  language gets no path, and isn't formatted.

- **An unsaved tab's stand-in goes in the workspace when there's one.** Notebook cells never do.
  `settings_for_url()` already uses
  `{workspace}/untitled` for unsaved tabs when exactly one workspace is open. That logic moves
  into one function that returns the document's path, real or stand-in, for example
  `{workspace}/untitled.md`. The settings lookup and the include check both use that path, so
  they can't disagree. Otherwise, the stand-in is a bare `untitled.md`, and Air's default
  settings apply, as they do today. Default settings only hold patterns that match at any
  depth, so a bare name is safe.

- **That's what keeps `.md` opt-in in the editor.** An unsaved Markdown tab is formatted only
  when `include` would also pick up a saved `.md` file at the workspace root.

- **Both handlers keep writing the steps out themselves.** The stand-in path just means they
  always go down the saved-document branch.

### Markdown indentation in the editor

When there's no `air.toml`, the LSP mixes the editor's indent settings into Air's
(`WorkspaceSettings::to_format_options()` calls `DocumentSettings::merge()`). The editor's value
is `editor.tabSize`, asked for per document, and VS Code's default is 4. The TODO in
`document_formatting_markdown()` says this can't reach Markdown because `markdown = true` needed
an `air.toml`. With Quarto on by default, it can:

```text
No air.toml, VS Code's default editor.tabSize = 4
Save analysis.qmd in VS Code   →  R chunks indented with 4 spaces
air format --check . in CI     →  CLI wants 2 spaces, check fails
```

`document_formatting_markdown()` uses `workspace_settings.settings().format.to_format_options()`
instead, so Markdown documents only ever see Air's settings, the same as the CLI. R documents
keep merging the editor's settings as they do today. The TODO goes away.

### VS Code

The `documentSelector` stops copying the include patterns. It lists every file kind Air
*knows*: `**/*.[Rr]`, `**/.Rprofile`, `**/Rprofile.site`, `**/*.md`, `**/*.[Rr]md`, and
`**/*.[Qq]md`. The server's include/exclude check then decides whether to format each one. That
way, `include = ["*.md"]` works in the editor without any change on the VS Code side.

### No code comments

Don't write code comments. If one feels essential, write `// TODO-DAVIS` and tell Davis.
Doc-comments that mention `markdown = true/false` or `SourceLanguage::Unknown` must be updated
or removed.

## Non-goals and accepted costs

- **No `air.toml` option for teaching Air new suffixes or file names.** The built-in list is
  enough until someone asks. Adding one later would also mean solving how the editor learns to
  send those files.

- **Hidden means "name starts with `.`".** Windows files that are hidden only by a file
  attribute are no longer skipped by the walker. That's rare in R projects, and include patterns
  still filter them.

- **CI breaks once on upgrade** for repos with unformatted `.Rmd`/`.qmd`. The fix is one
  `air format .`, and the CHANGELOG will say so.

- **Hidden folders stay skipped** even if a user's `include` points into one, for example
  `.github/`. Air already behaves this way today.

- **The language step is written out at each entry point, not shared.** "Skip unknown files"
  appears in the walker, stdin, and both LSP format handlers, and "forced unknown files become
  R" in the walker and stdin. Davis prefers seeing the decision where it happens. The tests
  cover each copy.

- **`include` can't name a folder.** `include = ["R/"]` is an error, and `include = ["R"]`
  only matches a file named `R`. Users write `R/**/*.[Rr]` instead.

- **The editor doesn't format `NAMESPACE`.** It isn't a known file name, so it's never sent
  to Air. `air format NAMESPACE --force` formats it as R. VS Code still labels it as R for
  syntax highlighting, through `filenames` in `package.json`.

- **VS Code lists Air as a formatter for every `.md` file,** even though `.md` is only
  formatted when `include` picks it up. The `documentSelector` is fixed when the extension
  starts, and VS Code globs can't express `air.toml` include rules. Users with another Markdown
  formatter may need to set `[markdown]`'s default formatter once.

- **Unsaved tabs act like a file at the workspace root.** With `default-include = false` and
  `include = ["R/**/*.[Rr]"]`, an unsaved R tab isn't formatted, because
  `{workspace}/untitled.R` isn't inside `R/`. Patterns tied to a folder, like `include = ["/docs/*.md"]`, don't cover unsaved
  tabs either. Notebook cells aren't affected, since they use default settings.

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
