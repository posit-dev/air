# A tab after a block quote marker breaks a fenced block inside a list

A fenced code block inside a quoted list is split into two unfinished blocks when the quote
marker is followed by a tab. Biome then adds closing fences in the wrong places. This changes
how the document renders: `hello` stops being the content of the original code block.

This is ordinary CommonMark. It does not use Quarto, R, definition lists, or any other Pandoc
extension. The parser reports no diagnostics for the input.

## Input

Each of the three lines starts with `>` followed by one **literal tab**. The snippet below
contains the actual tab characters, not the two characters `\t`.

````markdown
>	- ```text
>	  hello
>	  ```
````

## Biome's current output

The following is the exact output from Biome's Markdown formatter with spaces for indentation
and an indentation width of two. This is Biome's own Markdown output, not Air's R formatting.

````markdown
>	- ```text
  ```
>
>    hello
>
>   ```
  ```
````

## Expected output

Keep one fenced code block inside the quoted list item, with `hello` as its content. Normalizing
the tabs and list indentation is fine; adding fences that move the content into another block
is not. For example, this would preserve the meaning:

````markdown
> - ```text
>   hello
>   ```
````

The input renders as one block quote containing one list item and one code block containing
`hello`. The actual formatted output instead leaves that first code block empty and creates
another code block outside the quote containing quote markers and the text.

## Version and reproduction details

Reproduced on November 15, 2026, with Biome revision
`8c43bc0b620e0db4ec841ae20756acedcead9599`, using Rust 1.95 on macOS ARM64.

The reproduction calls `biome_markdown_parser::parse_markdown()` with default parser options,
then `biome_markdown_formatter::format_node()` with `MdFormatOptions::default()`, changed only
to space indentation and width two. No embedded-language formatter is involved.

To recreate the exact input bytes:

```python
from pathlib import Path

Path("input.md").write_text(
    ">\t- ```text\n>\t  hello\n>\t  ```\n",
    encoding="utf-8",
)
```

In the parsed tree, the first `MD_FENCED_CODE_BLOCK` contains only the opening-line newline
and has no closing fence token. The intended closing fence becomes a second
`MD_FENCED_CODE_BLOCK`, also without a closing fence token. This suggests the problem begins
in container/indentation parsing, before Markdown formatting.

The relevant fence-parser and fence-formatter files have the same Git blob hashes at the
checked upstream main revision `ee7e535d7520a43268d25cdb13bc449e052a03e2`. The formatter output
above was executed at the pinned revision, not through a released CLI or a rebuilt main checkout.

## Why this should remain one block

[CommonMark's tab rules](https://spec.commonmark.org/0.31.2/#tabs) use four-column tab stops for
block structure. A tab after a quote marker can partly satisfy the quote prefix and partly
provide indentation inside it. The remaining indentation in this example still permits the
list and its fenced block.

Cross-check: Pandoc 3.1.6, invoked with `--from=commonmark --to=html`, renders the input as the
single quoted/listed code block described above. Applying the same command to Biome's output
shows the changed block structure.

Source for investigation:

- [Fenced-block parsing](https://github.com/biomejs/biome/blob/8c43bc0b620e0db4ec841ae20756acedcead9599/crates/biome_markdown_parser/src/syntax/fenced_code_block.rs)

- [Quote-prefix and tab handling](https://github.com/biomejs/biome/blob/8c43bc0b620e0db4ec841ae20756acedcead9599/crates/biome_markdown_parser/src/syntax/quote.rs)

## Reporting status

Local issue draft only; nothing has been submitted upstream. A limited GitHub search for
Markdown, fences, tabs, and block quotes did not find an exact matching issue. Recheck for a
duplicate before filing, and add the eventual issue URL to Air's corresponding failing fixture.
