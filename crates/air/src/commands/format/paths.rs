use std::io;
use std::path::Path;
use std::path::PathBuf;

use biome_console::Console;
use biome_diagnostics::Error;
use workspace::discovery;
use workspace::discovery::discover_files;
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
use crate::diagnostics::ReadDiagnostic;
use crate::diagnostics::WalkDiagnostic;
use crate::diagnostics::WriteDiagnostic;
use crate::diagnostics::from_discover_settings_error;
use crate::diagnostics::from_format_source_block_errors;
use crate::diagnostics::from_parse_diagnostics;
use crate::diagnostics::print_format_check_diagnostic;
use crate::diagnostics::print_format_diagnostics;

pub(crate) fn format(
    paths: Vec<PathBuf>,
    mode: FormatMode,
    configuration: ConfigurationMode,
    exclude: discovery::Exclude,
    include: discovery::Include,
    console: &mut dyn Console,
) -> ExitStatus {
    let (resolver, default_settings) = match resolve_settings(&paths, configuration) {
        Ok((resolver, default_settings)) => (resolver, default_settings),
        Err(error) => {
            print_format_diagnostics(console, vec![from_discover_settings_error(error)]);
            return ExitStatus::Error;
        }
    };

    match mode {
        FormatMode::Write => {
            let diagnostics =
                format_paths_write(&paths, &resolver, &default_settings, exclude, include);

            let status = if !diagnostics.is_empty() {
                ExitStatus::Error
            } else {
                ExitStatus::Success
            };

            print_format_diagnostics(console, diagnostics);

            status
        }
        FormatMode::Check => {
            let (paths, diagnostics) =
                format_paths_check(&paths, &resolver, &default_settings, exclude, include);

            let status = if !diagnostics.is_empty() {
                ExitStatus::Error
            } else if !paths.is_empty() {
                ExitStatus::Failure
            } else {
                ExitStatus::Success
            };

            print_format_diagnostics(console, diagnostics);
            print_format_check_diagnostic(console, &paths);

            status
        }
    }
}

fn format_paths_write<P: AsRef<Path>>(
    paths: &[P],
    resolver: &PathResolver<Settings>,
    default_settings: &Settings,
    exclude: discovery::Exclude,
    include: discovery::Include,
) -> Vec<Error> {
    let files = discover_files(
        paths,
        resolver,
        default_settings,
        discovery::Mode::Format,
        exclude,
        include,
    );

    let mut diagnostics = Vec::new();

    for file in files {
        let file = match file {
            Ok(file) => file,
            Err(error) => {
                diagnostics.push(WalkDiagnostic::new(error).into());
                continue;
            }
        };

        let path = file.path();
        let source_language = file.source_language();

        let settings = resolver
            .resolve(path)
            .map_or(default_settings, |item| item.value());

        let formatted = match source_language {
            SourceLanguage::R => match format_r_path(path, &settings.format) {
                Ok(formatted) => formatted,
                Err(errors) => {
                    diagnostics.extend(errors);
                    continue;
                }
            },
            SourceLanguage::Markdown => {
                match format_markdown_path(path, FormatMode::Write, &settings.format) {
                    Ok((formatted, errors)) => {
                        diagnostics.extend(errors);
                        formatted
                    }
                    Err(errors) => {
                        diagnostics.extend(errors);
                        continue;
                    }
                }
            }
        };

        if let Err(error) = write_path(path, formatted) {
            diagnostics.push(WriteDiagnostic::new(path, error).into());
        }
    }

    diagnostics
}

fn format_paths_check<P: AsRef<Path>>(
    paths: &[P],
    resolver: &PathResolver<Settings>,
    default_settings: &Settings,
    exclude: discovery::Exclude,
    include: discovery::Include,
) -> (Vec<PathBuf>, Vec<Error>) {
    let files = discover_files(
        paths,
        resolver,
        default_settings,
        discovery::Mode::Format,
        exclude,
        include,
    );

    let mut changed = Vec::new();
    let mut diagnostics = Vec::new();

    for file in files {
        let file = match file {
            Ok(file) => file,
            Err(error) => {
                diagnostics.push(WalkDiagnostic::new(error).into());
                continue;
            }
        };

        let path = file.path();
        let source_language = file.source_language();

        let settings = resolver
            .resolve(path)
            .map_or(default_settings, |item| item.value());

        let formatted = match source_language {
            SourceLanguage::R => match format_r_path(path, &settings.format) {
                Ok(formatted) => formatted,
                Err(errors) => {
                    diagnostics.extend(errors);
                    continue;
                }
            },
            SourceLanguage::Markdown => {
                match format_markdown_path(path, FormatMode::Check, &settings.format) {
                    Ok((formatted, errors)) => {
                        diagnostics.extend(errors);
                        formatted
                    }
                    Err(errors) => {
                        diagnostics.extend(errors);
                        continue;
                    }
                }
            }
        };

        if let Some(path) = check_path(path, formatted) {
            changed.push(path);
        }
    }

    (changed, diagnostics)
}

fn format_r_path<P: AsRef<Path>>(
    path: P,
    settings: &FormatSettings,
) -> std::result::Result<FormattedSource, Vec<Error>> {
    let path = path.as_ref();
    tracing::trace!("Formatting {path}", path = path.display());

    let source = std::fs::read_to_string(path)
        .map_err(|error| vec![ReadDiagnostic::new(path, error).into()])?;

    let options = settings.to_format_options(&source);

    match source::format_r_source(&source, options) {
        Ok(formatted) => Ok(formatted),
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

fn format_markdown_path<P: AsRef<Path>>(
    path: P,
    mode: FormatMode,
    settings: &FormatSettings,
) -> std::result::Result<(FormattedSource, Vec<Error>), Vec<Error>> {
    let path = path.as_ref();
    tracing::trace!("Formatting {path}", path = path.display());

    let source = std::fs::read_to_string(path)
        .map_err(|error| vec![ReadDiagnostic::new(path, error).into()])?;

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
            Ok((formatted, errors))
        }
        Err(air_markdown::FormatSourceError::Parse(diagnostics)) => {
            // The whole markdown document failed to parse
            Err(from_parse_diagnostics(path, &source, diagnostics))
        }
    }
}

/// Returns `Ok(())` if the format results were successfully written back, otherwise
/// returns an error
fn write_path<P: AsRef<Path>>(path: P, formatted: FormattedSource) -> io::Result<()> {
    match formatted {
        FormattedSource::Changed(changed) => std::fs::write(path, &changed),
        FormattedSource::Unchanged => Ok(()),
    }
}

/// Returns `Some(path)` if a change occurred, otherwise returns `None`
fn check_path<P: AsRef<Path>>(path: P, formatted: FormattedSource) -> Option<PathBuf> {
    match formatted {
        FormattedSource::Changed(_) => Some(path.as_ref().to_path_buf()),
        FormattedSource::Unchanged => None,
    }
}
