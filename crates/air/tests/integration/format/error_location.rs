use std::process::Command;
use std::process::Stdio;

use tempfile::TempDir;

use crate::helpers::CommandExt;
use crate::helpers::binary_path;

#[test]
fn test_qmd_parse_error_location_matches_written_file_with_format() -> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    // The function expands over multiple lines, so the `1 2` parse error must
    // be reported relative to the newly written file contents, not the original
    // source!
    let path = "test.qmd";
    let contents = r#"
# Title

```{r}
f<-function(){1}
```

```{r}
1 2
```
"#
    .trim_start();
    std::fs::write(directory.join(path), contents)?;

    // Mostly interested in the snapshot error's reported locations
    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .arg("format")
            .arg(path)
            .arg("--no-color")
            .run()
    );

    let expect = r#"
# Title

```{r}
f <- function() {
  1
}
```

```{r}
1 2
```
"#
    .trim_start();
    assert_eq!(expect, std::fs::read_to_string(directory.join(path))?);

    Ok(())
}

#[test]
fn test_qmd_parse_error_location_matches_written_file_with_format_with_line_ending_conversion()
-> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    let path = "test.qmd";
    let contents =
        "# Title\r\n\r\n```{r}\r\nf<-function(){1}\r\n```\r\n\r\n```{r}\r\nf(x)\r\n1 2\r\n```\r\n";
    std::fs::write(directory.join(path), contents)?;

    let air_path = "air.toml";
    let air_contents = r#"
[format]
line-ending = "lf"
"#;
    std::fs::write(directory.join(air_path), air_contents)?;

    let output = Command::new(binary_path())
        .current_dir(directory)
        .arg("format")
        .arg(path)
        .arg("--no-color")
        .run();

    assert!(!output.stderr.contains('\r'));
    insta::assert_snapshot!(output);

    let expect = "# Title\n\n```{r}\nf <- function() {\n  1\n}\n```\n\n```{r}\nf(x)\n1 2\n```\n";
    assert_eq!(expect, std::fs::read_to_string(directory.join(path))?);

    Ok(())
}

#[test]
fn test_qmd_parse_error_location_matches_original_file_with_check() -> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    // We don't write the formatted contents back to disk, so with `--check`
    // we report parse errors relative to the original source
    let path = "test.qmd";
    let contents = r#"
# Title

```{r}
f<-function(){1}
```

```{r}
1 2
```
"#
    .trim_start();
    std::fs::write(directory.join(path), contents)?;

    // Snapshot locations should be relative to original source
    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .arg("format")
            .arg(path)
            .arg("--check")
            .arg("--no-color")
            .run()
    );

    assert_eq!(contents, std::fs::read_to_string(directory.join(path))?);

    Ok(())
}

#[test]
fn test_stdin_qmd_parse_error_location_matches_stdout() -> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    // Like with `air format .` that writes to files, we assume the user's
    // intent is to pipe the stdout straight into another file, so we report
    // errors relative to stdout.
    let test_path = "test.qmd";
    let test_contents = r#"
# Title

```{r}
f<-function(){1}
```

```{r}
1 2
```
"#
    .trim_start();

    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("format")
            .arg("--stdin-file-path")
            .arg(test_path)
            .arg("--no-color")
            .run_with_stdin(test_contents.to_string())
    );

    Ok(())
}

#[test]
fn test_stdin_qmd_parse_error_location_matches_stdin_with_check() -> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    // Like with `air format . --check`, we report parse errors relative to
    // stdin since the formatted result isn't seen
    let test_path = "test.qmd";
    let test_contents = r#"
# Title

```{r}
f<-function(){1}
```

```{r}
1 2
```
"#
    .trim_start();

    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .arg("format")
            .arg("--stdin-file-path")
            .arg(test_path)
            .arg("--check")
            .arg("--no-color")
            .run_with_stdin(test_contents.to_string())
    );

    Ok(())
}

#[test]
fn test_qmd_parse_error_location_matches_written_file_with_format_with_quoted_block()
-> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    let path = "test.qmd";
    let contents = r#"
# Title

> ```{r}
> f<-function(){1}
> ```
>
> ```{r}
> x <- 1
> 1 2
> ```
"#
    .trim_start();
    std::fs::write(directory.join(path), contents)?;

    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .arg("format")
            .arg(path)
            .arg("--no-color")
            .run()
    );

    let expect = r#"
# Title

> ```{r}
> f <- function() {
>   1
> }
> ```
>
> ```{r}
> x <- 1
> 1 2
> ```
"#
    .trim_start();
    assert_eq!(expect, std::fs::read_to_string(directory.join(path))?);

    Ok(())
}

#[test]
fn test_qmd_parse_error_location_matches_original_file_with_check_with_quoted_block()
-> anyhow::Result<()> {
    let directory = TempDir::new()?;
    let directory = directory.path();

    let path = "test.qmd";
    let contents = r#"
# Title

> ```{r}
> f<-function(){1}
> ```
>
> ```{r}
> x <- 1
> 1 2
> ```
"#
    .trim_start();
    std::fs::write(directory.join(path), contents)?;

    insta::assert_snapshot!(
        Command::new(binary_path())
            .current_dir(directory)
            .arg("format")
            .arg(path)
            .arg("--check")
            .arg("--no-color")
            .run()
    );

    assert_eq!(contents, std::fs::read_to_string(directory.join(path))?);

    Ok(())
}
