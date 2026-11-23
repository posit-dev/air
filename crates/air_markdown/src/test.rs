use air_r_formatter::context::RFormatOptions;
use settings::LineEnding;

use crate::FormatError;
use crate::FormattedSource;
use crate::Replacement;
use crate::assemble;
use crate::format_source;

fn format(source: &str, options: RFormatOptions) -> String {
    match format_source(source, options.clone()).unwrap() {
        FormattedSource::Changed(output) => {
            assert_eq!(
                format_source(&output, options).unwrap(),
                FormattedSource::Unchanged
            );
            output
        }
        FormattedSource::Unchanged => source.to_string(),
    }
}

#[test]
fn mixed_endings_in_options_skipped_blocks_and_strings() {
    let source = "prose\r\n\n```{r}\r\n#|  label: a\r\n#| echo: false\n\r\nx<-\"first\r\nsecond\"\r\n```\n\n```r\r\nx<-(\n```\r\n\n```python\nx=1\r\n```\nend\r";
    let expected = "prose\n\n```{r}\n#|  label: a\n#| echo: false\n\nx <- \"first\nsecond\"\n```\n\n```r\nx<-(\n```\n\n```python\nx=1\n```\nend\r";
    assert_eq!(format(source, RFormatOptions::default()), expected);
    assert_eq!(
        format(
            source,
            RFormatOptions::default().with_line_ending(LineEnding::Crlf)
        ),
        expected.replace('\n', "\r\n")
    );
}

#[test]
fn quoted_list_with_short_blank_prefix_and_crlf() {
    let source = "> - ```r\r\n>   x<-1\r\n>\r\n>   y<-2\r\n>   ```\r\n";
    let expected = "> - ```r\r\n>   x <- 1\r\n>   \r\n>   y <- 2\r\n>   ```\r\n";
    assert_eq!(
        format(
            source,
            RFormatOptions::default().with_line_ending(LineEnding::Crlf)
        ),
        expected
    );
    assert_eq!(
        format(source, RFormatOptions::default()),
        expected.replace("\r\n", "\n")
    );
}

#[test]
fn missing_final_newline_is_preserved() {
    assert_eq!(
        format("```r\nx<-1\n```\nend", RFormatOptions::default()),
        "```r\nx <- 1\n```\nend"
    );
    assert_eq!(
        format(
            "```r\r\nx<-1\r\n```\r\nend",
            RFormatOptions::default().with_line_ending(LineEnding::Crlf)
        ),
        "```r\r\nx <- 1\r\n```\r\nend"
    );
}

#[test]
fn replacement_ranges_are_checked() {
    for (start, end) in [(2, 1), (0, 100), (1, 2)] {
        let range = start..end;
        assert!(matches!(
            assemble(
                "🐈",
                vec![Replacement {
                    range,
                    text: String::new()
                }],
                LineEnding::Lf,
            ),
            Err(FormatError::Range)
        ));
    }
    assert!(matches!(
        assemble(
            "abc",
            vec![
                Replacement {
                    range: 0..2,
                    text: String::new()
                },
                Replacement {
                    range: 1..3,
                    text: String::new()
                }
            ],
            LineEnding::Lf,
        ),
        Err(FormatError::Range)
    ));
}
