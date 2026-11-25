#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord)]
pub enum FilePattern {
    /// Builtin default pattern
    Builtin(&'static str),

    /// From a user setting, such as an `extension` mapping
    User(String),
}

impl FilePattern {
    pub fn as_str(&self) -> &str {
        match self {
            FilePattern::Builtin(file_pattern) => file_pattern,
            FilePattern::User(file_pattern) => file_pattern.as_str(),
        }
    }
}
