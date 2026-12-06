//! The ids a test may name, read from the Plan (`acceptance-lock.md` §9.3, D-42).
//!
//! A criterion with neither cases nor transitions is tested as one id, `AC<n>`. One with
//! either is tested per case and per transition, `AC<n>.R<m>` and `AC<n>.T<m>`, and never
//! as `AC<n>` itself (D-44). These are the Plan's **finest** ids. A criterion an approved
//! Plan has no cases for, because its tables broke a rule (`plan-header.md` D-28), has
//! none here either, and is tested as one id.

use crate::format::junit::criterion_of;
use crate::format::plan::{Cell, Criterion};

#[cfg(test)]
pub(crate) mod tests;

/// One id of the Plan, and what it is, for a message about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanId {
    /// `AC1`, `AC2.R3` or `AC3.T1`.
    pub id: String,
    /// A criterion's text, a case's cells, or a transition's states and text.
    pub what: String,
}

/// The finest ids of `criteria`, in the Plan's order: each criterion's cases, then its
/// transitions, or the criterion itself when it has neither.
pub fn finest(criteria: &[Criterion]) -> Vec<PlanId> {
    let mut ids = Vec::new();
    for criterion in criteria {
        if criterion.cases.is_empty() && criterion.transitions.is_empty() {
            ids.push(PlanId {
                id: criterion.id.clone(),
                what: criterion.text.clone(),
            });
            continue;
        }
        for case in &criterion.cases {
            let mut what = format!("{}  →  {}", cells(&case.inputs), cells(&case.results));
            // The invariants the row protects, when its table has the column (D-29).
            if case.inv_column {
                let cited: Vec<String> = case
                    .invariants
                    .iter()
                    .map(|number| format!("INV-{number}"))
                    .collect();
                if cited.is_empty() {
                    what.push_str("; inv: (empty)");
                } else {
                    what.push_str(&format!("; inv: {}", cited.join(", ")));
                }
            }
            ids.push(PlanId {
                id: format!("{}.{}", criterion.id, case.id),
                what,
            });
        }
        for transition in &criterion.transitions {
            ids.push(PlanId {
                id: format!("{}.{}", criterion.id, transition.id),
                what: format!(
                    "{} → {}: {}",
                    transition.from_as_written, transition.to_as_written, transition.text
                ),
            });
        }
    }
    ids
}

/// `status: pending, paid: no`, with `(empty)` for an empty cell, as the gate shows a
/// case (`plan-header.md` §5.3 step 4).
pub fn cells(cells: &[Cell]) -> String {
    cells
        .iter()
        .map(|cell| {
            let value = if cell.value.is_empty() {
                "(empty)"
            } else {
                &cell.value
            };
            format!("{}: {value}", cell.column)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What an id a test names is, against the Plan (§9.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// One of the Plan's finest ids.
    Finest,
    /// `AC<n>` of a criterion that has cases or transitions: these are its ids (D-44).
    Plain(Vec<String>),
    /// `AC<n>.R<m>` or `AC<n>.T<m>` of a criterion with no case or no transition.
    NoneOfKind { criterion: String, kind: Kind },
    /// Not an id of the Plan: no such criterion, case or transition.
    Unknown,
}

/// A case or a transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Case,
    Transition,
}

impl Kind {
    pub fn plural(self) -> &'static str {
        match self {
            Self::Case => "cases",
            Self::Transition => "transitions",
        }
    }
}

/// What `id`, as the token rule writes it, is in `criteria`.
pub fn named(criteria: &[Criterion], id: &str) -> Named {
    let Some(criterion) = criteria
        .iter()
        .find(|criterion| criterion.id == criterion_of(id))
    else {
        return Named::Unknown;
    };
    let finer = |criterion: &Criterion| -> Vec<String> {
        finest(std::slice::from_ref(criterion))
            .into_iter()
            .map(|plan| plan.id)
            .collect()
    };
    let Some((_, part)) = id.split_once('.') else {
        let ids = finer(criterion);
        return if ids == [criterion.id.clone()] {
            Named::Finest
        } else {
            Named::Plain(ids)
        };
    };
    let (kind, none) = if part.starts_with('R') {
        (Kind::Case, criterion.cases.is_empty())
    } else {
        (Kind::Transition, criterion.transitions.is_empty())
    };
    if none {
        Named::NoneOfKind {
            criterion: criterion.id.clone(),
            kind,
        }
    } else if finer(criterion).iter().any(|known| known == id) {
        Named::Finest
    } else {
        Named::Unknown
    }
}
