use std::ffi::OsStr;
use std::fmt;
use std::fmt::Write;
use std::path::Path;

use biome_formatter::rowan::Printed;
use biome_parser::diagnostic::ParseDiagnostic;

#[derive(serde::Serialize)]
struct TestInfo {
    test_file: String,
}

pub struct SnapshotOutput<'a> {
    content: &'a str,
    index: Option<usize>,
}

impl<'a> SnapshotOutput<'a> {
    pub fn new(content: &'a str) -> Self {
        SnapshotOutput {
            content,
            index: None,
        }
    }

    pub fn with_index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }
}

pub struct SnapshotBuilder<'a> {
    input_file: &'a Path,
    snapshot: String,
}

impl<'a> SnapshotBuilder<'a> {
    pub fn new(input_file: &'a Path) -> Self {
        SnapshotBuilder {
            input_file,
            snapshot: String::new(),
        }
    }

    pub fn with_input(mut self, input: &str) -> Self {
        writeln!(self.snapshot).unwrap();
        writeln!(self.snapshot, "# Input").unwrap();
        writeln!(self.snapshot).unwrap();
        self.write_code(input);
        writeln!(self.snapshot).unwrap();
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_separator(mut self) -> Self {
        writeln!(self.snapshot, "=============================").unwrap();
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_multiple_outputs(mut self) -> Self {
        writeln!(self.snapshot, "# Outputs").unwrap();
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_output_and_options<T>(mut self, output: SnapshotOutput, options: T) -> Self
    where
        T: fmt::Display,
    {
        self.write_output_header(&output);

        writeln!(self.snapshot).unwrap();

        writeln!(self.snapshot, "-----").unwrap();
        write!(self.snapshot, "{options}").unwrap();
        writeln!(self.snapshot, "-----").unwrap();
        writeln!(self.snapshot).unwrap();

        self.write_code(output.content);
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_output(mut self, output: SnapshotOutput) -> Self {
        self.write_output_header(&output);

        writeln!(self.snapshot).unwrap();

        self.write_code(output.content);
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_unimplemented(mut self, formatted: &Printed) -> Self {
        if !formatted.verbatim_ranges().is_empty() {
            writeln!(self.snapshot).unwrap();
            writeln!(self.snapshot).unwrap();
            self.snapshot.push_str("## Unimplemented nodes/tokens");
            writeln!(self.snapshot).unwrap();
            writeln!(self.snapshot).unwrap();

            for (range, text) in formatted.verbatim() {
                writeln!(self.snapshot, "{text:?} => {range:?}").unwrap();
            }
        }

        self
    }

    pub fn with_errors(mut self, diagnostics: &[ParseDiagnostic]) -> Self {
        if diagnostics.is_empty() {
            return self;
        }
        writeln!(self.snapshot, "# Errors").unwrap();
        writeln!(self.snapshot, "```").unwrap();
        for diagnostic in diagnostics {
            writeln!(self.snapshot, "{message}", message = diagnostic.message).unwrap();
        }
        writeln!(self.snapshot, "```").unwrap();
        writeln!(self.snapshot).unwrap();

        self
    }

    pub fn with_lines_exceeding_max_width(mut self, output: &str, max_width: usize) -> Self {
        let mut lines_exceeding_max_width = output
            .lines()
            .enumerate()
            .filter(|(_, line)| line.len() > max_width)
            .peekable();

        if lines_exceeding_max_width.peek().is_some() {
            writeln!(
                self.snapshot,
                "# Lines exceeding max width of {max_width} characters"
            )
            .unwrap();
            writeln!(self.snapshot, "```").unwrap();

            for (index, line) in lines_exceeding_max_width {
                let line_number = index + 1;
                writeln!(self.snapshot, "{line_number:>5}: {line}").unwrap();
            }
            writeln!(self.snapshot, "```").unwrap();
            writeln!(self.snapshot).unwrap();
        }

        self
    }

    pub fn finish(self, relative_file_name: &str) {
        let file_name = self.input_file.file_name().and_then(OsStr::to_str).unwrap();

        let info = TestInfo {
            test_file: relative_file_name.to_owned(),
        };

        insta::with_settings!({
            prepend_module_to_snapshot => false,
            snapshot_path => self.input_file.parent().unwrap(),
            omit_expression => true,
            raw_info => &info.test_file.into()
        }, {
            insta::assert_snapshot!(file_name, self.snapshot);
        });
    }
}

impl SnapshotBuilder<'_> {
    fn write_code(&mut self, content: &str) {
        let longest_run = content
            .split(|ch| ch != '`')
            .map(str::len)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(3.max(longest_run + 1));
        let extension = self.input_file.extension().unwrap().to_str().unwrap();
        writeln!(self.snapshot, "{fence}{extension}").unwrap();
        self.snapshot.push_str(content);
        let missing_final_newline = !content.is_empty() && !content.ends_with('\n');
        if missing_final_newline {
            // Insert a newline for clarity's sake, we'll append the "No newline
            // at end of file" note at the end to make it clear that this input
            // was missing a final newline.
            writeln!(self.snapshot).unwrap();
        }
        writeln!(self.snapshot, "{fence}").unwrap();
        if missing_final_newline {
            writeln!(self.snapshot, "\\ No newline at end of file").unwrap();
        }
    }

    fn write_output_header(&mut self, output: &SnapshotOutput) {
        if let Some(index) = output.index {
            writeln!(self.snapshot, "## Output {index}").unwrap();
        } else {
            writeln!(self.snapshot, "# Output").unwrap();
        }
    }
}

#[cfg(test)]
mod test {
    use std::path::Path;

    use super::SnapshotBuilder;
    use super::SnapshotOutput;

    #[test]
    fn markdown_fences_and_missing_final_newlines() {
        let input = "````markdown\n```r\nx=1\n```\n````";
        let output = "```r\nx = 1\n```";
        let snapshot = SnapshotBuilder::new(Path::new("example.md"))
            .with_input(input)
            .with_output(SnapshotOutput::new(output))
            .with_output_and_options(SnapshotOutput::new(output), "options");
        assert_eq!(
            snapshot.snapshot,
            "\n# Input\n\n`````md\n````markdown\n```r\nx=1\n```\n````\n`````\n\\ No newline at end of file\n\n\n# Output\n\n````md\n```r\nx = 1\n```\n````\n\\ No newline at end of file\n\n# Output\n\n-----\noptions-----\n\n````md\n```r\nx = 1\n```\n````\n\\ No newline at end of file\n\n"
        );
    }

    #[test]
    fn ordinary_r_missing_final_newline() {
        let snapshot = SnapshotBuilder::new(Path::new("example.R"))
            .with_input("x=1")
            .with_output(SnapshotOutput::new("x = 1"));
        assert_eq!(
            snapshot.snapshot,
            "\n# Input\n\n```R\nx=1\n```\n\\ No newline at end of file\n\n\n# Output\n\n```R\nx = 1\n```\n\\ No newline at end of file\n\n"
        );
    }

    #[test]
    fn empty_code_has_no_final_newline_note() {
        let snapshot = SnapshotBuilder::new(Path::new("example.R"))
            .with_input("")
            .with_output(SnapshotOutput::new(""));
        assert_eq!(
            snapshot.snapshot,
            "\n# Input\n\n```R\n```\n\n\n# Output\n\n```R\n```\n\n"
        );
    }

    #[test]
    fn ordinary_r_keeps_triple_backticks() {
        let snapshot = SnapshotBuilder::new(Path::new("example.R"))
            .with_input("x=1\n")
            .with_output(SnapshotOutput::new("x = 1\n"));
        assert_eq!(
            snapshot.snapshot,
            "\n# Input\n\n```R\nx=1\n```\n\n\n# Output\n\n```R\nx = 1\n```\n\n"
        );
    }
}
