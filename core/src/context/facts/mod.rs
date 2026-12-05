//! The facts tables of `BUSINESS_CONTEXT.md` (`business-context.md` §6, #179).
//!
//! Under `## Regional / parameterized facts`, a markdown table lists the
//! combinations of values that hold: which provider a country uses, its cutoff. A
//! case row of a Plan is held to those tables, table against table (D-5), by
//! `gate::facts`. Only tables are read: prose in the section stays the planner's
//! to read, as everything in this file but ids and tables does.
//!
//! The file is read by the rules of the rest of this module: no marker, or nothing
//! after it, is [`Facts::None`]. So is a file whose section holds no table with a
//! data row (D-10), so a project that never wrote one behaves as before. A table
//! whose structure cannot be read honestly is a problem of the file, at its line
//! (D-11): which value stands in which column must be certain before a row is
//! matched against it.

use std::path::Path;

use crate::diagnostics::Diagnostics;
use crate::format::plan::{is_delimiter, row_cells};
use crate::format::values::without_comments;
use crate::fs::ProjectRoot;

use super::ContextError;
use super::invariants::{FILE, after_marker, heading_level, is_heading, read_text};

#[cfg(test)]
mod tests;

/// The heading the tables stand under, as `invar init` writes it.
const HEADING: &str = "Regional / parameterized facts";

/// One facts table with at least one data row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// 1-based line of its header in the file.
    pub line: usize,
    /// Its column names, as compared ([`compared`]).
    pub columns: Vec<String>,
    /// Its data rows, in file order.
    pub rows: Vec<Row>,
}

/// A data row: one combination that holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 1-based line in the file.
    pub line: usize,
    /// One value per column, as compared ([`compared`]); `*` matches any value.
    pub values: Vec<String>,
}

/// What `BUSINESS_CONTEXT.md` holds under `## Regional / parameterized facts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Facts {
    /// No file, no marker, or no table with a data row: nothing is compared.
    None,
    /// Every table with a data row, in file order.
    Tables(Vec<Table>),
    /// A table that cannot be read honestly; each problem at its line of the file.
    Invalid(Diagnostics),
}

/// A name or a value as it is compared: trimmed and in Unicode lowercase (D-6). A
/// cell has `\|` read as `|` already.
pub fn compared(text: &str) -> String {
    text.trim().to_lowercase()
}

/// Read `BUSINESS_CONTEXT.md` in `root`. A file that is not there is
/// [`Facts::None`]; one that cannot be read is an error.
pub fn load(root: &ProjectRoot) -> Result<Facts, ContextError> {
    read(&root.path().join(FILE))
}

fn read(path: &Path) -> Result<Facts, ContextError> {
    Ok(read_text(path)?.map_or(Facts::None, |text| parse(&text)))
}

/// The facts tables in a file's text.
pub fn parse(text: &str) -> Facts {
    let Some((lines, start)) = after_marker(text) else {
        return Facts::None;
    };

    // Each run of `|` lines in the section: the line, and its cells.
    let mut runs: Vec<Vec<(usize, Vec<String>)>> = Vec::new();
    let mut in_section = false;
    let mut in_comment = false;
    let mut fence = false;
    let mut in_run = false;
    for (index, raw) in lines.iter().enumerate().skip(start) {
        // A comment is not read, at the end of a row as anywhere else.
        let visible = without_comments(raw, &mut in_comment);
        let trimmed = visible.trim();
        let continues = in_run && trimmed.starts_with('|');
        in_run = false;
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some(level) = heading_level(trimmed) {
            if level <= 2 {
                in_section = level == 2 && is_heading(&trimmed[level..], HEADING);
            }
            continue;
        }
        if !in_section || !trimmed.starts_with('|') {
            continue;
        }
        if !continues {
            runs.push(Vec::new());
        }
        if let Some(run) = runs.last_mut() {
            run.push((index + 1, row_cells(trimmed)));
        }
        in_run = true;
    }

    let mut problems = Diagnostics::new();
    let tables: Vec<Table> = runs
        .iter()
        .filter_map(|rows| read_table(rows, &mut problems))
        .collect();

    if !problems.is_empty() {
        Facts::Invalid(problems)
    } else if tables.is_empty() {
        Facts::None
    } else {
        Facts::Tables(tables)
    }
}

const TABLE_FORM: &str = "`| country | provider |`, then `|---------|----------|`";

/// One table, when it breaks no rule and has a data row (§6.1, §6.4).
fn read_table(rows: &[(usize, Vec<String>)], problems: &mut Diagnostics) -> Option<Table> {
    let (header_line, header) = &rows[0];
    let found_before = problems.len();

    let mut columns: Vec<String> = Vec::new();
    for (index, name) in header.iter().enumerate() {
        let name = compared(name);
        if name.is_empty() {
            problems.at(
                *header_line,
                format!(
                    "column {} of this facts table has no name; name every column, as in \
                     {TABLE_FORM} (business-context.md §6.4)",
                    index + 1
                ),
            );
        } else if let Some(first) = columns.iter().position(|column| *column == name) {
            problems.at(
                *header_line,
                format!(
                    "columns {} and {} of this facts table are both named `{name}`, compared \
                     trimmed and case-insensitively; give each column its own name \
                     (business-context.md §6.4)",
                    first + 1,
                    index + 1
                ),
            );
        }
        columns.push(name);
    }

    let body = &rows[1..];
    match body.first() {
        Some((_, cells)) if cells.iter().all(|cell| is_delimiter(cell)) => {}
        Some((line, _)) => problems.at(
            *line,
            format!(
                "the second row of a facts table is its delimiter row, one `---` per column, \
                 as in {TABLE_FORM} (business-context.md §6.4)"
            ),
        ),
        None => problems.at(
            *header_line,
            format!(
                "this facts table has a header and nothing else; add its delimiter row and a \
                 row per combination, as in {TABLE_FORM} (business-context.md §6.4)"
            ),
        ),
    }
    // Every row is counted, the delimiter row included; without a delimiter row the
    // second row is counted as data, which it was meant as or not.
    for (line, cells) in body {
        if cells.len() != header.len() {
            problems.at(
                *line,
                format!(
                    "this row has {} cells and the facts table's header {}; write one cell \
                     per column, an empty one as `| |`, and a `|` inside a cell as `\\|` \
                     (business-context.md §6.4)",
                    cells.len(),
                    header.len()
                ),
            );
        }
    }
    if problems.len() > found_before {
        return None;
    }

    // The delimiter row is there: no problem was found.
    let data = &body[1..];
    if data.is_empty() {
        // A header alone is a table being started, not a fact (D-10).
        return None;
    }
    Some(Table {
        line: *header_line,
        columns,
        rows: data
            .iter()
            .map(|(line, cells)| Row {
                line: *line,
                values: cells.iter().map(|cell| compared(cell)).collect(),
            })
            .collect(),
    })
}
