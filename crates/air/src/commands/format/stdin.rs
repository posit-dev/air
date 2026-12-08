use std::io;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

use biome_console::Console;
use biome_diagnostics::Error;
use workspace::discovery;
use workspace::resolve::PathResolver;
use workspace::settings::FormatSettings;
use workspace::settings::Settings;
use workspace::source_language::SourceLanguage;

use crate::ExitStatus;
use crate::commands::format::ConfigurationMode;
use crate::commands::format::FormatMode;
use crate::commands::format::resolve_settings;
use crate::commands::format::source;
use crate::commands::format::source::FormatSourceError;
use crate::commands::format::source::FormattedSource;
use crate::diagnostics::FormatDiagnostic;
use crate::diagnostics::ParseDiagnosticsText;
use crate::diagnostics::StdinReadDiagnostic;
use crate::diagnostics::StdoutWriteDiagnostic;
use crate::diagnostics::from_discover_settings_error;
use crate::diagnostics::from_format_source_block_errors;
use crate::diagnostics::from_parse_diagnostics;
use crate::diagnostics::print_format_diagnostics;

#[derive(Debug)]
enum FormattedStdin {
    /// Stdin was formatted.
    Changed(String),
    /// Stdin was unchanged.
    Unchanged(String),
}

pub(crate) fn format(
    path: PathBuf,
    mode: FormatMode,
    configuration: ConfigurationMode,
    exclude: discovery::Exclude,
    include: discovery::Include,
    console: &mut dyn Console,
) -> ExitStatus {
    // Normalize up front, relative to current working directory
    let path = fs::normalize_path(path);

    let (resolver, default_settings) = match resolve_settings(&[&path], configuration) {
        Ok((resolver, default_settings)) => (resolver, default_settings),
        Err(error) => {
            print_format_diagnostics(console, vec![from_discover_settings_error(error)]);
            return ExitStatus::Error;
        }
    };

    match mode {
        FormatMode::Write => {
            match format_stdin_write(&path, &resolver, &default_settings, exclude, include) {
                Ok(()) => ExitStatus::Success,
                Err(diagnostics) => {
                    print_format_diagnostics(console, diagnostics);
                    ExitStatus::Error
                }
            }
        }
        FormatMode::Check => {
            match format_stdin_check(&path, &resolver, &default_settings, exclude, include) {
                Ok(changed) => {
                    if changed {
                        // Don't use `print_format_check_diagnostic()`, it
                        // doesn't add any information in stdin mode
                        ExitStatus::Failure
                    } else {
                        ExitStatus::Success
                    }
                }
                Err(diagnostics) => {
                    print_format_diagnostics(console, diagnostics);
                    ExitStatus::Error
                }
            }
        }
    }
}

fn format_stdin_write<P: AsRef<Path>>(
    path: P,
    resolver: &PathResolver<Settings>,
    default_settings: &Settings,
    exclude: discovery::Exclude,
    include: discovery::Include,
) -> Result<(), Vec<Error>> {
    let settings = resolver
        .resolve(&path)
        .map_or(default_settings, |item| item.value());

    let Some(source_language) = discover_stdin(&path, settings, exclude, include) else {
        return write_stdout(asis_stdin()?);
    };

    match source_language {
        SourceLanguage::R => {
            // Document level format errors prevent writing anything to stdout.
            let formatted = format_r_stdin(&path, &settings.format)?;
            write_stdout(formatted)
        }
        SourceLanguage::Markdown => {
            // Document level format errors prevent writing anything to stdout.
            // Cell level format errors still result in stdout, which contains
            // the formatted valid R code cells, and then we emit cell level
            // errors on stderr. This is consistent with path formatting.
            let (formatted, errors) =
                format_markdown_stdin(&path, FormatMode::Write, &settings.format)?;
            write_stdout(formatted)?;
            if errors.is_empty() {
                Ok(())
            } else {
                Err(errors)
            }
        }
    }
}

fn format_stdin_check<P: AsRef<Path>>(
    path: P,
    resolver: &PathResolver<Settings>,
    default_settings: &Settings,
    exclude: discovery::Exclude,
    include: discovery::Include,
) -> Result<bool, Vec<Error>> {
    let settings = resolver
        .resolve(&path)
        .map_or(default_settings, |item| item.value());

    let Some(source_language) = discover_stdin(&path, settings, exclude, include) else {
        // Don't even attempt to read from stdin, we know nothing will change
        return Ok(false);
    };

    let formatted = match source_language {
        SourceLanguage::R => {
            // Document level format errors result in `ExitStatus::Error`.
            format_r_stdin(&path, &settings.format)?
        }
        SourceLanguage::Markdown => {
            // Document level format errors result in `ExitStatus::Error`.
            // Cell level format errors result in `ExitStatus::Error`.
            let (formatted, errors) =
                format_markdown_stdin(&path, FormatMode::Check, &settings.format)?;
            if !errors.is_empty() {
                return Err(errors);
            }
            formatted
        }
    };

    match formatted {
        FormattedStdin::Changed(_) => Ok(true),
        FormattedStdin::Unchanged(_) => Ok(false),
    }
}

fn format_r_stdin<P: AsRef<Path>>(
    path: P,
    settings: &FormatSettings,
) -> Result<FormattedStdin, Vec<Error>> {
    tracing::trace!("Formatting stdin");

    let path = path.as_ref();

    let source = read_stdin().map_err(|error| vec![StdinReadDiagnostic::new(error).into()])?;

    let options = settings.to_format_options(&source);

    match source::format_r_source(&source, options) {
        Ok(FormattedSource::Changed(formatted)) => Ok(FormattedStdin::Changed(formatted)),
        Ok(FormattedSource::Unchanged) => Ok(FormattedStdin::Unchanged(source)),
        Err(FormatSourceError::Parse(diagnostics)) => {
            Err(from_parse_diagnostics(path, &source, diagnostics))
        }
        Err(FormatSourceError::Format(error)) => {
            Err(vec![FormatDiagnostic::new(path, error).into()])
        }
        Err(FormatSourceError::Print(error)) => {
            Err(vec![FormatDiagnostic::new(path, error).into()])
        }
    }
}

fn format_markdown_stdin<P: AsRef<Path>>(
    path: P,
    mode: FormatMode,
    settings: &FormatSettings,
) -> Result<(FormattedStdin, Vec<Error>), Vec<Error>> {
    tracing::trace!("Formatting stdin");

    let path = path.as_ref();

    let source = read_stdin().map_err(|error| vec![StdinReadDiagnostic::new(error).into()])?;

    let options = settings.to_format_options(&source);

    match source::format_markdown_source(&source, options) {
        Ok((formatted, errors)) => {
            let text = match mode {
                FormatMode::Write => match &formatted {
                    FormattedSource::Changed(formatted) => {
                        ParseDiagnosticsText::Formatted(formatted)
                    }
                    FormattedSource::Unchanged => ParseDiagnosticsText::Source(&source),
                },
                FormatMode::Check => ParseDiagnosticsText::Source(&source),
            };
            // If any individual blocks failed, convert their errors
            let errors = from_format_source_block_errors(path, text, errors);
            let formatted = match formatted {
                FormattedSource::Changed(formatted) => FormattedStdin::Changed(formatted),
                FormattedSource::Unchanged => FormattedStdin::Unchanged(source),
            };
            Ok((formatted, errors))
        }
        Err(air_markdown::FormatSourceError::Parse(diagnostics)) => {
            // The whole markdown document failed to parse
            Err(from_parse_diagnostics(path, &source, diagnostics))
        }
    }
}

fn asis_stdin() -> Result<FormattedStdin, Vec<Error>> {
    tracing::trace!("Passing stdin through unformatted");

    let old = read_stdin().map_err(|error| vec![StdinReadDiagnostic::new(error).into()])?;

    Ok(FormattedStdin::Unchanged(old))
}

/// Read from stdin
///
/// Blocks until EOF is received!
fn read_stdin() -> io::Result<String> {
    let mut out = String::new();
    io::stdin().lock().read_to_string(&mut out)?;
    Ok(out)
}

fn write_stdout(formatted: FormattedStdin) -> Result<(), Vec<Error>> {
    let formatted = match formatted {
        FormattedStdin::Changed(formatted) => formatted,
        FormattedStdin::Unchanged(formatted) => formatted,
    };

    // Never through the `console`, which would "sanitize" the formatted code
    std::io::stdout()
        .lock()
        .write_all(formatted.as_bytes())
        .map_err(|error| vec![StdoutWriteDiagnostic::new(error).into()])
}

/// "Discover" the stdin path's source language
///
/// The stdin equivalent of [workspace::discovery::discover_files()], and should
/// be aligned with its behavior. In other words, these should follow the same
/// rules:
///
/// ```bash
/// air format path/to/this.R
/// air format --stdin-file-path path/to/this.R
/// ```
fn discover_stdin<P: AsRef<Path>>(
    path: P,
    settings: &Settings,
    exclude: discovery::Exclude,
    include: discovery::Include,
) -> Option<SourceLanguage> {
    const IS_DIRECTORY: bool = false;

    let path = path.as_ref();

    match exclude {
        discovery::Exclude::Matched => {
            // `exclude` or `default_exclude` may exclude it. Like
            // `discover_files()`, matches against the path and its parents,
            // because using stdin to format `renv/activate.R` should refuse to format due
            // to our `default_exclude` of `**/renv/`.
            if let Some(glob) = workspace::discovery::any_exclude_matched_path_or_any_parents(
                path,
                IS_DIRECTORY,
                settings.format.exclude.as_ref(),
                settings.format.default_exclude.as_ref(),
            ) {
                tracing::trace!(
                    "Excluded due to '{glob}': {path}",
                    glob = glob.original(),
                    path = path.display()
                );
                return None;
            }
        }
        discovery::Exclude::Nothing => {
            // Exclusion patterns are not considered
        }
    }

    match include {
        discovery::Include::Matched => {
            // `include` or `default_include` must include it.
            // No need for `IS_DIRECTORY` since includes are only applicable for files.
            let Some(glob) = workspace::discovery::any_include_matched_path(
                path,
                settings.format.include.as_ref(),
                settings.format.default_include.as_ref(),
            ) else {
                tracing::trace!(
                    "Excluded due to not matching an include: {path}",
                    path = path.display()
                );
                return None;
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
                return None;
            };

            tracing::trace!(
                "Included due to '{glob}': {path}",
                glob = glob.original(),
                path = path.display()
            );
            Some(source_language)
        }
        discovery::Include::Everything => {
            let source_language = match SourceLanguage::from_path(path) {
                Some(source_language) => source_language,
                None => {
                    // With `--force`, treat unrecognized `path`s as R, i.e.
                    // so you can do `air format --stdin-file-path test.txt --force`.
                    SourceLanguage::R
                }
            };
            tracing::trace!(
                "Included due to including everything: {path}",
                path = path.display()
            );
            Some(source_language)
        }
    }
}

#[cfg(test)]
mod test {
    use tempfile::TempDir;
    use workspace::discovery;
    use workspace::settings::Settings;
    use workspace::source_language::SourceLanguage;

    use crate::commands::format::stdin::discover_stdin;

    #[test]
    fn test_default_includes_respected_for_directly_supplied_paths() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let test_big_r = tempdir.join("test1.R");
        let test_little_r = tempdir.join("test2.r");
        let test_qmd = tempdir.join("test3.qmd");
        let test_txt = tempdir.join("test4.txt");

        let settings = Settings::default();
        let exclude = discovery::Exclude::Matched;
        let include = discovery::Include::Matched;

        {
            // `{tempdir}/test1.R`
            // Part of default includes, so accepted
            assert_eq!(
                discover_stdin(test_big_r, &settings, exclude, include),
                Some(SourceLanguage::R)
            );
        }

        {
            // `{tempdir}/test2.r`
            // Part of default includes, so accepted
            assert_eq!(
                discover_stdin(test_little_r, &settings, exclude, include),
                Some(SourceLanguage::R)
            );
        }

        {
            // `{tempdir}/test3.qmd`
            // Part of default includes, so accepted
            assert_eq!(
                discover_stdin(test_qmd, &settings, exclude, include),
                Some(SourceLanguage::Markdown)
            );
        }

        {
            // `{tempdir}/test4.txt`
            // Not part of default includes, so rejected even though the user supplied it
            // directly.
            assert_eq!(discover_stdin(test_txt, &settings, exclude, include), None);
        }

        Ok(())
    }

    #[test]
    fn test_default_excludes_respected_for_directly_supplied_paths() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("renv"))?;

        // Exclude all of these
        std::fs::write(tempdir.join("R").join("cpp11.R"), b"")?;
        std::fs::write(tempdir.join("renv").join("activate.R"), b"")?;

        let settings = Settings::default();
        let exclude = discovery::Exclude::Matched;
        let include = discovery::Include::Matched;

        {
            // `{tempdir}/R/cpp11.R`
            // Directly supplied file matching default excludes is excluded
            let start = tempdir.join("R").join("cpp11.R");
            assert_eq!(
                discover_stdin(start.as_path(), &settings, exclude, include),
                None
            );
        }

        {
            // `{tempdir}/renv/activate.R`
            // Directly supplied file with parent matching default excludes is excluded
            let start = tempdir.join("renv").join("activate.R");
            assert_eq!(
                discover_stdin(start.as_path(), &settings, exclude, include),
                None
            );
        }

        Ok(())
    }

    #[test]
    fn test_exclude_nothing_allows_default_excluded_files() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        std::fs::create_dir(tempdir.join("R"))?;
        std::fs::create_dir(tempdir.join("renv"))?;

        let settings = Settings::default();
        let exclude = discovery::Exclude::Nothing;
        let include = discovery::Include::Matched;

        {
            // `cpp11.R` is a default exclude, but `Exclude::Nothing` bypasses it
            let start = tempdir.join("R").join("cpp11.R");
            assert_eq!(
                discover_stdin(start.as_path(), &settings, exclude, include),
                Some(SourceLanguage::R)
            );
        }

        {
            // `renv/activate.R` has a parent matching default excludes, but
            // `Exclude::Nothing` bypasses it
            let start = tempdir.join("renv").join("activate.R");
            assert_eq!(
                discover_stdin(start.as_path(), &settings, exclude, include),
                Some(SourceLanguage::R)
            );
        }

        Ok(())
    }

    #[test]
    fn test_include_everything_allows_non_r_files() -> anyhow::Result<()> {
        let tempdir = TempDir::new()?;
        let tempdir = tempdir.path();

        let test_txt = tempdir.join("test.txt");

        let settings = Settings::default();
        let exclude = discovery::Exclude::Matched;
        let include = discovery::Include::Everything;

        // `.txt` is not part of default includes, but `Include::Everything` bypasses that.
        // Since it is an unrecognized extension it is treated as R.
        assert_eq!(
            discover_stdin(test_txt, &settings, exclude, include),
            Some(SourceLanguage::R)
        );

        Ok(())
    }
}
