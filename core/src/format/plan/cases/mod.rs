//! A criterion's case tables (contract §6.7).
//!
//! Which lines belong to a table is decided by [`Blocks::take`], which reading
//! the criteria and checking them both call first, so the two cannot disagree
//! about it. What a table holds is read by [`read`], which reports each rule a
//! line breaks and keeps what follows the rules: the check of a draft and the
//! lenient read of an approved Plan (D-28) are one pass, whose problems the
//! second ignores.
//!
//! Structure only, never meaning (D-24): whether the rows hold every
//! combination, or say what the developer means, is the developer's judgement
//! at the gate.

use crate::diagnostics::Diagnostics;

use super::criteria::{Numbered, check_sequence};
use super::sections::fence_marker;

#[cfg(test)]
mod tests;

/// One row of a case table: `R1` and its cells, by column (§6.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// `R<n>`, without the criterion: `AC2.R1` is `AC2`'s case `R1`.
    pub id: String,
    pub inputs: Vec<Cell>,
    /// The columns whose header starts with `→ `, named without it (D-25).
    pub results: Vec<Cell>,
}

/// A cell of a case row, with the name of its column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub column: String,
    /// Without the whitespace around it, and with `\|` read as `|`. May be empty.
    pub value: String,
}

/// What a run of lines under a criterion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Table,
}

/// A case table, as its lines were taken from the section.
#[derive(Debug)]
pub(super) struct Block {
    pub(super) kind: Kind,
    /// The line of its first row.
    pub(super) line: usize,
    /// The item it belongs to, by its place among the items of the section;
    /// `None` when it is not indented under one.
    pub(super) owner: Option<usize>,
    /// Its rows, each with its line.
    rows: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Prose,
    Table,
    /// A fenced block: its lines are read as they were before 1.11.0, and a `|`
    /// in it does not start a table.
    Fence(char, usize),
}

/// The tables of a section, collected line by line.
#[derive(Debug)]
pub(super) struct Blocks {
    state: State,
    blocks: Vec<Block>,
}

impl Blocks {
    pub(super) fn new() -> Self {
        Self {
            state: State::Prose,
            blocks: Vec::new(),
        }
    }

    /// Whether `visible`, at `line`, belongs to a table. Such a line is kept here
    /// and is not the caller's to read. `owner` is the item a table starting at
    /// this line would belong to: the item above it, when the line is indented
    /// under one.
    pub(super) fn take(&mut self, visible: &str, line: usize, owner: Option<usize>) -> bool {
        let trimmed = visible.trim();
        match self.state {
            State::Fence(marker, count) => {
                if fence_marker(trimmed)
                    .is_some_and(|(found, length, bare)| found == marker && length >= count && bare)
                {
                    self.state = State::Prose;
                }
                return false;
            }
            State::Table if trimmed.starts_with('|') => {
                if let Some(block) = self.blocks.last_mut() {
                    block.rows.push((line, trimmed.to_owned()));
                }
                return true;
            }
            State::Table | State::Prose => self.state = State::Prose,
        }
        if let Some((marker, count, _)) = fence_marker(trimmed) {
            self.state = State::Fence(marker, count);
            return false;
        }
        if !trimmed.starts_with('|') {
            return false;
        }
        self.state = State::Table;
        self.blocks.push(Block {
            kind: Kind::Table,
            line,
            owner,
            rows: vec![(line, trimmed.to_owned())],
        });
        true
    }

    /// Every table, in file order.
    pub(super) fn finish(self) -> Vec<Block> {
        self.blocks
    }
}

/// The problem of a table that belongs to no criterion.
pub(super) fn orphan(block: &Block) -> &'static str {
    match block.kind {
        Kind::Table => {
            "a case table belongs to a criterion: indent every row by two spaces under the \
             criterion's item, after its line (plan-header.md §6.7)"
        }
    }
}

/// The cases of one criterion, from its tables in file order. `number` is the
/// criterion's, when its id is valid; references in messages then name it. Every
/// rule a table breaks goes to `found`, and a row that breaks one is left out.
pub(super) fn read(blocks: &[&Block], number: Option<u64>, found: &mut Diagnostics) -> Vec<Case> {
    let scope = number.map_or_else(String::new, |number| format!("AC{number}."));
    let mut cases = Ids::default();
    let mut read = Vec::new();
    for block in blocks {
        match block.kind {
            Kind::Table => read_table(block, &mut read, &mut cases, found),
        }
    }
    cases.check(&scope, "R", "case", found);
    read
}

/// The ids of one kind in a criterion, with their lines, for [`check_sequence`].
#[derive(Default)]
struct Ids {
    seen: Vec<(u64, usize)>,
    /// Rows that should have held an id and do not.
    without_valid_id: u64,
}

impl Ids {
    fn check(&self, scope: &str, letter: &str, thing: &str, found: &mut Diagnostics) {
        check_sequence(
            &self.seen,
            self.without_valid_id,
            &Numbered {
                scope,
                letter,
                thing,
                section: "§6.7",
            },
            found,
        );
    }
}

/// A column of a case table after `case`.
enum Column<'a> {
    Input(&'a str),
    Result(&'a str),
}

/// What a header names a column: a result when it starts with `→` and a space
/// (D-25), an input otherwise. `None` for a header with no name.
fn column(header: &str) -> Option<Column<'_>> {
    match header.strip_prefix("→ ") {
        Some(name) if !name.trim().is_empty() => Some(Column::Result(name.trim())),
        Some(_) => None,
        None if header.is_empty() || header == "→" => None,
        None => Some(Column::Input(header)),
    }
}

const TABLE_FORM: &str = "`| case | <input> | → <result> |`";

fn read_table(block: &Block, read: &mut Vec<Case>, ids: &mut Ids, found: &mut Diagnostics) {
    let rows: Vec<(usize, Vec<String>)> = block
        .rows
        .iter()
        .map(|(line, text)| (*line, cells(text)))
        .collect();
    let (header_line, header) = &rows[0];
    let header_line = *header_line;

    if header.first().map(String::as_str) != Some("case") {
        found.at(
            header_line,
            format!(
                "a case table starts with the column `case`, and this one starts with `{}`; \
                 write its header as {TABLE_FORM} (plan-header.md §6.7)",
                header.first().map_or("", String::as_str)
            ),
        );
        // Without the column, its first cells are not ids: reporting each would
        // only repeat this.
        ids.without_valid_id += rows.len().saturating_sub(2) as u64;
        return;
    }

    let mut columns = Vec::new();
    let mut named = true;
    for (index, name) in header.iter().enumerate().skip(1) {
        match column(name) {
            Some(column) => columns.push(column),
            None => {
                named = false;
                found.at(
                    header_line,
                    format!(
                        "column {} of this case table has no name; name every column, a result \
                         as `→ <name>` (plan-header.md §6.7)",
                        index + 1
                    ),
                );
            }
        }
    }
    let inputs = columns
        .iter()
        .filter(|column| matches!(column, Column::Input(_)))
        .count();
    if named && inputs == 0 {
        found.at(
            header_line,
            format!(
                "this case table has no input column; after `case`, name at least one input, \
                 as in {TABLE_FORM} (plan-header.md §6.7)"
            ),
        );
    }
    if named && inputs == columns.len() {
        found.at(
            header_line,
            format!(
                "this case table has no result column; a result's header starts with `→` and \
                 a space, as in {TABLE_FORM} (plan-header.md §6.7)"
            ),
        );
    }
    let well_formed = named && inputs > 0 && inputs < columns.len();

    let mut body = &rows[1..];
    match body.first() {
        Some((line, cells)) if cells.iter().all(|cell| is_delimiter(cell)) => {
            if cells.len() != header.len() {
                found.at(
                    *line,
                    format!(
                        "this delimiter row has {} cells and the header {}; write one `---` \
                         per column (plan-header.md §6.7)",
                        cells.len(),
                        header.len()
                    ),
                );
            }
            body = &body[1..];
        }
        Some((line, _)) => found.at(
            *line,
            "the second row of a case table is its delimiter row, one `---` per column, as \
             in `|------|-----|------|` (plan-header.md §6.7)",
        ),
        None => found.at(
            header_line,
            "this case table has a header and nothing else; add its delimiter row, \
             `|------|-----|------|`, and a row per case (plan-header.md §6.7)",
        ),
    }
    if body.is_empty() && rows.len() > 1 {
        found.at(
            header_line,
            "this case table has no case; add a row per case, starting with its id, as in \
             `| R1 | … |` (plan-header.md §6.7)",
        );
    }

    for (line, cells) in body {
        let id = cells.first().map_or("", String::as_str);
        let number = id_number(id, 'R');
        match number {
            Some(number) => ids.seen.push((number, *line)),
            None => {
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "`{id}` is not a case id; a row starts with `R` and a positive integer \
                         with no leading zero, as in `| R1 | … |`, numbered from `R1` within \
                         the criterion (plan-header.md §6.7)"
                    ),
                );
            }
        }
        if cells.len() != header.len() {
            found.at(
                *line,
                format!(
                    "this row has {} cells and the table's header {}; write one cell per \
                     column, an empty one as `| |`, and a `|` inside a cell as `\\|` \
                     (plan-header.md §6.7)",
                    cells.len(),
                    header.len()
                ),
            );
            continue;
        }
        if let (Some(_), true) = (number, well_formed) {
            let mut case = Case {
                id: id.to_owned(),
                inputs: Vec::new(),
                results: Vec::new(),
            };
            for (column, value) in columns.iter().zip(&cells[1..]) {
                let (list, name) = match column {
                    Column::Input(name) => (&mut case.inputs, name),
                    Column::Result(name) => (&mut case.results, name),
                };
                list.push(Cell {
                    column: (*name).to_owned(),
                    value: value.clone(),
                });
            }
            read.push(case);
        }
    }
}

/// A row's cells, each without the whitespace around it: what lies between its
/// `|`s, the leading one required and a trailing one optional, with `\|` read as
/// a `|` in a cell (§6.7).
fn cells(row: &str) -> Vec<String> {
    let inner = row.strip_prefix('|').unwrap_or(row);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    if !cell.trim().is_empty() {
        cells.push(cell);
    }
    cells.iter().map(|cell| cell.trim().to_owned()).collect()
}

/// `---`, `:--`, `--:` or `:-:`: one or more `-`, a `:` allowed at either end.
fn is_delimiter(cell: &str) -> bool {
    let inner = cell.strip_prefix(':').unwrap_or(cell);
    let inner = inner.strip_suffix(':').unwrap_or(inner);
    !inner.is_empty() && inner.bytes().all(|b| b == b'-')
}

/// The number of an id `<letter><n>`: a positive integer with no leading zero,
/// and nothing else.
fn id_number(token: &str, letter: char) -> Option<u64> {
    let digits = token.strip_prefix(letter)?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}
