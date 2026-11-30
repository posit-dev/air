use std::path::Path;
use std::sync::LazyLock;

use rustc_hash::FxHashMap;

use crate::source_language::SourceLanguage;

pub(crate) static DEFAULT_EXTENSION_PAIRS: LazyLock<Vec<ExtensionPair>> = LazyLock::new(|| {
    vec![
        ExtensionPair::new(String::from("r"), SourceLanguage::R),
        ExtensionPair::new(String::from("R"), SourceLanguage::R),
    ]
});

pub(crate) static DEFAULT_MARKDOWN_EXTENSION_PAIRS: LazyLock<Vec<ExtensionPair>> =
    LazyLock::new(|| {
        vec![
            ExtensionPair::new(String::from("md"), SourceLanguage::Markdown),
            ExtensionPair::new(String::from("rmd"), SourceLanguage::Markdown),
            ExtensionPair::new(String::from("Rmd"), SourceLanguage::Markdown),
            ExtensionPair::new(String::from("qmd"), SourceLanguage::Markdown),
            ExtensionPair::new(String::from("Qmd"), SourceLanguage::Markdown),
        ]
    });

/// Used by [crate::settings::FormatSettings::default()] with just [DEFAULT_EXTENSION_PAIRS]
/// since the `air.toml` `markdown` setting defaults to `false`
pub(crate) static DEFAULT_EXTENSION_MAPPING: LazyLock<ExtensionMapping> = LazyLock::new(|| {
    DEFAULT_EXTENSION_PAIRS
        .iter()
        .cloned()
        .collect::<ExtensionMapping>()
});

/// Internal struct to hold a single `extension -> source_language` pairing to be loaded
/// into an [ExtensionMapping]
#[derive(Debug, Clone)]
pub(crate) struct ExtensionPair {
    extension: String,
    source_language: SourceLanguage,
}

impl ExtensionPair {
    const fn new(extension: String, source_language: SourceLanguage) -> Self {
        Self {
            extension,
            source_language,
        }
    }
}

/// Mapping from a fixed set of known file extensions to their [SourceLanguage]
///
/// For example:
/// - Maps `r/R` to [SourceLanguage::R]
/// - When the `air.toml` `markdown` settings is active, maps
///   `md/rmd/Rmd/qmd/Qmd` to [SourceLanguage::Markdown]
#[derive(Debug, Clone)]
pub struct ExtensionMapping(FxHashMap<String, SourceLanguage>);

impl ExtensionMapping {
    /// Return the [SourceLanguage] for the given extension
    pub fn get_from_extension(&self, extension: &str) -> SourceLanguage {
        self.0
            .get(extension)
            .copied()
            .unwrap_or(SourceLanguage::Unknown)
    }

    /// Return the [SourceLanguage] for the given file's extension
    pub fn get_from_path(&self, path: &Path) -> SourceLanguage {
        let Some(extension) = path.extension() else {
            return SourceLanguage::Unknown;
        };
        let Some(extension) = extension.to_str() else {
            return SourceLanguage::Unknown;
        };
        self.get_from_extension(extension)
    }
}

impl FromIterator<ExtensionPair> for ExtensionMapping {
    fn from_iter<T: IntoIterator<Item = ExtensionPair>>(iter: T) -> Self {
        Self(
            iter.into_iter()
                .map(|pair| (pair.extension, pair.source_language))
                .collect(),
        )
    }
}
