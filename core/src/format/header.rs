//! A document that opens with a `---`-delimited header of `Key: value` lines, kept
//! verbatim: the Plan (`plan-header.md` §4) and the test plan (`test-plan.md` §4).
//!
//! What both formats share, and nothing either one decides: splitting the text into
//! lines with their own endings, finding the two delimiters, reading one header line
//! without losing a byte of it, finding duplicated keys, the value formats both use,
//! and replacing a file atomically. Which keys a header has, which are required and
//! what their values may be is each format's own (`format::plan::header`,
//! `format::test_plan`).
//!
//! Line-oriented on purpose, not YAML. Unknown keys and comments must survive a write
//! in their original positions (`plan-header.md` D-2), which a serde round trip cannot
//! do. Every line is kept verbatim; a known key's value is the only part a command ever
//! changes, and only that part is rewritten.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostics;

/// Exactly this, and nothing else, opens and closes a header.
pub const DELIMITER: &str = "---";

/// How a format names itself in the messages these shared rules give.
#[derive(Debug, Clone, Copy)]
pub struct Dialect {
    /// The document, in a sentence: `a Plan`.
    pub document: &'static str,
    /// Its header, in a sentence: `the Plan header`.
    pub header: &'static str,
    /// Where its header lines are specified: `plan-header.md §4.2`.
    pub rule: &'static str,
}

// --- lines, kept with their own endings --------------------------------------

/// One line and the exact terminator that ended it: `\n`, `\r\n`, `\r`, or
/// nothing on a last line without one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub eol: String,
}

impl Line {
    pub fn write_to(&self, out: &mut String) {
        out.push_str(&self.text);
        out.push_str(&self.eol);
    }
}

/// Split into `(text, terminator)` pairs. All three terminators are accepted, and
/// each line keeps its own: a file with mixed endings writes back with the same mix.
/// Concatenating the pairs gives back the input.
pub fn split_lines(text: &str) -> Vec<(&str, &str)> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\n' => {
                lines.push((&text[start..index], &text[index..index + 1]));
                index += 1;
                start = index;
            }
            b'\r' => {
                let end = if bytes.get(index + 1) == Some(&b'\n') {
                    index + 2
                } else {
                    index + 1
                };
                lines.push((&text[start..index], &text[index..end]));
                index = end;
                start = index;
            }
            _ => index += 1,
        }
    }
    if start < bytes.len() {
        lines.push((&text[start..], ""));
    }
    lines
}

// --- the document: header and rest --------------------------------------------

/// A text split at its delimiters (`plan-header.md` §4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// Whether the text started with a BOM, which is not part of any line.
    pub bom: bool,
    pub opening: Line,
    /// The lines between the delimiters, the first of them on line 2.
    pub header: Vec<Line>,
    pub closing: Line,
    /// Everything after the closing delimiter's line, verbatim.
    pub rest: String,
    /// The 1-based line number of the first line of `rest`.
    pub rest_first_line: usize,
}

/// Split `text` at its delimiters: the first line, after a BOM, is exactly `---`, and
/// the header ends at the next line that is exactly `---`; any later `---` is content.
/// `None`, with the problem in `found`, when either delimiter is missing.
pub fn split(text: &str, dialect: Dialect, found: &mut Diagnostics) -> Option<Split> {
    let (bom, text) = match text.strip_prefix('\u{FEFF}') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let lines = split_lines(text);

    match lines.first() {
        Some((first, _)) if *first == DELIMITER => {}
        Some((first, _)) => {
            let hint = if first.trim().is_empty() {
                "remove the blank lines above it".to_owned()
            } else if first.trim() == DELIMITER {
                "remove the spaces around it".to_owned()
            } else {
                format!(
                    "{} starts with its header, between two `---` lines",
                    dialect.document
                )
            };
            found.at(1, format!("the first line must be exactly `---`; {hint}"));
            return None;
        }
        None => {
            found.general(format!(
                "the file is empty; {} starts with a `---` line",
                dialect.document
            ));
            return None;
        }
    }

    let Some(closing_index) = lines
        .iter()
        .skip(1)
        .position(|(text, _)| *text == DELIMITER)
        .map(|position| position + 1)
    else {
        found.at(
            1,
            "the header opened here is never closed; add a line that is exactly `---` \
             after the last header key",
        );
        return None;
    };

    let to_line = |(text, eol): &(&str, &str)| Line {
        text: (*text).to_owned(),
        eol: (*eol).to_owned(),
    };
    // Everything after the closing line, as one verbatim string. Its byte offset is
    // the sum of the lines before it.
    let consumed: usize = lines[..=closing_index]
        .iter()
        .map(|(text, eol)| text.len() + eol.len())
        .sum();
    Some(Split {
        bom,
        opening: to_line(&lines[0]),
        header: lines[1..closing_index].iter().map(to_line).collect(),
        closing: to_line(&lines[closing_index]),
        rest: text[consumed..].to_owned(),
        rest_first_line: closing_index + 2,
    })
}

/// The first non-blank line of `rest`: its byte offset, its 0-based index among the
/// lines of `rest`, and its text. Where a body starts (`plan-header.md` §4.3, D-1).
pub fn first_non_blank(rest: &str) -> Option<(usize, usize, &str)> {
    let mut offset = 0;
    for (index, (line, eol)) in split_lines(rest).into_iter().enumerate() {
        if !line.trim().is_empty() {
            return Some((offset, index, line));
        }
        offset += line.len() + eol.len();
    }
    None
}

// --- one header line, kept verbatim ------------------------------------------

/// A header line. `Field` keeps the exact spelling of everything around the
/// value, so writing it back reproduces the original bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderLine {
    /// `<key>:<sep><value><trailing><eol>` — `trailing` holds trailing
    /// whitespace and an inline comment, if any.
    Field {
        key: String,
        sep: String,
        value: String,
        trailing: String,
        eol: String,
    },
    /// A blank line, a comment, or a line reported as invalid. Never touched.
    Verbatim(Line),
}

impl HeaderLine {
    pub fn write_to(&self, out: &mut String) {
        match self {
            Self::Field {
                key,
                sep,
                value,
                trailing,
                eol,
            } => {
                out.push_str(key);
                out.push(':');
                out.push_str(sep);
                out.push_str(value);
                out.push_str(trailing);
                out.push_str(eol);
            }
            Self::Verbatim(line) => line.write_to(out),
        }
    }

    /// A new `key: value` line right after this one, with its line ending.
    pub fn field_after(&self, key: &str, value: &str) -> Self {
        let Self::Field { eol, .. } = self else {
            unreachable!("only fields are followed by a new field");
        };
        Self::Field {
            key: key.to_owned(),
            sep: " ".to_owned(),
            value: value.to_owned(),
            trailing: String::new(),
            eol: eol.clone(),
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Field { key, .. } => Some(key),
            Self::Verbatim(_) => None,
        }
    }

    /// Replace the value, keeping the key, the inline comment and the line
    /// ending as they were.
    pub fn set_value(&mut self, new_value: &str) {
        let Self::Field {
            sep,
            value,
            trailing,
            ..
        } = self
        else {
            unreachable!("only fields have values");
        };
        if new_value.is_empty() {
            // Back to the creation form, `Approved-by:`, unless a comment
            // keeps the separator meaningful.
            if trailing.is_empty() {
                sep.clear();
            }
        } else {
            if sep.is_empty() {
                sep.push(' ');
            }
            // A comment written straight after the old empty value
            // (`Key: # note`) must stay a comment after the new one.
            if trailing.starts_with('#') {
                trailing.insert(0, ' ');
            }
        }
        *value = new_value.to_owned();
    }
}

/// Parse one header line. Problems go into `found`; the line is kept either
/// way, so a file with problems still round-trips.
pub fn parse_line(
    line: &Line,
    number: usize,
    dialect: Dialect,
    found: &mut Diagnostics,
) -> HeaderLine {
    let text = line.text.as_str();
    let verbatim = || HeaderLine::Verbatim(line.clone());

    if text.trim().is_empty() || text.trim_start().starts_with('#') {
        return verbatim();
    }
    if text.starts_with(char::is_whitespace) {
        found.at(
            number,
            format!(
                "header lines must not be indented: {} is a flat list of \
                 `Key: value` lines, without nested values ({})",
                dialect.header, dialect.rule
            ),
        );
        return verbatim();
    }
    let Some((key, rest)) = text.split_once(':') else {
        found.at(
            number,
            format!(
                "`{text}` is not a `Key: value` line; write it as `Key: value`, or as a `# comment`"
            ),
        );
        return verbatim();
    };
    if !is_key(key) {
        found.at(
            number,
            format!(
                "`{key}` is not a valid header key; keys are letters, digits, `-`, `_` \
                 and `.`, such as `Approved-by`"
            ),
        );
        return verbatim();
    }
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        found.at(
            number,
            format!("put a space after the colon: `{key}: {rest}`"),
        );
        return verbatim();
    }

    let sep_len = rest.len() - rest.trim_start().len();
    let (sep, after_sep) = rest.split_at(sep_len);
    let value_part = &after_sep[..inline_comment_start(after_sep)];
    let value = value_part.trim_end();
    let trailing = &after_sep[value.len()..];

    // Block scalars (`|`, `>`) and flow collections (`[`, `{`) are YAML
    // structure, which the contract lets a parser reject.
    if value.starts_with(['|', '>', '[', '{']) {
        found.at(
            number,
            format!(
                "`{key}` has a YAML structure as its value; {} takes \
                 plain one-line values only ({})",
                dialect.header, dialect.rule
            ),
        );
    }

    HeaderLine::Field {
        key: key.to_owned(),
        sep: sep.to_owned(),
        value: value.to_owned(),
        trailing: trailing.to_owned(),
        eol: line.eol.clone(),
    }
}

/// Parse every header line. `first_line` is the 1-based number of the first.
pub fn parse_lines(
    lines: &[Line],
    first_line: usize,
    dialect: Dialect,
    found: &mut Diagnostics,
) -> Vec<HeaderLine> {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| parse_line(line, first_line + index, dialect, found))
        .collect()
}

/// The fields of `parsed`, as `(key, value, line)`, the first of each key only. A key
/// that appears again is a problem at its line.
pub fn fields<'a>(
    parsed: &'a [HeaderLine],
    first_line: usize,
    found: &mut Diagnostics,
) -> Vec<(&'a str, &'a str, usize)> {
    let mut values: Vec<(&str, &str, usize)> = Vec::new();
    for (index, line) in parsed.iter().enumerate() {
        let HeaderLine::Field { key, value, .. } = line else {
            continue;
        };
        let number = first_line + index;
        if let Some((_, _, first)) = values.iter().find(|(seen, _, _)| *seen == key.as_str()) {
            found.at(
                number,
                format!("`{key}` appears twice (first on line {first}); keep one of them"),
            );
            continue;
        }
        values.push((key, value, number));
    }
    values
}

/// Where an inline comment starts: a `#` at the start, or one preceded by
/// whitespace — as in YAML. `sha256:ab#` is a value; `x # note` is a comment.
fn inline_comment_start(text: &str) -> usize {
    let mut previous_is_space = true;
    for (index, ch) in text.char_indices() {
        if ch == '#' && previous_is_space {
            return index;
        }
        previous_is_space = ch.is_whitespace();
    }
    text.len()
}

fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

// --- value formats ------------------------------------------------------------

/// `YYYY-MM-DD`, and a day that exists.
pub fn is_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &value[range];
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// `sha256:` + 64 lowercase hex.
pub fn is_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|hex| is_lower_hex(hex, 64))
}

/// Exactly `length` lowercase hex digits.
pub fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// An approver's name and a date that a header line can hold and read back unchanged:
/// what an approval checks before it writes them.
pub fn check_approver(by: &str, at: &str) -> Result<(), String> {
    if by.trim().is_empty() || by != by.trim() {
        return Err(format!(
            "the approver's name must be non-empty, without surrounding spaces: {by:?}"
        ));
    }
    if by.contains(['\n', '\r']) || by.contains(" #") || by.contains("\t#") {
        return Err(format!(
            "the approver's name cannot be written into the header as it is: {by:?}"
        ));
    }
    if !is_date(at) {
        return Err(format!("the approval date must be `YYYY-MM-DD`: {at:?}"));
    }
    Ok(())
}

// --- writing -------------------------------------------------------------------

/// Replace the file at `path` with `text` atomically: the new content goes to a
/// temporary file in the same directory, which is then renamed over the old one. A
/// crash halfway leaves the old file intact, never half an approval.
pub fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let temporary = temporary_path(path);
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// `spec.md` → `.spec.md.invar-tmp`, beside it.
pub fn temporary_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.invar-tmp"))
}
