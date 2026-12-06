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

use std::fmt::Write as _;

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

/// Whether `cells` hold against every table they share a column with, by the rule a
/// case row is held to: what the audit's uncovered combinations are filtered by,
/// on their inputs alone (plan-audit.md §5.3).
pub fn holds(tables: &[Table], cells: &[&Cell]) -> bool {
    tables.iter().all(|table| lacking(table, cells).is_none())
}

/// The row's non-empty cells in the columns it shares with `table`, when no data row
/// matches them; `None` when one does, or when no such cell is shared (D-9).
fn lacking(table: &Table, cells: &[&Cell]) -> Option<Vec<Cell>> {
    // Each shared cell with the index of its facts column. A case table has no two
    // columns of one name (plan-header.md §6.7), so each facts column meets one cell.
    // An empty cell says the value does not matter to the case: it is left out, like
    // the case id and `inv`, and a row with only empty shared cells is not compared.
    let shared: Vec<(&Cell, usize, String)> = cells
        .iter()
        .filter(|cell| !cell.value.is_empty())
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

/// What `plan approve` prints after the invariants: each mismatch as `plan validate`
/// prints it, at its line of the Plan `shown`, without the advice meant for the
/// planner, then what approving means. Empty when there is none (plan-header.md §5.3
/// step 4).
pub fn gate_text(mismatches: &[Mismatch], shown: &str) -> String {
    let mut out = String::new();
    if mismatches.is_empty() {
        return out;
    }
    let _ = writeln!(out, "Case rows against the facts tables in {FILE}:");
    for mismatch in mismatches {
        let _ = writeln!(
            out,
            "  {shown}:{}: warning: {}",
            mismatch.line,
            mismatch.text()
        );
    }
    // A row lacking in two tables is one row.
    let mut rows: Vec<&str> = mismatches.iter().map(|m| m.case.as_str()).collect();
    rows.dedup();
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{}: approving keeps {} as written.",
        match rows.len() {
            1 => "1 case row is a combination the facts tables do not have".to_owned(),
            count => format!("{count} case rows are combinations the facts tables do not have"),
        },
        if rows.len() == 1 { "it" } else { "them" }
    );
    out
}
