//! Tests for the test plan (contract `contracts/formats/test-plan.md`).
//!
//! The first group runs the contract's own examples, read straight out of the Markdown, so
//! the specification and the implementation cannot drift apart unnoticed. The rest pin each
//! rule down on its own.

use std::fs;
use std::path::Path;

use super::table::parse_covers;
use super::*;

/// The block of `### <number> ` in the contract, fenced as `fence` (`markdown`, or `` for
/// a bare block).
fn block(number: &str, fence: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/test-plan.md");
    let text = fs::read_to_string(path).unwrap();
    let after = text
        .split_once(&format!("### {number} "))
        .unwrap_or_else(|| panic!("test-plan.md has no example {number}"))
        .1;
    let body = after
        .split_once(&format!("```{fence}\n"))
        .unwrap_or_else(|| panic!("example {number} has no ```{fence} block"))
        .1;
    body.split_once("\n```\n").unwrap().0.to_owned() + "\n"
}

pub(crate) fn example(number: &str) -> String {
    block(number, "markdown")
}

/// The header of 12.1 and its `## Test cases` heading.
fn header_of_12_1() -> String {
    let full = example("12.1");
    let end = full.find("## Test cases").unwrap();
    full[..end].to_owned()
}

/// A table-only example under the header of 12.1.
fn with_header(table: &str) -> String {
    if table.starts_with("## Test cases") {
        let mut header = header_of_12_1();
        header.push_str(table);
        header
    } else {
        format!("{}## Test cases\n\n{table}", header_of_12_1())
    }
}

fn problems(text: &str) -> Vec<String> {
    match TestPlan::parse(text) {
        Ok(_) => Vec::new(),
        Err(found) => found
            .iter()
            .map(|d| match d.line {
                Some(line) => format!("{line}: {}", d.message),
                None => d.message.clone(),
            })
            .collect(),
    }
}

fn valid(text: &str) -> TestPlan {
    TestPlan::parse(text).unwrap_or_else(|found| panic!("expected valid:\n{found}"))
}

fn has(problems: &[String], text: &str) -> bool {
    problems.iter().any(|problem| problem.contains(text))
}

// --- the contract's examples -------------------------------------------------------

#[test]
fn contract_12_1_a_draft() {
    let plan = valid(&example("12.1"));
    let header = plan.header();
    assert_eq!(header.ticket, "SHOP-214");
    assert_eq!(header.status, Status::Draft);
    assert_eq!(header.source.repository, "example/shop");
    assert_eq!(header.source.pr, "88");
    assert_eq!(header.approved_checksum, None);
    let ids: Vec<String> = plan.rows().iter().map(|row| row.id.to_string()).collect();
    assert_eq!(ids, ["T1", "T2", "T3", "-", "T4"]);
    let excluded = &plan.rows()[3];
    assert_eq!(excluded.covers[0].to_string(), "AC1.R3");
    assert!(excluded.test.starts_with("covered by the developer's"));
    assert_eq!(
        plan.rows()[2].extends(),
        Some("tests/orders/cancel.spec.ts")
    );
    assert_eq!(plan.rows()[0].extends(), None);
    assert!(plan.table().starts_with("| id | covers"));
}

#[test]
fn contract_12_2_holds_the_approval_digest_of_12_1() {
    let draft = valid(&example("12.1"));
    let approved_header = example("12.2");
    let recorded = approved_header
        .lines()
        .find_map(|line| line.strip_prefix("Approved-checksum: "))
        .unwrap();
    assert_eq!(draft.approval_digest(), recorded);

    // Approving 12.1 as rade on 2026-12-21 at 09:12:05 UTC gives 12.2's header, with
    // `Approved-time` added after `Approved-at`, and the same body.
    let mut approved = draft.clone();
    approved
        .approve(
            "rade",
            "2026-12-21",
            "2026-12-21T09:12:05Z",
            None,
            &draft.approval_digest(),
        )
        .unwrap();
    let text = approved.to_text();
    assert!(text.starts_with(&approved_header), "{text}");
    assert_eq!(approved.body(), draft.body());
    assert_eq!(valid(&text).approval_digest(), recorded);
}

#[test]
fn contract_12_3_a_criterion_excluded_whole() {
    let plan = valid(&with_header(&example("12.3")));
    assert_eq!(plan.rows().len(), 3);
    assert_eq!(plan.rows()[0].covers.len(), 4);
}

#[test]
fn contract_12_4_a_gap_in_the_ids() {
    let found = problems(&with_header(&example("12.4")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(has(&found, "`T3` is out of sequence"), "{found:?}");
    assert!(has(&found, "this row is `T2`"), "{found:?}");
}

#[test]
fn contract_12_5_columns_in_another_order() {
    let found = problems(&with_header(&example("12.5")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        has(&found, "the table's header must be exactly"),
        "{found:?}"
    );
}

#[test]
fn contract_12_6_a_separator_and_an_empty_covers() {
    let found = problems(&with_header(&example("12.6")));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        has(&found, "separate ids with a comma and one space"),
        "{found:?}"
    );
    assert!(has(&found, "`covers` is empty"), "{found:?}");
}

#[test]
fn contract_12_7_two_values_in_one_cell() {
    let found = problems(&with_header(&example("12.7")));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        has(&found, "`type` holds one value, found `ui, api`"),
        "{found:?}"
    );
    assert!(has(&found, "`run` holds one value"), "{found:?}");
}

#[test]
fn contract_12_8_a_dash_row_with_a_placeholder_and_a_type() {
    let found = problems(&with_header(&example("12.8")));
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(has(&found, "its `type` must be empty"), "{found:?}");
    assert!(has(&found, "a placeholder"), "{found:?}");
    assert!(
        has(&found, "`T1` covers `AC2.T1`, which the `-` row"),
        "{found:?}"
    );
}

#[test]
fn contract_12_9_approved_without_a_checksum_is_valid_in_form() {
    let full = example("12.1");
    let body = &full[full.find("## Test cases").unwrap()..];
    let plan = valid(&format!("{}\n{body}", example("12.9")));
    assert_eq!(plan.header().status, Status::Approved);
    assert_eq!(plan.header().approved_checksum, None);
}

#[test]
fn contract_12_10_a_short_commit_and_no_pr() {
    let full = example("12.1");
    let body = &full[full.find("## Test cases").unwrap()..];
    let found = problems(&format!("{}\n{body}", example("12.10")));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(has(&found, "`Source-pr` has no value"), "{found:?}");
    assert!(
        has(
            &found,
            "`Source-commit` must be the pull request's head commit"
        ),
        "{found:?}"
    );
}

#[test]
fn contract_12_11_is_valid_on_its_own() {
    valid(&with_header(&example("12.11")));
}

#[test]
fn contract_12_12_and_12_13_source_ref() {
    let source = parse_ref(&block("12.12", "")).unwrap();
    assert_eq!(source, valid(&example("12.1")).header().source);
    let found = parse_ref(&block("12.13", "")).unwrap_err();
    let messages: Vec<String> = found.iter().map(|d| d.message.clone()).collect();
    assert!(
        has(&messages, "`Source-pr` is out of order"),
        "{messages:?}"
    );
    assert!(has(&messages, "a comment where"), "{messages:?}");
}

// --- the header ---------------------------------------------------------------------

#[test]
fn every_key_is_required_and_source_values_in_a_draft_too() {
    let found =
        problems("---\nTicket: SHOP-214\nStatus: draft\nSource-pr:\n---\n\n## Test cases\n");
    for key in ["Source-repository", "Source-commit", "Source-checksum"] {
        assert!(
            has(&found, &format!("the header has no `{key}` key")),
            "{found:?}"
        );
    }
    for key in APPROVAL_KEYS {
        assert!(
            has(
                &found,
                &format!("no `{key}` key; add it with an empty value")
            ),
            "{found:?}"
        );
    }
    assert!(has(&found, "`Source-pr` has no value"), "{found:?}");
}

#[test]
fn source_values_are_held_to_their_rules() {
    for (key, value) in [
        ("Source-repository", "shop"),
        ("Source-repository", "example/.."),
        ("Source-repository", "-x/shop"),
        ("Source-pr", "088"),
        ("Source-pr", "0"),
        ("Source-commit", "B479E652C1CD135CF9EB4FC13CBA0BCCA68CD7E3"),
        (
            "Source-checksum",
            "a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3",
        ),
    ] {
        let text = example("12.1");
        let line = text.lines().find(|line| line.starts_with(key)).unwrap();
        let found = problems(&text.replace(line, &format!("{key}: {value}")));
        assert_eq!(found.len(), 1, "{key}: {value}: {found:?}");
        assert!(has(&found, &format!("`{key}` must be")), "{found:?}");
    }
    // A 64-digit commit, from a SHA-256 repository, is one.
    let text =
        example("12.1").replace("b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3", &"ab".repeat(32));
    valid(&text);
}

#[test]
fn unknown_keys_and_comments_are_kept_through_an_approval() {
    let text = example("12.1").replace(
        "Status: draft\n",
        "Status: draft # set by the gate\nReviewer: ana\r\n",
    );
    let mut plan = valid(&text);
    let digest = plan.approval_digest();
    plan.approve("rade", "2026-12-21", "2026-12-21T09:12:05Z", None, &digest)
        .unwrap();
    let written = plan.to_text();
    assert!(written.contains("Status: approved # set by the gate\nReviewer: ana\r\n"));
    assert_eq!(
        written
            .replace("Approved-time: 2026-12-21T09:12:05Z\n", "")
            .replace("Status: approved", "Status: draft")
            .replace("Approved-by: rade", "Approved-by:")
            .replace("Approved-at: 2026-12-21", "Approved-at:")
            .replace(
                &format!("Approved-checksum: {digest}"),
                "Approved-checksum:"
            ),
        text
    );
}

#[test]
fn the_digest_ignores_header_order_and_blank_lines_before_the_body() {
    let text = example("12.1");
    let reordered = text
        .replace("Source-pr: 88\n", "")
        .replace("Status: draft\n", "Status: draft\nSource-pr: 88\n")
        .replace("---\n\n## Test cases", "---\n\n\n\n## Test cases");
    assert_eq!(
        valid(&reordered).approval_digest(),
        valid(&text).approval_digest()
    );
    let other_pr = text.replace("Source-pr: 88", "Source-pr: 89");
    assert_ne!(
        valid(&other_pr).approval_digest(),
        valid(&text).approval_digest()
    );
}

// --- the body -----------------------------------------------------------------------

#[test]
fn the_body_starts_with_test_cases() {
    let found =
        problems(&example("12.1").replace("## Test cases\n", "# SHOP-214\n\n## Test cases\n"));
    assert!(
        has(&found, "the body starts with `## Test cases`"),
        "{found:?}"
    );
    let found = problems(&format!("{}\n", header_of_12_1().trim_end_matches("\n")));
    assert!(has(&found, "the body is empty"), "{found:?}");
}

#[test]
fn only_the_listed_headings_once_and_in_order() {
    let text = example("12.1");
    let found = problems(&text.replace("## Open questions", "## Risks"));
    assert!(
        has(&found, "`## Risks` is not a heading of a test plan"),
        "{found:?}"
    );
    let found = problems(&text.replace("## Open questions", "## open questions"));
    assert!(
        has(&found, "write it exactly `## Open questions`"),
        "{found:?}"
    );
    let found = problems(&format!("{text}\n## Notes for the writer\n- again\n"));
    assert!(has(&found, "comes again, or out of order"), "{found:?}");
    // Counted inside a fence too (D-4).
    let found = problems(&text.replace(
        "## Open questions\n",
        "## Open questions\n```\n## Setup\n```\n",
    ));
    assert!(has(&found, "`## Setup` is not a heading"), "{found:?}");
}

#[test]
fn test_cases_holds_one_table_and_nothing_else() {
    let text = example("12.1");
    let found = problems(&text.replace("## Test cases\n\n", "## Test cases\n\nThe cases:\n"));
    assert!(
        has(&found, "text between `## Test cases` and its table"),
        "{found:?}"
    );
    let table = valid(&text).table().to_owned();
    let found = problems(&text.replace(&table, &format!("{table}\nSee the notes.\n")));
    assert!(has(&found, "text after the table"), "{found:?}");
    let found = problems(&text.replace(&table, &format!("{table}\n{table}")));
    assert!(has(&found, "a second table"), "{found:?}");
    let found = problems(&text.replace("| T2 |", "  | T2 |"));
    assert!(has(&found, "a table line is indented"), "{found:?}");
    let found = problems(&text.replace(&table, ""));
    assert!(has(&found, "`## Test cases` holds no table"), "{found:?}");
}

#[test]
fn rows_have_seven_cells_and_a_delimiter_row() {
    let text = example("12.1");
    let found = problems(&text.replace("| T4 | AC3            |", "| T4 |"));
    assert!(has(&found, "cells; every row has seven"), "{found:?}");
    let found = problems(&text.replace("|----|", "|====|"));
    assert!(has(&found, "the delimiter row"), "{found:?}");
}

#[test]
fn ids_are_test_case_ids_or_a_hyphen() {
    let text = example("12.1");
    for (id, expected) in [
        ("t1", "is not a test case id"),
        ("T01", "is not a test case id"),
        ("T0", "is not a test case id"),
        ("—", "is not `-`"),
        ("--", "is not `-`"),
    ] {
        let found = problems(&text.replacen("| T1 |", &format!("| {id} |"), 1));
        assert!(has(&found, expected), "{id}: {found:?}");
    }
    let found = problems(&text.replacen("| T2 |", "| T1 |", 1));
    assert!(has(&found, "`T1` appears twice"), "{found:?}");
}

#[test]
fn covers_is_ids_separated_by_a_comma_and_a_space() {
    for (cell, ok) in [
        ("AC1", true),
        ("AC1, AC1.R2, AC3.T1", true),
        ("AC1, AC1", true),
        ("AC1,AC2", false),
        ("AC1 ,AC2", false),
        ("AC1; AC2", false),
        ("ac1", false),
        ("AC01", false),
        ("AC1.r2", false),
        ("AC1.R", false),
        ("AC1-R2", false),
        ("R2", false),
        ("", false),
    ] {
        assert_eq!(parse_covers(cell).is_ok(), ok, "{cell:?}");
    }
    assert_eq!(parse_covers("AC1, AC1").unwrap().len(), 1);
}

#[test]
fn a_test_path_is_relative_with_forward_slashes() {
    let text = example("12.1");
    for path in [
        "/tests/a.spec.ts",
        "C:/tests/a.spec.ts",
        "tests\\a.spec.ts",
        "tests/",
        "tests//a.spec.ts",
        "./tests/a.spec.ts",
        "tests/../a.spec.ts",
    ] {
        let found = problems(&text.replace("tests/orders/cancel.spec.ts", path));
        assert!(
            has(&found, "`test` is `new` or a path"),
            "{path}: {found:?}"
        );
    }
    let found = problems(&text.replacen("| new                           |", "|  |", 1));
    assert!(has(&found, "`test` is empty"), "{found:?}");
}

#[test]
fn a_dash_row_on_a_case_allows_its_criterion_by_its_other_cases() {
    // §6.5: `- | AC1.R3` with a row naming the other cases.
    valid(&with_header(
        "| id | covers | type | area | level | test | run |\n\
         |----|--------|------|------|-------|------|-----|\n\
         | T1 | AC1.R1, AC1.R2, AC1.R4 | api | orders | smoke | new | ci |\n\
         | -  | AC1.R3 | | | | left to the developer's tests | |\n",
    ));
}

#[test]
fn crlf_and_a_bom_round_trip() {
    let text = format!("\u{FEFF}{}", example("12.1").replace('\n', "\r\n"));
    let plan = valid(&text);
    assert_eq!(plan.to_text(), text);
    assert_eq!(
        plan.approval_digest(),
        valid(&example("12.1")).approval_digest()
    );
}

// --- retired rows (§6.6, D-24) ------------------------------------------------------

#[test]
fn contract_12_19_a_retired_row() {
    let plan = valid(&with_header(&example("12.19")));
    let ids: Vec<String> = plan.rows().iter().map(|row| row.id.to_string()).collect();
    assert_eq!(ids, ["T1", "T2", "T3", "T4"]);
    let retired = &plan.rows()[2];
    assert_eq!(retired.id, RowId::Retired(3));
    assert!(retired.covers.is_empty());
    assert_eq!(retired.test, "removed: AC1.R5 is no longer in the Plan");
    assert_eq!(retired.extends(), None);
}

#[test]
fn contract_12_20_a_retired_row_deleted_and_one_with_a_type_and_a_placeholder() {
    let found = problems(&with_header(&example("12.20")));
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(has(&found, "`T3` is out of sequence"), "{found:?}");
    assert!(
        has(&found, "stays in the table as a retired row"),
        "{found:?}"
    );
    assert!(
        has(
            &found,
            "`T4` is retired, as its `covers` is `-`, and runs no test, so its `type`"
        ),
        "{found:?}"
    );
    assert!(
        has(
            &found,
            "`T4` is retired, as its `covers` is `-`, and gives its reason"
        ),
        "{found:?}"
    );
}

const RETIRED_TABLE_HEAD: &str = "| id | covers | type | area | level | test | run |\n\
                                  |----|--------|------|------|-------|------|-----|\n";

#[test]
fn a_retired_row_with_an_empty_reason_is_refused() {
    let table = format!(
        "{RETIRED_TABLE_HEAD}| T1 | AC1.R1 | ui | orders | smoke | new | ci |\n| T2 | - | | | | | |\n"
    );
    let found = problems(&with_header(&table));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(has(&found, "`T2` is retired"), "{found:?}");
    assert!(
        has(&found, "gives its reason in the `test` cell"),
        "{found:?}"
    );
}

#[test]
fn a_retired_row_with_any_value_filled_is_refused() {
    for (cells, column) in [
        ("| ui | | |", "`type`"),
        ("| | orders | |", "`area`"),
        ("| | | smoke |", "`level`"),
    ] {
        let table = format!("{RETIRED_TABLE_HEAD}| T1 | - {cells} removed: AC1.R5 is gone | |\n");
        let found = problems(&with_header(&table));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            has(&found, &format!("so its {column} must be empty")),
            "{found:?}"
        );
    }
    let table = format!("{RETIRED_TABLE_HEAD}| T1 | - | | | | removed: AC1.R5 is gone | ci |\n");
    let found = problems(&with_header(&table));
    assert!(has(&found, "so its `run` must be empty"), "{found:?}");
}

#[test]
fn a_retired_row_counts_for_the_ids() {
    // Its id cannot be given again, and the next row follows it.
    let table = format!(
        "{RETIRED_TABLE_HEAD}| T1 | - | | | | removed: AC1.R5 is gone | |\n\
         | T1 | AC1.R1 | ui | orders | smoke | new | ci |\n"
    );
    let found = problems(&with_header(&table));
    assert!(has(&found, "`T1` appears twice"), "{found:?}");
    let table = format!(
        "{RETIRED_TABLE_HEAD}| T1 | - | | | | removed: AC1.R5 is gone | |\n\
         | -  | AC1.R3 | | | | covered by the locked tests | |\n\
         | T2 | AC1.R1 | ui | orders | smoke | new | ci |\n"
    );
    let plan = valid(&with_header(&table));
    assert_eq!(plan.rows()[0].id, RowId::Retired(1));
    assert_eq!(plan.rows()[2].id, RowId::Test(2));
}

#[test]
fn a_dash_in_covers_beside_other_ids_is_not_a_retired_row() {
    let table =
        format!("{RETIRED_TABLE_HEAD}| T1 | -, AC1.R1 | ui | orders | smoke | new | ci |\n");
    let found = problems(&with_header(&table));
    assert!(!found.is_empty());
    assert!(!has(&found, "is retired"), "{found:?}");
}

// --- `Approved-time` (§5, *new in 1.4.0*) -------------------------------------------

const TIME: &str = "2026-12-21T09:12:05Z";

/// Example 12.2's header, as a test plan approved before 1.4.0 wrote it.
fn approved_before_1_4_0() -> String {
    let approved = example("12.2").replace(&format!("Approved-time: {TIME}\n"), "");
    let body = &example("12.1")[header_of_12_1().len()..];
    format!("{approved}\n{body}")
}

#[test]
fn an_approved_test_plan_without_approved_time_is_still_approved_and_valid() {
    let text = approved_before_1_4_0();
    assert!(!text.contains("Approved-time"));
    let plan = valid(&text);
    assert_eq!(plan.header().status, Status::Approved);
    assert_eq!(plan.header().approved_time, None);
    assert_eq!(plan.header().approved_at.as_deref(), Some("2026-12-21"));
    // The required approval keys are still the three: none is missing.
    assert_eq!(APPROVAL_KEYS, [APPROVED_BY, APPROVED_AT, APPROVED_CHECKSUM]);
    assert!(
        !WRITTEN_BY_APPROVE
            .iter()
            .all(|key| APPROVAL_KEYS.contains(key))
    );
}

#[test]
fn approving_sets_approved_time_or_adds_it_after_approved_at() {
    let draft = valid(&example("12.1"));
    let digest = draft.approval_digest();
    let mut added = draft.clone();
    added
        .approve("rade", "2026-12-21", TIME, None, &digest)
        .unwrap();
    assert!(added.to_text().contains(&format!(
        "Approved-at: 2026-12-21\nApproved-time: {TIME}\nApproved-checksum:"
    )));
    assert_eq!(added.header().approved_time.as_deref(), Some(TIME));

    // A key already there, empty, is set in place: no second one.
    let with_key =
        example("12.1").replace("Approved-checksum:", "Approved-time:\r\nApproved-checksum:");
    let mut set = valid(&with_key);
    set.approve("rade", "2026-12-21", TIME, None, &digest)
        .unwrap();
    let text = set.to_text();
    assert_eq!(text.matches("Approved-time").count(), 1, "{text}");
    assert!(
        text.contains(&format!("Approved-time: {TIME}\r\n")),
        "{text}"
    );
    assert_eq!(valid(&text).header().approved_time.as_deref(), Some(TIME));

    // Only a UTC time in whole seconds is written.
    for bad in [
        "2026-12-21",
        "2026-12-21T09:12:05+01:00",
        "2026-12-21T09:12:05.5Z",
    ] {
        assert!(
            draft
                .clone()
                .approve("rade", "2026-12-21", bad, None, &digest)
                .is_err(),
            "{bad}"
        );
    }
}

#[test]
fn reset_to_draft_empties_approved_time_and_never_adds_it() {
    let mut approved = valid(&format!(
        "{}{}",
        example("12.2"),
        &example("12.1")[header_of_12_1().len() - 1..]
    ));
    assert_eq!(approved.header().approved_time.as_deref(), Some(TIME));
    approved.reset_to_draft();
    let text = approved.to_text();
    assert!(
        text.contains("Approved-at:\nApproved-time:\nApproved-checksum:\n"),
        "{text}"
    );
    let read = valid(&text);
    assert_eq!(read.header().status, Status::Draft);
    assert_eq!(read.header().approved_time, None);

    let mut old = valid(&approved_before_1_4_0());
    old.reset_to_draft();
    assert!(!old.to_text().contains("Approved-time"));
}

#[test]
fn approved_time_is_held_to_its_form_and_is_an_approval_value() {
    for bad in [
        "2026-12-21",
        "2026-12-21T09:12:05",
        "2026-12-21T09:12:05+00:00",
        "2026-12-21 09:12:05Z",
    ] {
        let text = example("12.1").replace(
            "Approved-checksum:",
            &format!("Approved-time: {bad}\nApproved-checksum:"),
        );
        let found = problems(&text);
        assert_eq!(found.len(), 1, "{bad}: {found:?}");
        assert!(
            has(&found, "`Approved-time` must be a time in UTC"),
            "{found:?}"
        );
    }
    // A draft that holds a value is not an error (§5.1), and the guard sees it.
    let text = example("12.1").replace(
        "Approved-checksum:",
        &format!("Approved-time: {TIME}\nApproved-checksum:"),
    );
    let checked = TestPlan::check(&text);
    assert!(checked.problems.is_empty(), "{:?}", checked.problems);
    assert!(
        checked
            .approval_values
            .iter()
            .any(|(key, value)| *key == APPROVED_TIME && value == TIME)
    );
}

// --- `## Open questions` and `Accepted-open-questions` (§6.7, §5, *new in 1.5.0*) ----

/// Example 12.1 with `## Open questions` holding `section`.
fn with_questions(section: &str) -> String {
    example("12.1").replace(
        "## Open questions\n- None.\n",
        &format!("## Open questions\n{section}"),
    )
}

#[test]
fn the_questions_are_read_from_their_section_only_with_their_lines() {
    let text = with_questions(
        "- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.\n\
         - Q: Does the history show who cancelled? Assumed: the customer only.\n",
    );
    let plan = valid(&text);
    let questions = plan.questions();
    assert_eq!(questions.len(), 2);
    let line = text
        .lines()
        .position(|l| l.starts_with("- Q: Is a refund"))
        .unwrap()
        + 1;
    assert_eq!(questions[0].line, line);
    assert!(questions[0].answered());
    assert_eq!(questions[1].line, line + 1);
    assert!(!questions[1].answered());
    assert_eq!(valid(&example("12.1")).questions(), []);
    let notes_only = example("12.1").replace(
        "- T3 extends",
        "- Q: in the notes, not a question? Assumed: yes.\n- T3 extends",
    );
    assert_eq!(valid(&notes_only).questions(), []);
}

#[test]
fn an_accepted_count_is_written_after_approved_time_emptied_and_reset() {
    let draft = valid(&example("12.1"));
    let digest = draft.approval_digest();
    let mut accepted = draft.clone();
    accepted
        .approve("rade", "2026-12-21", TIME, Some(2), &digest)
        .unwrap();
    let text = accepted.to_text();
    assert!(
        text.contains(&format!(
            "Approved-time: {TIME}\nAccepted-open-questions: 2\nApproved-checksum:"
        )),
        "{text}"
    );
    let read = valid(&text);
    assert_eq!(read.header().accepted_open_questions, Some(2));
    assert_eq!(read.approval_digest(), digest);

    // Approved again with nothing accepted: the count an earlier approval left is emptied,
    // and a test plan without the key gets none.
    let mut again = read.clone();
    again
        .approve("rade", "2026-12-22", TIME, None, &digest)
        .unwrap();
    assert!(again.to_text().contains("\nAccepted-open-questions:\n"));
    assert_eq!(again.header().accepted_open_questions, None);
    let mut none = draft.clone();
    none.approve("rade", "2026-12-21", TIME, Some(0), &digest)
        .unwrap();
    assert!(!none.to_text().contains("Accepted-open-questions"));

    // A refresh empties it, keeping the key.
    let mut reset = read;
    reset.reset_to_draft();
    assert!(reset.to_text().contains("\nAccepted-open-questions:\n"));
    assert_eq!(reset.header().accepted_open_questions, None);
}

#[test]
fn accepted_open_questions_is_held_to_its_form_and_guarded() {
    for bad in ["0", "02", "two", "-1"] {
        let text = example("12.1").replace(
            "Approved-checksum:",
            &format!("Accepted-open-questions: {bad}\nApproved-checksum:"),
        );
        let found = problems(&text);
        assert_eq!(found.len(), 1, "{bad}: {found:?}");
        assert!(
            has(&found, "`Accepted-open-questions` must be"),
            "{found:?}"
        );
    }
    assert!(WRITTEN_BY_APPROVE.contains(&ACCEPTED_OPEN_QUESTIONS));
    assert!(!APPROVAL_KEYS.contains(&ACCEPTED_OPEN_QUESTIONS));
}
