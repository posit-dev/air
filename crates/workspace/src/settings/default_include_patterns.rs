use std::ops::Deref;
use std::sync::LazyLock;

use crate::file_pattern::FilePattern;
use crate::file_patterns::UnrootedFilePatterns;

/// The set of default include patterns
///
/// R files with any filename at any depth
///
/// See `DEFAULT_EXCLUDE_FILE_PATTERNS` for details on the exact structure of what can
/// be supplied here.
pub(crate) static DEFAULT_INCLUDE_FILE_PATTERNS: &[FilePattern] =
    &[FilePattern::Builtin("**/*.[R,r]")];

/// The set of additional default include patterns if `markdown` is supported
pub(crate) static DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS: &[FilePattern] = &[
    FilePattern::Builtin("**/*.md"),
    FilePattern::Builtin("**/*.[Rr]md"),
    FilePattern::Builtin("**/*.[Qq]md"),
];

/// Used by [crate::settings::FormatSettings]'s `default()` method
///
/// Notably does not include [DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS] because
/// [crate::settings::Markdown::default()] is
/// [crate::settings::Markdown::Disabled].
pub(crate) static DEFAULT_INCLUDE_PATTERNS: LazyLock<DefaultIncludePatterns> =
    LazyLock::new(|| {
        DefaultIncludePatterns::try_from_iter(DEFAULT_INCLUDE_FILE_PATTERNS.iter().cloned())
            .expect("Can create default include patterns")
    });

/// Typed wrapper representing default include patterns
#[derive(Debug, Clone)]
pub struct DefaultIncludePatterns(UnrootedFilePatterns);

impl DefaultIncludePatterns {
    pub(crate) fn try_from_iter<I>(patterns: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = FilePattern>,
    {
        Ok(Self(UnrootedFilePatterns::try_from_iter(patterns)?))
    }
}

impl Deref for DefaultIncludePatterns {
    type Target = UnrootedFilePatterns;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod test {
    use crate::settings::default_include_patterns::DEFAULT_INCLUDE_FILE_PATTERNS;
    use crate::settings::default_include_patterns::DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS;
    use crate::settings::default_include_patterns::DEFAULT_INCLUDE_PATTERNS;
    use crate::settings::default_include_patterns::DefaultIncludePatterns;

    #[test]
    fn test_doublestar_default_patterns() {
        let _ = DEFAULT_INCLUDE_FILE_PATTERNS
            .iter()
            .map(|pattern| assert!(pattern.as_str().starts_with("**/")));
        let _ = DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS
            .iter()
            .map(|pattern| assert!(pattern.as_str().starts_with("**/")));
    }

    #[test]
    fn test_default_include() -> anyhow::Result<()> {
        let default_patterns = &DEFAULT_INCLUDE_PATTERNS;

        assert!(default_patterns.matched("cpp11.R", false).is_some());
        assert!(default_patterns.matched("foo/cpp11.R", false).is_some());

        assert!(default_patterns.matched("cpp11.r", false).is_some());
        assert!(default_patterns.matched("foo/cpp11.r", false).is_some());

        assert!(default_patterns.matched("cpp11.py", false).is_none());
        assert!(default_patterns.matched("foo/cpp11.py", false).is_none());

        Ok(())
    }

    #[test]
    fn test_default_include_markdown() -> anyhow::Result<()> {
        let default_patterns = DefaultIncludePatterns::try_from_iter(
            DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS.iter().cloned(),
        )
        .expect("Can create default include file patterns");

        // Md
        assert!(default_patterns.matched("README.md", false).is_some());
        assert!(default_patterns.matched("foo/README.md", false).is_some());

        // Rmd
        assert!(default_patterns.matched("README.rmd", false).is_some());
        assert!(default_patterns.matched("foo/README.rmd", false).is_some());

        assert!(default_patterns.matched("README.Rmd", false).is_some());
        assert!(default_patterns.matched("foo/README.Rmd", false).is_some());

        assert!(default_patterns.matched("README.RMD", false).is_none());
        assert!(default_patterns.matched("foo/README.RMD", false).is_none());

        // Qmd
        assert!(default_patterns.matched("README.qmd", false).is_some());
        assert!(default_patterns.matched("foo/README.qmd", false).is_some());

        assert!(default_patterns.matched("README.Qmd", false).is_some());
        assert!(default_patterns.matched("foo/README.Qmd", false).is_some());

        assert!(default_patterns.matched("README.QMD", false).is_none());
        assert!(default_patterns.matched("foo/README.QMD", false).is_none());

        Ok(())
    }
}
