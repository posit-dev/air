use std::fs;
use std::path::Path;

use air_formatter_test::snapshot_builder::SnapshotBuilder;
use air_formatter_test::snapshot_builder::SnapshotOutput;
use air_markdown::FormattedSource;
use air_markdown::format_source;
use air_r_formatter::context::RFormatOptions;
use settings::AssignmentStyle;
use settings::LineEnding;

fn format(source: &str, ending: LineEnding) -> String {
    let options = RFormatOptions::default()
        .with_assignment_style(AssignmentStyle::Preserve)
        .with_line_ending(ending);
    let output = match format_source(source, options.clone()).unwrap() {
        FormattedSource::Changed(output) => output,
        FormattedSource::Unchanged => source.to_string(),
    };
    assert_eq!(
        format_source(&output, options).unwrap(),
        FormattedSource::Unchanged
    );
    output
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
    let source = line_ending::normalize(source);
    let output = format(&source, LineEnding::Lf);
    for input in [
        source.clone(),
        source.replace('\n', "\r\n"),
        source.replacen('\n', "\r\n", 1),
        source.replace('\n', "\r\n").replacen("\r\n", "\n", 1),
    ] {
        for ending in [LineEnding::Lf, LineEnding::Crlf] {
            let expected = if ending == LineEnding::Crlf {
                output.replace('\n', "\r\n")
            } else {
                output.clone()
            };
            assert_eq!(format(&input, ending), expected);
        }
    }
    SnapshotBuilder::new(input_file)
        .with_input(&source)
        .with_output(SnapshotOutput::new(&output))
        .finish(&relative);
}

tests_macros::gen_tests! {"tests/specs/**/*.md", crate::run, "md"}
