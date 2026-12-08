use std::fs;
use std::path::Path;

use air_formatter_test::snapshot_builder::SnapshotBuilder;
use air_formatter_test::snapshot_builder::SnapshotOutput;
use air_markdown::FormatSourceBlockError;
use air_markdown::FormattedSource;
use air_markdown::format_source;
use air_r_formatter::context::RFormatOptions;
use biome_parser::diagnostic::ParseDiagnostic;

fn format(source: &str, options: RFormatOptions) -> (String, Vec<ParseDiagnostic>) {
    let (formatted, errors) = format_source(source, options.clone()).unwrap();

    let formatted = match formatted {
        FormattedSource::Changed(formatted) => formatted,
        FormattedSource::Unchanged => source.to_string(),
    };

    let diagnostics = errors
        .into_iter()
        .flat_map(|error| match error {
            FormatSourceBlockError::Parse(error) => error.into_formatted_parse_diagnostics(),
            FormatSourceBlockError::Format(error) => {
                panic!("Failed to format a code cell: {error}")
            }
            FormatSourceBlockError::Print(error) => panic!("Failed to print a code cell: {error}"),
        })
        .collect();

    if let (FormattedSource::Changed(formatted), _) = format_source(&formatted, options).unwrap() {
        panic!("Formatting is not idempotent. Second pass produced:\n{formatted}");
    }

    (formatted, diagnostics)
}

fn run(input_file: &str, _expected_file: &str, _directory: &str, _file_type: &str) {
    let input_file = Path::new(input_file);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specs");
    let relative = input_file
        .strip_prefix(root)
        .unwrap()
        .to_str()
        .unwrap()
        .replace('\\', "/");
    let source = fs::read_to_string(input_file).unwrap();
    let options = format_options_for_test(&source);
    let (output, diagnostics) = format(&source, options);
    SnapshotBuilder::new(input_file)
        .with_input(&source)
        .with_output(SnapshotOutput::new(&output))
        .with_errors(&diagnostics)
        .finish(&relative);
}

/// Reads options off a leading HTML comment at the top of the test file
fn format_options_for_test(code: &str) -> RFormatOptions {
    let contents = if let Some(contents) = code.trim_start().strip_prefix("<!-- options") {
        contents.split_once("-->").expect("Closed test options").0
    } else {
        ""
    };
    let settings = workspace::toml::parse_air_inline_toml(contents)
        .expect("Can parse inline TOML")
        .into_settings(None)
        .unwrap();
    settings.format.to_format_options(code)
}

tests_macros::gen_tests! {"tests/specs/**/*.md", crate::run, "md"}
