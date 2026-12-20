//! §8: a test plan against its source Plan and the lists of `invar.yaml`.

use std::collections::BTreeMap;

use crate::diagnostics::Diagnostics;
use crate::format::config::TestsConfig;
use crate::format::plan::Criterion;
use crate::format::test_plan::{Part, PlanRef, RowId, TestPlan, list_of};
use crate::fs::ProjectRoot;

/// Every id of the source Plan, in Plan order: each criterion, then its cases, then its
/// transitions.
pub(super) fn plan_ids(criteria: &[Criterion]) -> Vec<PlanRef> {
    let number = |id: &str, letter: &str| id.strip_prefix(letter).and_then(|n| n.parse().ok());
    let mut ids = Vec::new();
    for criterion in criteria {
        let Some(n) = number(&criterion.id, "AC") else {
            continue;
        };
        ids.push(PlanRef {
            criterion: n,
            part: None,
        });
        ids.extend(criterion.cases.iter().filter_map(|case| {
            number(&case.id, "R").map(|r| PlanRef {
                criterion: n,
                part: Some(Part::Case(r)),
            })
        }));
        ids.extend(criterion.transitions.iter().filter_map(|transition| {
            number(&transition.id, "T").map(|t| PlanRef {
                criterion: n,
                part: Some(Part::Transition(t)),
            })
        }));
    }
    ids
}

/// How one id of the source Plan stands (§8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// By these test cases.
    Covered(Vec<String>),
    /// By the `-` row with this reason.
    Excluded(String),
    Neither,
}

/// Each id of the source Plan, in Plan order, with how it stands (§8, D-7).
pub fn standings(plan: &TestPlan, criteria: &[Criterion]) -> Vec<(PlanRef, Standing)> {
    plan_ids(criteria)
        .into_iter()
        .map(|id| {
            let covering: Vec<String> = plan
                .rows()
                .iter()
                .filter(|row| row.id != RowId::Excluded)
                .filter(|row| {
                    row.covers.iter().any(|named| match id.part {
                        // A criterion, by any of its ids.
                        None => named.criterion == id.criterion,
                        // A case or a transition, only by name.
                        Some(_) => *named == id,
                    })
                })
                .map(|row| row.id.to_string())
                .collect();
            let excluding = plan
                .rows()
                .iter()
                .filter(|row| row.id == RowId::Excluded)
                .find(|row| row.covers.iter().any(|named| named.excludes(&id)));
            let standing = match (covering.is_empty(), excluding) {
                (false, _) => Standing::Covered(covering),
                (true, Some(row)) => Standing::Excluded(row.test.clone()),
                (true, None) => Standing::Neither,
            };
            (id, standing)
        })
        .collect()
}

/// The problems of §8 that need the source Plan: ids it does not have, and ids neither
/// covered nor excluded.
pub(super) fn against_plan(plan: &TestPlan, criteria: &[Criterion], found: &mut Diagnostics) {
    let known = plan_ids(criteria);
    for row in plan.rows() {
        for id in &row.covers {
            if !known.contains(id) {
                found.at(
                    row.line,
                    format!(
                        "`{id}` is not an id of the source Plan: it has {} (test-plan.md §8)",
                        summary(&known)
                    ),
                );
            }
        }
    }
    for (id, standing) in standings(plan, criteria) {
        if standing == Standing::Neither {
            let how = match id.part {
                None => "name it, or one of its cases or transitions, in a test case's `covers`",
                Some(_) => {
                    "name it in a test case's `covers`: naming its criterion alone does not cover it"
                }
            };
            found.general(format!(
                "`{id}` of the source Plan is neither covered nor excluded: {how}, or exclude it \
                 with a `-` row that says why (test-plan.md §8, D-7)"
            ));
        }
    }
}

/// The criteria of the source Plan, and how many cases and transitions each has, for a
/// message.
fn summary(known: &[PlanRef]) -> String {
    let mut by_criterion: BTreeMap<u64, (usize, usize)> = BTreeMap::new();
    for id in known {
        let entry = by_criterion.entry(id.criterion).or_default();
        match id.part {
            Some(Part::Case(_)) => entry.0 += 1,
            Some(Part::Transition(_)) => entry.1 += 1,
            None => {}
        }
    }
    by_criterion
        .iter()
        .map(|(criterion, (cases, transitions))| {
            let mut text = format!("`AC{criterion}`");
            if *cases > 0 {
                text.push_str(&format!(" with `R1` to `R{cases}`"));
            }
            if *transitions > 0 {
                text.push_str(&format!(
                    "{} `T1` to `T{transitions}`",
                    if *cases > 0 { " and" } else { " with" }
                ));
            }
            text
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The values of every test case row are on their lists (§8).
pub(super) fn against_lists(plan: &TestPlan, tests: &TestsConfig, found: &mut Diagnostics) {
    for row in plan.rows().iter().filter(|row| row.id != RowId::Excluded) {
        for (column, value, list) in [
            ("type", &row.kind, &tests.types),
            ("area", &row.area, &tests.areas),
            ("level", &row.level, &tests.levels),
            ("run", &row.run, &tests.run),
        ] {
            if !list.contains(value) {
                found.at(
                    row.line,
                    format!(
                        "`{value}` is not in `tests.{}` of invar.yaml, which lists {}: use one of \
                         them, or add it to the list (test-plan.md §8)",
                        list_of(column),
                        list.iter()
                            .map(|value| format!("`{value}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
            }
        }
    }
}

/// A `test` path that names no file of the test repository (§6.4, OQ-2): a warning.
pub(super) fn missing_tests(plan: &TestPlan, root: &ProjectRoot, warnings: &mut Diagnostics) {
    for row in plan.rows() {
        if let Some(path) = row.extends()
            && !root.path().join(path).is_file()
        {
            warnings.at(
                row.line,
                format!(
                    "warning: `{path}` names no file in the test repository; if the test \
                     exists under another path, correct it, or write `new` (test-plan.md §6.4)"
                ),
            );
        }
    }
}
