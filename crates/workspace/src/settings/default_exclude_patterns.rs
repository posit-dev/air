use std::ops::Deref;
use std::sync::LazyLock;

use crate::file_patterns::UnrootedFilePatterns;

/// The set of default exclude patterns
///
/// Importantly, default patterns apply with or without a physical `air.toml`,
/// meaning that we absolutely cannot use globs that only match absolute paths
/// underneath a `root`. We supply [ignore::gitignore::GitignoreBuilder] a
/// `root` of the empty string when building [DEFAULT_EXCLUDE_PATTERNS], which
/// means that nothing is stripped from paths by `ignore` before performing a
/// match (which is why the patterns can't match absolute paths).
///
/// In a default pattern, you cannot use:
/// - Preceding `/`, like `/renv`, as that only matches `{root}/renv`
/// - Middle `/`, like `renv/*.R`, as that only matches `{root}/renv/*.R`
///
/// While not strictly necessary, to easily enforce this in tests all default patterns
/// must start with `**/`. Note that [ignore::gitignore::GitignoreBuilder] ensures that
/// `.git/` is equivalent to `**/.git/` and `cpp11.R` is equivalent to `**/cpp11.R`, so
/// this prefixing happens eventually anyways.
static DEFAULT_EXCLUDE_PATTERN_NAMES: &[&str] = &[
    // Directories
    // The trailing `/` prevents matching a non-directory file named, for example, `renv`.
    "**/.git/",
    "**/renv/",
    "**/revdep/",
    "**/testthat/_snaps/",
    // Files
    "**/cpp11.R",
    "**/RcppExports.R",
    "**/extendr-wrappers.R",
    "**/import-standalone-*.R",
];

static DEFAULT_EXCLUDE_PATTERNS: LazyLock<UnrootedFilePatterns> = LazyLock::new(|| {
    UnrootedFilePatterns::try_from_iter(DEFAULT_EXCLUDE_PATTERN_NAMES.iter().copied())
        .expect("Can create default exclude patterns")
});

/// Typed wrapper around [DEFAULT_EXCLUDE_PATTERNS]
///
/// Allows for free creation of [DefaultExcludePatterns] structs without needing to clone
/// the global [DEFAULT_EXCLUDE_PATTERNS] object.
#[derive(Debug)]
pub struct DefaultExcludePatterns(&'static UnrootedFilePatterns);

impl Default for DefaultExcludePatterns {
    /// Default exclude patterns
    ///
    /// Used in the [Default] method of [crate::settings::FormatSettings] to ensure that
    /// virtual `air.toml`s use the default exclude patterns.
    fn default() -> Self {
        Self(&DEFAULT_EXCLUDE_PATTERNS)
    }
}

impl Deref for DefaultExcludePatterns {
    type Target = UnrootedFilePatterns;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

#[cfg(test)]
mod test {
    use crate::settings::default_exclude_patterns::DEFAULT_EXCLUDE_PATTERN_NAMES;
    use crate::settings::default_exclude_patterns::DefaultExcludePatterns;

    #[test]
    fn test_doublestar_default_patterns() {
        for pattern in DEFAULT_EXCLUDE_PATTERN_NAMES {
            assert!(
                pattern.starts_with("**/"),
                "Default exclude pattern `{pattern}` must start with `**/`"
            );
        }
    }

    #[test]
    fn test_default_exclude() -> anyhow::Result<()> {
        let default_patterns = DefaultExcludePatterns::default();

        assert!(default_patterns.matched("renv", true).is_some());
        assert!(default_patterns.matched("renv", false).is_none());
        assert!(
            default_patterns
                .matched_path_or_any_parents("renv/activate.R", false)
                .is_some()
        );

        // `testthat/_snaps/` folder can contain `.R` or `.md` snapshots
        assert!(default_patterns.matched("testthat/_snaps", true).is_some());
        assert!(default_patterns.matched("testthat/_snaps", false).is_none());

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
}
