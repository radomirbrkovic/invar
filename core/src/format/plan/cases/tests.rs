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
    let text = valid();
    let criteria = parse(&text).criteria();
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
            invariants: Vec::new(),
            line: line_of(&text, "| R3 "),
            table: line_of(&text, "| case "),
            inv_column: false,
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
    for header in ["-> response", "=> response"] {
        assert_one_problem(
            &format!("{ITEM}  | case | status | {header} |\n  |---|---|---|\n  | R1 | a | b |"),
            "| case |",
            "this case table has no result column",
        );
    }
}

#[test]
fn an_arrow_without_a_space_is_refused_naming_the_header() {
    for (header, hint) in [
        ("→response", "as in `→ response`"),
        ("→→ response", "as in `→  response`"),
        ("→\tstock", "as in `→ \tstock`"),
    ] {
        assert_one_problem(
            &format!("{ITEM}  | case | status | {header} |\n  |---|---|---|\n  | R1 | a | b |"),
            "| case |",
            &format!("`{header}` starts with `→` and is not a result column"),
        );
        assert_one_problem(
            &format!("{ITEM}  | case | status | {header} |\n  |---|---|---|\n  | R1 | a | b |"),
            "| case |",
            hint,
        );
    }
    // One problem: not also "no result column" on top of it.
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | →response | → stock |\n  |---|---|---|---|\n  \
         | R1 | a | b | c |"
    ));
    assert_eq!(messages(&text).len(), 1, "{:#?}", messages(&text));
}

#[test]
fn the_contracts_example_of_a_result_header_without_its_space_is_refused() {
    let section = contract_example("9.20");
    let text = with_criteria(
        section
            .strip_prefix("## Acceptance criteria\n")
            .unwrap()
            .trim_end(),
    );
    assert_eq!(
        messages(&text),
        [format!(
            "line {}: `→response` starts with `→` and is not a result column: a result's \
             header is `→`, a space and its name, as in `→ response` (plan-header.md §6.7)",
            line_of(&text, "| case |")
        )]
    );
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
fn an_approved_plan_is_not_refused_for_its_tables_and_a_broken_criterion_has_no_cases() {
    // R1 twice, a short row and R4: read row by row, this was [R1, R1, R4].
    let broken = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n  \
         | R1 | c | d |\n  | R3 | e |\n  | R4 | g | h |\n- AC2: Given a, then:\n\n  \
         | case | x | → y |\n  |---|---|---|\n  | R1 | 1 | 2 |"
    ));
    assert!(
        !messages(&broken).is_empty(),
        "a draft is held to the rules"
    );

    let approved = approved(&broken);
    let criteria = parse(&approved).criteria();
    assert!(criteria[0].cases.is_empty(), "{:#?}", criteria[0].cases);
    // All or nothing per criterion (D-28): a sound one is still read.
    assert_eq!(criteria[1].cases.len(), 1);
    // A new approval is held to them again.
    assert!(!Plan::problems_as_draft(&approved, Mode::Light).is_empty());
}

#[test]
fn a_broken_diagram_takes_the_criterions_cases_with_it() {
    let text = approved(&with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | a | b |\n\n  \
         ```mermaid\n  stateDiagram-v2\n      a --> b: T1 x\n      b --> c\n  ```"
    )));
    let criterion = &parse(&text).criteria()[0];
    assert!(criterion.cases.is_empty() && criterion.transitions.is_empty());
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

// --- diagrams ---------------------------------------------------------------

use super::Transition;

fn transition(id: &str, from: &str, to: &str, text: &str) -> Transition {
    Transition {
        id: id.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        text: text.to_owned(),
        from_as_written: from.to_owned(),
        to_as_written: to.to_owned(),
        line: 0,
    }
}

/// `transitions` with every line 0, to compare with [`transition`]: the lines have a
/// test of their own.
fn lineless(transitions: &[Transition]) -> Vec<Transition> {
    transitions
        .iter()
        .map(|transition| Transition {
            line: 0,
            ..transition.clone()
        })
        .collect()
}

/// `lines` as a mermaid block under a criterion.
fn diagram(lines: &str) -> String {
    let indented: String = lines.lines().map(|line| format!("  {line}\n")).collect();
    format!("{ITEM}  ```mermaid\n{indented}  ```")
}

#[test]
fn the_contracts_example_with_a_diagram_is_valid_and_its_transitions_are_read() {
    let criteria = parse(&valid()).criteria();
    assert_eq!(
        lineless(&criteria[1].transitions),
        [
            transition("T1", "pending", "cancelled", "cancel, unpaid"),
            transition("T2", "pending", "pending", "cancel refused, paid"),
            transition("T3", "shipped", "shipped", "cancel refused"),
        ]
    );
    assert_eq!(
        criteria[1].text,
        "Given an order of mine, when I cancel it, then its status changes only as drawn:"
    );
    assert!(criteria[0].transitions.is_empty());
}

#[test]
fn the_contracts_invalid_example_is_refused_at_each_line() {
    let section = contract_example("9.16");
    let text = with_criteria(
        section
            .strip_prefix("## Acceptance criteria\n")
            .unwrap()
            .trim_end(),
    );
    let found = messages(&text);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].starts_with(&format!("line {}: ", line_of(&text, "| case |"))));
    assert!(found[0].contains("no result column"), "{found:#?}");
    assert!(found[1].starts_with(&format!("line {}: ", line_of(&text, "| R3 "))));
    assert!(found[1].contains("`AC1.R2` is missing"), "{found:#?}");
    assert!(found[2].starts_with(&format!("line {}: ", line_of(&text, ": cancel"))));
    assert!(found[2].contains("has no id"), "{found:#?}");
}

#[test]
fn the_contracts_example_of_lost_flowchart_edges_is_refused_at_each_line() {
    let section = contract_example("9.17");
    let text = with_criteria(
        section
            .strip_prefix("## Acceptance criteria\n")
            .unwrap()
            .trim_end(),
    );
    let found = messages(&text);
    assert_eq!(found.len(), 2, "{found:#?}");
    for (message, at) in found.iter().zip(["P -.->", "S;"]) {
        assert!(
            message.starts_with(&format!("line {}: ", line_of(&text, at))),
            "{found:#?}"
        );
        assert!(message.contains("is not a transition line"), "{found:#?}");
    }
}

#[test]
fn the_contracts_example_of_an_unlabelled_state_transition_is_refused_at_its_line() {
    let section = contract_example("9.18");
    let text = with_criteria(
        section
            .strip_prefix("## Acceptance criteria\n")
            .unwrap()
            .trim_end(),
    );
    assert_eq!(
        messages(&text),
        [format!(
            "line {}: `pending --> pending` has no label; every transition is labelled with \
             its id so that a test can name it, as in `pending --> cancelled: T1 cancel, \
             unpaid`, and only one from or to `[*]` may go without (plan-header.md §6.7)",
            line_of(&text, "pending --> pending")
        )]
    );
}

#[test]
fn the_contracts_example_of_a_lost_state_label_is_refused_at_its_line() {
    let section = contract_example("9.19");
    let text = with_criteria(
        section
            .strip_prefix("## Acceptance criteria\n")
            .unwrap()
            .trim_end(),
    );
    let found = messages(&text);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].starts_with(&format!("line {}: ", line_of(&text, "\"awaiting refund\""))),
        "{found:#?}"
    );
    assert!(found[0].contains("is not a transition line"), "{found:#?}");
}

#[test]
fn a_flowchart_in_any_direction_and_a_graph_are_read() {
    for kind in [
        "flowchart",
        "flowchart LR",
        "flowchart TD",
        "graph",
        "graph RL",
    ] {
        let text = with_criteria(&diagram(&format!(
            "{kind}\n    pending -->|T1 cancel, unpaid| cancelled\n    pending-->|T2 refused|pending"
        )));
        assert_eq!(
            lineless(&parse(&text).criteria()[0].transitions),
            [
                transition("T1", "pending", "cancelled", "cancel, unpaid"),
                transition("T2", "pending", "pending", "refused"),
            ],
            "{kind}"
        );
    }
}

#[test]
fn only_the_transition_lines_are_read_and_the_rest_is_ignored() {
    let text = with_criteria(&diagram(
        "%% the statuses of an order\n\nstateDiagram-v2\n    direction LR\n    [*] --> pending\n    \
         state \"Awaiting payment\" as pending\n    pending --> cancelled : T1 cancel\n    \
         note right of pending: T9 is not a transition\n    cancelled --> [*]\n    \
         shipped-->shipped:T2 refused",
    ));
    assert_eq!(
        lineless(&parse(&text).criteria()[0].transitions),
        [
            transition("T1", "pending", "cancelled", "cancel"),
            transition("T2", "shipped", "shipped", "refused"),
        ]
    );
}

#[test]
fn a_labelled_start_or_end_state_is_a_transition() {
    let text = with_criteria(&diagram(
        "stateDiagram-v2\n    [*] --> pending: T1 order placed\n    cancelled --> [*]: T2 archived",
    ));
    let transitions = &parse(&text).criteria()[0].transitions;
    assert_eq!(transitions[0].from, "[*]");
    assert_eq!(transitions[1].to, "[*]");
}

#[test]
fn a_flowchart_node_may_carry_a_shape_and_is_read_by_its_id() {
    let text = with_criteria(&diagram(
        "flowchart LR\n    A[Pending] -->|T1 cancel| B(Cancelled)\n    \
         A{Paid?} -->|T2 refused| A([Pending])\n    S((Shipped)) -->|T3 refused| S[Shipped order]",
    ));
    let shaped = |id, from, to, text, from_as_written: &str, to_as_written: &str| Transition {
        from_as_written: from_as_written.to_owned(),
        to_as_written: to_as_written.to_owned(),
        ..transition(id, from, to, text)
    };
    assert_eq!(
        lineless(&parse(&text).criteria()[0].transitions),
        [
            shaped("T1", "A", "B", "cancel", "A[Pending]", "B(Cancelled)"),
            shaped("T2", "A", "A", "refused", "A{Paid?}", "A([Pending])"),
            shaped(
                "T3",
                "S",
                "S",
                "refused",
                "S((Shipped))",
                "S[Shipped order]"
            ),
        ]
    );
}

#[test]
fn a_state_line_labelled_with_an_id_that_does_not_parse_is_refused_at_its_line() {
    for arrow in [
        "[*] --> \"Pending order\": T1 order placed",
        "pending order --> cancelled: T1 cancel",
        "pending --> cancelled, shipped: T1 cancel",
        "pending -> --> cancelled : T1 cancel",
        "pending --> cancelled: T01 cancel; shipped --> x: T2 y",
    ] {
        let found = messages(&with_criteria(&diagram(&format!(
            "stateDiagram-v2\n    {arrow}"
        ))));
        assert_eq!(found.len(), 1, "{arrow}: {found:#?}");
    }
    for arrow in [
        "[*] --> \"Pending order\": T1 order placed",
        "pending order --> cancelled: T1 cancel",
        "pending --> cancelled, shipped: T1 cancel",
    ] {
        assert_one_problem(
            &diagram(&format!("stateDiagram-v2\n    {arrow}")),
            arrow,
            "this edge is labelled with a transition id, and is not a transition line: write \
             it as `<state> --> <state>: T<n> …`",
        );
    }
}

#[test]
fn a_state_line_with_a_label_that_is_not_an_id_or_without_an_arrow_is_ignored() {
    let text = with_criteria(&diagram(
        "stateDiagram-v2\n    pending --> cancelled: T1 cancel\n    \
         note right of pending: T9 is a note, not a transition\n    \
         state \"T2 waiting\" as waiting\n    pending order --> x: cancel",
    ));
    assert!(messages(&text).is_empty(), "{:#?}", messages(&text));
}

#[test]
fn a_flowchart_line_without_an_id_label_is_ignored() {
    let text = with_criteria(&diagram(
        "flowchart LR\n    A --> B\n    A -.->|cancel| B\n    A -- cancel --> B\n    \
         A[Pending] --> B\n    A -->|T1 cancel| B",
    ));
    assert_eq!(
        lineless(&parse(&text).criteria()[0].transitions),
        [transition("T1", "A", "B", "cancel")]
    );
}

#[test]
fn a_flowchart_edge_labelled_with_an_id_that_does_not_parse_is_refused_at_its_line() {
    for edge in [
        "A -.->|T1 cancel| B",
        "A ==>|T1 cancel| B",
        "A -- T1 cancel --> B",
        "A == T1 cancel ==> B",
        "A -. T1 cancel .-> B",
        "A -->|T1 cancel| B;",
        "A -->|T1 cancel| B -->|T2 ship| C",
        "A[(Orders)] -->|T1 cancel| B",
        "A[Pending -->|T1 cancel| B",
        "A -->| T01 cancel| B C",
    ] {
        assert_one_problem(
            &diagram(&format!("flowchart LR\n    {edge}")),
            edge,
            "this edge is labelled with a transition id, and is not a transition line",
        );
    }
}

#[test]
fn a_refused_edge_may_fill_a_gap_without_a_second_problem() {
    assert_one_problem(
        &diagram("flowchart\n    a -->|T1 x| b\n    b -.->|T2 y| c\n    c -->|T3 z| d"),
        "-.->",
        "is not a transition line",
    );
}

#[test]
fn a_criterion_may_carry_a_table_and_several_diagrams() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | pending | 200 |\n\n  \
         ```mermaid\n  stateDiagram-v2\n      pending --> cancelled: T1 cancel\n  ```\n\n  \
         ~~~~mermaid\n  flowchart\n      shipped -->|T2 refused| shipped\n  ~~~~"
    ));
    let criterion = &parse(&text).criteria()[0];
    assert_eq!(criterion.cases.len(), 1);
    let ids: Vec<&str> = criterion
        .transitions
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["T1", "T2"]);
}

#[test]
fn a_mermaid_block_of_another_type_is_refused_at_its_type_line() {
    for kind in [
        "sequenceDiagram",
        "stateDiagram",
        "flowchart XY",
        "graph LR TD",
        "stateDiagram-v2 LR",
    ] {
        assert_one_problem(
            &diagram(&format!("{kind}\n    a --> b: T1 x")),
            kind,
            &format!(
                "a diagram in acceptance criteria is `stateDiagram-v2`, or `flowchart` or `graph` with an optional direction (`TB`, `TD`, `BT`, `RL`, `LR`), and this one is `{kind}`"
            ),
        );
    }
}

#[test]
fn an_empty_mermaid_block_has_no_type() {
    assert_one_problem(
        &diagram("%% nothing yet\n"),
        "```mermaid",
        "has no diagram type",
    );
}

#[test]
fn a_diagram_without_a_labelled_transition_is_refused() {
    assert_one_problem(
        &diagram("stateDiagram-v2\n    [*] --> pending\n    pending --> [*]"),
        "```mermaid",
        "this diagram has no labelled transition",
    );
    assert_one_problem(
        &diagram("flowchart LR\n    pending --> cancelled"),
        "```mermaid",
        "as in `pending -->|T1 cancel, unpaid| cancelled`",
    );
}

#[test]
fn an_unlabelled_state_transition_is_refused_unless_it_starts_or_ends_at_the_star() {
    for arrow in [
        "pending --> cancelled",
        "pending-->pending",
        "shipped  -->  cancelled  ",
    ] {
        assert_one_problem(
            &diagram(&format!("stateDiagram-v2\n    a --> b: T1 x\n    {arrow}")),
            arrow.trim_end(),
            "has no label; every transition is labelled with its id so that a test can name it",
        );
    }
    let text = with_criteria(&diagram(
        "stateDiagram-v2\n    [*] --> pending\n    pending --> cancelled: T1 cancel\n    \
         cancelled --> [*]\n    [*] --> [*]",
    ));
    assert!(messages(&text).is_empty(), "{:#?}", messages(&text));
}

#[test]
fn an_unlabelled_transition_may_fill_a_gap_and_does_not_also_count_as_none() {
    // One problem each: not a gap on top, and not "no labelled transition".
    assert_one_problem(
        &diagram("stateDiagram-v2\n    a --> b: T1 x\n    b --> c\n    c --> d: T3 z"),
        "b --> c",
        "`b --> c` has no label",
    );
    assert_one_problem(
        &diagram("stateDiagram-v2\n    pending --> cancelled"),
        "pending --> cancelled",
        "`pending --> cancelled` has no label",
    );
}

#[test]
fn a_flowchart_arrow_without_a_label_is_still_ignored() {
    let text = with_criteria(&diagram("flowchart\n    a --> b\n    a -->|T1 x| b"));
    assert!(messages(&text).is_empty(), "{:#?}", messages(&text));
}

#[test]
fn a_label_without_an_id_is_refused_at_its_line() {
    assert_one_problem(
        &diagram("stateDiagram-v2\n    pending --> cancelled: cancel"),
        ": cancel",
        "this transition's label has no id; start it with `T<n>`",
    );
    assert_one_problem(
        &diagram("stateDiagram-v2\n    pending --> cancelled:"),
        "cancelled:",
        "this transition's label has no id",
    );
    assert_one_problem(
        &diagram("flowchart\n    pending -->|cancel| cancelled"),
        "|cancel|",
        "this transition's label has no id",
    );
}

#[test]
fn a_malformed_transition_id_is_refused_naming_it() {
    for id in ["T01", "t1", "T1x", "T0", "T1:"] {
        assert_one_problem(
            &diagram(&format!(
                "stateDiagram-v2\n    pending --> cancelled: {id} cancel"
            )),
            "pending --> cancelled",
            &format!("`{id}` is not a transition id"),
        );
    }
}

#[test]
fn an_id_with_nothing_after_it_is_refused() {
    assert_one_problem(
        &diagram("stateDiagram-v2\n    pending --> cancelled: T1"),
        "pending --> cancelled",
        "`T1` says nothing after its id",
    );
    assert_one_problem(
        &diagram("flowchart\n    pending -->|T1 …| cancelled"),
        "pending -->",
        "`T1` says nothing after its id",
    );
}

#[test]
fn transition_ids_are_unique_contiguous_and_in_order_across_diagrams() {
    assert_one_problem(
        &diagram("stateDiagram-v2\n    a --> b: T1 x\n    b --> c: T3 y"),
        "T3 y",
        "`AC1.T3` follows `AC1.T1`, so `AC1.T2` is missing; ids are contiguous from `T1` — \
         add the transition or renumber (plan-header.md §6.7)",
    );
    assert_one_problem(
        &diagram("stateDiagram-v2\n    a --> b: T2 x\n    b --> c: T1 y"),
        "T1 y",
        "`AC1.T1` is out of order: it comes after `AC1.T2`",
    );
    let twice = "  ```mermaid\n  stateDiagram-v2\n      a --> b: T1 x\n  ```\n";
    assert_one_problem(
        &format!("{ITEM}{twice}\n{}", twice.replace("x", "again")),
        "T1 again",
        "`AC1.T1` appears again",
    );
}

#[test]
fn case_and_transition_ids_are_numbered_separately() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | → response |\n  |---|---|---|\n  | R1 | pending | 200 |\n\n  \
         ```mermaid\n  stateDiagram-v2\n      pending --> cancelled: T1 cancel\n  ```"
    ));
    assert!(messages(&text).is_empty(), "{:#?}", messages(&text));
}

#[test]
fn a_mermaid_block_that_is_never_closed_is_refused() {
    let text = with_criteria(&format!(
        "{ITEM}  ```mermaid\n  stateDiagram-v2\n      pending --> cancelled: T1 cancel"
    ));
    let found = messages(&text);
    assert!(
        found.iter().any(|message| message.starts_with(&format!(
            "line {}: this mermaid block is never closed",
            line_of(&text, "```mermaid")
        ))),
        "{found:#?}"
    );
}

#[test]
fn a_diagram_that_is_not_under_a_criterion_is_refused_once() {
    assert_one_problem(
        &format!("{ITEM}```mermaid\nstateDiagram-v2\n    pending --> cancelled: cancel\n```"),
        "```mermaid",
        "a diagram belongs to a criterion",
    );
}

#[test]
fn another_fenced_block_is_read_as_before() {
    let text = with_criteria(&format!(
        "{ITEM}  ```text\n  pending --> cancelled: cancel\n  ```\n- AC2: Given a, then b."
    ));
    let criteria = parse(&text).criteria();
    assert!(criteria[0].transitions.is_empty());
}

#[test]
fn an_approved_plan_is_not_refused_for_its_diagrams() {
    let broken = with_criteria(&diagram(
        "stateDiagram-v2\n    a --> b: T1 x\n    b --> c: cancel\n    c --> d: T3 z",
    ));
    // The label without an id may be what fills the gap, so only it is reported.
    assert_eq!(messages(&broken).len(), 1, "{:#?}", messages(&broken));
    let approved = approved(&broken);
    assert!(parse(&approved).criteria()[0].transitions.is_empty());
    assert!(!Plan::problems_as_draft(&approved, Mode::Light).is_empty());
}

// --- the invariant column (§6.7, D-29) --------------------------------------------

#[test]
fn an_inv_column_cites_invariants_and_is_neither_an_input_nor_a_result() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | inv | → response |\n  |---|---|---|---|\n  \
         | R1 | pending | | 200 |\n  | R2 | paid | INV-1 | 403 |\n  \
         | R3 | paid | INV-1, INV-3 | 404 |"
    ));
    let cases = &parse(&text).criteria()[0].cases;
    assert_eq!(cases[0].invariants, Vec::<u64>::new());
    assert_eq!(cases[1].invariants, [1]);
    assert_eq!(cases[2].invariants, [1, 3]);
    assert_eq!(cases[2].inputs, [cell("status", "paid")]);
    assert_eq!(cases[2].results, [cell("response", "404")]);
    assert_eq!(cases[2].line, line_of(&text, "| R3 "));
}

#[test]
fn the_inv_column_may_stand_anywhere_after_case() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | inv | → response | status |\n  |---|---|---|---|\n  | R1 | INV-2 | 200 | a |"
    ));
    let case = &parse(&text).criteria()[0].cases[0];
    assert_eq!(case.invariants, [2]);
    assert_eq!(case.inputs, [cell("status", "a")]);
}

#[test]
fn inv_in_another_case_is_refused_at_the_header_and_never_an_input() {
    for header in ["INV", "Inv", "iNv"] {
        let criteria = format!(
            "{ITEM}  | case | status | {header} | → response |\n  |---|---|---|---|\n  \
             | R1 | a | INV-1 | 200 |"
        );
        assert_one_problem(
            &criteria,
            "| case |",
            &format!(
                "`{header}` is not a column header: the column that cites invariants is headed `inv`"
            ),
        );
        let approved = approved(&with_criteria(&criteria));
        assert!(parse(&approved).criteria()[0].cases.is_empty(), "{header}");
    }
}

#[test]
fn a_header_that_only_starts_like_inv_is_an_ordinary_column() {
    for (header, input) in [("invariants", true), ("→ inv", false)] {
        let text = with_criteria(&format!(
            "{ITEM}  | case | status | {header} | → response |\n  |---|---|---|---|\n  \
             | R1 | a | INV-1 | 200 |"
        ));
        let case = &parse(&text).criteria()[0].cases[0];
        assert!(case.invariants.is_empty(), "{header}");
        assert_eq!(case.inputs.len(), if input { 2 } else { 1 }, "{header}");
    }
}

#[test]
fn a_duplicate_id_in_one_cell_is_merged() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | inv | → response |\n  |---|---|---|---|\n  \
         | R1 | a | INV-2, INV-1, INV-2 | 200 |"
    ));
    assert_eq!(parse(&text).criteria()[0].cases[0].invariants, [2, 1]);
}

#[test]
fn a_table_with_inv_still_needs_an_input_and_a_result() {
    assert_one_problem(
        &format!("{ITEM}  | case | inv | → response |\n  |---|---|---|\n  | R1 | INV-1 | 200 |"),
        "| case |",
        "this case table has no input column",
    );
    assert_one_problem(
        &format!("{ITEM}  | case | status | inv |\n  |---|---|---|\n  | R1 | a | INV-1 |"),
        "| case |",
        "this case table has no result column",
    );
}

#[test]
fn more_than_one_inv_column_is_refused_and_no_case_is_read() {
    let criteria = format!(
        "{ITEM}  | case | status | inv | inv | → response |\n  |---|---|---|---|---|\n  \
         | R1 | a | INV-1 | | 200 |"
    );
    assert_one_problem(&criteria, "| case |", "this case table has 2 `inv` columns");
    let approved = approved(&with_criteria(&criteria));
    assert!(parse(&approved).criteria()[0].cases.is_empty());
}

#[test]
fn an_inv_cell_that_is_not_a_list_of_ids_is_refused_at_its_row() {
    for cell in [
        "INV-01",
        "inv-3",
        "INV-1,INV-3",
        "INV-1; INV-3",
        "INV-1 , INV-3",
        "INV-x",
        "3",
        "AC1",
    ] {
        assert_one_problem(
            &format!(
                "{ITEM}  | case | status | inv | → response |\n  |---|---|---|---|\n  \
                 | R1 | a | {cell} | 200 |"
            ),
            "| R1 ",
            &format!("`{cell}` in the `inv` column is not a list of invariant ids"),
        );
    }
}

#[test]
fn an_approved_plan_with_a_malformed_inv_cell_has_no_cases_for_that_criterion() {
    let text = approved(&with_criteria(&format!(
        "{ITEM}  | case | status | inv | → response |\n  |---|---|---|---|\n  \
         | R1 | a | INV-1 | 200 |\n  | R2 | b | inv-2 | 403 |"
    )));
    assert!(parse(&text).criteria()[0].cases.is_empty());
}

#[test]
fn rows_cite_invariants_by_reference_in_file_order_with_criteria() {
    let text = with_criteria(&format!(
        "- AC1 (INV-1): Given a, then b.\n{}  | case | status | inv | → response |\n  \
         |---|---|---|---|\n  | R1 | a | | 200 |\n  | R2 | b | INV-3, INV-1 | 404 |\n\
         - AC3 (INV-3): Given c, then d.",
        ITEM.replace("AC1", "AC2")
    ));
    let refs = parse(&text).invariant_refs();
    let cited: Vec<(&str, &[u64])> = refs
        .cited
        .iter()
        .map(|(id, numbers, _)| (id.as_str(), numbers.as_slice()))
        .collect();
    assert_eq!(
        cited,
        [
            ("AC1", &[1][..]),
            ("AC2.R2", &[3, 1][..]),
            ("AC3", &[3][..])
        ]
    );
    assert_eq!(refs.cited[1].2, line_of(&text, "| R2 "));
    assert_eq!(refs.citing(1), ["AC1", "AC2.R2"]);
    assert_eq!(refs.citing(3), ["AC2.R2", "AC3"]);
}

#[test]
fn the_contracts_example_with_an_inv_column_cites_from_a_row() {
    let text = contract_example("9.21");
    let plan = Plan::parse(&with_criteria_of(&valid(), &text), Mode::Light)
        .unwrap_or_else(|problems| panic!("{problems}"));
    let refs = plan.invariant_refs();
    assert_eq!(refs.citing(1), ["AC1"]);
    assert_eq!(refs.citing(3), ["AC2.R3"]);
}

#[test]
fn the_contracts_invalid_inv_example_names_its_problems() {
    let text = with_criteria_of(&valid(), &contract_example("9.22"));
    let found = messages(&text);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found[0].contains("2 `inv` columns"), "{found:#?}");
    assert!(
        found[1].contains("`INV-01` in the `inv` column"),
        "{found:#?}"
    );
}

/// `plan` with the `## Acceptance criteria` and `## Implementation context` of
/// `sections`, a fragment of a Plan holding both.
fn with_criteria_of(plan: &str, sections: &str) -> String {
    let start = plan.find("## Acceptance criteria\n").unwrap();
    format!("{}{sections}", &plan[..start])
}

// --- one name per column (§6.7, D-25) ----------------------------------------------

#[test]
fn two_columns_of_one_name_are_refused_at_the_header_and_no_case_is_read() {
    for (header, first, second, name) in [
        ("| case | provider | → provider |", 2, 3, "provider"),
        ("| case | Status | status  |", 2, 3, "status"),
        ("| case | → response | →  Response |", 2, 3, "response"),
        ("| case | Case | → response |", 1, 2, "case"),
    ] {
        let columns = header.matches('|').count() - 1;
        let criteria = format!(
            "{ITEM}  {header}\n  |{}\n  | R1 |{}",
            "---|".repeat(columns),
            " a |".repeat(columns - 1)
        );
        let found = messages(&with_criteria(&criteria));
        assert!(
            found.iter().any(|message| message.contains(&format!(
                "columns {first} and {second} of this case table are both named `{name}`"
            ))),
            "{header}: {found:#?}"
        );
        let approved = approved(&with_criteria(&criteria));
        assert!(parse(&approved).criteria()[0].cases.is_empty(), "{header}");
    }
}

#[test]
fn the_places_named_are_those_of_the_header_even_after_a_column_without_a_name() {
    let found = messages(&with_criteria(&format!(
        "{ITEM}  | case | | status | → Status |\n  |---|---|---|---|\n  | R1 | a | b | c |"
    )));
    assert!(
        found.iter().any(|message| message
            .contains("columns 3 and 4 of this case table are both named `status`")),
        "{found:#?}"
    );
}

#[test]
fn an_inv_column_and_a_result_named_inv_are_two_names() {
    let text = with_criteria(&format!(
        "{ITEM}  | case | status | inv | → inv |\n  |---|---|---|---|\n  | R1 | a | INV-1 | x |"
    ));
    let case = &parse(&text).criteria()[0].cases[0];
    assert_eq!(case.invariants, [1]);
    assert_eq!(case.results, [cell("inv", "x")]);
}

#[test]
fn two_inv_columns_are_one_problem_not_two() {
    assert_one_problem(
        &format!(
            "{ITEM}  | case | status | inv | inv | → response |\n  |---|---|---|---|---|\n  \
             | R1 | a | INV-1 | | 200 |"
        ),
        "| case |",
        "this case table has 2 `inv` columns",
    );
}

#[test]
fn a_transition_has_its_line_and_a_diagram_its_source_as_written() {
    let text = with_criteria(
        "- AC1: Given an order, then:\n\n  ```mermaid\n  stateDiagram-v2\n      [*] --> pending\n      \
         pending --> cancelled: T1 cancel\n  ```\n",
    );
    let criterion = &parse(&text).criteria()[0];
    let line = text
        .lines()
        .position(|line| line.contains("T1 cancel"))
        .unwrap()
        + 1;
    assert_eq!(criterion.transitions[0].line, line);
    let fence = text
        .lines()
        .position(|line| line.contains("```mermaid"))
        .unwrap()
        + 1;
    assert_eq!(criterion.diagrams.len(), 1);
    assert_eq!(criterion.diagrams[0].line, fence);
    // The fence's indentation is removed; the diagram's own is kept.
    assert_eq!(
        criterion.diagrams[0].source,
        "stateDiagram-v2\n    [*] --> pending\n    pending --> cancelled: T1 cancel"
    );
}

#[test]
fn a_diagram_that_breaks_a_rule_is_still_source_while_its_transitions_are_not_read() {
    // A draft is held to every rule; its source is still what the file says.
    let text = with_criteria(
        "- AC1: Given an order, then:\n\n  ```mermaid\n  stateDiagram-v2\n      \
         pending --> cancelled\n  ```\n",
    );
    let criterion = &Plan::read_anyway(&text, Mode::Light).unwrap().criteria()[0];
    assert!(criterion.transitions.is_empty());
    assert_eq!(
        criterion.diagrams[0].source,
        "stateDiagram-v2\n    pending --> cancelled"
    );
}
