//! End-to-end: acceptance tests per case and transition (#183, `acceptance-lock.md` 1.7.0,
//! `test-results.md` 1.3.0). The real binary on a project whose Plan has a case table and a
//! state diagram, with a fake `run` command that copies a canned JUnit report: locked, then
//! verified with results, then run.

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use assert_cmd::assert::Assert;
use tempfile::TempDir;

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

const CANCEL: &str = "<?php\n// invar-lock: SHOP-214\n\
    it('AC2.R1: cancels a pending order', fn () => expect(false)->toBeTrue());\n\
    it('AC2.R2: refuses a paid order', fn () => expect(false)->toBeTrue());\n\
    it('AC3.T1: pending becomes cancelled', fn () => expect(false)->toBeTrue());\n";
const SHOW: &str = "<?php\n// invar-lock: SHOP-214\n\
    test('test_ac1_shows_when', fn () => expect(false)->toBeTrue());\n";

/// The test cases of both files, each `child` (`""` for passed).
fn report(children: [&str; 4]) -> String {
    let names = [
        (A, "it AC2.R1: cancels a pending order"),
        (A, "it AC2.R2: refuses a paid order"),
        (A, "it AC3.T1: pending becomes cancelled"),
        (B, "test_ac1_shows_when"),
    ];
    let cases: String = names
        .iter()
        .zip(children)
        .map(|((file, name), child)| {
            let inner = match child {
                "" => String::new(),
                "failure" => "<failure type=\"ExpectationFailedException\">Failed asserting \
                              that false is true.</failure>"
                    .to_owned(),
                other => format!("<{other}/>"),
            };
            format!("<testcase name=\"{name}\" file=\"{file}\">{inner}</testcase>\n")
        })
        .collect();
    format!("<testsuites><testsuite>\n{cases}</testsuite></testsuites>\n")
}

struct Project {
    dir: TempDir,
}

impl Project {
    fn new() -> Self {
        let project = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        project.write("invar.yaml", CONFIG);
        project.write("fake-runner.sh", "cp canned.xml \"$1\"\n");
        let checksum = project.hash_of(&format!("Acceptance: required\n{BODY}"));
        project.write(
            SPEC,
            &format!(
                "---\nTicket: SHOP-214\nModule: orders\nStatus: approved\nApproved-by: rade\n\
                 Approved-at: 2026-10-05\nApproved-checksum: {checksum}\n\
                 Acceptance: required\n---\n\n{BODY}"
            ),
        );
        project.write(A, CANCEL);
        project.write(B, SHOW);
        project
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    fn hash_of(&self, text: &str) -> String {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("to-hash.txt");
        fs::write(&file, text).unwrap();
        let output = Command::cargo_bin("invar")
            .unwrap()
            .arg("hash")
            .arg(&file)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn invar(&self, args: &[&str]) -> Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(self.root())
            .args(args)
            .assert()
    }
}

fn stdout_of(assert: &Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn stderr_of(assert: &Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).unwrap()
}

/// The `ac=` list on the lock line of `text`.
fn list(text: &str) -> &str {
    let after = text.split_once(" ac=").unwrap().1;
    after.split_whitespace().next().unwrap()
}

#[test]
fn a_plan_with_cases_and_a_diagram_is_locked_verified_and_run_per_id() {
    let project = Project::new();

    // Locked: every case and transition red, each file records the ids it covers.
    project.write("canned.xml", &report(["failure"; 4]));
    let locked = project.invar(&["acceptance", "lock", "SHOP-214"]).success();
    let out = stdout_of(&locked);
    assert!(out.ends_with("locked SHOP-214 2 file(s)\n"), "{out}");
    for id in ["AC1:", "AC2.R1:", "AC2.R2:", "AC3.T1:"] {
        assert!(out.contains(id), "{id}\n{out}");
    }
    assert_eq!(list(&project.read(A)), "AC2.R1,AC2.R2,AC3.T1");
    assert_eq!(list(&project.read(B)), "AC1");
    project
        .invar(&["acceptance", "verify"])
        .success()
        .stdout("verified 2 locked file(s)\n");

    // Verified with the team's report: green.
    project.write("junit.xml", &report(["", "", "", ""]));
    let verified = project
        .invar(&["acceptance", "verify", "--results", "junit.xml"])
        .success()
        .stdout("verified 2 locked file(s), and 4 locked test(s) passed\n");
    assert_eq!(stderr_of(&verified), "");

    // A report that left out one case is refused per id, and one that failed it too.
    project.write(
        "junit.xml",
        &report(["", "", "", ""]).replace(
            "<testcase name=\"it AC2.R2: refuses a paid order\" \
             file=\"tests/Acceptance/cancel_test.php\"></testcase>\n",
            "",
        ),
    );
    let partial = project
        .invar(&["acceptance", "verify", "--results", "junit.xml"])
        .failure()
        .stdout("");
    assert!(
        stderr_of(&partial).contains(&format!(
            "{A}: AC2.R2: no test of this id from this file is in the results"
        )),
        "{}",
        stderr_of(&partial)
    );

    // Run: one line per finest id of the Plan, and red names the case.
    project.write("canned.xml", &report(["", "failure", "", ""]));
    let run = project.invar(&["acceptance", "run", "SHOP-214"]).failure();
    assert_eq!(
        stdout_of(&run),
        format!(
            "AC1: passed\nAC2.R1: passed\nAC2.R2: not passed\n  {A}: `it AC2.R2: refuses a \
             paid order` (AC2.R2): failure: Failed asserting that false is true.\nAC3.T1: \
             passed\nacceptance: red SHOP-214\n"
        )
    );
    project.write("canned.xml", &report(["", "", "", ""]));
    let run = project.invar(&["acceptance", "run", "SHOP-214"]).success();
    assert_eq!(
        stdout_of(&run),
        "AC1: passed\nAC2.R1: passed\nAC2.R2: passed\nAC3.T1: passed\nacceptance: green \
         SHOP-214\n"
    );
}

#[test]
fn a_plain_criterion_test_on_a_criterion_with_cases_is_not_locked() {
    let project = Project::new();
    project.write(
        "canned.xml",
        &report(["failure"; 4]).replace(
            "it AC3.T1: pending becomes cancelled",
            "it AC3: the whole flow",
        ),
    );
    let refused = project
        .invar(&["acceptance", "lock", "SHOP-214"])
        .failure()
        .stdout("");
    let stderr = stderr_of(&refused);
    assert!(
        stderr.contains(
            "`it AC3: the whole flow` (AC3)\n    it names only AC3, which has cases or \
             transitions, so each test names one of them: AC3.T1"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("no test covers:\n  AC3.T1: pending → cancelled: cancel, unpaid"),
        "{stderr}"
    );
    // Nothing was written.
    assert_eq!(project.read(A), CANCEL);
    assert_eq!(project.read(B), SHOW);
}
