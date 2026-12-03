use std::path::Path;

/// The language Air actually treats a file as
///
/// Used for routing between the R and Markdown formatters
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum SourceLanguage {
    R,
    Markdown,
}

impl SourceLanguage {
    /// Maps a `path` to a known [SourceLanguage]
    ///
    /// This set of mappings represents the ONLY kinds of files that Air will
    /// ever format, unless `--force` bypasses it.
    ///
    /// In the future, if there is reasonable demand, we could make this list
    /// more dynamic by exposing ruff's `extension` config option. But note that
    /// it would mean the LSP would also need a dynamic `documentSelector` as
    /// well, and probably isn't worth the trouble.
    pub fn from_path(path: &Path) -> Option<Self> {
        // Try known file names
        if let Some(language) = path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .and_then(Self::from_file_name)
        {
            return Some(language);
        }

        // Try known file extensions
        if let Some(language) = path
            .extension()
            .and_then(|extension| extension.to_str())
            .and_then(Self::from_extension)
        {
            return Some(language);
        }

        None
    }

    fn from_file_name(file_name: &str) -> Option<Self> {
        match file_name {
            ".Rprofile" => Some(Self::R),
            "Rprofile.site" => Some(Self::R),
            _ => None,
        }
    }

    fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "r" => Some(Self::R),
            "R" => Some(Self::R),
            "md" => Some(Self::Markdown),
            "rmd" => Some(Self::Markdown),
            "Rmd" => Some(Self::Markdown),
            "qmd" => Some(Self::Markdown),
            "Qmd" => Some(Self::Markdown),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::source_language::SourceLanguage;

    #[test]
    fn test_from_path() {
        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.r")),
            Some(SourceLanguage::R)
        );
        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.R")),
            Some(SourceLanguage::R)
        );

        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.md")),
            Some(SourceLanguage::Markdown)
        );
        assert_eq!(SourceLanguage::from_path(&PathBuf::from("a.Md")), None);

        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.rmd")),
            Some(SourceLanguage::Markdown)
        );
        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.Rmd")),
            Some(SourceLanguage::Markdown)
        );
        assert_eq!(SourceLanguage::from_path(&PathBuf::from("a.RMD")), None);

        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.qmd")),
            Some(SourceLanguage::Markdown)
        );
        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("a.Qmd")),
            Some(SourceLanguage::Markdown)
        );
        assert_eq!(SourceLanguage::from_path(&PathBuf::from("a.QMD")), None);

        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from(".Rprofile")),
            Some(SourceLanguage::R)
        );
        assert_eq!(
            SourceLanguage::from_path(&PathBuf::from("Rprofile.site")),
            Some(SourceLanguage::R)
        );
    }
}
