use std::ops::Deref;
use std::sync::LazyLock;

use crate::file_pattern::FilePattern;
use crate::file_patterns::UnrootedFilePatterns;

/// The set of default exclude patterns
///
/// Importantly, default patterns apply with or without a physical `air.toml`,
/// meaning that we absolutely cannot use globs that only match absolute paths
/// underneath a `root`. We supply [ignore::gitignore::GitignoreBuilder] a
/// `root` of the empty string when building [DEFAULT_EXCLUDE_FILE_PATTERNS],
/// which means that nothing is stripped from paths by `ignore` before
/// performing a match (which is why the patterns can't match absolute paths).
///
/// In a default pattern, you cannot use:
/// - Preceding `/`, like `/renv`, as that only matches `{root}/renv`
/// - Middle `/`, like `renv/*.R`, as that only matches `{root}/renv/*.R`
///
/// While not strictly necessary, to easily enforce this in tests all default patterns
/// must start with `**/`. Note that [ignore::gitignore::GitignoreBuilder] ensures that
/// `.git/` is equivalent to `**/.git/` and `cpp11.R` is equivalent to `**/cpp11.R`, so
/// this prefixing happens eventually anyways.
pub(crate) static DEFAULT_EXCLUDE_FILE_PATTERNS: &[FilePattern] = &[
    // Directories
    // The trailing `/` prevents matching a non-directory file named, for example, `renv`.
    FilePattern::Builtin("**/.git/"),
    FilePattern::Builtin("**/renv/"),
    FilePattern::Builtin("**/revdep/"),
    // Files
    FilePattern::Builtin("**/cpp11.R"),
    FilePattern::Builtin("**/RcppExports.R"),
    FilePattern::Builtin("**/extendr-wrappers.R"),
    FilePattern::Builtin("**/import-standalone-*.R"),
];

pub(crate) static DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS: &[FilePattern] = &[
    // Directories
    FilePattern::Builtin("**/testthat/_snaps/"),
];

/// Used by [crate::settings::FormatSettings]'s `default()` method
///
/// Notably does not include [DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS] because
/// `markdown` is `false` by default.
pub(crate) static DEFAULT_EXCLUDE_PATTERNS: LazyLock<DefaultExcludePatterns> =
    LazyLock::new(|| {
        DefaultExcludePatterns::try_from_iter(DEFAULT_EXCLUDE_FILE_PATTERNS.iter().cloned())
            .expect("Can create default exclude patterns")
    });

/// Typed wrapper representing default exclude patterns
#[derive(Debug, Clone)]
pub struct DefaultExcludePatterns(UnrootedFilePatterns);

impl DefaultExcludePatterns {
    pub(crate) fn try_from_iter<I>(patterns: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = FilePattern>,
    {
        Ok(Self(UnrootedFilePatterns::try_from_iter(patterns)?))
    }
}

impl Deref for DefaultExcludePatterns {
    type Target = UnrootedFilePatterns;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod test {
    use crate::settings::DEFAULT_EXCLUDE_PATTERNS;
    use crate::settings::DefaultExcludePatterns;
    use crate::settings::default_exclude_patterns::DEFAULT_EXCLUDE_FILE_PATTERNS;
    use crate::settings::default_exclude_patterns::DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS;

    #[test]
    fn test_doublestar_default_patterns() {
        let _ = DEFAULT_EXCLUDE_FILE_PATTERNS
            .iter()
            .map(|pattern| assert!(pattern.as_str().starts_with("**/")));
        let _ = DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS
            .iter()
            .map(|pattern| assert!(pattern.as_str().starts_with("**/")));
    }

    #[test]
    fn test_default_exclude() -> anyhow::Result<()> {
        let default_patterns = &DEFAULT_EXCLUDE_PATTERNS;

        assert!(default_patterns.matched("renv", true).is_some());
        assert!(default_patterns.matched("renv", false).is_none());
        assert!(
            default_patterns
                .matched_path_or_any_parents("renv/activate.R", false)
                .is_some()
        );

        assert!(default_patterns.matched("cpp11.R", false).is_some());
        assert!(default_patterns.matched("foo/cpp11.R", false).is_some());

        assert!(
            default_patterns
                .matched("import-standalone-types-check.R", false)
                .is_some()
        );
        assert!(
            default_patterns
                .matched("R/import-standalone-foo.R", false)
                .is_some()
        );
        assert!(
            default_patterns
                .matched("pkg/R/import-standalone-foo.R", false)
                .is_some()
        );

        Ok(())
    }

    #[test]
    fn test_default_exclude_markdown() -> anyhow::Result<()> {
        let default_patterns = DefaultExcludePatterns::try_from_iter(
            DEFAULT_EXCLUDE_MARKDOWN_FILE_PATTERNS.iter().cloned(),
        )
        .expect("Can create default exclude file patterns");

        // testthat/_snaps/ folder full of `.md` snapshots
        assert!(default_patterns.matched("testthat/_snaps", true).is_some());
        assert!(default_patterns.matched("testthat/_snaps", false).is_none());

        Ok(())
    }
}
