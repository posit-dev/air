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
