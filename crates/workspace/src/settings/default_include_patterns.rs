use std::ops::Deref;
use std::sync::LazyLock;

use crate::file_patterns::UnrootedFilePatterns;

/// The set of default include patterns
///
/// See `DEFAULT_EXCLUDE_PATTERN_NAMES` for details on the exact structure of what can
/// be supplied here.
static DEFAULT_INCLUDE_PATTERN_NAMES: &[&str] = &[
    "**/*.[Rr]",
    "**/.Rprofile",
    "**/Rprofile.site",
    "**/*.[Rr]md",
    "**/*.[Qq]md",
];

static DEFAULT_INCLUDE_PATTERNS: LazyLock<UnrootedFilePatterns> = LazyLock::new(|| {
    UnrootedFilePatterns::try_from_iter(DEFAULT_INCLUDE_PATTERN_NAMES.iter().copied())
        .expect("Can create default include patterns")
});

/// Typed wrapper around [DEFAULT_INCLUDE_PATTERNS]
///
/// Allows for free creation of [DefaultIncludePatterns] structs without needing to clone
/// the global [DEFAULT_INCLUDE_PATTERNS] object.
#[derive(Debug)]
pub struct DefaultIncludePatterns(&'static UnrootedFilePatterns);

impl Default for DefaultIncludePatterns {
    /// Default include patterns
    ///
    /// Used in the [Default] method of [crate::settings::FormatSettings] to ensure that
    /// virtual `air.toml`s use the default include patterns.
    fn default() -> Self {
        Self(&DEFAULT_INCLUDE_PATTERNS)
    }
}

impl Deref for DefaultIncludePatterns {
    type Target = UnrootedFilePatterns;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

#[cfg(test)]
mod test {
    use crate::settings::default_include_patterns::DEFAULT_INCLUDE_PATTERN_NAMES;
    use crate::settings::default_include_patterns::DefaultIncludePatterns;

    #[test]
    fn test_doublestar_default_patterns() {
        for pattern in DEFAULT_INCLUDE_PATTERN_NAMES {
            assert!(
                pattern.starts_with("**/"),
                "Default include pattern `{pattern}` must start with `**/`"
            );
        }
    }

    #[test]
    fn test_default_include() -> anyhow::Result<()> {
        let default_patterns = DefaultIncludePatterns::default();

        // R
        assert!(default_patterns.matched("cpp11.R", false).is_some());
        assert!(default_patterns.matched("foo/cpp11.R", false).is_some());

        assert!(default_patterns.matched("cpp11.r", false).is_some());
        assert!(default_patterns.matched("foo/cpp11.r", false).is_some());

        // .Rprofile
        assert!(default_patterns.matched(".Rprofile", false).is_some());
        assert!(default_patterns.matched("foo/.Rprofile", false).is_some());

        // Rprofile.site
        assert!(default_patterns.matched("Rprofile.site", false).is_some());
        assert!(
            default_patterns
                .matched("foo/Rprofile.site", false)
                .is_some()
        );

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

        // NOT md by default! Would match too many unrelated files.
        // Though users can opt in with `include`.
        assert!(default_patterns.matched("README.md", false).is_none());
        assert!(default_patterns.matched("foo/README.md", false).is_none());

        // Other
        assert!(default_patterns.matched("cpp11.py", false).is_none());
        assert!(default_patterns.matched("foo/cpp11.py", false).is_none());

        Ok(())
    }
}
