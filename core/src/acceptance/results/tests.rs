//! Tests for the results check (`acceptance-lock.md` §10.5), on test cases built by
//! hand. `tests/acceptance_results.rs` runs the commands on real reports.

use crate::format::junit::{Criterion as Token, Outcome, TestCase};
use crate::format::plan::Criterion;

use super::{LockedFile, check};

const DIR: &str = "tests/Acceptance";
const A: &str = "tests/Acceptance/a_test.php";
const B: &str = "tests/Acceptance/b_test.php";

fn locked(paths: &[&str]) -> Vec<LockedFile> {
    paths
        .iter()
        .map(|path| LockedFile {
            path: (*path).to_owned(),
            ticket: "SHOP-214".to_owned(),
            criteria: None,
        })
        .collect()
}

/// One file, locked with the list `ids`.
fn listed(path: &str, ids: &[&str]) -> LockedFile {
    LockedFile {
        path: path.to_owned(),
        ticket: "SHOP-214".to_owned(),
        criteria: Some(ids.iter().map(|id| (*id).to_owned()).collect()),
    }
}

fn case(file: &str, name: &str, outcome: Outcome) -> TestCase {
    let ids = crate::format::junit::ids(name);
    TestCase {
        name: name.to_owned(),
        file: file.to_owned(),
        outcome,
        criterion: match ids.as_slice() {
            [] => Token::None,
            [one] => Token::One(one.clone()),
            _ => Token::Several(ids.clone()),
        },
        failure_type: (outcome != Outcome::Passed).then(|| "Type".to_owned()),
        message: (outcome != Outcome::Passed).then(|| "\n  first line\nsecond line".to_owned()),
    }
}

fn criteria(ids: &[&str]) -> Vec<Criterion> {
    ids.iter()
        .map(|id| Criterion {
            id: (*id).to_owned(),
            text: format!("the text of {id}"),
            invariants: Vec::new(),
            cases: Vec::new(),
            transitions: Vec::new(),
            diagrams: Vec::new(),
        })
        .collect()
}

#[test]
fn every_locked_test_passed_is_green() {
    let results = check(
        DIR,
        &locked(&[A, B]),
        &[
            case(A, "it AC1 cancels", Outcome::Passed),
            case(B, "it AC2 refuses", Outcome::Passed),
        ],
    );
    assert!(results.green());
    assert!(results.problems().is_empty());
    assert!(results.green_for(&criteria(&["AC1", "AC2"])));
}

#[test]
fn failure_error_and_skipped_are_each_not_passed() {
    for outcome in [Outcome::Failure, Outcome::Error, Outcome::Skipped] {
        let results = check(DIR, &locked(&[A]), &[case(A, "it AC1 cancels", outcome)]);
        assert!(!results.green(), "{outcome:?}");
        let problems = results.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        // The file, the test, the criterion, the outcome and the first line of the message.
        assert!(
            problems[0].starts_with(&format!("{A}: `it AC1 cancels` (AC1): ")),
            "{problems:?}"
        );
        assert!(problems[0].ends_with(": first line"), "{problems:?}");
    }
}

#[test]
fn a_locked_file_with_no_test_case_is_not_run() {
    let results = check(DIR, &locked(&[A, B]), &[case(A, "it AC1", Outcome::Passed)]);
    assert!(!results.green());
    assert_eq!(results.not_run, vec![B.to_owned()]);
    let problems = results.problems();
    assert!(problems[0].starts_with(&format!("{B}: not run by your test suite")));
    assert!(problems[0].contains("Add tests/Acceptance to a test suite"));
}

#[test]
fn a_test_passed_once_and_failed_once_is_not_passed_whichever_came_first() {
    for outcomes in [
        [Outcome::Failure, Outcome::Passed],
        [Outcome::Passed, Outcome::Failure],
    ] {
        let cases: Vec<TestCase> = outcomes
            .iter()
            .map(|outcome| case(A, "it AC1", *outcome))
            .collect();
        let results = check(DIR, &locked(&[A]), &cases);
        assert!(!results.green(), "{outcomes:?}");
        assert_eq!(results.tests.len(), 1, "one test, two occurrences");
        let problems = results.problems();
        assert!(
            problems[0].contains("passed in one run and failure in another"),
            "{problems:?}"
        );
        assert!(problems[0].contains("only on a retry is not accepted"));
    }
    // Twice green is green.
    let twice = [
        case(A, "it AC1", Outcome::Passed),
        case(A, "it AC1", Outcome::Passed),
    ];
    assert!(check(DIR, &locked(&[A]), &twice).green());
}

#[test]
fn test_cases_of_files_that_are_not_locked_are_ignored() {
    let results = check(
        DIR,
        &locked(&[A]),
        &[
            case(A, "it AC1", Outcome::Passed),
            case("tests/Feature/x_test.php", "it fails", Outcome::Failure),
            case(B, "it AC2 pending", Outcome::Error),
        ],
    );
    assert!(results.green(), "{:?}", results.problems());
    assert_eq!(results.tests.len(), 1);
}

#[test]
fn every_problem_is_listed_files_first() {
    let results = check(
        DIR,
        &locked(&[A, B]),
        &[
            case(A, "it AC1", Outcome::Failure),
            case(A, "it AC2", Outcome::Skipped),
            case(A, "no token", Outcome::Error),
        ],
    );
    let problems = results.problems();
    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(problems[0].starts_with(&format!("{B}: not run")));
    assert!(problems[1].contains("(AC1): failure"));
    assert!(problems[2].contains("(AC2): skipped"));
    assert!(problems[3].contains("`no token` (no criterion id): error"));
}

#[test]
fn a_message_with_no_text_shows_its_type() {
    let mut failed = case(A, "it AC1", Outcome::Failure);
    failed.message = None;
    let results = check(DIR, &locked(&[A]), &[failed]);
    assert!(results.problems()[0].ends_with("(AC1): failure: Type"));
}

#[test]
fn render_says_each_criterion_then_the_line_to_key_on() {
    let green = check(
        DIR,
        &locked(&[A]),
        &[
            case(A, "it AC1", Outcome::Passed),
            case(A, "it AC2", Outcome::Passed),
        ],
    );
    assert_eq!(
        green.render("SHOP-214", &criteria(&["AC1", "AC2"])),
        "AC1: passed\nAC2: passed\nacceptance: green SHOP-214\n"
    );

    let red = check(
        DIR,
        &locked(&[A, B]),
        &[
            case(A, "it AC1", Outcome::Passed),
            case(A, "it AC2", Outcome::Failure),
        ],
    );
    let out = red.render("SHOP-214", &criteria(&["AC1", "AC2", "AC3"]));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "AC1: passed");
    assert_eq!(lines[1], "AC2: not passed");
    assert_eq!(
        lines[2],
        format!("  {A}: `it AC2` (AC2): failure: first line")
    );
    assert_eq!(lines[3], "AC3: not passed");
    assert_eq!(lines[4], "  no test of AC3 ran");
    assert_eq!(lines[5], "not passed, and of no id of the Plan:");
    assert!(lines[6].starts_with(&format!("  {B}: not run by your test suite")));
    assert_eq!(lines.last(), Some(&"acceptance: red SHOP-214"));
}

#[test]
fn a_criterion_no_test_ran_is_red_even_when_every_test_passed() {
    let results = check(DIR, &locked(&[A]), &[case(A, "it AC1", Outcome::Passed)]);
    assert!(results.green());
    assert!(!results.green_for(&criteria(&["AC1", "AC2"])));
    let out = results.render("SHOP-214", &criteria(&["AC1", "AC2"]));
    assert!(out.ends_with("AC2: not passed\n  no test of AC2 ran\nacceptance: red SHOP-214\n"));
}

#[test]
fn every_criterion_a_line_lists_needs_a_test_of_that_file_in_the_results() {
    let files = [listed(A, &["AC1", "AC2"])];
    let partial = check(DIR, &files, &[case(A, "it AC1: cancels", Outcome::Passed)]);
    assert!(!partial.green());
    assert_eq!(partial.missing, vec![(A.to_owned(), "AC2".to_owned())]);
    assert_eq!(
        partial.problems(),
        vec![format!(
            "{A}: AC2: no test of this id from this file is in the results"
        )]
    );
    assert!(partial.notes().is_empty());

    // A test of AC2 from another file does not count for this one.
    let elsewhere = check(
        DIR,
        &[listed(A, &["AC1", "AC2"]), listed(B, &["AC2"])],
        &[
            case(A, "it AC1", Outcome::Passed),
            case(B, "it AC2", Outcome::Passed),
        ],
    );
    assert_eq!(elsewhere.missing, vec![(A.to_owned(), "AC2".to_owned())]);

    let whole = check(
        DIR,
        &files,
        &[
            case(A, "it AC1", Outcome::Passed),
            case(A, "it AC2", Outcome::Passed),
        ],
    );
    assert!(whole.green(), "{:?}", whole.problems());
}

#[test]
fn a_file_that_did_not_run_is_said_once_and_not_per_criterion() {
    let results = check(DIR, &[listed(A, &["AC1", "AC2"])], &[]);
    assert_eq!(results.not_run, vec![A.to_owned()]);
    assert!(results.missing.is_empty());
    assert_eq!(results.problems().len(), 1);
}

#[test]
fn a_file_with_no_list_gets_a_note_and_the_rule_of_before() {
    let results = check(DIR, &locked(&[A]), &[case(A, "it AC1", Outcome::Passed)]);
    assert!(results.green());
    let notes = results.notes();
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].starts_with(&format!("{A}: locked before the criteria")),
        "{notes:?}"
    );
}

// --- per case and transition (1.7.0, D-42, D-43, D-45) ------------------------------

/// The Plan of `crate::acceptance::ids` tests: AC1; AC2 with R1 and R2; AC3 with T1.
fn cases_plan() -> Vec<Criterion> {
    crate::acceptance::ids::tests::criteria(crate::acceptance::ids::tests::PLAN)
}

#[test]
fn every_case_a_line_lists_needs_its_own_test_of_that_file() {
    let files = [listed(A, &["AC1", "AC2.R1", "AC2.R2", "AC3.T1"])];
    let partial = check(
        DIR,
        &files,
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
            case(A, "it AC-3-T1", Outcome::Passed),
        ],
    );
    assert!(!partial.green());
    assert_eq!(
        partial.problems(),
        vec![format!(
            "{A}: AC2.R2: no test of this id from this file is in the results"
        )]
    );
    // A test of AC2.R1 is not one of AC2.R2, nor of AC2.
    assert!(partial.notes().is_empty());
}

#[test]
fn a_line_locked_before_cases_counts_a_case_test_for_its_criterion_with_a_note() {
    // `ac=AC1,AC2` from before 1.7.0, for tests the token rule now reads as cases (D-43).
    let files = [listed(A, &["AC1", "AC2"])];
    let results = check(
        DIR,
        &files,
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
            case(A, "test_ac2_r2", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
        ],
    );
    assert!(results.green(), "{:?}", results.problems());
    assert_eq!(
        results.notes(),
        vec![format!(
            "{A}: AC2 is counted from the tests that name AC2.R1, AC2.R2: the file was locked \
             before cases and transitions were recorded. Locking it again records them"
        )]
    );
    // A failing case test still fails the file.
    let red = check(
        DIR,
        &files,
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Failure),
        ],
    );
    assert!(!red.green());
    assert_eq!(
        red.problems(),
        vec![format!("{A}: `test_ac2_r1` (AC2.R1): failure: first line")]
    );
}

#[test]
fn a_line_whose_criteria_are_named_as_written_gets_no_note() {
    // A new `ac=AC1` for a criterion with no cases: nothing was counted, so no note.
    let results = check(
        DIR,
        &[listed(A, &["AC1"])],
        &[case(A, "test_ac1", Outcome::Passed)],
    );
    assert!(results.green());
    assert!(results.notes().is_empty());
    // A case id is never counted for another case, nor for a criterion it is not of.
    let results = check(
        DIR,
        &[listed(A, &["AC1", "AC2.R1"])],
        &[
            case(A, "test_ac1_r1", Outcome::Passed),
            case(A, "test_ac2_r2", Outcome::Passed),
        ],
    );
    assert_eq!(results.missing, vec![(A.to_owned(), "AC2.R1".to_owned())]);
}

#[test]
fn run_says_each_finest_id_of_the_plan_and_no_line_for_a_criterion_with_cases() {
    let results = check(
        DIR,
        &[listed(A, &["AC1", "AC2.R1", "AC2.R2", "AC3.T1"])],
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
            case(A, "it AC2.R2 refuses", Outcome::Failure),
            case(A, "it AC3.T1 cancels", Outcome::Passed),
        ],
    );
    assert_eq!(
        results.render("SHOP-214", &cases_plan()),
        format!(
            "AC1: passed\nAC2.R1: passed\nAC2.R2: not passed\n  {A}: `it AC2.R2 refuses` \
             (AC2.R2): failure: first line\nAC3.T1: passed\nacceptance: red SHOP-214\n"
        )
    );
    let green = check(
        DIR,
        &[listed(A, &["AC1", "AC2.R1", "AC2.R2", "AC3.T1"])],
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Passed),
            case(A, "test_ac2_r2", Outcome::Passed),
            case(A, "test_ac3_t1", Outcome::Passed),
        ],
    );
    assert!(green.green_for(&cases_plan()));
    assert!(
        green
            .render("SHOP-214", &cases_plan())
            .ends_with("AC3.T1: passed\nacceptance: green SHOP-214\n")
    );
}

#[test]
fn run_says_a_case_no_test_ran_and_one_skipped_as_any_other() {
    let results = check(
        DIR,
        &[listed(A, &["AC1", "AC2.R1", "AC3.T1"])],
        &[
            case(A, "test_ac1", Outcome::Passed),
            case(A, "test_ac2_r1", Outcome::Skipped),
            case(A, "test_ac3_t1", Outcome::Passed),
        ],
    );
    let out = results.render("SHOP-214", &cases_plan());
    assert!(
        out.contains(&format!(
            "AC2.R1: not passed\n  {A}: `test_ac2_r1` (AC2.R1): skipped: first line\n\
             AC2.R2: not passed\n  no test of AC2.R2 ran\n"
        )),
        "{out}"
    );
    assert!(out.ends_with("acceptance: red SHOP-214\n"), "{out}");
}
