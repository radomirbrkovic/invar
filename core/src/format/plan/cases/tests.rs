//! Case tables (plan-header.md §6.7, D-24 to D-28), through the Plan as a
//! reader sees it: `Plan::parse`, `Plan::check` and `Plan::criteria`.

use std::fs;
use std::path::Path;

use super::super::{Mode, Plan};
use super::{Case, Cell};

// --- fixtures ---------------------------------------------------------------

/// The markdown block under the contract heading `### <number> `, whatever the
/// length of its fence: an example that holds a fenced diagram is fenced with
/// four backticks.
fn contract_example(number: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/plan-header.md");
    let text = fs::read_to_string(&path).unwrap();
    let after_heading = text
        .split_once(&format!("### {number} "))
        .unwrap_or_else(|| panic!("the contract has no example {number}"))
        .1;
    let (before, body) = after_heading
        .split_once("markdown\n")
        .unwrap_or_else(|| panic!("example {number} has no markdown block"));
    let fence = format!(
        "\n{}\n",
        "`".repeat(before.chars().rev().take_while(|c| *c == '`').count())
    );
    body.split_once(&fence)
        .unwrap_or_else(|| panic!("example {number} has no closing fence"))
        .0
        .to_owned()
        + "\n"
}

/// Example 9.15: a valid draft with a case table and a diagram.
fn valid() -> String {
    contract_example("9.15")
}

/// Example 9.15 with `criteria` as its `## Acceptance criteria`.
fn with_criteria(criteria: &str) -> String {
    let text = valid();
    let start = text.find("## Acceptance criteria\n").unwrap();
    let end = text.find("## Implementation context\n").unwrap();
    format!(
        "{}## Acceptance criteria\n{criteria}\n\n{}",
        &text[..start],
        &text[end..]
    )
}

/// The same Plan, approved: its header says so, which is all reading it needs.
fn approved(text: &str) -> String {
    text.replacen(
        "Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n",
        "Status: approved\nApproved-by: rade\nApproved-at: 2026-12-01\nApproved-checksum: \
         sha256:0000000000000000000000000000000000000000000000000000000000000000\n",
        1,
    )
}

fn parse(text: &str) -> Plan {
    Plan::parse(text, Mode::Light)
        .unwrap_or_else(|problems| panic!("expected a valid Plan:\n{problems}"))
}

/// Every message, `line N: ` prefixed.
fn messages(text: &str) -> Vec<String> {
    Plan::check(text, Mode::Light)
        .problems
        .to_string()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The 1-based line of the first line that contains `needle`.
fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} not in the fixture"))
        + 1
}

/// `criteria` yields exactly one problem, on the line holding `at`, saying `what`.
fn assert_one_problem(criteria: &str, at: &str, what: &str) {
    let text = with_criteria(criteria);
    let found = messages(&text);
    assert_eq!(found.len(), 1, "{criteria}\n{found:#?}");
    let prefix = format!("line {}: ", line_of(&text, at));
    assert!(found[0].starts_with(&prefix), "{prefix}\n{found:#?}");
    assert!(found[0].contains(what), "{what:?}\n{found:#?}");
}

fn cell(column: &str, value: &str) -> Cell {
    Cell {
        column: column.to_owned(),
        value: value.to_owned(),
    }
}

const ITEM: &str = "- AC1: Given an order, when its owner cancels it, then:\n\n";

// --- valid tables -----------------------------------------------------------

#[test]
fn the_contracts_example_with_a_table_is_valid_and_its_cases_are_read() {
    let criteria = parse(&valid()).criteria();
    assert_eq!(criteria.len(), 3);
    let first = &criteria[0];
    assert_eq!(
        first.text,
        "Given an order, when someone cancels it, then the response and the stock depend on \
         the order's state and on who asks:"
    );
    let ids: Vec<&str> = first.cases.iter().map(|case| case.id.as_str()).collect();
    assert_eq!(ids, ["R1", "R2", "R3", "R4"]);
    assert_eq!(
        first.cases[2],
        Case {
            id: "R3".to_owned(),
            inputs: vec![
                cell("status", "pending"),
                cell("paid", "no"),
                cell("actor", "other team"),
            ],
            results: vec![cell("response", "404"), cell("stock", "unchanged")],
        }
    );
    assert!(criteria[1].cases.is_empty());
    assert!(criteria[2].cases.is_empty());
}

#[test]
fn a_criterion_without_a_table_reads_as_before() {
    let text = with_criteria("- AC1: Given x,\n  when y, then z.\n- AC2: Given a, then b.");
    let criteria = parse(&text).criteria();
    assert_eq!(criteria[0].text, "Given x, when y, then z.");
    assert!(criteria.iter().all(|criterion| criterion.cases.is_empty()));
}

#[test]
fn prose_after_a_table_still_belongs_to_the_criterion() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | pending | 200 |\n\n  \
         In every case the order is reloaded.\n- AC2: Given a, then b."
    ));
    let criteria = parse(&text).criteria();
    assert_eq!(
        criteria[0].text,
        "Given an order, when its owner cancels it, then: In every case the order is reloaded."
    );
    assert_eq!(criteria[0].cases.len(), 1);
    assert_eq!(criteria[1].id, "AC2");
}

#[test]
fn ids_run_on_across_the_tables_of_a_criterion_and_restart_for_the_next() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | actor | → response |\n  |---|---|---|\n  | R1 | owner | 200 |\n  \
         | R2 | admin | 200 |\n\n  | case | team | → response |\n  |:--|:-:|--:|\n  \
         | R3 | other | 404 |\n- AC2: Given a, then b:\n\n  | case | x | → y |\n  |---|---|---|\n  \
         | R1 | 1 | 2 |"
    ));
    let criteria = parse(&text).criteria();
    let ids = |index: usize| -> Vec<String> {
        criteria[index]
            .cases
            .iter()
            .map(|case| case.id.clone())
            .collect()
    };
    assert_eq!(ids(0), ["R1", "R2", "R3"]);
    assert_eq!(ids(1), ["R1"]);
    assert_eq!(criteria[0].cases[2].inputs, [cell("team", "other")]);
}

#[test]
fn an_escaped_pipe_is_part_of_a_cell_and_the_trailing_pipe_is_optional() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | filter | → shown |\n  |---|---|---|\n  | R1 | a \\| b | yes\n  | R2 | | |"
    ));
    let cases = &parse(&text).criteria()[0].cases;
    assert_eq!(cases[0].inputs, [cell("filter", "a | b")]);
    assert_eq!(cases[0].results, [cell("shown", "yes")]);
    assert_eq!(cases[1].inputs, [cell("filter", "")]);
    assert_eq!(cases[1].results, [cell("shown", "")]);
}

#[test]
fn a_result_column_may_come_before_an_input() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | → response | status |\n  |---|---|---|\n  | R1 | 200 | pending |"
    ));
    let case = &parse(&text).criteria()[0].cases[0];
    assert_eq!(case.inputs, [cell("status", "pending")]);
    assert_eq!(case.results, [cell("response", "200")]);
}

#[test]
fn a_pipe_in_another_fenced_block_is_not_a_table() {
    let text = with_criteria(&format!(
        "{ITEM}  ```text\n  | not | a | table |\n  ```\n- AC2: Given a, then b."
    ));
    let criteria = parse(&text).criteria();
    assert!(criteria[0].cases.is_empty());
}

// --- refused tables ---------------------------------------------------------

#[test]
fn a_table_that_does_not_start_with_case_is_refused_once() {
    assert_one_problem(
        &format!(
            "{ITEM}  | id | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n  | R7 | c | d |"
        ),
        "| id |",
        "a case table starts with the column `case`, and this one starts with `id`",
    );
    assert_one_problem(
        &format!("{ITEM}  | Case | status | → response |\n  |---|---|---|\n  | R1 | a | b |"),
        "| Case |",
        "starts with `Case`",
    );
}

#[test]
fn a_column_without_a_name_is_refused() {
    for header in [
        "| case | | → response |",
        "| case | status | → |",
        "| case | status | →  |",
    ] {
        assert_one_problem(
            &format!("{ITEM}  {header}\n  |---|---|---|\n  | R1 | a | b |"),
            header,
            "has no name",
        );
    }
}

#[test]
fn a_table_needs_an_input_and_a_result_column() {
    assert_one_problem(
        &format!("{ITEM}  | case | → response |\n  |---|---|\n  | R1 | 200 |"),
        "| case |",
        "this case table has no input column",
    );
    assert_one_problem(
        &format!("{ITEM}  | case | status | response |\n  |---|---|---|\n  | R1 | a | 200 |"),
        "| case |",
        "this case table has no result column",
    );
}

#[test]
fn only_an_arrow_and_a_space_mark_a_result() {
    for header in ["-> response", "→response", "=> response"] {
        assert_one_problem(
            &format!("{ITEM}  | case | status | {header} |\n  |---|---|---|\n  | R1 | a | b |"),
            "| case |",
            "this case table has no result column",
        );
    }
}

#[test]
fn the_second_row_is_the_delimiter_row() {
    assert_one_problem(
        &format!("{ITEM}  | case | status | → response |\n  | R1 | a | b |"),
        "| R1 |",
        "the second row of a case table is its delimiter row",
    );
    assert_one_problem(
        &format!("{ITEM}  | case | status | → response |\n  |---|---|\n  | R1 | a | b |"),
        "|---|---|",
        "this delimiter row has 2 cells and the header 3",
    );
    assert_one_problem(
        &format!("{ITEM}  | case | status | → response |"),
        "| case |",
        "this case table has a header and nothing else",
    );
}

#[test]
fn a_table_without_a_case_is_refused() {
    assert_one_problem(
        &format!("{ITEM}  | case | status | → response |\n  |---|---|---|"),
        "| case |",
        "this case table has no case",
    );
}

#[test]
fn a_row_with_another_number_of_cells_is_refused_at_its_line() {
    assert_one_problem(
        &format!(
            "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n  \
             | R2 | a | b | c |"
        ),
        "| R2 |",
        "this row has 4 cells and the table's header 3",
    );
    assert_one_problem(
        &format!("{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a |"),
        "| R1 |",
        "this row has 2 cells and the table's header 3",
    );
}

#[test]
fn a_first_cell_that_is_not_a_case_id_is_refused() {
    for id in ["R01", "r1", "R0", "R 1", "R1x", "1", "AC1.R1", ""] {
        assert_one_problem(
            &format!("{ITEM}  | case | status | → response |\n  |---|---|---|\n  | {id} | a | b |"),
            "| a | b |",
            &format!("`{id}` is not a case id"),
        );
    }
}

#[test]
fn a_duplicate_case_id_is_refused_naming_the_criterion() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n  \
         | R1 | c | d |"
    ));
    assert_eq!(
        messages(&text),
        [format!(
            "line {}: `AC1.R1` appears again (first on line {}); each case has its own id — \
             renumber them (plan-header.md §6.7)",
            line_of(&text, "| c | d |"),
            line_of(&text, "| a | b |"),
        )]
    );
}

#[test]
fn a_gap_and_a_wrong_order_are_refused() {
    let table =
        |rows: &str| format!("{ITEM}  | case | status | → response |\n  |---|---|---|\n{rows}");
    assert_one_problem(
        &table("  | R1 | a | b |\n  | R3 | c | d |"),
        "| c | d |",
        "`AC1.R3` follows `AC1.R1`, so `AC1.R2` is missing; ids are contiguous from `R1` — \
         add the case or renumber (plan-header.md §6.7)",
    );
    assert_one_problem(
        &table("  | R2 | a | b |"),
        "| a | b |",
        "`AC1.R2` is the first id, so `AC1.R1` is missing",
    );
    assert_one_problem(
        &table("  | R2 | a | b |\n  | R1 | c | d |"),
        "| c | d |",
        "`AC1.R1` is out of order: it comes after `AC1.R2`",
    );
}

#[test]
fn a_second_table_that_starts_again_at_r1_is_a_duplicate() {
    let table = "  | case | status | → response |\n  |---|---|---|\n";
    assert_one_problem(
        &format!("{ITEM}{table}  | R1 | a | b |\n\n{table}  | R1 | c | d |"),
        "| c | d |",
        "`AC1.R1` appears again",
    );
}

#[test]
fn a_table_that_is_not_under_a_criterion_is_refused_once() {
    assert_one_problem(
        &format!("{ITEM}| case | status | → response |\n|---|---|---|\n| R1 | a | b |"),
        "| case |",
        "a case table belongs to a criterion",
    );
    assert_one_problem(
        "  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n- AC1: Given x.",
        "| case |",
        "a case table belongs to a criterion",
    );
}

#[test]
fn every_problem_of_a_table_is_reported_in_one_run() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | response |\n  | R1 | a |\n  | R3 | c | d |"
    ));
    assert_eq!(messages(&text).len(), 4, "{:#?}", messages(&text));
}

// --- an approved Plan (D-28) ------------------------------------------------

#[test]
fn an_approved_plan_is_not_refused_for_its_tables_and_is_read_as_far_as_they_go() {
    let broken = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n  \
         | R3 | c |\n  | R4 | e | f |"
    ));
    assert!(
        !messages(&broken).is_empty(),
        "a draft is held to the rules"
    );

    let approved = approved(&broken);
    let plan = parse(&approved);
    let ids: Vec<String> = plan.criteria()[0]
        .cases
        .iter()
        .map(|case| case.id.clone())
        .collect();
    assert_eq!(ids, ["R1", "R4"]);
    // A new approval is held to them again.
    assert!(!Plan::problems_as_draft(&approved, Mode::Light).is_empty());
}

#[test]
fn a_table_outside_a_criterion_is_refused_even_when_approved() {
    let text = approved(&with_criteria(&format!(
        "{ITEM}| case | status | → response |\n|---|---|---|\n| R1 | a | b |"
    )));
    let found = messages(&text);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("a case table belongs to a criterion"));
}
