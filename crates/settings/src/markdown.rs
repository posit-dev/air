use std::fmt::Display;
use std::str::FromStr;

#[derive(Debug, Default, Clone, Copy, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Markdown {
    /// Format R code blocks within markdown (`.md`, `.Rmd`, `.qmd`) files
    Enabled,

    /// Don't format R code blocks within markdown (`.md`, `.Rmd`, `.qmd`) files
    #[default]
    Disabled,
}

impl Markdown {
    pub const fn is_enabled(&self) -> bool {
        matches!(self, Markdown::Enabled)
    }
}

impl FromStr for Markdown {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "enabled" => Ok(Self::Enabled),
            "disabled" => Ok(Self::Disabled),
            _ => Err("Unsupported value for this option"),
        }
    }
}

impl Display for Markdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Markdown::Enabled => std::write!(f, "Enabled"),
            Markdown::Disabled => std::write!(f, "Disabled"),
        }
    }
}
