//! `invar done --results` on a Plan with a case table and a state diagram (#183,
//! `acceptance-lock.md` §10.5 and D-43): the real binary in a git repository with a
//! branch off `main`, the files locked by the real `acceptance lock` with a fake runner.

mod common;

use std::fmt::Write as _;

use common::{Project, stdout};
use predicates::str::contains;
use sha2::{Digest, Sha256};

const SPEC: &str = ".invar/plans/SHOP-214-cancel-order/spec.md";

const CONFIG: &str = "acceptance:\n  dir: tests/Acceptance\n  \
    run: [\"sh\", \"fake-runner.sh\", \"{report}\", \"{files}\"]\n";

const BODY: &str = "## Ticket\nSHOP-214 — Cancel an order.\n\n\
    ## Intent\nA customer can cancel an order while it is unpaid.\n\n\
    ## Scope\n`Orders` only.\n\n\
    ## Open questions / answers\nNone.\n\n\
    ## Rejected alternatives\nNone.\n\n\
    ## Acceptance criteria\n\n\
    - AC1: Given a cancelled order, when its owner opens it, then it shows when it was cancelled.\n\
    - AC2: Given an order, when its owner cancels it, then the response depends on its status:\n\n  \
    | case | status  | → response |\n  \
    |------|---------|------------|\n  \
    | R1   | pending | 200        |\n  \
    | R2   | paid    | 403        |\n\n\
    - AC3: Given an order, when its owner cancels it, then its status changes only as drawn:\n\n  \
    ```mermaid\n  stateDiagram-v2\n      pending --> cancelled: T1 cancel, unpaid\n  ```\n\n\
    ## Implementation context\n- AI_CONTEXT: controllers stay thin\n";

const A: &str = "tests/Acceptance/cancel_test.php";
const B: &str = "tests/Acceptance/show_test.php";

/// The tests of [`A`] and [`B`], by file and name, in the order of every report.
const TESTS: [(&str, &str); 4] = [
    (A, "it AC2.R1: cancels a pending order"),
    (A, "it AC2.R2: refuses a paid order"),
    (A, "it AC3.T1: pending becomes cancelled"),
    (B, "test_ac1_shows_when"),
];

/// A report with each of `tests` and its outcome: `""` passed, `"failure"` failed.
fn report(tests: &[((&str, &str), &str)]) -> String {
    let mut cases = String::new();
    for ((file, name), outcome) in tests {
        let inner = if outcome.is_empty() {
            String::new()
        } else {
            format!("<{outcome}>Failed asserting that false is true.</{outcome}>")
        };
        let _ = writeln!(
            cases,
            "<testcase name=\"{name}\" file=\"{file}\">{inner}</testcase>"
        );
    }
    format!("<testsuites><testsuite>\n{cases}</testsuite></testsuites>\n")
}

fn all(outcome: &str) -> Vec<((&'static str, &'static str), &str)> {
    TESTS.iter().map(|test| (*test, outcome)).collect()
}

/// `main`, then a branch with the approved Plan, its two test files locked by `lock`
/// from a red run, and all of it committed.
fn locked() -> Project {
    let project = Project::new(CONFIG);
    approve(&project);
    project.write("fake-runner.sh", "cp canned.xml \"$1\"\n");
    project.write(
        A,
        "<?php\n// invar-lock: SHOP-214\n\
         it('AC2.R1: cancels a pending order', fn () => expect(false)->toBeTrue());\n\
         it('AC2.R2: refuses a paid order', fn () => expect(false)->toBeTrue());\n\
         it('AC3.T1: pending becomes cancelled', fn () => expect(false)->toBeTrue());\n",
    );
    project.write(
        B,
        "<?php\n// invar-lock: SHOP-214\n\
         test('test_ac1_shows_when', fn () => expect(false)->toBeTrue());\n",
    );
    project.write("canned.xml", &report(&all("failure")));
    project
        .invar(&["acceptance", "lock", "SHOP-214"])
        .success()
        .stdout(contains("locked SHOP-214 2 file(s)"));
    assert!(
        project
            .read(A)
            .unwrap()
            .contains(" ac=AC2.R1,AC2.R2,AC3.T1\n")
    );
    project.commit_all("test(orders): lock SHOP-214's acceptance tests");
    project
}

/// The Plan, approved with `Acceptance: required`, the checksum from `invar hash`.
fn approve(project: &Project) {
    project.write("to-hash.txt", &format!("Acceptance: required\n{BODY}"));
    let checksum = stdout(&project.invar(&["hash", "to-hash.txt"]).success());
    std::fs::remove_file(project.root().join("to-hash.txt")).unwrap();
    project.write(
        SPEC,
        &format!(
            "---\nTicket: SHOP-214\nModule: orders\nStatus: approved\nApproved-by: rade\n\
             Approved-at: 2026-10-05\nApproved-checksum: {}\nAcceptance: required\n---\n\n{BODY}",
            checksum.trim()
        ),
    );
}

fn done(project: &Project) -> assert_cmd::assert::Assert {
    project.invar(&["done", "SHOP-214", "--results", "junit.xml"])
}

fn stderr(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).unwrap()
}

#[test]
fn every_id_passed_closes_the_cycle() {
    let project = locked();
    project.write("junit.xml", &report(&all("")));
    let closed = done(&project).success();
    assert_eq!(stderr(&closed), "");
    assert!(project.read(SPEC).is_none(), "the Plan is deleted");
}

#[test]
fn a_case_that_did_not_run_is_refused_by_its_id_and_nothing_is_deleted() {
    let project = locked();
    let mut ran = all("");
    ran.remove(1);
    project.write("junit.xml", &report(&ran));
    let refused = done(&project).failure();
    let message = stderr(&refused);
    assert!(
        message.contains(&format!(
            "{A}: AC2.R2: no test of this id from this file is in the results"
        )),
        "{message}"
    );
    assert!(!message.contains("AC2.R1"), "{message}");
    assert!(project.read(SPEC).is_some(), "nothing is deleted");
}

/// `text` with the lock line `// invar-lock: SHOP-214` locked by hand as 1.6.0 locked
/// it, with the list `ac=<list>`: the digest of `acceptance-lock.md` §4 over the file
/// without the line, then `ac=<list>`.
fn locked_before_1_7_0(text: &str, list: &str) -> String {
    let line = "// invar-lock: SHOP-214";
    let covered = format!("{}ac={list}\n", text.replacen(&format!("{line}\n"), "", 1));
    let digest: String = Sha256::digest(covered.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    text.replacen(line, &format!("{line} sha256:{digest} ac={list}"), 1)
}

#[test]
fn a_file_locked_before_cases_closes_with_the_compatibility_note() {
    // A file locked under 1.6.0 for AC2, whose test the token rule now reads as AC2.R1.
    let project = Project::new(CONFIG);
    approve(&project);
    const OLD: &str = "tests/Acceptance/old_test.php";
    project.write(
        OLD,
        &locked_before_1_7_0(
            "<?php\n// invar-lock: SHOP-214\n\
             test('test_ac2_r1_cancels_a_pending_order', fn () => expect(true)->toBeTrue());\n",
            "AC2",
        ),
    );
    project.commit_all("test(orders): a file locked before cases were recorded");
    project
        .invar(&["acceptance", "verify"])
        .success()
        .stdout("verified 1 locked file(s)\n");

    project.write(
        "junit.xml",
        &report(&[((OLD, "test_ac2_r1_cancels_a_pending_order"), "")]),
    );
    let closed = done(&project).success();
    assert_eq!(
        stderr(&closed),
        format!(
            "note: {OLD}: AC2 is counted from the tests that name AC2.R1: the file was \
             locked before cases and transitions were recorded. Locking it again records them\n"
        )
    );
    assert!(project.read(SPEC).is_none(), "the Plan is deleted");
}
