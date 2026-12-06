//! Tests for the render (`contracts/formats/plan-render.md`), from Plans and results built
//! here. `tests/plan_render.rs` runs the command and pins its bytes.

use std::path::Path;

use super::{NOT_RUN, Render, build};
use crate::acceptance::results::{self, LockedFile};
use crate::context::MARKER;
use crate::context::invariants::{Invariants, parse as parse_invariants};
use crate::diagnostics::Diagnostics;
use crate::format::junit::{Criterion as Token, Outcome, TestCase, ids};
use crate::format::plan::{Mode, Plan};
use crate::gate::approval;
use crate::gate::validate::Report;

const BODY: &str = "## Ticket\nSHOP-214 — Cancel an order.\n\n\
    ## Intent\nCancel.\n\n\
    ## Scope\n`Orders` only.\n\n\
    ## Open questions / answers\nNone.\n\n\
    ## Rejected alternatives\nNone.\n\n\
    ## Acceptance criteria\n\n\
    - AC1: Given a cancelled order, then it shows when.\n\
    - AC2 (INV-1): Given an order, when its owner cancels it, then:\n\n  \
    | case | status  | inv   | → response |\n  \
    |------|---------|-------|------------|\n  \
    | R1   | pending |       | 200        |\n  \
    | R2   | paid    | INV-1 | 403        |\n\n\
    - AC3: Given an order, then its status changes only as drawn:\n\n  \
    ```mermaid\n  stateDiagram-v2\n      [*] --> pending\n      \
    pending --> cancelled: T1 cancel\n  ```\n\n\
    ## Implementation context\n- AI_CONTEXT: thin\n- BUSINESS_CONTEXT INV-1: paid stays\n";

fn draft_text() -> String {
    format!(
        "---\nTicket: SHOP-214\nModule: orders\nStatus: draft\nApproved-by:\nApproved-at:\n\
         Approved-checksum:\n---\n\n{BODY}"
    )
}

/// The draft approved by `rade`, with `checksum`, and `Acceptance: required`.
fn approved_text(checksum: &str) -> String {
    format!(
        "---\nTicket: SHOP-214\nModule: orders\nStatus: approved\nApproved-by: rade\n\
         Approved-at: 2026-10-05\nApproved-checksum: {checksum}\nAcceptance: required\n---\n\n\
         {BODY}"
    )
}

/// `text` approved as `plan approve` would record it: its own digest.
fn approved() -> String {
    let placeholder = approved_text(&format!("sha256:{}", "0".repeat(64)));
    let plan = Plan::read_anyway(&placeholder, Mode::Light).unwrap();
    approved_text(&approval::current_digest(&plan))
}

fn plan(text: &str) -> Plan {
    Plan::read_anyway(text, Mode::Light).unwrap()
}

fn valid() -> Report {
    Report::refused(Path::new("spec.md"), None, Diagnostics::new())
}

fn render_of(text: &str) -> Render {
    build(
        &plan(text),
        ".invar/plans/SHOP-214-cancel-order/spec.md",
        &valid(),
        &[],
        None,
        &Invariants::None,
        NOT_RUN,
    )
}

fn file(path: &str, list: Option<&[&str]>) -> LockedFile {
    LockedFile {
        path: path.to_owned(),
        ticket: "SHOP-214".to_owned(),
        criteria: list.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect()),
    }
}

// --- the Plan (§4) ------------------------------------------------------------

#[test]
fn a_draft_has_no_approval_values_and_its_current_digest() {
    let render = render_of(&draft_text());
    assert_eq!(render.render, "1.0.0");
    assert_eq!(render.ticket, "SHOP-214");
    assert_eq!(render.state, "draft");
    assert_eq!(render.checksum.recorded, None);
    assert_eq!(
        render.checksum.current,
        approval::current_digest(&plan(&draft_text()))
    );
    assert_eq!(render.approved_by, None);
    assert_eq!(render.approved_at, None);
    assert_eq!(render.acceptance, None);
    assert_eq!(render.problems, []);
    let headings: Vec<&str> = render.sections.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(
        headings,
        [
            "Ticket",
            "Intent",
            "Scope",
            "Open questions / answers",
            "Rejected alternatives",
            "Acceptance criteria",
            "Implementation context"
        ]
    );
    assert_eq!(render.sections[1].text, "Cancel.\n\n");
}

#[test]
fn the_state_is_plan_checks() {
    let current = render_of(&approved());
    assert_eq!(current.state, "approved");
    assert_eq!(
        current.checksum.recorded.as_deref(),
        Some(current.checksum.current.as_str())
    );
    assert_eq!(current.approved_by.as_deref(), Some("rade"));
    assert_eq!(current.approved_at.as_deref(), Some("2026-10-05"));
    assert_eq!(current.acceptance, Some("required"));

    let changed = render_of(&approved().replace("then it shows when", "then it shows the time"));
    assert_eq!(changed.state, "changed after approval");
    assert_ne!(
        changed.checksum.recorded,
        Some(changed.checksum.current.clone())
    );

    let unrecorded = render_of(&approved_text(""));
    assert_eq!(unrecorded.state, "approved without its values");
    assert_eq!(unrecorded.checksum.recorded, None);
}

#[test]
fn the_problems_are_plan_validates_with_their_lines() {
    let mut problems = Diagnostics::new();
    problems.at(12, "a problem");
    problems.general("another");
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &Report::refused(Path::new("spec.md"), None, problems),
        &[],
        None,
        &Invariants::None,
        NOT_RUN,
    );
    // In the order `plan validate` prints them.
    let printed: Vec<(Option<usize>, &str)> = render
        .problems
        .iter()
        .map(|problem| (problem.line, problem.message.as_str()))
        .collect();
    let mut expected = Diagnostics::new();
    expected.at(12, "a problem");
    expected.general("another");
    let order: Vec<(Option<usize>, &str)> = expected
        .iter()
        .map(|problem| (problem.line, problem.message.as_str()))
        .collect();
    assert_eq!(printed, order);
    assert!(printed.contains(&(Some(12), "a problem")));
    assert!(printed.contains(&(None, "another")));
}

// --- the criteria (§5) ---------------------------------------------------------

#[test]
fn criteria_carry_their_cases_transitions_and_diagrams() {
    let render = render_of(&draft_text());
    let ids: Vec<&str> = render.criteria.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["AC1", "AC2", "AC3"]);
    let ac2 = &render.criteria[1];
    assert_eq!(ac2.invariants, ["INV-1"]);
    assert_eq!(ac2.cases[0].id, "AC2.R1");
    assert_eq!(ac2.cases[0].inputs[0].column, "status");
    assert_eq!(ac2.cases[0].inputs[0].value, "pending");
    assert_eq!(ac2.cases[0].results[0].column, "response");
    // An empty `inv` cell is `[]`; one citing is its ids.
    assert_eq!(ac2.cases[0].inv, Some(Vec::new()));
    assert_eq!(ac2.cases[1].inv, Some(vec!["INV-1".to_owned()]));
    let ac3 = &render.criteria[2];
    assert_eq!(ac3.transitions[0].id, "AC3.T1");
    assert_eq!(ac3.transitions[0].from, "pending");
    assert_eq!(ac3.transitions[0].to, "cancelled");
    assert_eq!(ac3.transitions[0].text, "cancel");
    assert_eq!(
        ac3.diagrams[0].source,
        "stateDiagram-v2\n    [*] --> pending\n    pending --> cancelled: T1 cancel"
    );
    // A table without an `inv` column has null.
    let without = render_of(&draft_text().replace(
        "  | case | status  | inv   | → response |\n  \
         |------|---------|-------|------------|\n  \
         | R1   | pending |       | 200        |\n  \
         | R2   | paid    | INV-1 | 403        |\n",
        "  | case | status  | → response |\n  |------|---------|------------|\n  \
         | R1   | pending | 200        |\n  | R2   | paid    | 403        |\n",
    ));
    assert_eq!(without.criteria[1].cases[0].inv, None);
}

#[test]
fn locked_files_are_given_per_finest_id_and_an_old_line_at_the_level_it_names() {
    let locked = [
        file("tests/Acceptance/b_test.php", Some(&["AC2.R1", "AC3.T1"])),
        file("tests/Acceptance/a_test.php", Some(&["AC1", "AC2.R1"])),
        // Before 1.7.0: `AC2` only, shown under AC2, not under a case (D-3).
        file("tests/Acceptance/old_test.php", Some(&["AC2"])),
        // Before 1.5.0: no list.
        file("tests/Acceptance/older_test.php", None),
    ];
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &locked,
        None,
        &Invariants::None,
        NOT_RUN,
    );
    let [ac1, ac2, ac3] = &render.criteria[..] else {
        panic!("three criteria");
    };
    assert_eq!(ac1.tests, ["tests/Acceptance/a_test.php"]);
    assert_eq!(ac2.tests, ["tests/Acceptance/old_test.php"]);
    assert_eq!(
        ac2.cases[0].tests,
        ["tests/Acceptance/a_test.php", "tests/Acceptance/b_test.php"]
    );
    assert_eq!(ac2.cases[1].tests, Vec::<String>::new());
    assert_eq!(ac3.tests, Vec::<String>::new());
    assert_eq!(ac3.transitions[0].tests, ["tests/Acceptance/b_test.php"]);
    assert_eq!(
        render.tests_without_ids,
        ["tests/Acceptance/older_test.php"]
    );
    // Without reports, no result anywhere.
    assert!(render.criteria.iter().all(|c| c.result.is_none()));
    assert!(ac2.cases.iter().all(|c| c.result.is_none()));
}

fn case(file: &str, name: &str, outcome: Outcome) -> TestCase {
    let found = ids(name);
    TestCase {
        name: name.to_owned(),
        file: file.to_owned(),
        outcome,
        criterion: match found.as_slice() {
            [] => Token::None,
            [one] => Token::One(one.clone()),
            _ => Token::Several(found.clone()),
        },
        failure_type: None,
        message: None,
    }
}

#[test]
fn results_are_acceptance_runs_per_finest_id() {
    const A: &str = "tests/Acceptance/a_test.php";
    let locked = [file(A, Some(&["AC1", "AC2.R1", "AC2.R2", "AC3.T1"]))];
    let outcome = results::check(
        "tests/Acceptance",
        &locked,
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
            case(A, "test_ac2_r2", Outcome::Failure),
        ],
    );
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &locked,
        Some(&outcome),
        &Invariants::None,
        NOT_RUN,
    );
    let [ac1, ac2, ac3] = &render.criteria[..] else {
        panic!("three criteria");
    };
    assert_eq!(ac1.result, Some("passed"));
    // A criterion with cases is not a finest id: its cases have the results.
    assert_eq!(ac2.result, None);
    assert_eq!(ac2.cases[0].result, Some("passed"));
    assert_eq!(ac2.cases[1].result, Some("not passed"));
    assert_eq!(ac3.result, None);
    assert_eq!(ac3.transitions[0].result, Some("not run"));
}

#[test]
fn reports_with_nothing_of_the_ticket_make_every_finest_id_not_run() {
    let outcome = results::check("tests/Acceptance", &[], &[]);
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &[],
        Some(&outcome),
        &Invariants::None,
        NOT_RUN,
    );
    assert_eq!(render.criteria[0].result, Some("not run"));
    assert_eq!(render.criteria[1].cases[1].result, Some("not run"));
    assert_eq!(render.criteria[2].transitions[0].result, Some("not run"));
}

// --- the gate (§6) -------------------------------------------------------------

#[test]
fn invariants_are_the_gates_coverage_or_null_without_ids() {
    let file = parse_invariants(&format!(
        "{MARKER}\n## Invariants\n- INV-1: A paid order is never cancelled.\n\
         - INV-2: Stock is released in the same transaction.\n"
    ));
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &[],
        None,
        &file,
        NOT_RUN,
    );
    let invariants = render.invariants.unwrap();
    assert_eq!(invariants[0].id, "INV-1");
    assert_eq!(invariants[0].text, "A paid order is never cancelled.");
    assert!(invariants[0].named);
    assert_eq!(invariants[0].cited_by, ["AC2", "AC2.R2"]);
    assert_eq!(invariants[1].id, "INV-2");
    assert!(!invariants[1].named);
    assert_eq!(invariants[1].cited_by, Vec::<String>::new());

    let without_ids = parse_invariants(&format!("{MARKER}\n## Invariants\n- Paid stays paid.\n"));
    assert!(matches!(without_ids, Invariants::WithoutIds { .. }));
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &[],
        None,
        &without_ids,
        NOT_RUN,
    );
    assert_eq!(render.invariants, None);
}

#[test]
fn the_audit_is_the_lines_the_gate_prints_or_null_when_not_run() {
    assert_eq!(render_of(&draft_text()).audit, None);
    let lines = "plan audit: READY, but the Plan changed after it\n\
                 plan audit: the Acceptance criteria changed since the audit began";
    let render = build(
        &plan(&draft_text()),
        "spec.md",
        &valid(),
        &[],
        None,
        &Invariants::None,
        lines,
    );
    assert_eq!(
        render.audit,
        Some(vec![
            "plan audit: READY, but the Plan changed after it".to_owned(),
            "plan audit: the Acceptance criteria changed since the audit began".to_owned()
        ])
    );
}

// --- the bytes (§7) ------------------------------------------------------------

#[test]
fn the_json_is_two_space_lf_with_one_newline_and_keys_in_contract_order() {
    let json = render_of(&draft_text()).to_json();
    assert!(json.starts_with("{\n  \"render\": \"1.0.0\",\n  \"ticket\": \"SHOP-214\",\n"));
    assert!(json.ends_with("}\n") && !json.ends_with("}\n\n"));
    assert!(!json.contains('\r'));
    let keys: Vec<&str> = json
        .lines()
        .filter(|line| line.starts_with("  \"") && !line.starts_with("   "))
        .map(|line| line.trim_start().split('"').nth(1).unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "render",
            "ticket",
            "path",
            "state",
            "checksum",
            "approved_by",
            "approved_at",
            "acceptance",
            "problems",
            "preamble",
            "sections",
            "criteria",
            "invariants",
            "audit",
            "tests_without_ids"
        ]
    );
    // Absent is null, never a missing key.
    assert!(json.contains("\"approved_by\": null,"), "{json}");
    assert!(json.contains("\"result\": null"), "{json}");
    assert_eq!(json, render_of(&draft_text()).to_json());
}
