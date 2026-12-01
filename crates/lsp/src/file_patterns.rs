use std::path::Path;

use workspace::settings::DefaultExcludePatterns;
use workspace::settings::DefaultIncludePatterns;
use workspace::settings::ExcludePatterns;
use workspace::settings::FormatSettings;
use workspace::settings::IncludePatterns;

/// Return `true` if the document at the given [`Path`] should be excluded from formatting
pub(crate) fn is_document_excluded_from_formatting(
    path: &Path,
    format_settings: &FormatSettings,
) -> bool {
    is_document_excluded(
        path,
        format_settings.exclude.as_ref(),
        format_settings.default_exclude.as_ref(),
        format_settings.include.as_ref(),
        format_settings.default_include.as_ref(),
    )
}

/// Return `true` if the document at the given [`Path`] should be excluded
///
/// The logic for the resolution considers both exclusion and inclusion and is as follows:
/// 1. Check for `exclude` and `default_exclude` patterns first.
/// 2. Check for `include` and `default_include` patterns next.
/// 3. If none of the above conditions are met, the document is excluded.
fn is_document_excluded(
    path: &Path,
    exclude: Option<&ExcludePatterns>,
    default_exclude: Option<&DefaultExcludePatterns>,
    include: Option<&IncludePatterns>,
    default_include: Option<&DefaultIncludePatterns>,
) -> bool {
    const IS_DIRECTORY: bool = false;

    // First check for explicit exclusions.
    // Checking ancestors is important. For a path of `renv/activate.R`, we'd miss the
    // default exclusion criteria of the `renv` folder if we don't look up the file tree.
    // Similarly for `testthat/_snaps/foo.md`, we'd miss the default exclusion criteria
    // of `testthat/_snaps/` if we don't look up the tree.
    if let Some(glob) = workspace::discovery::any_exclude_matched_path_or_any_parents(
        path,
        IS_DIRECTORY,
        exclude,
        default_exclude,
    ) {
        tracing::trace!(
            "Excluded file due to '{glob}' {path}",
            glob = glob.original(),
            path = path.display()
        );
        return true;
    }

    // Then check for explicit inclusions (`.R`, `.Rmd`, and `.qmd` by default
    // plus user `include`s, which may turn on `.md` support). No need for
    // `IS_DIRECTORY` since includes are only applicable for files.
    if let Some(glob) =
        workspace::discovery::any_include_matched_path(path, include, default_include)
    {
        tracing::trace!(
            "Included file due to '{glob}' {path}",
            glob = glob.original(),
            path = path.display()
        );
        return false;
    }

    tracing::trace!(
        "Excluded file due to fallthrough {path}",
        path = path.display()
    );
    true
}
