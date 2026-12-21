//! Tests for assembling the review input (M1-20). The command as a whole —
//! the refusals, the real git diff, the exit codes — is tested in
//! `tests/review_input.rs`.

use crate::context::{Binding, File, State};
use crate::format::plan::Plan;

use super::{
    Diff, FileStat, LockedFor, TestChanges, TestDiffs, TestFile, choose, locked_for, parse_numstat,
    under,
};
use crate::context::invariants::Invariants;
use crate::git::{ChangeKind, ChangedFile};

/// [`super::render`] for a project whose invariants have no ids, as before #158, and
/// with no `review.test_paths`, as before #185.
fn render(plan: &Plan, binding: &Binding, base: &str, diff: &Diff, tests: &Tests) -> String {
    super::render(
        plan,
        binding,
        &Invariants::None,
        base,
        diff,
        tests,
        &TestChanges::NotSet,
        &reviewed(),
    )
}

/// [`super::render`] with `changes`, nothing else of note.
fn render_tests(changes: &TestChanges) -> String {
    super::render(
        &plan(PLAN),
        &no_binding(),
        &Invariants::None,
        "main",
        &Diff::Full("diff --git a/x b/x\n".to_owned()),
        &NONE,
        changes,
        &reviewed(),
    )
}

/// The commit of every rendered example.
fn reviewed() -> super::Reviewed {
    super::Reviewed {
        commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        notes: Vec::new(),
    }
}
use crate::pr_body::acceptance::{Locked, LockedFile, Tests};

/// The fixture has no `Acceptance` value.
const NONE: Tests = Tests::NotRecorded;

const PLAN: &str = "\
---
Ticket: SHOP-214
Module: orders
Status: approved
Approved-by: rade
Approved-at: 2026-10-05
Approved-checksum: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
---

## Ticket
TICKET-TEXT-NOT-SHOWN

## Intent
Customers cancel unpaid orders.

## Scope
Only `app/Actions/Orders`.

## Open questions / answers
- Q: QUESTION-NOT-SHOWN A: yes

## Rejected alternatives
- REJECTED-NOT-SHOWN

## Acceptance criteria
- AC1: Given an unpaid order, when I cancel it, then it is cancelled.
- AC2: Given another team's order, when I cancel it, then the response is 404.

## Implementation context
- BUSINESS_CONTEXT invariant: every query is scoped to the team.
";

fn plan(text: &str) -> Plan {
    Plan::parse(text).unwrap()
}

fn no_binding() -> Binding {
    Binding { files: Vec::new() }
}

fn business(text: &str) -> Binding {
    Binding {
        files: vec![File {
            name: "BUSINESS_CONTEXT.md",
            label: "business rules the application must obey; binding",
            state: State::Loaded(text.to_owned()),
        }],
    }
}

fn in_order(haystack: &str, needles: &[&str]) -> bool {
    let positions: Vec<usize> = needles
        .iter()
        .map(|needle| {
            haystack
                .find(needle)
                .unwrap_or_else(|| panic!("no {needle:?} in:\n{haystack}"))
        })
        .collect();
    positions.windows(2).all(|pair| pair[0] < pair[1])
}

const PATCH: &str = "diff --git a/app/A.php b/app/A.php\n--- a/app/A.php\n+++ b/app/A.php\n@@ -1 +1 @@\n-old\n+new\n";

// --- what is shown, and in what order ------------------------------------------------

#[test]
fn the_four_sections_then_the_binding_context_then_the_diff() {
    let out = render(
        &plan(PLAN),
        &business("Every query is scoped to the team."),
        "main",
        &Diff::Full(PATCH.to_owned()),
        &NONE,
    );

    assert!(
        out.starts_with("=== invar review input: SHOP-214 ===\n"),
        "{out}"
    );
    assert!(out.contains("approved by rade on 2026-10-05"), "{out}");
    assert!(
        in_order(
            &out,
            &[
                "=== Plan: Intent ===",
                "Customers cancel unpaid orders.",
                "=== Plan: Scope ===",
                "=== Plan: Acceptance criteria ===",
                "then the response is 404.",
                "=== Plan: Implementation context ===",
                "=== invar: binding context ===",
                "Every query is scoped to the team.",
                "=== diff against main",
                "+new",
                "=== end of diff ===",
            ]
        ),
        "{out}"
    );
}

#[test]
fn what_explains_the_plan_rather_than_states_it_is_left_out() {
    let out = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &NONE);

    for absent in [
        "TICKET-TEXT-NOT-SHOWN",
        "QUESTION-NOT-SHOWN",
        "REJECTED-NOT-SHOWN",
        "Open questions",
        "Rejected alternatives",
        // Nothing of the decision log, whatever is in the project.
        "decision log",
    ] {
        assert!(!out.contains(absent), "{absent:?} in:\n{out}");
    }
}

#[test]
fn the_same_arguments_give_the_same_bytes() {
    let diff = Diff::Full(PATCH.to_owned());
    let binding = business("Rule.");
    let a = render(&plan(PLAN), &binding, "main", &diff, &NONE);
    let b = render(&plan(PLAN), &binding, "main", &diff, &NONE);
    assert_eq!(a, b);
}

#[test]
fn a_plan_checked_out_with_other_line_endings_gives_the_same_bytes() {
    let diff = Diff::Full(PATCH.to_owned());
    let lf = render(&plan(PLAN), &no_binding(), "main", &diff, &NONE);
    let crlf = render(
        &plan(&PLAN.replace('\n', "\r\n")),
        &no_binding(),
        "main",
        &diff,
        &NONE,
    );
    assert_eq!(lf, crlf);
}

#[test]
fn without_binding_context_there_is_no_binding_block() {
    let out = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &NONE);
    assert!(!out.contains("binding context ==="), "{out}");
}

#[test]
fn an_empty_diff_says_there_is_nothing_to_review() {
    let out = render(&plan(PLAN), &no_binding(), "develop", &Diff::Empty, &NONE);
    assert!(out.contains("=== diff against develop ==="), "{out}");
    assert!(out.contains("Nothing is committed on this branch"), "{out}");
    assert!(
        out.contains("=== end of diff ===\n\n=== Tests changed"),
        "{out}"
    );
}

#[test]
fn a_patch_without_a_final_newline_still_closes_on_its_own_line() {
    let out = render(
        &plan(PLAN),
        &no_binding(),
        "main",
        &Diff::Full("+new".to_owned()),
        &NONE,
    );
    assert!(out.contains("+new\n\n=== end of diff ===\n"), "{out}");
}

// --- the budget -----------------------------------------------------------------------

#[test]
fn a_patch_within_the_budget_is_shown_whole_and_one_character_over_is_not() {
    let size = PATCH.chars().count();
    assert_eq!(
        choose(PATCH.to_owned(), "", size),
        Diff::Full(PATCH.to_owned())
    );
    match choose(PATCH.to_owned(), "1\t1\tapp/A.php\n", size - 1) {
        Diff::Files {
            chars,
            budget,
            files,
        } => {
            assert_eq!((chars, budget), (size, size - 1));
            assert_eq!(files.len(), 1);
        }
        other => panic!("expected Files, got {other:?}"),
    }
}

#[test]
fn the_budget_counts_characters_not_bytes() {
    let patch = "+ć\n".repeat(10);
    assert_eq!(patch.chars().count(), 30);
    assert!(matches!(choose(patch, "", 30), Diff::Full(_)));
}

#[test]
fn a_blank_patch_is_empty() {
    assert_eq!(choose(String::new(), "", 10), Diff::Empty);
    assert_eq!(choose("\n".to_owned(), "", 10), Diff::Empty);
}

#[test]
fn over_the_budget_the_files_are_listed_and_the_patch_is_not() {
    let diff = Diff::Files {
        chars: 50_123,
        budget: 40_000,
        files: vec![
            FileStat {
                added: Some(12),
                deleted: Some(3),
                path: "app/Actions/Orders/CancelOrder.php".to_owned(),
            },
            FileStat {
                added: None,
                deleted: None,
                path: "public/logo.png".to_owned(),
            },
        ],
    };
    let out = render(&plan(PLAN), &no_binding(), "main", &diff, &NONE);

    assert!(
        out.contains("the diff is 50123 characters, over the budget of 40000"),
        "{out}"
    );
    assert!(out.contains("read the files you need"), "{out}");
    assert!(
        out.contains("\n+12 -3  app/Actions/Orders/CancelOrder.php\n"),
        "{out}"
    );
    assert!(out.contains("\nbinary  public/logo.png\n"), "{out}");
    assert!(
        out.contains("=== end of changed files ===\n\n=== Tests changed"),
        "{out}"
    );
}

#[test]
fn numstat_lines_are_read_with_binaries_and_renames() {
    let files = parse_numstat(
        "12\t3\tapp/A.php\n-\t-\tpublic/logo.png\n0\t0\tapp/{Old => New}/B.php\nnot a line\n",
    );
    assert_eq!(
        files,
        [
            FileStat {
                added: Some(12),
                deleted: Some(3),
                path: "app/A.php".to_owned(),
            },
            FileStat {
                added: None,
                deleted: None,
                path: "public/logo.png".to_owned(),
            },
            FileStat {
                added: Some(0),
                deleted: Some(0),
                path: "app/{Old => New}/B.php".to_owned(),
            },
        ]
    );
}

// --- `## Acceptance tests to change` (plan-header.md §6.5) -----------------------

fn with_tests_to_change(content: &str) -> String {
    PLAN.replacen(
        "## Implementation context\n",
        &format!("## Acceptance tests to change\n{content}\n## Implementation context\n"),
        1,
    )
}

#[test]
fn the_tests_to_change_come_right_after_the_criteria() {
    let text = with_tests_to_change("- tests/A.php — delete — no longer applies\n");
    let out = render(&plan(&text), &no_binding(), "main", &Diff::Empty, &NONE);
    assert!(
        out.contains(
            "is 404.\n\n\
             === Plan: Acceptance tests to change ===\n\n\
             - tests/A.php — delete — no longer applies\n\n\
             === Acceptance tests ===\n"
        ),
        "{out}"
    );
}

#[test]
fn nothing_is_written_when_the_section_is_absent_or_says_none() {
    let without = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &NONE);
    assert!(!without.contains("Acceptance tests to change"), "{without}");

    let none = with_tests_to_change("_none_\n");
    assert_eq!(
        render(&plan(&none), &no_binding(), "main", &Diff::Empty, &NONE),
        without
    );
}

// --- the locked acceptance tests (AT-14) --------------------------------------------

/// The lines of `=== Acceptance tests ===`, up to the next heading.
fn acceptance_section(out: &str) -> &str {
    let after = out.split_once("=== Acceptance tests ===\n\n").unwrap().1;
    after.split_once("\n\n=== ").unwrap().0
}

#[test]
fn the_acceptance_tests_come_after_the_criteria_and_before_the_context() {
    let out = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &NONE);
    assert!(
        in_order(
            &out,
            &[
                "=== Plan: Acceptance criteria ===",
                "=== Acceptance tests ===",
                "=== Plan: Implementation context ===",
            ]
        ),
        "{out}"
    );
}

#[test]
fn skipped_says_the_coders_own_tests_are_judged_as_before() {
    for tests in [Tests::Skipped, Tests::NotRecorded] {
        let out = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &tests);
        let section = acceptance_section(&out);
        assert!(section.starts_with("Acceptance: skipped\n\n"), "{section}");
        assert!(section.contains("Judge the coder's own tests, if any, as before"));
        assert!(section.contains("as information, not as a defect"));
    }
}

#[test]
fn required_lists_per_criterion_the_files_that_name_it() {
    let tests = Tests::Required(Locked {
        dir: "tests/Acceptance".to_owned(),
        files: vec![
            LockedFile {
                path: "tests/Acceptance/A.php".to_owned(),
                criteria: vec!["AC1".to_owned()],
                ids: vec!["AC1".to_owned()],
            },
            LockedFile {
                path: "tests/Acceptance/Helpers.php".to_owned(),
                criteria: Vec::new(),
                ids: Vec::new(),
            },
        ],
        unlocked: vec!["unlocked by the developer: tests/Acceptance/A.php (round 1)".to_owned()],
    });
    let out = render(&plan(PLAN), &no_binding(), "main", &Diff::Empty, &tests);
    let section = acceptance_section(&out);
    assert!(section.starts_with("Acceptance: required\n\n"), "{section}");
    assert!(section.contains("read the tests in each file"), "{section}");
    assert!(
        section.contains("`asserts`, `weaker` or `unrelated`"),
        "{section}"
    );
    assert!(
        section.contains("- AC1: tests/Acceptance/A.php\n- AC2: named by no locked file\n"),
        "{section}"
    );
    assert!(
        section.contains("Locked files that name no criterion:\n- tests/Acceptance/Helpers.php"),
        "{section}"
    );
    assert!(section.contains("read these with extra care"), "{section}");
    assert!(
        section.ends_with("- unlocked by the developer: tests/Acceptance/A.php (round 1)"),
        "{section}"
    );
}

#[test]
fn required_without_a_config_section_shows_no_files() {
    let out = render(
        &plan(PLAN),
        &no_binding(),
        "main",
        &Diff::Empty,
        &Tests::RequiredWithoutConfig,
    );
    let section = acceptance_section(&out);
    assert!(section.starts_with("Acceptance: required\n\n"), "{section}");
    assert!(section.contains("no `acceptance:` section"), "{section}");
    assert!(!section.contains("- AC1"), "{section}");
}

// --- tests changed on the branch (#185) ----------------------------------------------

fn tests_section(out: &str) -> &str {
    let at = out
        .find("=== Tests changed on the branch against main")
        .unwrap_or_else(|| panic!("no tests section in:\n{out}"));
    &out[at..]
}

fn file(kind: ChangeKind, path: &str, lines: Option<(u64, u64)>) -> TestFile {
    TestFile {
        change: ChangedFile {
            kind,
            path: path.to_owned(),
            old_path: None,
            lines,
        },
        locked: None,
    }
}

#[test]
fn the_tests_section_comes_last_after_the_diff() {
    let out = render_tests(&TestChanges::NotSet);
    assert!(in_order(
        &out,
        &[
            "=== end of diff ===",
            "=== Tests changed on the branch against main"
        ]
    ));
    assert!(
        out.ends_with("=== end of tests changed on the branch ===\n"),
        "{out}"
    );
}

#[test]
fn without_test_paths_the_reviewer_takes_the_tests_from_the_diff() {
    let out = render_tests(&TestChanges::NotSet);
    assert_eq!(
        tests_section(&out),
        "=== Tests changed on the branch against main — the files review.test_paths matches; \
         .invar/ left out ===\n\n\
         review.test_paths is not set in invar.yaml, so no file is picked out as a test: take \
         the test files from the diff of the branch, and say which ones you took.\n\n\
         === end of tests changed on the branch ===\n"
    );
}

#[test]
fn no_matching_file_is_said_in_one_line() {
    let out = render_tests(&TestChanges::Changed {
        files: Vec::new(),
        diffs: TestDiffs::Nothing,
    });
    assert!(
        tests_section(&out).contains(
            "===\n\nNo file matching review.test_paths changed on this branch.\n\n=== end"
        ),
        "{out}"
    );
}

#[test]
fn each_file_is_listed_with_its_status_and_marks_then_the_diffs() {
    let mut renamed = file(ChangeKind::Renamed, "tests/New.php", Some((1, 1)));
    renamed.change.old_path = Some("tests/Old.php".to_owned());
    let mut own = file(ChangeKind::Added, "tests/Acceptance/Mine.php", Some((9, 0)));
    own.locked = Some(LockedFor::Reviewed);
    let mut other = file(
        ChangeKind::Modified,
        "tests/Acceptance/Theirs.php",
        Some((1, 2)),
    );
    other.locked = Some(LockedFor::Other("SHOP-190".to_owned()));
    let changes = TestChanges::Changed {
        files: vec![
            own,
            other,
            file(ChangeKind::Deleted, "tests/Gone.php", Some((0, 5))),
            renamed,
            file(ChangeKind::Modified, "tests/fixture.png", None),
        ],
        diffs: TestDiffs::Full("diff --git a/tests/Gone.php b/tests/Gone.php\n-gone".to_owned()),
    };
    let out = render_tests(&changes);
    assert_eq!(
        tests_section(&out).split_once("===\n\n").unwrap().1,
        "added  tests/Acceptance/Mine.php — locked for SHOP-214, the ticket reviewed: judged \
         under the locked tests, not here\n\
         modified  tests/Acceptance/Theirs.php — locked for SHOP-190\n\
         deleted  tests/Gone.php\n\
         renamed  tests/Old.php → tests/New.php\n\
         modified  tests/fixture.png — binary\n\
         \n\
         diff --git a/tests/Gone.php b/tests/Gone.php\n-gone\n\
         \n\
         === end of tests changed on the branch ===\n"
    );
}

#[test]
fn over_the_budget_the_files_are_counted_and_the_diffs_left_out() {
    let changes = TestChanges::Changed {
        files: vec![
            file(ChangeKind::Modified, "tests/A.php", Some((3, 7))),
            file(ChangeKind::Added, "tests/b.bin", None),
        ],
        diffs: TestDiffs::Over {
            chars: 40_001,
            budget: 40_000,
        },
    };
    let out = render_tests(&changes);
    assert_eq!(
        tests_section(&out).split_once("===\n\n").unwrap().1,
        "+3 -7  modified  tests/A.php\n\
         binary  added  tests/b.bin — binary\n\
         \n\
         The diffs are 40001 characters, over the budget of 40000, so they are not included: \
         read the files you need from the repository.\n\
         \n\
         === end of tests changed on the branch ===\n"
    );
}

#[test]
fn only_files_locked_for_the_ticket_reviewed_leave_no_diffs() {
    let mut own = file(ChangeKind::Added, "tests/Acceptance/Mine.php", Some((9, 0)));
    own.locked = Some(LockedFor::Reviewed);
    let out = render_tests(&TestChanges::Changed {
        files: vec![own],
        diffs: TestDiffs::Nothing,
    });
    assert!(
        tests_section(&out).ends_with("not here\n\n=== end of tests changed on the branch ===\n"),
        "{out}"
    );
}

#[test]
fn a_lock_line_with_a_digest_marks_its_ticket() {
    let digest = "sha256:".to_owned() + &"a".repeat(64);
    let mine = format!("<?php\n// invar-lock: SHOP-214 {digest}\nit('AC1');\n");
    let theirs = format!("<?php\n// invar-lock: SHOP-190 {digest}\nit('AC1');\n");
    assert_eq!(
        locked_for(Some(mine.as_bytes()), "SHOP-214"),
        Some(LockedFor::Reviewed)
    );
    assert_eq!(
        locked_for(Some(theirs.as_bytes()), "SHOP-214"),
        Some(LockedFor::Other("SHOP-190".to_owned()))
    );
    // A pending line, no line, no file, and a file that is not UTF-8 mark nothing.
    assert_eq!(
        locked_for(Some(b"<?php\n// invar-lock: SHOP-214\n"), "SHOP-214"),
        None
    );
    assert_eq!(locked_for(Some(b"<?php\nit('AC1');\n"), "SHOP-214"), None);
    assert_eq!(locked_for(None, "SHOP-214"), None);
    assert_eq!(locked_for(Some(&[0xff, 0xfe]), "SHOP-214"), None);
}

#[test]
fn a_path_is_under_the_acceptance_dir_only_inside_it() {
    assert!(under("tests/Acceptance/A.php", "tests/Acceptance"));
    assert!(under("tests/Acceptance/A.php", "./tests/Acceptance/"));
    assert!(under("tests/Acceptance/deep/A.php", "tests/Acceptance"));
    assert!(!under("tests/AcceptanceOld/A.php", "tests/Acceptance"));
    assert!(!under("tests/A.php", "tests/Acceptance"));
    assert!(under("A.php", "."));
}
