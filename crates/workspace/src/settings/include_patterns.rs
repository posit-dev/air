use std::ops::Deref;
use std::path::Path;

use crate::configuration_file_patterns::ConfigurationFilePatterns;

/// User supplied `include` patterns
///
/// See [ConfigurationFilePatterns] for details
#[derive(Debug)]
pub struct IncludePatterns(ConfigurationFilePatterns);

impl IncludePatterns {
    /// Construct [IncludePatterns] from an iterator of patterns
    pub(crate) fn try_from_iter<'str, I>(root: Option<&Path>, patterns: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = &'str str>,
    {
        // `include` patterns must match files, never folders. We try and do
        // some simple detection of this to help users out.
        let patterns: Vec<&str> = patterns.into_iter().collect();
        for pattern in patterns.iter() {
            if targets_folder(pattern) {
                return Err(err_targets_folder(pattern));
            }
        }

        Ok(Self(ConfigurationFilePatterns::try_from_iter(
            root, patterns,
        )?))
    }
}

impl Deref for IncludePatterns {
    type Target = ConfigurationFilePatterns;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn targets_folder(pattern: &str) -> bool {
    pattern.ends_with('/')
}

fn err_targets_folder(pattern: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "Pattern `{pattern}` must target files to `include`. It is currently a pattern targeting a folder."
    )
}

#[cfg(test)]
mod test {
    use std::path::Path;

    use crate::settings::IncludePatterns;

    #[test]
    fn test_include_rejects_folder_pattern_when_rooted() {
        let root = Path::new("root");
        let error = IncludePatterns::try_from_iter(Some(root), ["R/"]).unwrap_err();
        insta::assert_snapshot!(error);
    }

    #[test]
    fn test_include_rejects_folder_pattern_when_unrooted() {
        let error = IncludePatterns::try_from_iter(None, ["R/"]).unwrap_err();
        insta::assert_snapshot!(error);
    }

    #[test]
    fn test_include_rejects_whitelisted_folder_pattern() {
        let root = Path::new("root");
        let error = IncludePatterns::try_from_iter(Some(root), ["!R/"]).unwrap_err();
        insta::assert_snapshot!(error);
    }

    #[test]
    fn test_include_rejects_folder_pattern_among_file_patterns() {
        let root = Path::new("root");
        let error =
            IncludePatterns::try_from_iter(Some(root), ["*.md", "tests/", "R/"]).unwrap_err();
        insta::assert_snapshot!(error);
    }

    #[test]
    fn test_include_accepts_file_patterns_when_rooted() -> anyhow::Result<()> {
        let root = Path::new("root");
        let patterns = IncludePatterns::try_from_iter(Some(root), ["R/**/*.[Rr]", "*.md"])?;

        assert!(patterns.matched("root/R/a.R", false).is_some());
        assert!(patterns.matched("root/R/sub/a.r", false).is_some());
        assert!(patterns.matched("root/notes.md", false).is_some());
        assert!(patterns.matched("root/tests/a.R", false).is_none());

        Ok(())
    }

    #[test]
    fn test_include_accepts_file_patterns_when_unrooted() -> anyhow::Result<()> {
        let patterns = IncludePatterns::try_from_iter(None, ["**/R/**/*.[Rr]", "*.md"])?;

        assert!(patterns.matched("project/R/a.R", false).is_some());
        assert!(patterns.matched("project/notes.md", false).is_some());
        assert!(patterns.matched("project/tests/a.R", false).is_none());

        Ok(())
    }

    #[test]
    fn test_include_accepts_ambiguous_pattern() -> anyhow::Result<()> {
        // Not much we can do about this case, it matches files and folders
        let root = Path::new("root");
        let patterns = IncludePatterns::try_from_iter(Some(root), ["R"])?;
        assert!(patterns.matched("root/R", false).is_some());
        assert!(patterns.matched("root/R/a.R", false).is_none());

        let patterns = IncludePatterns::try_from_iter(None, ["R"])?;
        assert!(patterns.matched("project/R", false).is_some());
        assert!(patterns.matched("project/R/a.R", false).is_none());

        Ok(())
    }
}
