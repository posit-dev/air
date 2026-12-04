use workspace::source_language::SourceLanguage;

/// Matching names for `LanguageClientOptions`'s `documentSelector` in `lsp.ts`
///
/// Only consulted when a document doesn't have an on-disk path, which is our
/// preference. This happens for selectors with `scheme: "untitled"` and
/// `scheme: "vscode-notebook-cell".
#[derive(Debug, Copy, Clone)]
pub enum LanguageId {
    R,
    Markdown,
    Quarto,
    Unknown,
}

impl From<&str> for LanguageId {
    fn from(value: &str) -> Self {
        match value {
            "r" => LanguageId::R,
            "markdown" => LanguageId::Markdown,
            "quarto" => LanguageId::Quarto,
            _ => LanguageId::Unknown,
        }
    }
}

impl LanguageId {
    pub(crate) fn source_language(self) -> Option<SourceLanguage> {
        match self {
            LanguageId::R => Some(SourceLanguage::R),
            LanguageId::Markdown => Some(SourceLanguage::Markdown),
            LanguageId::Quarto => Some(SourceLanguage::Markdown),
            LanguageId::Unknown => None,
        }
    }
}
