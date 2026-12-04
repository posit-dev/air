mod default_exclude_patterns;
mod default_include_patterns;
mod default_table;
mod exclude_patterns;
mod include_patterns;
mod line_ending;

pub use default_exclude_patterns::DefaultExcludePatterns;
pub use default_include_patterns::DefaultIncludePatterns;
pub use default_table::*;
pub use exclude_patterns::ExcludePatterns;
pub use include_patterns::IncludePatterns;
pub(crate) use line_ending::LineEnding;

use air_r_formatter::context::RFormatOptions;
use settings::AssignmentStyle;
use settings::IndentStyle;
use settings::IndentWidth;
use settings::LineWidth;
use settings::PersistentLineBreaks;
use settings::Skip;
use settings::Table;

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
    pub exclude: Option<ExcludePatterns>,
    pub default_exclude: Option<DefaultExcludePatterns>,
    pub include: Option<IncludePatterns>,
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
    /// defaults.
    fn default() -> Self {
        Self {
            indent_style: Default::default(),
            indent_width: Default::default(),
            line_ending: Default::default(),
            line_width: Default::default(),
            persistent_line_breaks: Default::default(),
            assignment_style: Default::default(),
            exclude: Default::default(),
            default_exclude: Some(DefaultExcludePatterns::default()),
            include: Default::default(),
            default_include: Some(DefaultIncludePatterns::default()),
            skip: Default::default(),
            table: Some(DEFAULT_TABLE.clone()),
        }
    }
}

impl FormatSettings {
    /// Finalize `RFormatOptions` in preparation for a formatting operation on `source`
    ///
    /// Currently intended to work with any `source`, R or Markdown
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
