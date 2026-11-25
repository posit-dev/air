/// The language Air actually treats a file as
///
/// Used for routing between the R and Markdown formatters
#[derive(Debug, Copy, Clone, Default)]
pub enum SourceLanguage {
    #[default]
    R,
    Markdown,
}
