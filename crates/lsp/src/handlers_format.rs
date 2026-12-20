use std::path::PathBuf;

use aether_lsp_utils::proto::{from_proto, to_proto};
use aether_lsp_utils::replacement::Replacement;
use air_r_syntax::{RStatementList, RSyntaxKind, RSyntaxNode, WalkEvent};
use biome_line_index::LineIndex;
use biome_rowan::{AstNode, Language, SyntaxElement};
use biome_text_size::{TextRange, TextSize};
use tower_lsp::lsp_types;
use url::Url;
use workspace::source_language::SourceLanguage;

use crate::documents::Document;
use crate::file_patterns::is_document_excluded_from_formatting;
use crate::main_loop::LspState;
use crate::state::WorldState;
use crate::workspaces::WorkspaceSettings;

#[tracing::instrument(level = "info", skip_all)]
pub(crate) fn document_formatting(
    params: lsp_types::DocumentFormattingParams,
    lsp_state: &LspState,
    state: &WorldState,
) -> anyhow::Result<Option<Vec<lsp_types::TextEdit>>> {
    let uri = &params.text_document.uri;
    let doc = state.get_document_or_error(uri)?;
    let workspace_settings = lsp_state.workspace_document_settings(uri);
    let path = uri_file_path(uri);

    if let Some(path) = path.as_deref() {
        // If it is on-disk, check the `path` against our includes / excludes
        if is_document_excluded_from_formatting(path, &workspace_settings.settings().format) {
            return Ok(None);
        }
    }

    let source_language = match path.as_deref() {
        Some(path) => SourceLanguage::from_path(path),
        None => doc.language_id().source_language(),
    };

    let Some(source_language) = source_language else {
        // Can happen with:
        // - A matched user `include` that Air's language list doesn't know,
        //   i.e. `include = ["*.txt"]`
        // - An untitled tab whose language id isn't known (non-issue for VS
        //   Code because the document selector restricts what we get to known
        //   language ids, but could happen with other IDEs)
        return Ok(None);
    };

    match source_language {
        SourceLanguage::R => document_formatting_r(uri, doc, workspace_settings),
        SourceLanguage::Markdown => document_formatting_markdown(uri, doc, workspace_settings),
    }
}

fn document_formatting_r(
    uri: &Url,
    doc: &Document,
    workspace_settings: WorkspaceSettings,
) -> anyhow::Result<Option<Vec<lsp_types::TextEdit>>> {
    // Parse on demand when we get a format request. It's so fast it doesn't
    // require any kind of incrementality.
    let parse = air_r_parser::parse(&doc.contents, Default::default());

    if parse.has_errors() {
        // Refuse to format in the face of parse errors, but only log a warning
        // rather than returning an LSP error, as toast notifications here are distracting.
        tracing::warn!("Failed to format {uri}. Can't format when there are parse errors.");
        return Ok(None);
    }

    let format_options = workspace_settings.to_format_options(&doc.contents, &doc.settings);

    let formatted = air_r_formatter::format_node(format_options, &parse.syntax())?;
    let formatted = formatted.print()?;
    let mut formatted = formatted.into_code();

    if doc.contents == formatted {
        // Nothing changed!
        return Ok(None);
    }

    // For notebook cells, remove the trailing newline that the formatter adds.
    // The formatter always adds a trailing newline for R files (which is correct
    // for standalone files), but notebook cells should not have this trailing newline
    // to avoid an empty line at the end of the chunk.
    if uri.scheme() == "vscode-notebook-cell" {
        pop_trailing_newline(&mut formatted);
    }

    let replacement = Replacement::between(
        &doc.contents,
        &doc.line_index.newlines,
        &formatted,
        &LineIndex::new(&formatted).newlines,
    );

    let text_edit = lsp_types::TextEdit {
        range: to_proto::range(
            replacement.source_range(),
            &doc.line_index,
            doc.position_encoding,
        )?,
        new_text: formatted[replacement.modified_range()].to_owned(),
    };

    Ok(Some(vec![text_edit]))
}

fn document_formatting_markdown(
    uri: &Url,
    doc: &Document,
    workspace_settings: WorkspaceSettings,
) -> anyhow::Result<Option<Vec<lsp_types::TextEdit>>> {
    // Note that we do not merge in document settings for markdown blocks. The
    // document settings are for the markdown file itself, and don't really
    // apply to the R code within the code blocks.
    let format_options = workspace_settings
        .settings()
        .format
        .to_format_options(&doc.contents);

    let formatted = air_markdown::format_source(&doc.contents, format_options);

    let formatted = match formatted {
        Ok((formatted, errors)) => {
            // The markdown formatter returns per-cell errors, but still formats
            // any valid R code cells. We skip any cells that have errors, but
            // we at least log them for debugability.
            for error in errors {
                tracing::trace!("Skipped a code cell in {uri}: {error:?}");
            }
            formatted
        }
        Err(error) => match error {
            air_markdown::FormatSourceError::Parse(errors) => {
                // Refuse to format in the face of markdown document parse
                // errors, but only log rather than returning an LSP error, as
                // toast notifications here are distracting. These should be
                // very rare. It is hard to make biome's markdown parser truly
                // error.
                tracing::trace!(
                    "Failed to format {uri}. Can't format when there are parse errors: {errors:?}"
                );
                return Ok(None);
            }
        },
    };

    let formatted = match formatted {
        air_markdown::FormattedSource::Changed(formatted) => formatted,
        air_markdown::FormattedSource::Unchanged => {
            // Nothing changed!
            return Ok(None);
        }
    };

    let replacement = Replacement::between(
        &doc.contents,
        &doc.line_index.newlines,
        &formatted,
        &LineIndex::new(&formatted).newlines,
    );

    let text_edit = lsp_types::TextEdit {
        range: to_proto::range(
            replacement.source_range(),
            &doc.line_index,
            doc.position_encoding,
        )?,
        new_text: formatted[replacement.modified_range()].to_owned(),
    };

    Ok(Some(vec![text_edit]))
}

#[tracing::instrument(level = "info", skip_all)]
pub(crate) fn document_range_formatting(
    params: lsp_types::DocumentRangeFormattingParams,
    lsp_state: &LspState,
    state: &WorldState,
) -> anyhow::Result<Option<Vec<lsp_types::TextEdit>>> {
    let uri = &params.text_document.uri;
    let doc = state.get_document_or_error(uri)?;
    let workspace_settings = lsp_state.workspace_document_settings(uri);
    let path = uri_file_path(uri);

    if let Some(path) = path.as_deref() {
        // If it is on-disk, check the `path` against our includes / excludes
        if is_document_excluded_from_formatting(path, &workspace_settings.settings().format) {
            return Ok(None);
        }
    }

    let source_language = match path.as_deref() {
        Some(path) => SourceLanguage::from_path(path),
        None => doc.language_id().source_language(),
    };

    let Some(source_language) = source_language else {
        // Can happen with:
        // - A matched user `include` that Air's language list doesn't know,
        //   i.e. `include = ["*.txt"]`
        // - An untitled tab whose language id isn't known (non-issue for VS
        //   Code because the document selector restricts what we get to known
        //   language ids, but could happen with other IDEs)
        return Ok(None);
    };

    match source_language {
        SourceLanguage::R => {
            document_range_formatting_r(uri, doc, params.range, workspace_settings)
        }
        SourceLanguage::Markdown => {
            // We don't support range formatting for markdown
            Ok(None)
        }
    }
}

fn document_range_formatting_r(
    uri: &Url,
    doc: &Document,
    range: lsp_types::Range,
    workspace_settings: WorkspaceSettings,
) -> anyhow::Result<Option<Vec<lsp_types::TextEdit>>> {
    // Parse on demand when we get a format request. It's so fast it doesn't
    // require any kind of incrementality.
    let parse = air_r_parser::parse(&doc.contents, Default::default());

    if parse.has_errors() {
        // Refuse to format in the face of parse errors, but only log a warning
        // rather than returning an LSP error, as toast notifications here are distracting.
        tracing::warn!("Failed to format {uri}. Can't format when there are parse errors.");
        return Ok(None);
    }

    let range = from_proto::text_range(range, &doc.line_index, doc.position_encoding)?;

    let logical_lines = find_deepest_enclosing_logical_lines(parse.syntax(), range);
    if logical_lines.is_empty() {
        tracing::warn!("Can't find logical line");
        return Ok(None);
    };

    // Find the overall formatting range by concatenating the ranges of the logical lines.
    // We use the "non-whitespace-range" as that corresponds to what Biome will format.
    let format_range = logical_lines
        .iter()
        .map(text_non_whitespace_range)
        .reduce(|acc, new| acc.cover(new))
        .expect("`logical_lines` is non-empty");

    // We need to wrap in an `RRoot` otherwise the comments get attached too
    // deep in the tree. See `CommentsBuilderVisitor` in biome_formatter and the
    // `is_root` logic. Note that `node` needs to be wrapped in at least two
    // other nodes in order to fix this problem, and here we have an `RRoot` and
    // `RStatementList` that do the job.
    //
    // Since we only format logical lines, it is fine to wrap in a statement list.
    let Some(statements): Option<Vec<air_r_syntax::AnyRStatement>> = logical_lines
        .into_iter()
        .map(air_r_syntax::AnyRStatement::cast)
        .collect()
    else {
        tracing::warn!("Can't cast to `AnyRStatement`");
        return Ok(None);
    };

    let list = air_r_factory::r_statement_list(statements);
    let eof = air_r_syntax::RSyntaxToken::new_detached(RSyntaxKind::EOF, "", vec![], vec![]);
    let root = air_r_factory::r_root(list, eof).build();

    // It doesn't make sense for range formatting to ever change line endings,
    // so always match the document's existing line endings
    let line_ending = line_ending::infer(&doc.contents);

    let format_options = workspace_settings
        .to_format_options(&doc.contents, &doc.settings)
        .with_line_ending(line_ending);

    let format_info = biome_formatter::format_sub_tree(
        root.syntax(),
        air_r_formatter::RFormatLanguage::new(format_options),
    )?;

    if format_info.range().is_none() {
        // Happens in edge cases when biome returns a `Printed::new_empty()`
        return Ok(None);
    };

    let mut format_text = format_info.into_code();

    // Remove last hard break line from our artifical statement list
    pop_trailing_newline(&mut format_text);

    // The output of `format_sub_tree()` includes the leading whitespace (i.e.
    // the first line's indentation). We need to drop this to avoid indenting
    // the first line twice.
    //
    // Note that this would all be much simpler if we could find a way to use
    // biome's `format_range()` directly, as it handles this slicing more
    // correctly for us using the first token's source marker. The only thing
    // the printer can emit before that first token is indentation, so trimming
    // like this is equivalent for the time being.
    let format_text = format_text.trim_start_matches([' ', '\t']).to_string();

    let text_edit = lsp_types::TextEdit {
        range: to_proto::range(format_range, &doc.line_index, doc.position_encoding)?,
        new_text: format_text,
    };

    Ok(Some(vec![text_edit]))
}

fn pop_trailing_newline(x: &mut String) {
    if x.ends_with("\r\n") {
        x.truncate(x.len() - 2);
    } else if x.ends_with('\n') {
        x.pop();
    }
}

// From biome_formatter
fn text_non_whitespace_range<E, L>(elem: &E) -> TextRange
where
    E: Into<SyntaxElement<L>> + Clone,
    L: Language,
{
    let elem: SyntaxElement<L> = elem.clone().into();

    let start = elem
        .leading_trivia()
        .into_iter()
        .flat_map(|trivia| trivia.pieces())
        .find_map(|piece| {
            if piece.is_whitespace() || piece.is_newline() {
                None
            } else {
                Some(piece.text_range().start())
            }
        })
        .unwrap_or_else(|| elem.text_trimmed_range().start());

    let end = elem
        .trailing_trivia()
        .into_iter()
        .flat_map(|trivia| trivia.pieces().rev())
        .find_map(|piece| {
            if piece.is_whitespace() || piece.is_newline() {
                None
            } else {
                Some(piece.text_range().end())
            }
        })
        .unwrap_or_else(|| elem.text_trimmed_range().end());

    TextRange::new(start, end)
}

/// Finds consecutive logical lines. Currently that's only statements at
/// top-level or in a braced list.
fn find_deepest_enclosing_logical_lines(node: RSyntaxNode, range: TextRange) -> Vec<RSyntaxNode> {
    let start_lists = find_statement_lists(&node, range.start(), false);
    let mut end_lists = find_statement_lists(&node, range.end(), true);

    // An end in top-level trivia (e.g. the final newline) has no trimmed
    // statement to anchor it. Only the top-level list encloses that end.
    let ends_in_trivia = end_lists.is_empty() && !range.is_empty();
    if ends_in_trivia {
        end_lists.extend(start_lists.first().cloned());
    }

    // Both vectors of lists should have a common prefix, starting from the
    // program's statement list. As soon as the lists diverge we stop.
    let Some(list) = start_lists
        .into_iter()
        .zip(end_lists)
        .take_while(|pair| pair.0 == pair.1)
        .map(|pair| pair.0)
        .last()
    else {
        // Should not happen as the range is always included in the program's statement list
        tracing::warn!("Can't find common list parent");
        return vec![];
    };

    let Some(list) = RStatementList::cast(list) else {
        tracing::warn!("Can't cast to statement list");
        return vec![];
    };

    let iter = list.into_iter();

    // We've chosen to be liberal about user selections and always widen the
    // range to include the selection bounds. If we wanted to be conservative
    // instead, we could use this `filter()` instead of the `skip_while()` and
    // `take_while()`:
    //
    // ```rust
    // .filter(|node| range.contains_range(node.text_trimmed_range()))
    // ```
    let mut logical_lines: Vec<RSyntaxNode> = iter
        .map(|statement| statement.into_syntax())
        .skip_while(|node| {
            if ends_in_trivia {
                // Starting in a trailing comment doesn't select the preceding code.
                node.text_trimmed_range().end() <= range.start()
            } else {
                !node.text_range_with_trivia().contains(range.start())
            }
        })
        .collect();

    let mut len = logical_lines
        .iter()
        .take_while(|node| node.text_trimmed_range().start() <= range.end())
        .count();

    // Formatting drops `;`, so a statement sharing a line with the last one must
    // come along or the two would be joined
    if len > 0 {
        while logical_lines
            .get(len)
            .is_some_and(|node| !node.has_leading_newline())
        {
            len += 1;
        }
    }

    logical_lines.truncate(len);
    logical_lines
}

fn find_statement_lists(node: &RSyntaxNode, offset: TextSize, end: bool) -> Vec<RSyntaxNode> {
    let mut preorder = node.preorder();
    let mut nodes: Vec<RSyntaxNode> = vec![];

    while let Some(event) = preorder.next() {
        match event {
            WalkEvent::Enter(node) => {
                let Some(parent) = node.parent() else {
                    continue;
                };

                let is_contained = if end {
                    let trimmed_node_range = node.text_trimmed_range();
                    trimmed_node_range.contains_inclusive(offset)
                } else {
                    let node_range = node.text_range_with_trivia();
                    node_range.contains(offset)
                };

                if !is_contained {
                    preorder.skip_subtree();
                    continue;
                }

                if parent.kind() == RSyntaxKind::R_STATEMENT_LIST {
                    nodes.push(parent.clone());
                    continue;
                }
            }

            WalkEvent::Leave(_) => {}
        }
    }

    nodes
}

/// Extract an on-disk `path` from a `uri` if possible
///
/// Not all documents have an on-disk `path`, like 'untitled' and
/// 'vscode-notebook-cell' schemes
fn uri_file_path(uri: &Url) -> Option<PathBuf> {
    if uri.scheme() == "file" {
        match uri.to_file_path() {
            Ok(path) => Some(path),
            Err(error) => {
                tracing::warn!("Can't convert {uri} to file path: {error:?}");
                None
            }
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use aether_lsp_utils::proto::PositionEncoding;
    use tower_lsp::lsp_types::DidChangeWorkspaceFoldersParams;
    use tower_lsp::lsp_types::WorkspaceFolder;
    use tower_lsp::lsp_types::WorkspaceFoldersChangeEvent;
    use url::Url;

    use crate::documents::Document;
    use crate::language::LanguageId;
    use crate::test::FileName;
    use crate::test::TestClientExt;
    use crate::test::new_test_client;

    const AIR_TOML_LINE_ENDING_LF: &str = "[format]\nline-ending = \"lf\"\n";
    const AIR_TOML_LINE_ENDING_CRLF: &str = "[format]\nline-ending = \"crlf\"\n";

    /// Format `doc` as `file_name` inside a fresh workspace, optionally containing an
    /// `air.toml` with `air_toml` as its contents
    async fn format_in_workspace(
        client: &mut lsp_test::lsp_client::TestClient,
        file_name: &str,
        air_toml: Option<&str>,
        doc: &Document,
        range: Option<biome_text_size::TextRange>,
    ) -> Option<Vec<tower_lsp::lsp_types::TextEdit>> {
        let tempdir = tempfile::TempDir::new().unwrap();
        let workspace = tempdir.path();

        if let Some(air_toml) = air_toml {
            std::fs::write(workspace.join("air.toml"), air_toml).unwrap();
        }

        client
            .did_change_workspace_folders(DidChangeWorkspaceFoldersParams {
                event: WorkspaceFoldersChangeEvent {
                    added: vec![WorkspaceFolder {
                        uri: Url::from_file_path(workspace).unwrap(),
                        name: "workspace".to_string(),
                    }],
                    removed: vec![],
                },
            })
            .await;

        let url = Url::from_file_path(workspace.join(file_name)).unwrap();
        let filename = FileName::Url(url.to_string());

        match range {
            Some(range) => {
                client
                    .format_document_range_edits(doc, filename, range)
                    .await
            }
            None => client.format_document_edits(doc, filename).await,
        }
    }

    /// Apply LSP `edits` to `text` the way VS Code would (#314)
    ///
    /// This is a rough client equivalent of our server side
    /// [aether_lsp_utils::proto::from_proto::apply_text_edits()].
    ///
    /// In particular, we mimic the VS Code behavior that replaces all line
    /// endings within our edits with the document's existing line endings (it
    /// seems VS Code doesn't want to allow a formatter to ever change line
    /// endings for a file). Historically this has proved problematic for us
    /// when a format request would produce a diff that is purely about changing
    /// line endings from, say, lf to crlf, because a minimal diff of that is
    /// made up of lone `\r` insertions and deletions. We've since adopted the
    /// ruff model that sends back 1 edit that always covers full lines, which
    /// side steps this problem entirely, but we still test that we are getting
    /// the right result.
    fn apply_edits_like_vs_code(
        text: &str,
        mut edits: Vec<tower_lsp::lsp_types::TextEdit>,
    ) -> String {
        assert!(text.is_ascii());
        let bytes = text.as_bytes();

        // Start and end (excluding the line ending) of each line
        let mut lines = vec![];
        let mut start = 0;
        let mut i = 0;
        while i < bytes.len() {
            let eol_len = match bytes[i] {
                b'\r' if bytes.get(i + 1) == Some(&b'\n') => 2,
                b'\r' | b'\n' => 1,
                _ => 0,
            };
            if eol_len == 0 {
                i += 1;
                continue;
            }
            lines.push((start, i));
            i += eol_len;
            start = i;
        }
        lines.push((start, bytes.len()));

        let offset =
            |position: tower_lsp::lsp_types::Position| match lines.get(position.line as usize) {
                Some((start, end)) => (start + position.character as usize).min(*end),
                None => bytes.len(),
            };

        let document_eol = match line_ending::infer(text) {
            settings::LineEnding::Lf => "\n",
            settings::LineEnding::Crlf => "\r\n",
        };

        // Apply from the bottom up so earlier offsets stay valid
        edits.sort_by_key(|edit| {
            std::cmp::Reverse((edit.range.start.line, edit.range.start.character))
        });

        let mut output = text.to_string();
        for edit in edits {
            // Normalize line endings in edits to the document line ending like VS
            // Code does
            let new_text = edit
                .new_text
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .replace('\n', document_eol);
            output.replace_range(offset(edit.range.start)..offset(edit.range.end), &new_text);
        }
        output
    }

    /// An LSP edit replacing whole lines, from the start of line `start` up to the
    /// start of line `end`, with `new_text`. Lines are zero based.
    fn line_edit(start: u32, end: u32, new_text: &str) -> tower_lsp::lsp_types::TextEdit {
        tower_lsp::lsp_types::TextEdit {
            range: tower_lsp::lsp_types::Range::new(
                tower_lsp::lsp_types::Position::new(start, 0),
                tower_lsp::lsp_types::Position::new(end, 0),
            ),
            new_text: String::from(new_text),
        }
    }

    #[tokio::test]
    async fn test_format() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let doc = Document::doodle(
"
1
2+2
3 + 3 +
3",
        );

        let formatted = client.format_document(&doc, FileName::Random).await;
        insta::assert_snapshot!(formatted);
    }

    #[tokio::test]
    async fn test_format_edit_covers_changed_line() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let doc = Document::doodle(
"1
2+2
3
",
        );

        let edits = client
            .format_document_edits(&doc, FileName::Random)
            .await
            .unwrap();

        assert_eq!(edits, vec![line_edit(1, 2, "2 + 2\n")]);
    }

    #[tokio::test]
    async fn test_format_edit_covers_lines_between_changes() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let doc = Document::doodle(
"1
2+2
3
4+4
5
",
        );

        let edits = client
            .format_document_edits(&doc, FileName::Random)
            .await
            .unwrap();

        // Not precisely a "minimal" diff, but a very fast one to compute, and a
        // very easy one to reason about. Most of the time it doesn't get much
        // more minimal anyways.
        assert_eq!(edits, vec![line_edit(1, 4, "2 + 2\n3\n4 + 4\n")]);
    }

    #[tokio::test]
    async fn test_format_range_none() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<>>",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<
>>",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<1
>>",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);
    }

    #[tokio::test]
    async fn test_format_range_ending_in_top_level_trivia() -> anyhow::Result<()> {
        // #522: A selection can extend past the code into a comment or final newline.
        let mut client = new_test_client().await;

        for (marked, expected) in [
            (
                "<<f <- function(x) {\nx+1\n}\n>>",
                "f <- function(x) {\n  x + 1\n}\n",
            ),
            ("<<1+1\r\n>>\r\n2+2", "1 + 1\r\n\r\n2+2"),
            ("<<1+1\n# note>>\n2+2", "1 + 1\n# note\n2+2"),
            ("1+1 <<# note\n2+2\n>>", "1+1 # note\n2 + 2\n"),
        ] {
            let (doc, range) = Document::doodle_and_range(marked);
            let edits = client
                .format_document_range_edits(&doc, FileName::Random, range)
                .await
                .unwrap();
            assert_eq!(apply_edits_like_vs_code(&doc.contents, edits), expected);
        }

        let (doc, range) = Document::doodle_and_range("1+1 <<# note>>\n2+2");
        let edits = client
            .format_document_range_edits(&doc, FileName::Random, range)
            .await;
        assert!(edits.is_none());

        Ok(())
    }

    #[tokio::test]
    async fn test_format_range_logical_lines() {
        let mut client = new_test_client().await;

        // 2+2 is the logical line to format
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
<<2+2>>
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
#
<<2+2>>
",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        // The element in the braced expression is a logical line
        // FIXME: Should this be the whole `{2+2}` instead?
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
{<<2+2>>}
",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
<<{2+2}>>
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        // The deepest element in the braced expression is our target
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
{
  2+2
  {
    <<3+3>>
  }
}
",
        );

        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);
    }

    #[tokio::test]
    async fn test_format_range_mismatched_indent() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1
  <<2+2>>
",
        );

        // We don't change indentation when `2+2` is formatted
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        // Debatable: Should we make an effort to remove unneeded indentation
        // when it's part of the range?
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1
<<  2+2>>
",
        );
        let output_wide = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        assert_eq!(output, output_wide);
    }

    // Whitespace after a token on the same line is that token's trailing
    // trivia, so a range starting there selects the token's logical line
    #[tokio::test]
    async fn test_format_range_mid_line() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"a;<< b>>
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"{<< a>> }
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        // FIXME: `b` should be indented or we should format the whole `{`?
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"{ a;<< b>> }
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);
    }

    // The separator before a mid-line logical line doesn't count as indentation
    #[tokio::test]
    async fn test_format_range_mid_line_indent() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"a; <<{
1
}>>
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"{ x;  <<f(
1)>>  }
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);
    }

    // Formatting drops `;`, so a range ending before another statement on the
    // same line widens to include it
    #[tokio::test]
    async fn test_format_range_semicolons() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a>>; b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a;>> b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a>> ; b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a>>; b; c
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"a; <<b>>; c
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a; b>>; c
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a; b>>
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"{ <<a>>; b }
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"if (x) <<a>>; b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        // A `;` before a line break is dropped without widening
        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a;>>
b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<a>>; # c
b
",
        );
        let output = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output);
    }

    #[tokio::test]
    async fn test_format_range_multiple_lines() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
<<#
2+2>>
",
        );

        let output1 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output1);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<1+1
#
2+2>>
",
        );
        let output2 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output2);
    }

    #[tokio::test]
    async fn test_format_range_unmatched_lists() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"0+0
<<1+1
{
  2+2>>
}
3+3
",
        );

        let output1 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output1);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"0+0
<<1+1
{
>>  2+2
}
3+3
",
        );
        let output2 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output2);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"0+0
<<1+1
{
  2+2
}
>>3+3
",
        );
        let output3 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output3);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"0+0
1+1
{
<<  2+2
}
>>3+3
",
        );
        let output4 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output4);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"<<1+1>>
2+2
",
        );

        let output5 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output5);

        #[rustfmt::skip]
        let (doc, range) = Document::doodle_and_range(
"1+1
<<2+2>>
",
        );

        let output6 = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output6);
    }

    #[tokio::test]
    async fn test_format_indent_options() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let mut doc = Document::doodle("{1}");

        doc.settings.indent_width = Some(settings::IndentWidth::try_from(8_u8).unwrap());
        let output_8_spaces = client.format_document(&doc, FileName::Random).await;
        insta::assert_snapshot!(output_8_spaces);

        doc.settings.indent_style = Some(settings::IndentStyle::Tab);
        let output_tab = client.format_document(&doc, FileName::Random).await;
        insta::assert_snapshot!(output_tab);
    }

    #[tokio::test]
    async fn test_format_markdown_ignores_indent_options() {
        let mut client = new_test_client().await;

        let tempdir = tempfile::TempDir::new().unwrap();
        let tempdir = tempdir.path();

        let url = Url::from_file_path(tempdir.join("analysis.qmd")).unwrap();

        let mut doc = Document::doodle_with_language(
            "```{r}
if (x) {
y
}
```
",
            LanguageId::Quarto,
        );

        let expect = "```{r}
if (x) {
  y
}
```
";

        // Ignores document settings even when there isn't an `air.toml`. These
        // settings are really only for the markdown document itself, not
        // embedded code blocks.
        doc.settings.indent_width = Some(settings::IndentWidth::try_from(4_u8).unwrap());
        let output = client
            .format_document(&doc, FileName::Url(url.to_string()))
            .await;
        assert_eq!(output, expect);

        doc.settings.indent_style = Some(settings::IndentStyle::Tab);
        let output = client
            .format_document(&doc, FileName::Url(url.to_string()))
            .await;
        assert_eq!(output, expect);
    }

    #[tokio::test]
    async fn test_format_qmd_skip_comment_leaves_chunk_unchanged() {
        let mut client = new_test_client().await;

        let input = r#"
<!-- fmt: skip -->
```{r}
x<-c(1,2,  3)
```

```{r}
1+1
```
"#
        .trim_start();

        let output = r#"
<!-- fmt: skip -->
```{r}
x<-c(1,2,  3)
```

```{r}
1 + 1
```
"#
        .trim_start();

        let doc = Document::doodle_with_language(input, LanguageId::Quarto);

        let edits = format_in_workspace(&mut client, "analysis.qmd", None, &doc, None)
            .await
            .unwrap();

        assert_eq!(apply_edits_like_vs_code(input, edits), output);
    }

    #[tokio::test]
    async fn test_format_range_indent_options() {
        let mut client = new_test_client().await;

        #[rustfmt::skip]
        let (mut doc, range) = Document::doodle_and_range("<<{1}>>");

        doc.settings.indent_width = Some(settings::IndentWidth::try_from(8_u8).unwrap());
        let output_8_spaces = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output_8_spaces);

        doc.settings.indent_style = Some(settings::IndentStyle::Tab);
        let output_tab = client
            .format_document_range(&doc, FileName::Random, range)
            .await;
        insta::assert_snapshot!(output_tab);
    }

    #[tokio::test]
    async fn test_format_untitled_files() {
        let mut client = new_test_client().await;

        // `untitled:Untitled-1` is what VS Code gives us for an untitled file
        // that has its language id set to 'r'
        let filename = FileName::Url(String::from("untitled:Untitled-1"));

        let input = "1+1";
        let expect = "1 + 1\n";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;

        assert_eq!(output, expect);
    }

    #[tokio::test]
    async fn test_format_notebook_cells() {
        let mut client = new_test_client().await;

        // Notebook cells use the `vscode-notebook-cell` scheme
        // They should NOT have a trailing newline, unlike regular files
        let filename = FileName::Url(String::from("vscode-notebook-cell:/path/to/notebook#cell1"));

        let input = "1+1";
        // Note: No trailing newline in the expected output for notebook cells
        let expect = "1 + 1";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, expect);

        // Test with multiple lines
        let filename = FileName::Url(String::from("vscode-notebook-cell:/path/to/notebook#cell2"));
        let input = "1+1\nx<-2";
        let expect = "1 + 1\nx <- 2";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, expect);

        // Test with a trailing line
        let filename = FileName::Url(String::from("vscode-notebook-cell:/path/to/notebook#cell3"));
        let input = "1+1\n";
        let expect = "1 + 1";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, expect);

        // Test with two trailing lines
        let filename = FileName::Url(String::from("vscode-notebook-cell:/path/to/notebook#cell3"));
        let input = "1+1\n\n";
        let expect = "1 + 1";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, expect);
    }

    #[tokio::test]
    async fn test_format_default_excluded_files() {
        let as_file_url = |path: &str| {
            #[cfg(not(windows))]
            let prefix = "/";
            #[cfg(windows)]
            let prefix = "C:/";

            // file://<hostname>/<path>
            // - <hostname> is the empty string for us
            // - <path> must start with the right OS specific prefix
            format!("file:///{prefix}{path}")
        };

        let mut client = new_test_client().await;

        // `cpp11.R` is excluded from formatting by default
        let filename = FileName::Url(as_file_url("cpp11.R"));
        let input = "1+1";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, input);

        // `renv/` is excluded from formatting by default
        let filename = FileName::Url(as_file_url("renv/activate.R"));
        let input = "1+1";
        let doc = Document::doodle(input);
        let output = client.format_document(&doc, filename).await;
        assert_eq!(output, input);
    }

    #[tokio::test]
    async fn test_format_excluded_files() {
        let as_file_url = |path: &Path| format!("file:///{path}", path = path.display());

        let mut client = new_test_client().await;

        // Create a tempdir that will serve as our workspace
        let tempdir = tempfile::TempDir::new().unwrap();
        let tempdir = tempdir.path();

        // Note that `test.R` is formatted by default
        let input = "1+1";
        let output = "1 + 1\n";
        let url = as_file_url(tempdir.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);

        // Write the `air.toml` to disk inside the workspace so the server can discover it
        let air_path = tempdir.join("air.toml");
        let air_contents = r#"
[format]
exclude = ["test.R"]
default-exclude = false
"#;
        std::fs::write(&air_path, air_contents).unwrap();

        // Open the tempdir as the workspace, the server will load in the `air.toml`
        let workspace_folder = WorkspaceFolder {
            uri: Url::parse(&as_file_url(tempdir)).unwrap(),
            name: "workspace".to_string(),
        };
        client
            .did_change_workspace_folders(DidChangeWorkspaceFoldersParams {
                event: WorkspaceFoldersChangeEvent {
                    added: vec![workspace_folder],
                    removed: vec![],
                },
            })
            .await;

        // Now `test.R` should be excluded
        let input = "1+1";
        let url = as_file_url(tempdir.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, input);

        // And `cpp11.R` should now be formatted
        let input = "1+1";
        let output = "1 + 1\n";
        let url = as_file_url(tempdir.join("cpp11.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);
    }

    #[tokio::test]
    async fn test_format_md_is_skipped_by_default() {
        let mut client = new_test_client().await;

        let doc = Document::doodle_with_language("```{r}\n1+1\n```\n", LanguageId::Markdown);

        // Not part of the `default_include` set
        assert!(
            format_in_workspace(&mut client, "notes.md", None, &doc, None)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn test_format_md_is_formatted_when_included() {
        let mut client = new_test_client().await;

        let input = "```{r}\n1+1\n```\n";
        let doc = Document::doodle_with_language(input, LanguageId::Markdown);

        // Manually included via `include`
        let air_toml = "[format]\ninclude = [\"*.md\"]\n";

        let edits = format_in_workspace(&mut client, "notes.md", Some(air_toml), &doc, None)
            .await
            .unwrap();

        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "```{r}\n1 + 1\n```\n"
        );
    }

    #[tokio::test]
    async fn test_format_rprofile() {
        let mut client = new_test_client().await;

        let input = "1+1";
        let doc = Document::doodle(input);

        // Part of `default_include` and set as one of the `documentSelectors` in `lsp.ts`
        let edits = format_in_workspace(&mut client, ".Rprofile", None, &doc, None)
            .await
            .unwrap();

        assert_eq!(apply_edits_like_vs_code(input, edits), "1 + 1\n");
    }

    #[tokio::test]
    async fn test_format_unknown_file_extension_is_skipped_even_when_included() {
        let mut client = new_test_client().await;

        let doc = Document::doodle("1+1");
        let air_toml = "[format]\ninclude = [\"*.txt\"]\n";

        assert!(
            format_in_workspace(&mut client, "notes.txt", Some(air_toml), &doc, None,)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn test_format_skip_functions() {
        let as_file_url = |path: &Path| format!("file:///{path}", path = path.display());

        let mut client = new_test_client().await;

        // Create a tempdir that will serve as our workspace
        let tempdir = tempfile::TempDir::new().unwrap();
        let tempdir = tempdir.path();

        // Note that `graph_from_literal()` is formatted by default
        let input = r#"
igraph::graph_from_literal(Alice +--+ Jerry)
1+1
"#
        .trim_start();
        let output = r#"
igraph::graph_from_literal(Alice + --+Jerry)
1 + 1
"#
        .trim_start();
        let url = as_file_url(tempdir.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);

        // Write the `air.toml` to disk inside the workspace so the server can discover it
        let air_path = tempdir.join("air.toml");
        let air_contents = r#"
[format]
skip = ["graph_from_literal"]
"#;
        std::fs::write(&air_path, air_contents).unwrap();

        // Open the tempdir as the workspace, the server will load in the `air.toml`
        let workspace_folder = WorkspaceFolder {
            uri: Url::parse(&as_file_url(tempdir)).unwrap(),
            name: "workspace".to_string(),
        };
        client
            .did_change_workspace_folders(DidChangeWorkspaceFoldersParams {
                event: WorkspaceFoldersChangeEvent {
                    added: vec![workspace_folder],
                    removed: vec![],
                },
            })
            .await;

        // Now `graph_from_literal()` should be skipped, but `1+1` is still formatted
        let input = r#"
igraph::graph_from_literal(Alice +--+ Jerry)
1+1
"#
        .trim_start();
        let output = r#"
igraph::graph_from_literal(Alice +--+ Jerry)
1 + 1
"#
        .trim_start();
        let url = as_file_url(tempdir.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);
    }

    #[tokio::test]
    async fn test_files_outside_the_workspace_dont_get_workspace_settings() {
        // https://github.com/posit-dev/air/issues/294

        let as_file_url = |path: &Path| format!("file:///{path}", path = path.display());

        let mut client = new_test_client().await;

        // Create a tempdir that will serve as our base of operations
        let tempdir = tempfile::TempDir::new().unwrap();
        let tempdir = tempdir.path();

        // Note that `workspace < directory` lexicographically, but we still don't want
        // `workspace` settings to apply to files in `directory`. We want default settings
        // to apply.
        let workspace = tempdir.join("a");
        let directory = tempdir.join("b");

        std::fs::create_dir(&workspace).unwrap();

        // Write the `air.toml` to disk inside the workspace so the server can discover it
        let air_path = workspace.join("air.toml");
        let air_contents = r#"
[format]
indent-width = 8
"#;
        std::fs::write(&air_path, air_contents).unwrap();

        // Open `workspace` as the workspace, the server will load in the `air.toml`
        let workspace_folder = WorkspaceFolder {
            uri: Url::parse(&as_file_url(workspace.as_path())).unwrap(),
            name: "workspace".to_string(),
        };
        client
            .did_change_workspace_folders(DidChangeWorkspaceFoldersParams {
                event: WorkspaceFoldersChangeEvent {
                    added: vec![workspace_folder],
                    removed: vec![],
                },
            })
            .await;

        // `{directory}/test.R` should get default settings, as it is not under `{workspace}`
        let input = "list(\n  1\n)\n";
        let output = "list(\n  1\n)\n";
        let url = as_file_url(directory.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);

        // `{workspace}/test.R` should get workspace settings (and the increased indent)
        let input = "list(\n  1\n)\n";
        let output = "list(\n        1\n)\n";
        let url = as_file_url(workspace.join("test.R").as_path());
        let filename = FileName::Url(url);
        let doc = Document::new(
            input.to_string(),
            Some(0),
            LanguageId::R,
            PositionEncoding::Utf8,
        );
        let result = client.format_document(&doc, filename).await;
        assert_eq!(result, output);
    }

    #[tokio::test]
    async fn test_format_crlf_document_already_formatted() {
        let mut client = new_test_client().await;
        let doc = Document::doodle("1 + 1\r\nf(a, b)\r\n");
        assert!(
            format_in_workspace(&mut client, "test.R", None, &doc, None)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn test_format_crlf_document_with_line_breaks() {
        let mut client = new_test_client().await;

        // Adds and removes line breaks, and has a CRLF inside a multiline string
        let input = "f(a,\r\n\r\n\r\nb)\r\n{\r\n\r\n\r\n1}\r\nx<-\"a\r\nb\"\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(&mut client, "test.R", None, &doc, None)
            .await
            .unwrap();

        assert_eq!(
            edits,
            vec![line_edit(
                0,
                9,
                "f(\r\n  a,\r\n\r\n  b\r\n)\r\n{\r\n  1\r\n}\r\nx <- \"a\r\n"
            )]
        );
        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "f(\r\n  a,\r\n\r\n  b\r\n)\r\n{\r\n  1\r\n}\r\nx <- \"a\r\nb\"\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_crlf_document_with_multiline_backtick_identifier() {
        let mut client = new_test_client().await;

        // Formatter internally normalizes `a\r\nb` to `a\nb`, then the printer
        // adds `\r\n` back
        let doc = Document::doodle("x<-`a\r\nb`\r\n");
        let edits = format_in_workspace(&mut client, "test.R", None, &doc, None)
            .await
            .unwrap();

        assert_eq!(edits, vec![line_edit(0, 1, "x <- `a\r\n")]);
    }

    #[tokio::test]
    async fn test_format_lf_setting_in_crlf_document_with_multiline_backtick_identifier() {
        let mut client = new_test_client().await;

        // Formatter internally normalizes `a\r\nb` to `a\nb`, then the printer
        // keeps the `\n`
        let doc = Document::doodle("x<-`a\r\nb`\r\n");
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_LF),
            &doc,
            None,
        )
        .await
        .unwrap();

        assert_eq!(edits, vec![line_edit(0, 2, "x <- `a\nb`\n")]);
    }

    #[tokio::test]
    async fn test_format_crlf_setting_in_crlf_document() {
        // Used to corrupt the document with `\r\r\n` line endings
        let mut client = new_test_client().await;

        let input = "1 + 1\r\nf(a,b)\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_CRLF),
            &doc,
            None,
        )
        .await
        .unwrap();

        assert_eq!(edits, vec![line_edit(1, 2, "f(a, b)\r\n")]);
        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "1 + 1\r\nf(a, b)\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_crlf_setting_in_lf_document() {
        // https://github.com/posit-dev/air/issues/314
        let mut client = new_test_client().await;

        let input = "1+1\nf(a,b)\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_CRLF),
            &doc,
            None,
        )
        .await
        .unwrap();

        // Changing line endings sends the whole document due to how
        // `Replacement::between()` works. This is good! This is how we side
        // step line ending related issues like those in #314.
        assert_eq!(edits, vec![line_edit(0, 2, "1 + 1\r\nf(a, b)\r\n")]);

        // A client that forces its own EOL onto edit text (VS Code) keeps its
        // line endings, but no longer doubles every newline. We can't do much
        // about this client behavior, we are trying to do what the user
        // requested!
        assert_eq!(apply_edits_like_vs_code(input, edits), "1 + 1\nf(a, b)\n");
    }

    #[tokio::test]
    async fn test_format_crlf_setting_in_mixed_document() {
        let mut client = new_test_client().await;

        let input = "1 + 1\r\nf(a, b)\nx <- 1\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_CRLF),
            &doc,
            None,
        )
        .await
        .unwrap();

        // Note how this sends the whole line not just a bare `\r` even though
        // thats the minimal insertion. This is the right behavior for most
        // editors.
        assert_eq!(edits, vec![line_edit(1, 2, "f(a, b)\r\n")]);

        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "1 + 1\r\nf(a, b)\r\nx <- 1\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_crlf_setting_in_mixed_document_with_lf_blank_line() {
        let mut client = new_test_client().await;

        let input = "1 + 1\r\n\nx <- 1\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_CRLF),
            &doc,
            None,
        )
        .await
        .unwrap();

        // Note how this sends the whole line not just a bare `\r` even though
        // thats the minimal insertion. This is the right behavior for most
        // editors.
        assert_eq!(edits, vec![line_edit(1, 2, "\r\n")]);

        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "1 + 1\r\n\r\nx <- 1\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_lf_setting_in_crlf_document() {
        // Used to silently keep the `\r\n` line endings
        let mut client = new_test_client().await;

        let input = "1+1\r\nf(a,b)\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_LF),
            &doc,
            None,
        )
        .await
        .unwrap();

        assert_eq!(edits, vec![line_edit(0, 2, "1 + 1\nf(a, b)\n")]);
        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "1 + 1\r\nf(a, b)\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_lf_setting_in_formatted_crlf_document() {
        let mut client = new_test_client().await;

        let input = "1 + 1\r\n";
        let doc = Document::doodle(input);
        let edits = format_in_workspace(
            &mut client,
            "test.R",
            Some(AIR_TOML_LINE_ENDING_LF),
            &doc,
            None,
        )
        .await
        .unwrap();

        assert_eq!(edits, vec![line_edit(0, 1, "1 + 1\n")]);
        assert_eq!(apply_edits_like_vs_code(input, edits), "1 + 1\r\n");
    }

    #[tokio::test]
    async fn test_format_range_crlf_document() {
        let mut client = new_test_client().await;

        // Range formatting always keeps the document's own line endings, even when
        // `line-ending` requests otherwise
        for air_toml in [
            None,
            Some(AIR_TOML_LINE_ENDING_LF),
            Some(AIR_TOML_LINE_ENDING_CRLF),
        ] {
            let (doc, range) = Document::doodle_and_range("1+1\r\n<<f(a,\r\nb)>>\r\n3+3\r\n");
            let input = doc.contents.clone();
            let edits = format_in_workspace(&mut client, "test.R", air_toml, &doc, Some(range))
                .await
                .unwrap();
            assert_eq!(
                apply_edits_like_vs_code(&input, edits),
                "1+1\r\nf(a, b)\r\n3+3\r\n"
            );
        }
    }

    #[tokio::test]
    async fn test_format_notebook_cells_crlf() {
        let mut client = new_test_client().await;

        // The trailing `\r\n` is removed in full, not just its `\n`
        let filename = FileName::Url(String::from("vscode-notebook-cell:/path/to/notebook#cell1"));
        let input = "1+1\r\nx<-2\r\n";
        let doc = Document::doodle(input);
        let edits = client.format_document_edits(&doc, filename).await.unwrap();

        assert_eq!(edits, vec![line_edit(0, 2, "1 + 1\r\nx <- 2")]);
        assert_eq!(apply_edits_like_vs_code(input, edits), "1 + 1\r\nx <- 2");
    }

    #[tokio::test]
    async fn test_format_quarto_crlf_document() {
        let mut client = new_test_client().await;

        let input = "```{r}\r\n1+1\r\n```\r\n";
        let doc = Document::doodle_with_language(input, LanguageId::Quarto);
        let edits = format_in_workspace(&mut client, "test.qmd", None, &doc, None)
            .await
            .unwrap();

        assert_eq!(edits, vec![line_edit(1, 2, "1 + 1\r\n")]);
        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "```{r}\r\n1 + 1\r\n```\r\n"
        );
    }

    #[tokio::test]
    async fn test_format_quarto_crlf_setting_in_lf_document() {
        let mut client = new_test_client().await;

        let input = "```{r}\n1+1\n```\n";
        let doc = Document::doodle_with_language(input, LanguageId::Quarto);
        let edits = format_in_workspace(
            &mut client,
            "test.qmd",
            Some(AIR_TOML_LINE_ENDING_CRLF),
            &doc,
            None,
        )
        .await
        .unwrap();

        assert_eq!(edits, vec![line_edit(0, 3, "```{r}\r\n1 + 1\r\n```\r\n")]);
        assert_eq!(
            apply_edits_like_vs_code(input, edits),
            "```{r}\n1 + 1\n```\n"
        );
    }
}
