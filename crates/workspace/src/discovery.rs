//
// discovery.rs
//
// Copyright (C) 2025 Posit Software, PBC. All rights reserved.
//
//

use std::fmt::Display;
use std::fmt::Formatter;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use ignore::DirEntry;
use ignore::gitignore::Glob;
use rustc_hash::FxHashSet;

use crate::config::user_config_directory;
use crate::resolve::PathResolver;
use crate::settings::DefaultExcludePatterns;
use crate::settings::DefaultIncludePatterns;
use crate::settings::ExcludePatterns;
use crate::settings::IncludePatterns;
use crate::settings::Settings;
use crate::source_language::SourceLanguage;
use crate::toml::ParseTomlError;
use crate::toml::find_air_toml_in_directory;
use crate::toml::parse_air_toml;

#[derive(Debug)]
pub struct DiscoveredSettings {
    pub directory: PathBuf,
    pub settings: Settings,
}

#[derive(Debug)]
pub enum DiscoverSettingsError {
    Read {
        path: PathBuf,
        error: io::Error,
    },

    /// Keeps `contents` since [toml::de::Error::span()] points into them,
    /// which is used by the CLI for reporting code frames in errors
    Deserialize {
        path: PathBuf,
        contents: String,
        error: Box<toml::de::Error>,
    },

    /// Valid TOML with a logic error in the settings, preventing conversion
    /// from parsed TOML to [Settings], like a rooted `exclude` in a user level
    /// `air.toml`
    Logic {
        path: PathBuf,
        error: anyhow::Error,
    },
}

/// We implement `Display` and `std::error::Error` for [DiscoverSettingsError]
/// solely for the LSP, since it needs to log the error. The CLI converts this
/// error into a biome `Diagnostic` instead, with a full code frame where
/// applicable.
impl Display for DiscoverSettingsError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read { path, error } => {
                write!(f, "Failed to read {path}:\n{error}", path = path.display())
            }
            Self::Deserialize { path, error, .. } => {
                write!(f, "Failed to parse {path}:\n{error}", path = path.display())
            }
            Self::Logic { path, error } => {
                write!(f, "Failed to parse {path}:\n{error}", path = path.display())
            }
        }
    }
}

impl std::error::Error for DiscoverSettingsError {}

/// This is the core function for walking a set of `paths` looking for `air.toml`s.
///
/// You typically follow this function up by loading the set of returned path into a
/// [crate::resolve::PathResolver].
///
/// For each `path`, we:
/// - Walk up its ancestors, looking for an `air.toml`
/// - TODO(hierarchical): Walk down its children, looking for nested `air.toml`s
pub fn discover_settings<P: AsRef<Path>>(
    paths: &[P],
) -> Result<Vec<DiscoveredSettings>, DiscoverSettingsError> {
    let paths: Vec<PathBuf> = paths.iter().map(fs::normalize_path).collect();

    let mut seen = FxHashSet::default();
    let mut discovered_settings = Vec::with_capacity(paths.len());

    // Discover all `Settings` across all `paths`, looking up each path's directory tree
    for path in &paths {
        for ancestor in path.ancestors() {
            let is_new_ancestor = seen.insert(ancestor);

            if !is_new_ancestor {
                // We already visited this ancestor, we can stop here.
                break;
            }

            if let Some(toml) = find_air_toml_in_directory(ancestor) {
                let settings = parse_settings(&toml, Some(ancestor))?;
                discovered_settings.push(DiscoveredSettings {
                    directory: ancestor.to_path_buf(),
                    settings,
                });
                break;
            }
        }
    }

    for discovered_setting in &discovered_settings {
        tracing::trace!(
            "Discovered settings at '{directory}'",
            directory = discovered_setting.directory.display()
        );
    }

    // TODO(hierarchical): Also iterate into the directories and collect `air.toml`
    // found nested withing the directories for hierarchical support

    Ok(discovered_settings)
}

/// Discover the user level `air.toml`, if one exists
///
/// Searches [user_config_directory()] for an `air.toml`. Returns `Err` on parse
/// failure, like [discover_settings()].
///
/// The user level config has no project directory to root against, so its `exclude`
/// and `include` patterns are parsed as unrooted (a `root` of `None`), and a rooted
/// pattern is a propagated error.
pub fn discover_user_settings() -> Result<Option<Settings>, DiscoverSettingsError> {
    let Some(directory) = user_config_directory() else {
        return Ok(None);
    };

    let Some(toml) = find_air_toml_in_directory(&directory) else {
        return Ok(None);
    };

    let settings = parse_settings(&toml, None)?;

    tracing::trace!(
        "Discovered user settings at '{directory}'",
        directory = directory.display()
    );

    Ok(Some(settings))
}

/// Parse [Settings] from a given `air.toml`
// TODO(hierarchical): Allow for an `extends` option in `air.toml`, which will make things
// more complex, but will be very useful once we support hierarchical configuration as a
// way of "inheriting" most top level configuration while slightly tweaking it in a nested directory.
fn parse_settings(toml: &Path, root: Option<&Path>) -> Result<Settings, DiscoverSettingsError> {
    // Parse, mapping `ParseTomlError`s into `DiscoverSettingsError`s
    let options = parse_air_toml(toml).map_err(|error| match error {
        ParseTomlError::Read { path, error } => DiscoverSettingsError::Read { path, error },
        ParseTomlError::Deserialize {
            path,
            contents,
            error,
        } => DiscoverSettingsError::Deserialize {
            path,
            contents,
            error,
        },
    })?;

    // Convert `TomlOptions` into `Settings`, mapping issues in the conversion
    // to `Logic` errors
    options
        .into_settings(root)
        .map_err(|error| DiscoverSettingsError::Logic {
            path: toml.to_path_buf(),
            error,
        })
}

pub struct DiscoveredFile {
    path: PathBuf,
    source_language: SourceLanguage,
}

impl DiscoveredFile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn source_language(&self) -> SourceLanguage {
        self.source_language
    }
}

type DiscoveredFiles = Vec<Result<DiscoveredFile, ignore::Error>>;

/// File discovery mode
///
/// Currently only for the formatter, but it is likely we would use the same
/// infrastructure for a linter, but with different `exclude` and `include` rules.
#[derive(Debug)]
pub enum Mode {
    /// Use formatter specific `exclude` and `include` rules
    Format,
}

#[derive(Debug, Copy, Clone)]
pub enum Exclude {
    /// Filter out files matching `exclude` and `default_exclude` patterns
    Matched,

    /// Exclude nothing
    Nothing,
}

#[derive(Debug, Copy, Clone)]
pub enum Include {
    /// Filter for files matching `default_include` patterns
    Matched,

    /// Include everything
    Everything,
}

/// For each provided `path`, recursively search for any files within that `path`
/// that match our criteria
///
/// NOTE: Make sure that the criteria that guide `path` discovery are also
/// consistently applied to [discover_settings()].
pub fn discover_files<P: AsRef<Path>>(
    paths: &[P],
    resolver: &PathResolver<Settings>,
    default_settings: &Settings,
    mode: Mode,
    exclude: Exclude,
    include: Include,
) -> DiscoveredFiles {
    let paths: Vec<PathBuf> = paths.iter().map(fs::normalize_path).collect();

    let Some((first_path, paths)) = paths.split_first() else {
        // No paths provided
        return Vec::new();
    };

    let mut builder = ignore::WalkBuilder::new(first_path);

    for path in paths {
        builder.add(path);
    }

    // Roughly `builder.standard_filters(true)`, but we set
    // `builder.hidden(false)` because we want to discover `.Rprofile`s.
    builder.hidden(false);
    builder.parents(true);
    builder.ignore(false);
    builder.git_ignore(true);
    builder.git_global(true);
    builder.git_exclude(true);

    // Prefer `available_parallelism()`, with a max of 12 threads
    builder.threads(
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZeroUsize::get)
            .min(12),
    );

    let walker = builder.build_parallel();

    // Run the `WalkParallel` to collect all R files.
    let state = FilesState::new(resolver, default_settings, mode, exclude, include);
    let mut visitor_builder = FilesVisitorBuilder::new(&state);
    walker.visit(&mut visitor_builder);

    state.finish()
}

/// Shared state across the threads of the walker
struct FilesState<'settings> {
    files: std::sync::Mutex<DiscoveredFiles>,
    resolver: &'settings PathResolver<Settings>,
    default_settings: &'settings Settings,
    mode: Mode,
    exclude: Exclude,
    include: Include,
}

impl<'settings> FilesState<'settings> {
    fn new(
        resolver: &'settings PathResolver<Settings>,
        default_settings: &'settings Settings,
        mode: Mode,
        exclude: Exclude,
        include: Include,
    ) -> Self {
        Self {
            files: std::sync::Mutex::new(Vec::new()),
            resolver,
            default_settings,
            mode,
            exclude,
            include,
        }
    }

    fn finish(self) -> DiscoveredFiles {
        self.files.into_inner().unwrap()
    }
}

/// Object capable of building a [FilesVisitor]
///
/// Implements the `build()` method of [ignore::ParallelVisitorBuilder], which
/// [ignore::WalkParallel] utilizes to create one [FilesVisitor] per thread.
struct FilesVisitorBuilder<'settings> {
    state: &'settings FilesState<'settings>,
}

impl<'settings> FilesVisitorBuilder<'settings> {
    fn new(state: &'settings FilesState<'settings>) -> Self {
        Self { state }
    }
}

impl<'settings> ignore::ParallelVisitorBuilder<'settings> for FilesVisitorBuilder<'settings> {
    /// Constructs the per-thread [FilesVisitor], called for us by `ignore`
    fn build(&mut self) -> Box<dyn ignore::ParallelVisitor + 'settings> {
        Box::new(FilesVisitor {
            files: vec![],
            state: self.state,
        })
    }
}

/// Object that implements [ignore::ParallelVisitor]'s `visit()` method
///
/// A files visitor has its `visit()` method repeatedly called. It modifies its own
/// synchronous state by pushing to its thread specific `files` while visiting. On `Drop`,
/// the collected `files` are appended to the global set of `state.files`.
struct FilesVisitor<'settings> {
    files: DiscoveredFiles,
    state: &'settings FilesState<'settings>,
}

impl ignore::ParallelVisitor for FilesVisitor<'_> {
    /// Visit a file in the tree
    ///
    /// Visiting a file requires two actions:
    /// - Deciding whether or not to accept the file
    /// - Deciding whether or not to `WalkState::Continue` or `WalkState::Skip`
    ///
    /// ## Importance of `WalkState::Skip`
    ///
    /// We only return `WalkState::Skip` when we reject a file due to our `exclude`
    /// criteria, but this case is extremely important. It is a nice optimization because
    /// if we reject `renv/` then we never look at `renv/activate.R` at all, but it also
    /// affects the behavior of `exclude` in general. With `exclude = ["renv/"]`,
    /// `matches("renv")` of course returns `true`, but `matches("renv/activate.R")`
    /// returns `false`. This means that in order to correctly implement the `exclude`
    /// behavior, we absolutely cannot recurse into `renv/` after we reject it, otherwise
    /// we will blindly accept its children unless we run `matches()` on each parent
    /// directory of `"renv/activate.R"` as well, which would be wasteful and expensive.
    fn visit(&mut self, result: std::result::Result<DirEntry, ignore::Error>) -> ignore::WalkState {
        // Determine if `ignore` gave us a valid `result` or not
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                // Store error but continue walking
                self.files.push(Err(error));
                return ignore::WalkState::Continue;
            }
        };

        match self.state.mode {
            Mode::Format => self.visit_format(entry),
        }
    }
}

impl FilesVisitor<'_> {
    /// Visit each entry using formatter specific `exclude` and `include` rules
    fn visit_format(&mut self, entry: DirEntry) -> ignore::WalkState {
        let path = entry.path();

        // An entry is directly supplied if the user provided it directly on the command
        // line, and it was not discovered by looking into a directory
        let is_directly_supplied = entry.depth() == 0;

        let is_directory = entry.file_type().is_none_or(|ft| ft.is_dir());

        // Mock `builder.hidden(true)`, but specially allow `.Rprofile` through.
        // The `SourceLanguage::from_path()` check later on knows to treat it as
        // R. `builder.hidden(true)` does allow directly supplied dotted folders
        // and files, so we only perform this check on discovered children.
        if !is_directly_supplied && entry.file_name().as_encoded_bytes().starts_with(b".") {
            if is_directory {
                tracing::trace!(
                    "Excluded due to hidden directory: {path}",
                    path = path.display()
                );
                return ignore::WalkState::Skip;
            }
            if entry.file_name() != ".Rprofile" {
                tracing::trace!("Excluded due to hidden file: {path}", path = path.display());
                return ignore::WalkState::Continue;
            }
        }

        // Retrieve the settings for this `path`
        let settings = self
            .state
            .resolver
            .resolve(path)
            .map_or(self.state.default_settings, |item| item.value());

        match self.state.exclude {
            Exclude::Matched => {
                // Throw out any directly supplied `path` where the path itself or any
                // parent is excluded. For example, `air format cpp11.R` is immediately
                // skipped since `**/cpp11.R` is an excluded pattern. Similarly, `air
                // format renv/activate.R` and `air format renv/subdir/` are immediately
                // skipped since `**/renv/` is an excluded pattern and we look at the
                // directly supplied path's parents.
                if is_directly_supplied
                    && let Some(glob) = any_exclude_matched_path_or_any_parents(
                        path,
                        is_directory,
                        settings.format.exclude.as_ref(),
                        settings.format.default_exclude.as_ref(),
                    )
                {
                    tracing::trace!(
                        "Excluded due to '{glob}': {path}",
                        glob = glob.original(),
                        path = path.display()
                    );
                    return ignore::WalkState::Skip;
                }

                // If this `path` was found from recursive search, don't check the path's
                // parents when looking at exclusion rules
                if !is_directly_supplied
                    && let Some(glob) = any_exclude_matched_path(
                        path,
                        is_directory,
                        settings.format.exclude.as_ref(),
                        settings.format.default_exclude.as_ref(),
                    )
                {
                    tracing::trace!(
                        "Excluded due to '{glob}': {path}",
                        glob = glob.original(),
                        path = path.display()
                    );
                    return ignore::WalkState::Skip;
                }
            }
            Exclude::Nothing => {
                // Exclusion patterns are not considered
            }
        }

        if is_directory {
            // Recurse into any directory that hasn't been excluded
            return ignore::WalkState::Continue;
        }

        // Now handle files
        match self.state.include {
            Include::Matched => {
                // Files that haven't been excluded are only included if they
                // match an `include` or `default_include` pattern, even if they
                // are directly supplied by the user!
                let Some(glob) = any_include_matched_path(
                    path,
                    settings.format.include.as_ref(),
                    settings.format.default_include.as_ref(),
                ) else {
                    tracing::trace!(
                        "Excluded due to not matching an include: {path}",
                        path = path.display()
                    );
                    return ignore::WalkState::Continue;
                };

                // Files that pass the `include` and `default_include` check
                // must also map to a recognizable language (R or Markdown)
                // within our hardcoded list. For example, this check rejects
                // `include = ["*.txt"]`.
                let Some(source_language) = SourceLanguage::from_path(path) else {
                    tracing::trace!(
                        "Excluded due to unknown language despite '{glob}': {path}",
                        glob = glob.original(),
                        path = path.display()
                    );
                    return ignore::WalkState::Continue;
                };

                tracing::trace!(
                    "Included due to '{glob}': {path}",
                    glob = glob.original(),
                    path = path.display()
                );
                self.files.push(Ok(DiscoveredFile {
                    path: entry.into_path(),
                    source_language,
                }));
                ignore::WalkState::Continue
            }
            Include::Everything => {
                let source_language = match SourceLanguage::from_path(path) {
                    Some(source_language) => source_language,
                    None => {
                        // With `--force`, treat unrecognized `path`s as R, i.e.
                        // so you can do `air format test.txt --force` or
                        // `air format NAMESPACE --force`.
                        SourceLanguage::R
                    }
                };
                tracing::trace!(
                    "Included due to including everything: {path}",
                    path = path.display()
                );
                self.files.push(Ok(DiscoveredFile {
                    path: entry.into_path(),
                    source_language,
                }));
                ignore::WalkState::Continue
            }
        }
    }
}

impl Drop for FilesVisitor<'_> {
    fn drop(&mut self) {
        // Lock the global shared set of `files`
        // Unwrap: If we can't lock the mutex then something is very wrong
        let mut files = self.state.files.lock().unwrap();

        // Transfer files gathered on this thread to the global set
        if files.is_empty() {
            *files = std::mem::take(&mut self.files);
        } else {
            files.append(&mut self.files);
        }
    }
}

/// Returns the glob that matches this `path`, or `None` if no glob matches
///
/// Does not search parents, so a path of `renv/activate.R` would not match
/// a pattern of `**/renv/`
fn any_exclude_matched_path<'patterns, P: AsRef<Path>>(
    path: P,
    is_directory: bool,
    exclude: Option<&'patterns ExcludePatterns>,
    default_exclude: Option<&'patterns DefaultExcludePatterns>,
) -> Option<&'patterns Glob> {
    let path = path.as_ref();

    if let Some(glob) = exclude.and_then(|exclude| exclude.matched(path, is_directory)) {
        return Some(glob);
    }

    if let Some(glob) =
        default_exclude.and_then(|default_exclude| default_exclude.matched(path, is_directory))
    {
        return Some(glob);
    }

    None
}

/// Returns the glob that matches this `path`, or `None` if no glob matches
///
/// Searches parents, so a path of `renv/activate.R` would match a pattern of `**/renv/`,
/// but this has a performance cost, so should only be used when necessary.
pub fn any_exclude_matched_path_or_any_parents<'patterns, P: AsRef<Path>>(
    path: P,
    is_directory: bool,
    exclude: Option<&'patterns ExcludePatterns>,
    default_exclude: Option<&'patterns DefaultExcludePatterns>,
) -> Option<&'patterns Glob> {
    let path = path.as_ref();

    if let Some(glob) =
        exclude.and_then(|exclude| exclude.matched_path_or_any_parents(path, is_directory))
    {
        return Some(glob);
    }

    if let Some(glob) = default_exclude
        .and_then(|default_exclude| default_exclude.matched_path_or_any_parents(path, is_directory))
    {
        return Some(glob);
    }

    None
}

/// Returns the glob that matches this `path`, or `None` if no glob matches
///
/// Includes are only about files, so this is only ever called on a file and never a
/// directory
///
/// Importantly, an `include` is only allowed to be a pattern that matches a
/// file, such as `R/*.R`, not `R/`. If it was `R/` and we used
/// `matched_path_or_any_parents()`, it would match everything under `R/`,
/// including files that Air can't format, and we'd have to rely on the
/// `SourceLanguage` check to throw those out. But this is pretty gross and
/// misleading and can result in some surprises! This behavior matches ruff,
/// where `exclude` can match folders but `include` only matches files. For this
/// reason, we can also use the cheaper `matched()`.
pub fn any_include_matched_path<'patterns, P: AsRef<Path>>(
    path: P,
    include: Option<&'patterns IncludePatterns>,
    default_include: Option<&'patterns DefaultIncludePatterns>,
) -> Option<&'patterns Glob> {
    const IS_DIRECTORY: bool = false;

    let path = path.as_ref();

    if let Some(glob) = include.and_then(|include| include.matched(path, IS_DIRECTORY)) {
        return Some(glob);
    }

    if let Some(glob) =
        default_include.and_then(|default_include| default_include.matched(path, IS_DIRECTORY))
    {
        return Some(glob);
    }

    None
}

#[cfg(test)]
mod test {
    use anyhow::Context;
    use tempfile::TempDir;

    use crate::config::set_user_config_directory_env_var;
    use crate::discovery::DiscoveredFile;
    use crate::discovery::Exclude;
    use crate::discovery::Include;
    use crate::discovery::Mode;
    use crate::discovery::discover_files;
    use crate::discovery::discover_settings;
    use crate::discovery::discover_user_settings;
    use crate::resolve::PathResolver;
    use crate::settings::Settings;
    use crate::source_language::SourceLanguage;

    #[test]
    fn test_finds_typical_r_files() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("tests"))?;
        std::fs::create_dir(tempdir.join("tests").join("testthat"))?;

        let test_path = tempdir.join("R").join("test.R");
        std::fs::write(&test_path, b"")?;

        let test2_path = tempdir.join("tests").join("testthat").join("test2.R");
        std::fs::write(&test2_path, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 2);
        let mut files = [files.pop().unwrap()?, files.pop().unwrap()?];
        files.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        let mut expect = [
            DiscoveredFile {
                path: test_path,
                source_language: SourceLanguage::R,
            },
            DiscoveredFile {
                path: test2_path,
                source_language: SourceLanguage::R,
            },
        ];
        expect.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        assert_eq!(files[0].path(), expect[0].path());
        assert_eq!(files[0].source_language(), expect[0].source_language());

        assert_eq!(files[1].path(), expect[1].path());
        assert_eq!(files[1].source_language(), expect[1].source_language());

        Ok(())
    }

    #[test]
    fn test_default_includes_respected_during_recursive_discovery() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let test_r = tempdir.join("test.R");
        let test_py = tempdir.join("test.py");

        std::fs::write(&test_r, b"")?;
        std::fs::write(&test_py, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;

        assert_eq!(file.path(), test_r.as_path());

        Ok(())
    }

    #[test]
    fn test_default_includes_respected_for_directly_supplied_paths() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let test_big_r = tempdir.join("test1.R");
        let test_little_r = tempdir.join("test2.r");
        let test_qmd = tempdir.join("test3.qmd");
        let test_txt = tempdir.join("test4.txt");

        std::fs::write(&test_big_r, b"")?;
        std::fs::write(&test_little_r, b"")?;
        std::fs::write(&test_qmd, b"")?;
        std::fs::write(&test_txt, b"")?;

        {
            // `{tempdir}/test1.R`
            // Part of default includes, so accepted
            let start = &[&test_big_r];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let mut files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 1);
            assert_eq!(files.pop().unwrap().unwrap().path(), test_big_r);
        }

        {
            // `{tempdir}/test2.r`
            // Part of default includes, so accepted
            let start = &[&test_little_r];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let mut files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 1);
            assert_eq!(files.pop().unwrap().unwrap().path(), test_little_r);
        }

        {
            // `{tempdir}/test3.qmd`
            // Part of default includes, so accepted
            let start = &[&test_qmd];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let mut files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 1);
            assert_eq!(files.pop().unwrap().unwrap().path(), test_qmd);
        }

        {
            // `{tempdir}/test4.txt`
            // Not part of default includes, so rejected even though the user supplied it
            // directly.
            let start = &[&test_txt];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 0);
        }

        Ok(())
    }

    #[test]
    fn test_default_exclude_patterns() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("renv"))?;
        std::fs::create_dir(tempdir.join("renv").join("subdir"))?;
        std::fs::create_dir(tempdir.join("revdep"))?;
        std::fs::create_dir(tempdir.join("revdep").join("pkg"))?;

        // Find this one
        let test_path = tempdir.join("R").join("test.R");
        std::fs::write(&test_path, b"")?;

        // Exclude all of these
        std::fs::write(tempdir.join("renv").join("activate.R"), b"")?;
        std::fs::write(tempdir.join("revdep").join("pkg").join("foo.R"), b"")?;
        std::fs::write(tempdir.join("R").join("cpp11.R"), b"")?;
        std::fs::write(tempdir.join("R").join("RcppExports.R"), b"")?;
        std::fs::write(tempdir.join("R").join("extendr-wrappers.R"), b"")?;
        std::fs::write(tempdir.join("R").join("import-standalone-types.R"), b"")?;

        {
            // `{tempdir}`
            // Folder containing folders and files that match default excludes
            let start = &[tempdir];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let mut files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 1);
            assert_eq!(files.pop().unwrap().unwrap().path(), test_path);
        }

        {
            // `{tempdir}/R/cpp11.R`
            // Directly supplied file matching default excludes is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("R").join("cpp11.R")];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 0);
        }

        {
            // `{tempdir}/renv`
            // Directly supplied directory matching default excludes is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("renv")];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 0);
        }

        {
            // `{tempdir}/renv/activate.R`
            // Directly supplied file with parent matching default excludes is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("renv").join("activate.R")];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 0);
        }

        {
            // `{tempdir}/renv/subdir/`
            // Directly supplied directory with parent matching default excludes is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("renv").join("subdir")];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 0);
        }

        Ok(())
    }

    #[test]
    fn test_user_exclude_patterns() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let air_path = tempdir.join("air.toml");
        let air_contents = r#"
[format]
exclude = ["exclude/"]
"#;
        std::fs::write(&air_path, air_contents)?;

        std::fs::create_dir(tempdir.join("exclude"))?;
        std::fs::create_dir(tempdir.join("exclude").join("subdir"))?;

        // Should always exclude all of these
        std::fs::write(tempdir.join("exclude").join("test.R"), b"")?;
        std::fs::write(tempdir.join("exclude").join("subdir").join("test.R"), b"")?;

        {
            // `{tempdir}`
            let start = &[tempdir];

            let mut settings = discover_settings(start)?;
            let settings = settings.pop().context("Should find air.toml")?;

            let mut resolver = PathResolver::new();
            resolver.add(&settings.directory, settings.settings);
            let default_settings = Settings::default();

            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert!(files.is_empty());
        }

        {
            // `{tempdir}/exclude/`
            // Directly supplied directory matching user exclude is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("exclude")];

            let mut settings = discover_settings(start)?;
            let settings = settings.pop().context("Should find air.toml")?;

            let mut resolver = PathResolver::new();
            resolver.add(&settings.directory, settings.settings);
            let default_settings = Settings::default();

            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert!(files.is_empty());
        }

        {
            // `{tempdir}/exclude/test.R`
            // Directly supplied file with parent matching user exclude is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("exclude").join("test.R")];

            let mut settings = discover_settings(start)?;
            let settings = settings.pop().context("Should find air.toml")?;

            let mut resolver = PathResolver::new();
            resolver.add(&settings.directory, settings.settings);
            let default_settings = Settings::default();

            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert!(files.is_empty());
        }

        {
            // `{tempdir}/exclude/subdir/`
            // Directly supplied folder with parent matching user exclude is excluded
            // https://github.com/posit-dev/air/issues/472
            let start = &[tempdir.join("exclude").join("subdir")];

            let mut settings = discover_settings(start)?;
            let settings = settings.pop().context("Should find air.toml")?;

            let mut resolver = PathResolver::new();
            resolver.add(&settings.directory, settings.settings);
            let default_settings = Settings::default();

            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert!(files.is_empty());
        }

        Ok(())
    }

    #[test]
    fn test_exclude_nothing_allows_default_excluded_files() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;

        let cpp11_path = tempdir.join("R").join("cpp11.R");
        std::fs::write(&cpp11_path, b"")?;

        // `cpp11.R` is a default exclude, but `Exclude::Nothing` bypasses it
        let start = &[&cpp11_path];
        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            start,
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Matched,
        );
        assert_eq!(files.len(), 1);
        assert_eq!(files.pop().unwrap().unwrap().path(), cpp11_path);

        Ok(())
    }

    #[test]
    fn test_exclude_nothing_recursive_case() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("vignettes"))?;

        let test_path = tempdir.join("R").join("test.R");
        std::fs::write(&test_path, b"")?;

        let cpp11_path = tempdir.join("R").join("cpp11.R");
        std::fs::write(&cpp11_path, b"")?;

        let test_txt = tempdir.join("vignettes").join("test.txt");
        std::fs::write(&test_txt, b"")?;

        let test_qmd = tempdir.join("vignettes").join("test.qmd");
        std::fs::write(&test_qmd, b"")?;

        // Recursing into `tempdir` with `Exclude::Nothing` discovers `test.R`,
        // `cpp11.R`, and `test.qmd`, but not `test.txt`
        let start = &[tempdir];
        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            start,
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Matched,
        );

        assert_eq!(files.len(), 3);

        let mut files = [
            files.pop().unwrap().unwrap(),
            files.pop().unwrap().unwrap(),
            files.pop().unwrap().unwrap(),
        ];
        files.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        let mut expect = [
            DiscoveredFile {
                path: test_path,
                source_language: SourceLanguage::R,
            },
            DiscoveredFile {
                path: cpp11_path,
                source_language: SourceLanguage::R,
            },
            DiscoveredFile {
                path: test_qmd,
                source_language: SourceLanguage::Markdown,
            },
        ];
        expect.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        assert_eq!(files[0].path(), expect[0].path());
        assert_eq!(files[0].source_language(), expect[0].source_language());

        assert_eq!(files[1].path(), expect[1].path());
        assert_eq!(files[1].source_language(), expect[1].source_language());

        assert_eq!(files[2].path(), expect[2].path());
        assert_eq!(files[2].source_language(), expect[2].source_language());

        Ok(())
    }

    #[test]
    fn test_include_everything_allows_non_r_files() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let test_txt = tempdir.join("test.txt");
        std::fs::write(&test_txt, b"")?;

        // `.txt` is not part of default includes, but `Include::Everything` bypasses that
        let start = &[&test_txt];
        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            start,
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Everything,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), test_txt);
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_include_everything_recursive_case() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("vignettes"))?;

        let test_path = tempdir.join("R").join("test.R");
        std::fs::write(&test_path, b"")?;

        let cpp11_path = tempdir.join("R").join("cpp11.R");
        std::fs::write(&cpp11_path, b"")?;

        let test_txt = tempdir.join("vignettes").join("test.txt");
        std::fs::write(&test_txt, b"")?;

        let test_qmd = tempdir.join("vignettes").join("test.qmd");
        std::fs::write(&test_qmd, b"")?;

        // Recursing into `tempdir` with `Include::Everything` discovers `test.R` and
        // `test.qmd`, and `test.txt`, but not `cpp11.R`
        let start = &[tempdir];
        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            start,
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Everything,
        );

        assert_eq!(files.len(), 3);

        let mut files = [
            files.pop().unwrap().unwrap(),
            files.pop().unwrap().unwrap(),
            files.pop().unwrap().unwrap(),
        ];
        files.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        let mut expect = [
            DiscoveredFile {
                path: test_path,
                source_language: SourceLanguage::R,
            },
            DiscoveredFile {
                path: test_qmd,
                source_language: SourceLanguage::Markdown,
            },
            DiscoveredFile {
                path: test_txt,
                source_language: SourceLanguage::R,
            },
        ];
        expect.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        assert_eq!(files[0].path(), expect[0].path());
        assert_eq!(files[0].source_language(), expect[0].source_language());

        assert_eq!(files[1].path(), expect[1].path());
        assert_eq!(files[1].source_language(), expect[1].source_language());

        assert_eq!(files[2].path(), expect[2].path());
        assert_eq!(files[2].source_language(), expect[2].source_language());

        Ok(())
    }

    #[test]
    fn test_md_not_included_by_default_during_recursive_discovery() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(tempdir.join("README.md"), b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_md_not_included_by_default_when_directly_supplied() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let readme = tempdir.join("README.md");
        std::fs::write(&readme, b"")?;

        // Must match an `include` or `default_include`, and `.md` isn't in our
        // default set!
        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let files = discover_files(
            &[&readme],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_include_respected_during_recursive_discovery() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(tempdir.join("air.toml"), "[format]\ninclude = [\"*.md\"]\n")?;

        let readme = tempdir.join("README.md");
        std::fs::write(&readme, b"")?;

        std::fs::create_dir(tempdir.join("R"))?;
        let test_r = tempdir.join("R").join("test.R");
        std::fs::write(&test_r, b"")?;

        std::fs::create_dir(tempdir.join("docs"))?;
        let notes = tempdir.join("docs").join("notes.md");
        std::fs::write(&notes, b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        let mut files = files.into_iter().collect::<Result<Vec<_>, _>>()?;
        files.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        assert_eq!(files.len(), 3);

        assert_eq!(files[0].path(), test_r);
        assert_eq!(files[0].source_language(), SourceLanguage::R);

        assert_eq!(files[1].path(), readme);
        assert_eq!(files[1].source_language(), SourceLanguage::Markdown);

        assert_eq!(files[2].path(), notes);
        assert_eq!(files[2].source_language(), SourceLanguage::Markdown);

        Ok(())
    }

    #[test]
    fn test_include_respected_for_directly_supplied_paths() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(tempdir.join("air.toml"), "[format]\ninclude = [\"*.md\"]\n")?;

        let readme = tempdir.join("README.md");
        std::fs::write(&readme, b"")?;

        let mut settings = discover_settings(&[&readme])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[&readme],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), readme);
        assert_eq!(file.source_language(), SourceLanguage::Markdown);

        Ok(())
    }

    #[test]
    fn test_include_is_rooted_at_air_toml_directory() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ninclude = [\"docs/*.md\"]\n",
        )?;

        std::fs::create_dir(tempdir.join("docs"))?;
        let notes = tempdir.join("docs").join("notes.md");
        std::fs::write(&notes, b"")?;

        std::fs::create_dir(tempdir.join("other"))?;
        std::fs::create_dir(tempdir.join("other").join("docs"))?;
        std::fs::write(tempdir.join("other").join("docs").join("notes.md"), b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), notes);
        assert_eq!(file.source_language(), SourceLanguage::Markdown);

        Ok(())
    }

    #[test]
    fn test_exclude_wins_over_include() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ninclude = [\"*.md\"]\nexclude = [\"README.md\"]\n",
        )?;

        std::fs::write(tempdir.join("README.md"), b"")?;

        let notes = tempdir.join("notes.md");
        std::fs::write(&notes, b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), notes);
        assert_eq!(file.source_language(), SourceLanguage::Markdown);

        Ok(())
    }

    #[test]
    fn test_include_of_unknown_file_skipped_during_recursive_discovery() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // Yes the user requests `*.txt`, but `SourceLanguage` doesn't recognize this,
        // so we reject `notes.txt`
        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ninclude = [\"*.txt\"]\n",
        )?;

        std::fs::write(tempdir.join("notes.txt"), b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_include_of_unknown_file_skipped_when_directly_supplied() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // Yes the user requests `*.txt`, but `SourceLanguage` doesn't recognize
        // this, so we reject `notes.txt` (would need to be `--force`d, causing
        // `Include::Everything`)
        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ninclude = [\"*.txt\"]\n",
        )?;

        let notes = tempdir.join("notes.txt");
        std::fs::write(&notes, b"")?;

        let mut settings = discover_settings(&[&notes])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[&notes],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_force_treats_directly_supplied_unknown_file_as_r() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let notes = tempdir.join("notes.txt");
        std::fs::write(&notes, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            &[&notes],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Everything,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), notes);
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_force_treats_directly_supplied_md_as_markdown() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // `SourceLanguage` knows about `*.md` as part of its fixed set, so when
        // `--force` is active it recognizes it as the right language, rather
        // than falling through to R even though the user hasn't set an `*.md`
        // include.
        let readme = tempdir.join("README.md");
        std::fs::write(&readme, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            &[&readme],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Everything,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), readme);
        assert_eq!(file.source_language(), SourceLanguage::Markdown);

        Ok(())
    }

    #[test]
    fn test_no_default_include_and_no_include_finds_nothing() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ndefault-include = false\n",
        )?;

        std::fs::write(tempdir.join("test.R"), b"")?;
        std::fs::write(tempdir.join("test.qmd"), b"")?;
        std::fs::write(tempdir.join(".Rprofile"), b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_no_default_include_and_no_include_rejects_directly_supplied_r_file()
    -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ndefault-include = false\n",
        )?;

        let test_r = tempdir.join("test.R");
        std::fs::write(&test_r, b"")?;

        let mut settings = discover_settings(&[&test_r])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[&test_r],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_no_default_include_with_include_finds_only_include() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ndefault-include = false\ninclude = [\"R/**/*.[Rr]\"]\n",
        )?;

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("R").join("subdir"))?;
        std::fs::create_dir(tempdir.join("tests"))?;
        std::fs::create_dir(tempdir.join("tests").join("testthat"))?;
        std::fs::create_dir(tempdir.join("vignettes"))?;

        let test_r = tempdir.join("R").join("test.R");
        std::fs::write(&test_r, b"")?;

        let subdir_r = tempdir.join("R").join("subdir").join("test.r");
        std::fs::write(&subdir_r, b"")?;

        std::fs::write(tempdir.join("R").join("notes.md"), b"")?;
        std::fs::write(tempdir.join("tests").join("testthat").join("test-a.R"), b"")?;
        std::fs::write(tempdir.join("vignettes").join("intro.qmd"), b"")?;
        std::fs::write(tempdir.join(".Rprofile"), b"")?;
        std::fs::write(tempdir.join("top.R"), b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        let mut files = files.into_iter().collect::<Result<Vec<_>, _>>()?;
        files.sort_by(|file1, file2| file1.path().cmp(file2.path()));

        assert_eq!(files.len(), 2);

        assert_eq!(files[0].path(), subdir_r);
        assert_eq!(files[0].source_language(), SourceLanguage::R);

        assert_eq!(files[1].path(), test_r);
        assert_eq!(files[1].source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_no_default_include_still_applies_default_exclude() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ndefault-include = false\ninclude = [\"R/**/*.[Rr]\"]\n",
        )?;

        std::fs::create_dir(tempdir.join("R"))?;

        let test_r = tempdir.join("R").join("test.R");
        std::fs::write(&test_r, b"")?;

        // Should not find `cpp11.R`! It's a default exclude!
        std::fs::write(tempdir.join("R").join("cpp11.R"), b"")?;

        let mut settings = discover_settings(&[tempdir])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), test_r);
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_no_default_include_ignored_with_force() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(
            tempdir.join("air.toml"),
            "[format]\ndefault-include = false\n",
        )?;

        let test_r = tempdir.join("test.R");
        std::fs::write(&test_r, b"")?;

        let mut settings = discover_settings(&[&test_r])?;
        let settings = settings.pop().context("Should find air.toml")?;

        let mut resolver = PathResolver::new();
        resolver.add(&settings.directory, settings.settings);
        let default_settings = Settings::default();

        let mut files = discover_files(
            &[&test_r],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Everything,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), test_r);
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_hidden_rprofile_is_discovered() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let rprofile = tempdir.join(".Rprofile");
        std::fs::write(&rprofile, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), rprofile.as_path());
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_hidden_entries_skipped_during_recursive_discovery() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(tempdir.join(".scratch.R"), b"")?;

        std::fs::create_dir(tempdir.join(".quarto"))?;
        std::fs::write(tempdir.join(".quarto").join("notes.qmd"), b"")?;

        std::fs::create_dir(tempdir.join(".github"))?;
        std::fs::write(tempdir.join(".github").join("script.R"), b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_hidden_entries_skipped_with_exclude_nothing_and_include_everything()
    -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::write(tempdir.join(".scratch.R"), b"")?;

        std::fs::create_dir(tempdir.join(".quarto"))?;
        std::fs::write(tempdir.join(".quarto").join("notes.qmd"), b"")?;

        std::fs::create_dir(tempdir.join(".github"))?;
        std::fs::write(tempdir.join(".github").join("script.R"), b"")?;

        std::fs::create_dir(tempdir.join(".git"))?;
        std::fs::write(tempdir.join(".git").join("config"), b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let files = discover_files(
            &[tempdir],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Nothing,
            Include::Everything,
        );

        assert_eq!(files.len(), 0);

        Ok(())
    }

    #[test]
    fn test_directly_supplied_hidden_directory_is_discovered() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // `builder.hidden(true)` allows directly supplied hidden directories to
        // be walked. We now use `builder.hidden(false)`, but we purposefully
        // retain this behavior.
        let github = tempdir.join(".github");
        std::fs::create_dir(&github)?;

        let script = github.join("script.R");
        std::fs::write(&script, b"")?;

        let resolver = PathResolver::new();
        let default_settings = Settings::default();
        let mut files = discover_files(
            &[&github],
            &resolver,
            &default_settings,
            Mode::Format,
            Exclude::Matched,
            Include::Matched,
        );

        assert_eq!(files.len(), 1);
        let file = files.pop().unwrap()?;
        assert_eq!(file.path(), script);
        assert_eq!(file.source_language(), SourceLanguage::R);

        Ok(())
    }

    #[test]
    fn test_gitignore() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // You have to create a `.git` directory for `ignore` to respect `.gitignore` by default
        std::fs::create_dir(tempdir.join(".git"))?;

        let gitignore_path = tempdir.join(".gitignore");
        let gitignore_contents = r#"
ignore/
"#;
        std::fs::write(&gitignore_path, gitignore_contents)?;

        std::fs::create_dir(tempdir.join("ignore"))?;
        std::fs::create_dir(tempdir.join("ignore").join("subdir"))?;

        std::fs::write(tempdir.join("ignore").join("test.R"), b"")?;
        std::fs::write(tempdir.join("ignore").join("subdir").join("test.R"), b"")?;

        {
            // `{tempdir}/`
            // When `ignore/` is "discovered" via recursive search, the `.gitignore` is respected
            let start = &[tempdir];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert!(files.is_empty());
        }

        {
            // `{tempdir}/ignore/`
            // When `ignore/` is directly provided, `.gitignore` is bypassed unlike our
            // `exclude` behavior that searches the parents of any user provided
            // directories. This is {ignore} specific behavior that we don't control, and
            // {ignore}'s author prefers this. It's probably not a very big deal, because
            // it's unlikely that a user (or pre-commit or RStudio) will call `air format
            // <folder-that-has-been-gitignored>` directly.
            let start = &[tempdir.join("ignore")];
            let resolver = PathResolver::new();
            let default_settings = Settings::default();
            let files = discover_files(
                start,
                &resolver,
                &default_settings,
                Mode::Format,
                Exclude::Matched,
                Include::Matched,
            );
            assert_eq!(files.len(), 2);
        }

        Ok(())
    }

    #[test]
    fn test_discover_user_settings_present() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        // `user_config_directory()` appends `air` to the config directory
        let directory = tempdir.join("air");
        std::fs::create_dir(&directory)?;
        std::fs::write(directory.join("air.toml"), "[format]\nindent-width = 3\n")?;

        unsafe { set_user_config_directory_env_var(tempdir) };

        let settings = discover_user_settings()?.context("Should find user air.toml")?;
        assert_eq!(
            settings.format.indent_width,
            settings::IndentWidth::try_from(3u8)?
        );

        Ok(())
    }

    #[test]
    fn test_discover_user_settings_prefers_visible_air_toml() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let directory = tempdir.join("air");
        std::fs::create_dir(&directory)?;
        std::fs::write(directory.join("air.toml"), "[format]\nindent-width = 3\n")?;
        std::fs::write(directory.join(".air.toml"), "[format]\nindent-width = 4\n")?;

        unsafe { set_user_config_directory_env_var(tempdir) };

        // `air.toml` wins over `.air.toml`
        let settings = discover_user_settings()?.context("Should find user air.toml")?;
        assert_eq!(
            settings.format.indent_width,
            settings::IndentWidth::try_from(3u8)?
        );

        Ok(())
    }

    #[test]
    fn test_discover_user_settings_unparseable() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let directory = tempdir.join("air");
        std::fs::create_dir(&directory)?;

        let air_toml = directory.join("air.toml");
        std::fs::write(&air_toml, "this is not valid toml")?;

        unsafe { set_user_config_directory_env_var(tempdir) };

        // Scrub the tempdir path so the snapshot is stable across machines
        let error = discover_user_settings().unwrap_err().to_string();
        let error = error.replace(air_toml.to_str().unwrap(), "[AIR_TOML]");
        insta::assert_snapshot!(error);

        Ok(())
    }

    #[test]
    fn test_discover_user_settings_rejects_rooted_exclude() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let directory = tempdir.join("air");
        std::fs::create_dir(&directory)?;

        // A rooted `exclude` pattern (interior `/`) has no meaning without a project
        // directory to root against, so it is an error in a user level config
        let air_toml = directory.join("air.toml");
        std::fs::write(&air_toml, "[format]\nexclude = [\"src/foo.R\"]\n")?;

        unsafe { set_user_config_directory_env_var(tempdir) };

        // Scrub the tempdir path so the snapshot is stable across machines
        let error = discover_user_settings().unwrap_err().to_string();
        let error = error.replace(air_toml.to_str().unwrap(), "[AIR_TOML]");
        insta::assert_snapshot!(error);

        Ok(())
    }

    #[test]
    fn test_discover_user_settings_rejects_rooted_include() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let directory = tempdir.join("air");
        std::fs::create_dir(&directory)?;

        let air_toml = directory.join("air.toml");
        std::fs::write(&air_toml, "[format]\ninclude = [\"R/**/*.[Rr]\"]\n")?;

        unsafe { set_user_config_directory_env_var(tempdir) };

        let error = discover_user_settings().unwrap_err().to_string();
        let error = error.replace(air_toml.to_str().unwrap(), "[AIR_TOML]");
        insta::assert_snapshot!(error);

        Ok(())
    }
}
