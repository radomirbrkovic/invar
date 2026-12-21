//! Tests of a test plan against its source Plan (`test-plan.md` §8, D-7). The CLI tests
//! in `tests/test_plan.rs` run the contract's examples end to end.

use crate::format::plan::{Criterion, Plan};
use crate::format::test_plan::{Part, PlanRef, TestPlan};

use super::coverage::{Standing, plan_ids, standings};

const HEADER: &str = "---\nTicket: SHOP-214\nSource-repository: example/shop\nSource-pr: 88\n\
    Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3\n\
    Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3\n\
    Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n---\n\n## Test cases\n\n\
    | id | covers | type | area | level | test | run |\n|----|----|----|----|----|----|----|\n";

fn test_plan(rows: &str) -> TestPlan {
    TestPlan::parse(&format!("{HEADER}{rows}")).unwrap()
}

/// The criteria of `plan-header.md` example 9.15: `AC1` with cases `R1` to `R4`, `AC2`
/// with transitions `T1` to `T3`, and `AC3`.
fn criteria() -> Vec<Criterion> {
    criteria_of(|plan| plan.to_owned())
}

/// The criteria of 9.15 after `edit`.
fn criteria_of(edit: impl Fn(&str) -> String) -> Vec<Criterion> {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../contracts/formats/plan-header.md"
    ))
    .unwrap();
    let start = doc.find("### 9.15 ").unwrap();
    let from = doc[start..].find("````markdown\n").unwrap() + start + "````markdown\n".len();
    let to = doc[from..].find("\n````\n").unwrap() + from + 1;
    Plan::parse(&edit(&doc[from..to])).unwrap().criteria()
}

fn id(text: &str) -> PlanRef {
    let (criterion, part) = text.split_once('.').unwrap_or((text, ""));
    let criterion = criterion[2..].parse().unwrap();
    let part = match part.split_at_checked(1) {
        Some(("R", n)) => Some(Part::Case(n.parse().unwrap())),
        Some(("T", n)) => Some(Part::Transition(n.parse().unwrap())),
        _ => None,
    };
    PlanRef { criterion, part }
}

fn standing_of(plan: &TestPlan, of: &str) -> Standing {
    standings(plan, &criteria())
        .into_iter()
        .find(|(known, _)| *known == id(of))
        .unwrap()
        .1
}

#[test]
fn the_ids_of_the_source_plan_are_in_plan_order() {
    let ids: Vec<String> = plan_ids(&criteria())
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        ids,
        [
            "AC1", "AC1.R1", "AC1.R2", "AC1.R3", "AC1.R4", "AC2", "AC2.T1", "AC2.T2", "AC2.T3",
            "AC3"
        ]
    );
}

#[test]
fn a_criterion_is_covered_by_any_of_its_ids_and_a_case_only_by_its_own() {
    let plan = test_plan("| T1 | AC1.R1 | ui | orders | smoke | new | ci |\n");
    assert_eq!(
        standing_of(&plan, "AC1"),
        Standing::Covered(vec!["T1".into()])
    );
    assert_eq!(
        standing_of(&plan, "AC1.R1"),
        Standing::Covered(vec!["T1".into()])
    );
    assert_eq!(standing_of(&plan, "AC1.R2"), Standing::Neither);

    let plan = test_plan("| T1 | AC1 | ui | orders | smoke | new | ci |\n");
    assert_eq!(
        standing_of(&plan, "AC1"),
        Standing::Covered(vec!["T1".into()])
    );
    assert_eq!(standing_of(&plan, "AC1.R1"), Standing::Neither);
}

#[test]
fn a_dash_row_on_a_criterion_excludes_its_cases_and_transitions() {
    let plan = test_plan("| -  | AC2 |  |  |  | the state machine is covered elsewhere |  |\n");
    let excluded = Standing::Excluded("the state machine is covered elsewhere".into());
    assert_eq!(standing_of(&plan, "AC2"), excluded);
    assert_eq!(standing_of(&plan, "AC2.T1"), excluded);
    assert_eq!(standing_of(&plan, "AC3"), Standing::Neither);
}

#[test]
fn a_dash_row_on_a_case_leaves_its_criterion_alone() {
    let plan = test_plan("| -  | AC1.R2 |  |  |  | covered by the locked tests |  |\n");
    assert_eq!(
        standing_of(&plan, "AC1.R2"),
        Standing::Excluded("covered by the locked tests".into())
    );
    assert_eq!(standing_of(&plan, "AC1"), Standing::Neither);
}

// --- §16.4: what changed ----------------------------------------------------------

use super::diff::{Change, changes};

fn changed_ids(edit: impl Fn(&str) -> String) -> Vec<(String, &'static str)> {
    changes(&criteria(), &criteria_of(edit))
        .into_iter()
        .map(|(id, change)| {
            let kind = match change {
                Change::Changed { .. } => "changed",
                Change::Added { .. } => "added",
                Change::Removed { .. } => "removed",
            };
            (id.to_string(), kind)
        })
        .collect()
}

#[test]
fn the_same_plan_has_no_change() {
    assert!(changed_ids(|plan| plan.to_owned()).is_empty());
}

#[test]
fn whitespace_and_text_outside_the_criteria_change_nothing() {
    let ids = changed_ids(|plan| {
        plan.replace(
            "- AC3: Given an order I cancelled,",
            "- AC3:   Given  an order I cancelled,",
        )
        .replace("| R1   | pending | no   |", "|R1|pending|no|")
        .replace(
            "pending --> cancelled: T1 cancel, unpaid",
            "pending  -->  cancelled:  T1 cancel,   unpaid",
        )
        .replace("Soft-deleting the order", "Archiving the order")
    });
    assert!(ids.is_empty(), "{ids:?}");
}

#[test]
fn a_criterion_is_changed_by_its_statement_alone() {
    let ids =
        changed_ids(|plan| plan.replace("listed with status `cancelled`", "listed as cancelled"));
    assert_eq!(ids, [("AC3".to_owned(), "changed")]);
}

#[test]
fn a_transition_is_changed_by_its_states_or_its_label() {
    let ids = changed_ids(|plan| {
        plan.replace(
            "pending --> cancelled: T1 cancel, unpaid",
            "pending --> void: T1 cancel, unpaid",
        )
        .replace(
            "shipped --> shipped: T3 cancel refused",
            "shipped --> shipped: T3 refused",
        )
    });
    assert_eq!(
        ids,
        [
            ("AC2.T1".to_owned(), "changed"),
            ("AC2.T3".to_owned(), "changed")
        ]
    );
}

#[test]
fn transitions_and_criteria_added_are_named() {
    let ids = changed_ids(|plan| {
        plan.replace(
            "      shipped --> shipped: T3 cancel refused\n",
            "      shipped --> shipped: T3 cancel refused\n      cancelled --> cancelled: T4 cancel again\n",
        )
        .replace(
            "## Implementation context",
            "- AC4: Given a cancelled order, when I open it, then no Cancel button is shown.\n\n\
             ## Implementation context",
        )
    });
    assert_eq!(
        ids,
        [("AC2.T4".to_owned(), "added"), ("AC4".to_owned(), "added")]
    );
}

#[test]
fn transitions_and_criteria_removed_are_named() {
    let ids = changed_ids(|plan| {
        let start = plan.find("- AC3:").unwrap();
        let end = plan.find("## Implementation context").unwrap();
        format!("{}{}", &plan[..start], &plan[end..])
            .replace("      shipped --> shipped: T3 cancel refused\n", "")
    });
    assert_eq!(
        ids,
        [
            ("AC2.T3".to_owned(), "removed"),
            ("AC3".to_owned(), "removed")
        ]
    );
}

#[test]
fn a_renamed_column_changes_every_row_of_its_table() {
    let ids = changed_ids(|plan| plan.replace("| actor      |", "| who        |"));
    let rows: Vec<_> = ["AC1.R1", "AC1.R2", "AC1.R3", "AC1.R4"]
        .into_iter()
        .map(|id| (id.to_owned(), "changed"))
        .collect();
    assert_eq!(ids, rows);
}
