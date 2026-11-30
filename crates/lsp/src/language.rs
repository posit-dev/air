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
