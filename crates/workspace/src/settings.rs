mod default_exclude_patterns;
mod default_include_patterns;
mod default_table;
mod exclude_patterns;
mod line_ending;

pub(crate) use default_exclude_patterns::DEFAULT_EXCLUDE_PATTERNS;
pub use default_exclude_patterns::DefaultExcludePatterns;
pub(crate) use default_include_patterns::DEFAULT_INCLUDE_FILE_PATTERNS;
pub(crate) use default_include_patterns::DEFAULT_INCLUDE_MARKDOWN_FILE_PATTERNS;
pub use default_include_patterns::DefaultIncludePatterns;
pub use default_table::*;
pub use exclude_patterns::ExcludePatterns;
pub(crate) use line_ending::LineEnding;

use air_r_formatter::context::RFormatOptions;
use settings::AssignmentStyle;
use settings::IndentStyle;
use settings::IndentWidth;
use settings::LineWidth;
use settings::Markdown;
use settings::PersistentLineBreaks;
use settings::Skip;
use settings::Table;

use crate::settings::default_include_patterns::DEFAULT_INCLUDE_PATTERNS;

/// Resolved configuration settings used within air
///
/// May still require a source document to finalize some options, such as
/// `LineEnding::Auto` in the formatter.
#[derive(Debug, Default)]
pub struct Settings {
    /// Settings to configure code formatting.
    pub format: FormatSettings,
}

#[derive(Debug)]
pub struct FormatSettings {
    pub indent_style: IndentStyle,
    pub indent_width: IndentWidth,
    pub line_ending: LineEnding,
    pub line_width: LineWidth,
    pub persistent_line_breaks: PersistentLineBreaks,
    pub assignment_style: AssignmentStyle,
    pub markdown: Markdown,
    pub exclude: Option<ExcludePatterns>,
    pub default_exclude: Option<DefaultExcludePatterns>,
    pub default_include: Option<DefaultIncludePatterns>,
    pub skip: Option<Skip>,
    pub table: Option<Table>,
}

impl Default for FormatSettings {
    /// [Default] handler for [FormatSettings]
    ///
    /// Used anywhere [Settings::default()] is called, such as the CLI with
    /// `--no-configuration` or when no `air.toml` is found, and the LSP when no
    /// `air.toml` is found.
    ///
    /// Notably `default_exclude` and `default_include` have non-`None`
    /// defaults. And since `markdown` is [Markdown::Disabled] by default, the
    /// [DEFAULT_INCLUDE_PATTERNS] don't include markdown patterns.
    fn default() -> Self {
        Self {
            indent_style: Default::default(),
            indent_width: Default::default(),
            line_ending: Default::default(),
            line_width: Default::default(),
            persistent_line_breaks: Default::default(),
            assignment_style: Default::default(),
            markdown: Default::default(),
            exclude: Default::default(),
            default_exclude: Some(DEFAULT_EXCLUDE_PATTERNS.clone()),
            default_include: Some(DEFAULT_INCLUDE_PATTERNS.clone()),
            skip: Default::default(),
            table: Some(DEFAULT_TABLE.clone()),
        }
    }
}

impl FormatSettings {
    /// Finalize `RFormatOptions` in preparation for a formatting operation on `source`
    pub fn to_format_options(&self, source: &str) -> RFormatOptions {
        RFormatOptions::new()
            .with_indent_style(self.indent_style)
            .with_indent_width(self.indent_width)
            .with_line_ending(self.line_ending.finalize(source))
            .with_line_width(self.line_width)
            .with_persistent_line_breaks(self.persistent_line_breaks)
            .with_assignment_style(self.assignment_style)
            // Note that `clone()` on these options is ultimately on an `Arc`
            .with_skip(self.skip.clone())
            .with_table(self.table.clone())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use crate::settings::Settings;
    use crate::toml::parse_air_inline_toml;
    use settings::Markdown;

    #[test]
    fn test_resolve_markdown() -> Result<()> {
        // Default
        assert_eq!(Settings::default().format.markdown, Markdown::Disabled);

        // Default `air.toml`
        let settings = parse_air_inline_toml("")?.into_settings(None)?;
        assert_eq!(settings.format.markdown, Markdown::Disabled);

        let settings = parse_air_inline_toml("[format]\nmarkdown = false")?.into_settings(None)?;
        assert_eq!(settings.format.markdown, Markdown::Disabled);

        let settings = parse_air_inline_toml("[format]\nmarkdown = true")?.into_settings(None)?;
        assert_eq!(settings.format.markdown, Markdown::Enabled);

        Ok(())
    }
}
