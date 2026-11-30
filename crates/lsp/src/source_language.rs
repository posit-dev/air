use std::path::Path;

use workspace::settings::FormatSettings;
use workspace::source_language::SourceLanguage;

use crate::language::LanguageId;

/// Get the [SourceLanguage] for this document, used to dispatch to the
/// correct formatter
///
/// - If we have an on-disk `path`, prefer using that for the lookup
/// - If we don't, like for an `untitled` scheme or `vscode-notebook-cell`, use
///   its `language_id`
///
/// This is tightly related to the `documentSelector` in `lsp.ts`
///
/// We can't determine the [SourceLanguage] any earlier because we need a
/// current copy of [FormatSettings] to fully resolve it. If `markdown` is
/// flipped to `false`, then we dynamically update [FormatSettings] and
/// refuse to recognize markdown files as [SourceLanguage::Markdown].
pub(crate) fn source_language(
    path: Option<&Path>,
    language_id: LanguageId,
    settings: &FormatSettings,
) -> SourceLanguage {
    match path {
        Some(path) => settings.extension_mapping.get_from_path(path),
        None => match language_id {
            LanguageId::R => settings.extension_mapping.get_from_extension("r"),
            LanguageId::Markdown => settings.extension_mapping.get_from_extension("md"),
            LanguageId::Quarto => settings.extension_mapping.get_from_extension("qmd"),
            LanguageId::Unknown => SourceLanguage::Unknown,
        },
    }
}
