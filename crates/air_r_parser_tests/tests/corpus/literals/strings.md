## Strings

```r
"foo"
"foo
bar"
"#"
","
"}"
'foo'
'foo
bar'
'#'
','
'}'
```

## Strings without content

```r
""
''
```

## Strings with escape sequences

```r
"\\"
"\ "
"\n"
"\t"
"\r"

"\1"
"\7"
"\12"
"\123"
"\1234"

"\x1"
"\x01"
"\x012"

"\u1"
"\u01"
"\u001"
"\u0001"
"\u00011"

"\u{1}"
"\u{01}"
"\u{001}"
"\u{0001}"

"\U{1}"
"\U{01}"
"\U{001}"
"\U{0001}"
"\U{00001}"
"\U{000001}"
"\U{0000001}"
"\U{00000001}"

"\U1"
"\U01"
"\U001"
"\U0001"
"\U00001"
"\U000001"
"\U0000001"
"\U00000001"
"\U000000011"

"\uD834\uDD1E"

"foo\"bar"
"foo\ "
"foo\
"
"\""
'\''
```

## Unrecognized escape [error]

```r
"\q"
```

```r
'\8'
```

## Nul escape [error]

```r
"\0"
```

```r
"\00"
```

```r
"\000"
```

```r
"\x0"
```

```r
"\x00"
```

```r
"\u0"
```

```r
"\u0000"
```

```r
"\u{0000}"
```

```r
"\U00000000"
```

## Octal escape out of range [error]

```r
"\400"
```

## Escape without hexadecimal digits [error]

```r
"\x"
```

```r
"\u"
```

```r
"\u{}"
```

## Unicode escape without a closing brace [error]

```r
"\u{41"
```

## Unicode escape out of range [error]

```r
"\U110000"
```

## Unpaired surrogate [error]

R only warns about these. We deliberately error because it is almost certainly a
user mistake and R should probably really error. It also makes our life easier on
the decoding side of things to disallow these up front.

```r
"\uD834"
```

```r
"\uDD1E\uD834"
```

## Mixed byte and Unicode escapes [error]

```r
"\u0041\x41"
```

## Only the first invalid escape is reported [error]

```r
"\q \w"
```

## Code after an invalid escape still parses [error]

```r
x <- "\q\"a"
y <- 1
```

## Trailing backslash at the end of the file [error]

```r
"abc\
```

## Raw strings

```r
r"(raw string)"
R"{another raw string}"
R"--[yet another ]- raw string]--"

r"(")"
r"("")"
r"(')"
r"('')"

r"-(-)-"
r"-()-)-"
r"--()-")--"

r"( () )"
r"(())"
r"( ())"
r"(() )"
r"-())-"
r"-(())-)-"

r"(raw
string
)"

# Empty raw strings
r"()"
r'()'
R"{}"
r"--[]--"

# Leading whitespace and newlines after open
r"(  hello)"
r"(\nhello)"
r"(
hello
)"
f(r"(\nhello\n)")
f(r"(
hello
)")

# Single quoted raw strings
r'(a)'
r'(')'
r'(")'

r()
```

## Raw strings with `|`

R accepts `|` as a raw string delimiter, though `?Quotes` doesn't say so.

```r
r"|raw string|"
R'|raw string|'
r"--|a|--"

r"||"
r"|||"
r"|a|b|"
r"-|a|-|-"

r"|(|"
r"(|)"
```

## Unclosed double quote [error]

```r
"\"
```

## Unclosed single quote [error]

```r
'\'
```

## Unclosed raw string [error]

```r
r"(
"
```

```r
r"|"
```

## String values

```r
"hi there!"
'hi there!'
"'"
"multiline
string"
r"("some raw string
business")"
```
