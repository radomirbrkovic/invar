//! The input combinations no case row covers (`plan-audit.md` §5.3, #180).
//!
//! **Computed, never judged** (D-6). For each case table, every combination of one
//! value per input column, from the values the column already holds, is held against
//! the rows; those no row covers are listed, less those the facts tables of
//! `BUSINESS_CONTEXT.md` rule out. Which of them matter is the auditor's to say: most
//! tables leave combinations out on purpose, so nothing here is a finding.
//!
//! **An empty cell is not a value** (`plan-header.md` §6.7). It covers every value of
//! its column, and a column with no value at all is left out of the combinations.

use std::fmt::Write as _;

use crate::context::facts::{Facts, Table, compared};
use crate::format::plan::{Case, Cell, Criterion};
use crate::gate::facts::holds;

#[cfg(test)]
mod tests;

/// The most combinations listed for one table; the rest are counted.
pub const LIMIT: usize = 50;

/// The most combinations enumerated for one table. Past it, the table is one line
/// with the number, and nothing is enumerated: every combination is held against
/// every row, and ten values in each of eight columns would take half a minute.
pub const MOST: u128 = 1_000_000;

/// The line the list starts with when the facts tables cannot be read.
const FACTS_UNREADABLE: &str = "the facts tables of BUSINESS_CONTEXT.md cannot be read, so no \
                                combination is left out for them";

/// One case table's uncovered combinations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    /// `AC2`.
    pub criterion: String,
    /// 1-based line of the table's header in the Plan.
    pub line: usize,
    /// The input columns that have a value, in table order, as the header names them.
    pub inputs: Vec<String>,
    /// The first [`LIMIT`] uncovered combinations, one value per input, each written
    /// as it first appears in its column.
    pub listed: Vec<Vec<String>>,
    /// Every uncovered combination the facts tables leave in.
    pub total: usize,
    /// The number of combinations, when it is past [`MOST`] and none was enumerated;
    /// `listed` is then empty and `total` zero.
    pub too_many: Option<u128>,
}

/// The list `plan audit input` and `plan audit report` print: one block per table
/// with an uncovered combination, or nothing. `facts` is `None` when
/// `BUSINESS_CONTEXT.md` cannot be read; then, as for a facts table that cannot be
/// read, nothing is left out, and the list says so.
pub fn list(criteria: &[Criterion], facts: Option<&Facts>) -> String {
    let (tables, unreadable): (&[Table], bool) = match facts {
        Some(Facts::Tables(tables)) => (tables, false),
        Some(Facts::None) => (&[], false),
        Some(Facts::Invalid(_)) | None => (&[], true),
    };
    render(&compute(criteria, tables), unreadable)
}

/// Every table of `criteria` with an uncovered combination, criteria in Plan order and
/// tables in file order.
pub fn compute(criteria: &[Criterion], tables: &[Table]) -> Vec<Uncovered> {
    criteria
        .iter()
        .flat_map(|criterion| {
            criterion
                .cases
                .chunk_by(|a, b| a.table == b.table)
                .filter_map(|rows| table(&criterion.id, rows, tables))
        })
        .collect()
}

/// An input column with its values: each as written where it first appears, and as
/// compared (business-context.md §6.2).
struct Column<'a> {
    name: &'a str,
    index: usize,
    values: Vec<(&'a str, String)>,
}

/// The uncovered combinations of one table, `rows` all of it; `None` when it has one
/// input column, or no combination is left.
fn table(criterion: &str, rows: &[Case], facts: &[Table]) -> Option<Uncovered> {
    let first = rows.first()?;
    if first.inputs.len() < 2 {
        return None;
    }
    let mut columns: Vec<Column> = Vec::new();
    for (index, cell) in first.inputs.iter().enumerate() {
        let mut values: Vec<(&str, String)> = Vec::new();
        for row in rows {
            let value = row.inputs[index].value.as_str();
            let value_compared = compared(value);
            if !value.is_empty() && !values.iter().any(|(_, seen)| *seen == value_compared) {
                values.push((value, value_compared));
            }
        }
        if !values.is_empty() {
            columns.push(Column {
                name: &cell.column,
                index,
                values,
            });
        }
    }
    if columns.is_empty() {
        return None;
    }
    let inputs = || {
        columns
            .iter()
            .map(|column| column.name.to_owned())
            .collect()
    };
    let product = columns.iter().fold(1u128, |product, column| {
        product.saturating_mul(column.values.len() as u128)
    });
    if product > MOST {
        return Some(Uncovered {
            criterion: criterion.to_owned(),
            line: first.table,
            inputs: inputs(),
            listed: Vec::new(),
            total: 0,
            too_many: Some(product),
        });
    }
    // Each row's cells in those columns, as compared: `None` for an empty one.
    let cells: Vec<Vec<Option<String>>> = rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|column| {
                    let value = &row.inputs[column.index].value;
                    (!value.is_empty()).then(|| compared(value))
                })
                .collect()
        })
        .collect();

    let mut listed = Vec::new();
    let mut total = 0;
    // The place of each column's value: the last column turns fastest.
    let mut at = vec![0; columns.len()];
    loop {
        let covered = cells.iter().any(|row| {
            row.iter()
                .zip(&columns)
                .zip(&at)
                .all(|((cell, column), place)| {
                    cell.as_ref()
                        .is_none_or(|cell| *cell == column.values[*place].1)
                })
        });
        if !covered {
            let combination: Vec<Cell> = columns
                .iter()
                .zip(&at)
                .map(|(column, place)| Cell {
                    column: column.name.to_owned(),
                    value: column.values[*place].0.to_owned(),
                })
                .collect();
            if holds(facts, &combination.iter().collect::<Vec<_>>()) {
                total += 1;
                if listed.len() < LIMIT {
                    listed.push(combination.into_iter().map(|cell| cell.value).collect());
                }
            }
        }
        if !next(&mut at, &columns) {
            break;
        }
    }
    (total > 0).then(|| Uncovered {
        criterion: criterion.to_owned(),
        line: first.table,
        inputs: inputs(),
        listed,
        total,
        too_many: None,
    })
}

/// Turn `at` to the next combination, the last column fastest; `false` after the last.
fn next(at: &mut [usize], columns: &[Column]) -> bool {
    for place in (0..at.len()).rev() {
        at[place] += 1;
        if at[place] < columns[place].values.len() {
            return true;
        }
        at[place] = 0;
    }
    false
}

/// The list's lines, two spaces in: one block per table. Empty when `uncovered` is.
pub fn render(uncovered: &[Uncovered], facts_unreadable: bool) -> String {
    let mut out = String::new();
    if uncovered.is_empty() {
        return out;
    }
    if facts_unreadable {
        let _ = writeln!(out, "  {FACTS_UNREADABLE}");
    }
    for table in uncovered {
        let heading = format!(
            "  {}, table at line {} ({})",
            table.criterion,
            table.line,
            table.inputs.join(", ")
        );
        if let Some(product) = table.too_many {
            let _ = writeln!(out, "{heading}: {product} combinations, too many to list");
            continue;
        }
        let _ = writeln!(out, "{heading}:");
        for combination in &table.listed {
            let values: Vec<String> = table
                .inputs
                .iter()
                .zip(combination)
                .map(|(input, value)| format!("{input}: {value}"))
                .collect();
            let _ = writeln!(out, "    {}", values.join(", "));
        }
        if table.total > table.listed.len() {
            let _ = writeln!(
                out,
                "    … and {} more ({} uncovered)",
                table.total - table.listed.len(),
                table.total
            );
        }
    }
    out
}
