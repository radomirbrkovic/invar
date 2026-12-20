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
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../contracts/formats/plan-header.md"
    ))
    .unwrap();
    let start = doc.find("### 9.15 ").unwrap();
    let from = doc[start..].find("````markdown\n").unwrap() + start + "````markdown\n".len();
    let to = doc[from..].find("\n````\n").unwrap() + from + 1;
    Plan::parse(&doc[from..to]).unwrap().criteria()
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
