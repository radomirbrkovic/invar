//! Case rows against the facts tables of `BUSINESS_CONTEXT.md` (plan-header.md §6.8,
//! business-context.md §6.3, #179).
//!
//! Table against table: a case row and a facts table are compared on the columns
//! they share, by name, and a row whose values there match no data row is a
//! combination the table does not have. No prose is read and nothing is
//! interpreted; `*` in a facts cell is the one value that matches any other.
//!
//! **A warning, never a refusal** (D-30): the table may be what is out of date, when
//! the ticket itself brings a new country or provider. It reaches the planner from
//! `plan validate` and the developer at the gate, and the developer decides.

use crate::context::facts::{Facts, Table, compared};
use crate::context::invariants::FILE;
use crate::diagnostics::Diagnostics;
use crate::format::plan::{Cell, Criterion};

#[cfg(test)]
mod tests;

/// A facts cell that matches any value (business-context.md D-7).
const ANY: &str = "*";

/// A case row whose values in the columns it shares with a facts table form no
/// combination of that table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// `AC2.R3`.
    pub case: String,
    /// The row's line in the Plan.
    pub line: usize,
    /// The row's cells in the shared columns, as the Plan writes them, results named
    /// without `→ `.
    pub values: Vec<Cell>,
    /// The line of the facts table's header in `BUSINESS_CONTEXT.md`.
    pub table: usize,
}

impl Mismatch {
    /// What is wrong, without advice: `` `AC2.R3` has `country: RS`, … ``.
    pub fn text(&self) -> String {
        let values = self
            .values
            .iter()
            .map(|cell| format!("`{}: {}`", cell.column, cell.value))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "`{}` has {values}, a combination the facts table at {FILE}:{} does not have",
            self.case, self.table
        )
    }
}

/// Every case row of `criteria` against every table of `facts`, in Plan order, then
/// table order. Nothing when the file has no valid tables: a malformed one is an
/// error elsewhere, and no warning drawn from it could be trusted (D-11).
pub fn check(facts: &Facts, criteria: &[Criterion]) -> Vec<Mismatch> {
    let Facts::Tables(tables) = facts else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for criterion in criteria {
        for case in &criterion.cases {
            let cells: Vec<&Cell> = case.inputs.iter().chain(&case.results).collect();
            for table in tables {
                if let Some(values) = lacking(table, &cells) {
                    found.push(Mismatch {
                        case: format!("{}.{}", criterion.id, case.id),
                        line: case.line,
                        values,
                        table: table.line,
                    });
                }
            }
        }
    }
    found
}

/// The row's cells in the columns it shares with `table`, when no data row matches
/// them; `None` when one does, or when they share no column (D-9).
fn lacking(table: &Table, cells: &[&Cell]) -> Option<Vec<Cell>> {
    // Each shared cell with the index of its facts column. Two case columns that
    // compare equal to one name both meet that column, and both must match one row.
    let shared: Vec<(&Cell, usize, String)> = cells
        .iter()
        .filter_map(|cell| {
            let name = compared(&cell.column);
            let index = table.columns.iter().position(|column| *column == name)?;
            Some((*cell, index, compared(&cell.value)))
        })
        .collect();
    if shared.is_empty() {
        return None;
    }
    let holds = table.rows.iter().any(|row| {
        shared.iter().all(|(_, index, value)| {
            let fact = &row.values[*index];
            fact == ANY || fact == value
        })
    });
    (!holds).then(|| {
        shared
            .into_iter()
            .map(|(cell, _, _)| cell.clone())
            .collect()
    })
}

/// What `plan validate` prints for a draft: one warning per mismatch, at the row's
/// line, with what to do about it.
pub fn warnings(mismatches: &[Mismatch]) -> Diagnostics {
    let mut found = Diagnostics::new();
    for mismatch in mismatches {
        found.at(
            mismatch.line,
            format!(
                "warning: {}; correct the row, or ask the developer whether the table is out \
                 of date (business-context.md §6)",
                mismatch.text()
            ),
        );
    }
    found
}
