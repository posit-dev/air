# Changelog

# Development version

- Air now natively formats R code cells within Quarto, R Markdown, and
  (optionally) Markdown documents. Read all about this feature and how to
  enable it in your editor in our new
  [markdown guide](https://posit-dev.github.io/air/markdown.html) (#455).

- New `include` and `default-include` options, similar in spirit to the existing
  `exclude` and `default-exclude` options. These options should rarely be
  needed, but there are at least two use cases for them:

  - Air doesn't format Markdown documents by default, but you can opt-in to
    formatting of them with `include = [ "*.md" ]`.

  - If you'd like to completely control which files Air formats when you run
    `air format .`, then set `default-include = false` and supply a list of
    `include`s instead.

- `.Rprofile` and `Rprofile.site` have been added to `default-include`s, meaning
  that `air format .` will now find and format them.

- `testthat/_snaps/` has been added to `default-exclude`s.

- Air now reports invalid escapes in strings and backtick-quoted names as syntax
  errors, like `"\q"`, `"\0"`, and `"\u0041\x41"`.

- Fixed a number of language server issues with `line-ending`:

  - Explicit `line-ending = "crlf"` no longer inserts extra newlines into
    documents with Unix line endings (#314), or `\r\r\n` line endings into
    documents that already use Windows line endings.

  - Explicit `line-ending = "lf"` now converts documents with Windows line
    endings rather than silently leaving them as is.

  - Range formatting always keeps the document's existing line endings.

# 0.13.0

- Air no longer utilizes [tree-sitter-r](https://github.com/r-lib/tree-sitter-r)
  for parsing R files. Instead, Air now ships with a completely custom R parser
  written entirely in Rust. This comes with a number of benefits!

  - Air is now roughly 2x faster. Formatting all of dplyr has gone from 300ms to
    150ms on an M2 Mac. The actual parsing stage is around 7x faster.

  - Air now emits precise error messages when a file fails to parse due to
    syntax errors.

  - Air no longer has C in its dependency chain. This means that we'll be able
    to add WASM support for Air much easier now.

  If you are building a Rust based project that needs to parse R files, we
  encourage you to use our `air_r_parser` crate (pinned to a git SHA since we
  haven't put it on crates.io yet).

- We've fixed a number of minor issues through the new parser:

  - Air more accurately accepts certain syntax:

    - `r"|...|"`, which are raw strings using the undocumented `|` delimiter

    - `%a\b%` where previously the `\` failed to parse

    - `for` loops with `...` or `..1` as the loop variable, like
      `for (... in x)`

    - Unary `?` and `~` now have correct precedence when mixed with their binary
      counterparts (#565).

  - Air more accurately rejects certain syntax errors:

    - `1 2`, which are two expressions side by side without a semicolon or
      newline

    - Stray top-level `;`

    - `pkg::` without a right-hand side

    - `x$1` where the right-hand side is not an identifier

    - `=` assignment where R doesn't allow it, i.e. in argument values,
      parameter defaults, `if` and `while` conditions, and `for` loop sequences
      (#563)

- Air now emits much improved diagnostics at the command line. In particular,
  syntax errors in both R files and your `air.toml` are reported with a *code
  frame* that shows the exact location of the issue (#558):

  ```
  > air format .

  R/arrange.R:137:13 parse ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    ✖ Expected a loop sequence but instead found ')'.

      135 │   names(cols) <- as.character(seq_dots)
      136 │
    > 137 │   for (i in ) {
          │             ^
      138 │     name <- vec_paste0("..", i)
      139 │     dot <- dots[[i]]


  R/case-when.R:301:5 parse ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    ✖ Expected `,` but instead found `values`.

      299 │   .size <- case_when_size_common(
      300 │     conditions = conditions
    > 301 │     values = values,
          │     ^^^^^^
      302 │     size = .size
      303 │   )


  format ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    ✖ Found 2 errors.
  ```

  And for an `air.toml` issue:

  ```
  > air format . --check

  air.toml:2:15 configuration ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    ✖ unknown variant `aut`, expected one of `auto`, `lf`, `crlf`, `native`

      1 │ [format]
    > 2 │ line-ending = "aut"
        │               ^^^^^


  format ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

    ✖ Found 1 error.
  ```

- Air no longer emits colored output when stderr is not a terminal, such as when
  stderr is redirected to a file.

- Fixed an issue where formatting a curly-curly expression, like `{{ x }}`, with
  a comment between its inner and outer braces wasn't idempotent (#541).

# 0.12.0

- New `--no-configuration` flag to format with Air's built-in defaults without
  loading a project or user configuration file (#479, @LeonidasZhak).

- `data.table::rowwiseDT()` calls are now formatted as tables by default (#525,
  @MichaelChirico). Empty named arguments like `x =` are treated as column
  headers of the table.

# 0.11.0

- New support for a user level `air.toml`. This is used as a fallback instead of
  Air's default settings whenever there isn't a project level `air.toml`
  available (#309):

  - On Linux and macOS, place it at `~/.config/air/air.toml`.
  - On Windows, place it at `%APPDATA%\air\air.toml`.

  For shared projects, we highly recommend using a version controlled project
  level `air.toml` instead to ensure that everyone shares the same settings.

# 0.10.0

- New `assignment-style` option to enforce a preferred assignment operator, with
  the following values:

  - `"arrow"`: Use `<-`. This is the default, aligning Air further with the
    [tidyverse style
    guide](https://style.tidyverse.org/syntax.html#assignment-1).

  - `"equal"`: Use `=`.

  - `"preserve"`: Assignment operators are preserved as is.

  Note that prior to this option, Air's behavior was implicitly `"preserve"`.
  Set `"preserve"` or `"equal"` directly if you prefer either of those behaviors
  (#502).

- Fixed an issue where `# fmt: skip file` in a file with CRLF line endings would
  result in `\r\n` line endings getting converted to `\r\r\n` (#498).

- Updated bundled tree-sitter-r, which comes with a few small fixes:

  - Hexadecimal constants with decimals are no longer parsed as two separate
    values (#495).

  - `.{digit}` (like `.1`) is now correctly parsed as a double rather than as an
    identifier. This means that things like `function(.1 = 1) {}`, where `.1` is
    expected to be an identifier but not a double, now correctly fails to parse
    (#496).

  - `else` is no longer consumed as eagerly in some special cases (#499).

# 0.9.0

- New `--stdin-file-path <path>` to read from stdin. Read more about this on
  [the website](https://posit-dev.github.io/air/cli.html#stdin) (#471).

- Air's behavior relating to directly supplied files and the `exclude` /
  `default-exclude` options has changed to be safer by default. Previously,
  `air format cpp11.R` would format `cpp11.R`, even though it was part of the
  set of `default-exclude`s, because we assumed that a direct request from a
  user like this could override these rules. However, tools such as pre-commit
  or IDEs that format via stdin will blindly call `air format` on any file that
  changes and have no knowledge of whether that file should be excluded or not.
  For this reason, we now exclude files that match `exclude` or
  `default-exclude` patterns even if they are directly supplied on the command
  line.

  Similarly, `air format my.qmd` no longer attempts to format `my.qmd`. This
  file is not excluded by `exclude` or `default-exclude`, but is also not
  included by our internal set of `default-include`s, which currently only
  accept `.R` and `.r` files. Rather than blindly trying to format this directly
  supplied file, Air now ignores it (#476).

- New `--force` flag to bypass all exclusion and inclusion rules and force a
  file or folder to be formatted. This flag applies recursively, meaning that
  all files within a forced folder will also be forcibly formatted, regardless
  of file type. This flag should rarely be needed, but serves as an escape hatch
  for cases like `air format r-code.txt --force`, which is no longer
  automatically formatted by Air as of this release due to the change mentioned
  above (#478).

- New `air generate-shell-completion <SHELL>` hidden command that emits a script
  to stdout that generates shell completions. Supports bash, zsh, fish,
  powershell, and elvish (#477, @salim-b).

  For zsh, run the following to add to your `.zshrc`:

  ```bash
  echo 'eval "$(air generate-shell-completion zsh)"' >> ~/.zshrc
  ```

  For powershell, run the following to add to your profile:

  ```powershell
  if (!(Test-Path -Path $PROFILE)) {
    New-Item -ItemType File -Path $PROFILE -Force
  }
  Add-Content -Path $PROFILE -Value '(& air generate-shell-completion powershell) | Out-String | Invoke-Expression'
  ```

  Then restart your shell and type `air <tab>` to see completions.

# 0.8.2

- Air is now distributed on PyPI as `air-formatter` (#467).

  This allows air to be invoked via uv:

  ```bash
  # Global install of `air`
  uv tool install air-formatter
  air format .

  # One-off run
  uvx --from air-formatter air format .
  ```

- Air is now code-signed on Windows (#461).

# 0.8.1

- Added color to Air's terminal help. Disable by setting the environment
  variable `NO_COLOR=1` (#447, @etiennebacher).

- Fixed an issue with Unicode elements and table alignment (#449).

# 0.8.0

- Added support for table formatting of `tribble()` and `fcase()` calls (#113).
  You can also opt into table formatting for any other call with the
  `# fmt: table` comment directive, or the `table` TOML option. See also the
  `default-table` option to turn off Air's defaults for `tribble()` and
  `fcase()`.

  Note: This feature is experimental. We'd be grateful for any feedback!

- Formulas are now treated like assignment operators rather than like comparison
  operators, which means they now left-align expression chains on the right-hand
  side of the formula, respect persistent line breaks, and never automatically
  break around the `~` operator itself (#336, #402).

  With model formulas:

  ```r
  # Before:
  y ~
    year +
      age +
      size

  # After:
  y ~
    year +
    age +
    size
  ```

  With complex `case_when()` calls:

  ```r
  # Before:
  case_when(
    x %in% c(1, 2) ~
      {
        this + complex + thing
      },
    x %in% c(3, 4) ~
      {
        that + thing
      }
  )

  # After:
  case_when(
    x %in% c(1, 2) ~ {
      this + complex + thing
    },
    x %in% c(3, 4) ~ {
      that + thing
    }
  )
  ```

# 0.7.1

- We now recommend using [Tombi](https://github.com/tombi-toml/tombi) for
  `air.toml` autocompletion and validation instead of Even Better TOML. Tombi is
  easily installable from the [VS Code
  Marketplace](https://marketplace.visualstudio.com/items?itemName=tombi-toml.tombi),
  the [OpenVSX Marketplace](https://open-vsx.org/namespace/tombi-toml), as a
  [Zed
  extension](https://zed.dev/extensions?query=tombi&filter=language-servers), or
  using some other [supported installation
  method](https://tombi-toml.github.io/tombi/docs/installation). We've improved
  on our `air.toml` configuration documentation to help tombi provide the best
  `air.toml` editing experience (#371).

# 0.7.0

- Autobracing is a new feature applied to if statements, for loops, while loops,
  repeat loops, and function definitions. This feature will automatically add
  `{}` around the body of these code elements in certain cases to maximize
  readability, consistency, and portability (#225, #334).

  For example:

  ```r
  if (condition)
    a

  # Becomes:
  if (condition) {
    a
  }
  ```

  ```r
  fn <- function(
    a, b
  ) a + b

  # Becomes:
  fn <- function(
    a,
    b
  ) {
    a + b
  }
  ```

  Single line if statements and function definitions are still allowed in
  certain contexts:

  ```r
  list(a = if (is.null(x)) NA else x)

  map(xs, function(x) x + 1)
  ```

- Empty `{}` are no longer ever expanded (#43).

  This allows for syntax like:

  ```r
  dummy <- function() {}

  while (waiting()) {}

  switch(x, a = {}, b = 2)

  function(
    expr = {}
  ) {
    this_first()
    expr
  }
  ```

- Binary exponents are now supported in hexadecimal constants (#357).

- `NULL` is now allowed in function call argument name position (#357).

- Fixed a case where some valid raw strings would cause a parse error (#255).

# 0.6.0

- Added documentation on using Air's GitHub Action,
  [setup-air](https://github.com/posit-dev/setup-air).

- Added documentation on using Air in
  [Zed](https://github.com/zed-industries/zed).

# 0.5.0

- Added support for a `skip` field in `air.toml` (#273).

  This is an extension of the `# fmt: skip` comment feature that provides a
  single place for you to list functions you never want formatting for. For
  example:

  ```toml
  skip = ["tribble", "graph_from_literal"]
  ```

  This `skip` configuration would skip formatting for these function calls, even
  without a `# fmt: skip` comment:

  ```r
  tribble(
    ~x, ~y,
     1,  2,
     3,  4
  )

  igraph::graph_from_literal(A +-+ B +---+ C ++ D + E)
  ```

  We expect this to be useful when working with packages that provide domain
  specific languages that come with their own unique formatting conventions.

- Fixed an issue where `air.toml` settings were not being applied to the correct
  R files (#294).

# 0.4.1

- Language server configuration variables are now fully optional, avoiding
  issues in editors like Zed or Helix (#246).

# 0.4.0

- Parenthesized expressions now tightly hug (#248).

- We now allow up to 2 lines between top-level elements of a file. This makes it
  possible to separate long scripts into visually distinct sections (#40).

- Unary formulas (i.e. anonymous functions) like `~ .x + 1` now add a space
  between the `~` and the right-hand side, unless the right-hand side is very
  simple, like `~foo` or `~1` (#235).

- Semicolons at the very start or very end of a file no longer cause the parser
  to panic (#238).

- Assigned pipelines no longer double-indent when a persistent line break is
  used (#220).

- Hugging calls like:

  ```r
  list(c(
    1,
    2
  ))
  ```

  are no longer fully expanded (#21).

- Assigned pipelines no longer double-indent (#220).

- Added support for special "skip" comments.

  Use `# fmt: skip` to avoid formatting the following node and all of its
  children. In this case, the `tribble()` call and all of its arguments (#52).

  ```r
  # fmt: skip
  tribble(
    ~a, ~b,
     1,  2
  )
  ```

  Use `# fmt: skip file` to avoid formatting an entire file. This comment must
  appear at the top of the file before any non-comment R code (#219).

# 0.3.0

- Air has gained support for excluding files and folders (#128).

  - Air now excludes a set of default R files and folders by default. These
    include generated files such as `cpp11.R` and `RcppExports.R`, as well as
    folders that may contain such files, like `renv/` and `revdep/`. If you'd
    prefer to have Air format these files as well, set the new `default-exclude`
    option to `false`.

  - To add additional files or folders to exclude, use the new `exclude` option.
    This accepts a list of `.gitignore` style patterns, such as
    `exclude = ["file.R", "folder/", "files-like-*-this.R"]`.

- Linux binaries are now available. Note that your Linux distribution must
  support glibc 2.31+ for the binary to work (#71).

- ARM Windows binaries are now available (#170).

# 0.2.0

- Initial public release, yay!

  Note that we first released 0.2.0 as 1.0.0. If you have installed the VS Code
  extension or the CLI program as 1.0.0, please uninstall it.

- Fixed an issue where the language server failed to start due to logging being
  initialized twice.

- Added a synchronization mechanism between IDE and Air settings. See
  documentation for more information
  https://posit-dev.github.io/air/configuration.html#settings-synchronization.

- Renamed `ignore-magic-line-break` to `persistent-line-breaks` (#177).

- In the CLI, errors and warnings are now written to stderr. This allows you to
  see issues that occur during `air format`, such as parse errors or file not
  found errors (#155).

- New global CLI option `--log-level` to control the log level. The default is
  `warn` (#155).

- New global CLI option `--no-color` to disable colored output (#155).

- Air now supports `.air.toml` files in addition to `air.toml` files. If both
  are in the same directory, `air.toml` is preferred, but we don't recommend
  doing that (#152).

# 0.1.2

- The default indent style has been changed to spaces. The default indent width
  has been changed to two. This more closely matches the overwhelming majority
  of existing R code.

- Parse errors in your document no longer trigger an LSP error when you request
  document or range formatting (which typically would show up as an annoying
  toast notification in your code editor) (#120).

- `air format` is now faster on Windows when nothing changes (#90).

- `air format --check` now works correctly with Windows line endings (#123).

- Magic line breaks are now supported in left assignment (#118).

# 0.1.1

- The LSP gains range formatting support (#63).

- The `air format` command has been improved and is now able to take multiple
  files and directories.

# 0.1.0

- Initial release.
