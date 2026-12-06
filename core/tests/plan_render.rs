//! End-to-end tests for `invar plan render --json` (`contracts/formats/plan-render.md`):
//! the real binary in throwaway projects, its bytes pinned under `tests/snapshots/`.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use assert_cmd::assert::Assert;
use tempfile::TempDir;

const DIR: &str = ".invar/plans/SHOP-214-cancel-order";
const SPEC: &str = ".invar/plans/SHOP-214-cancel-order/spec.md";

const CONFIG: &str = "acceptance:\n  dir: tests/Acceptance\n  \
    run: [\"sh\", \"fake-runner.sh\", \"{report}\", \"{files}\"]\n";

const BUSINESS: &str = "<!-- invar-context: v1 -->\n# BUSINESS_CONTEXT.md\n\n## Invariants\n\n\
    - INV-1: A paid order is never cancelled; it goes through the refund flow.\n\
    - INV-2: Every query on team data is scoped to the current team.\n";

/// A Plan with no case or diagram.
const PLAIN: &str = "## Ticket\nSHOP-214 — Cancel an unpaid order.\n\n\
    ## Intent\nA customer can cancel an order they have not paid for.\n\n\
    ## Scope\n- app/Actions/CancelOrder.php\n\n\
    ## Open questions / answers\nNone.\n\n\
    ## Rejected alternatives\nNone.\n\n\
    ## Acceptance criteria\n\n\
    - AC1: Given an unpaid order, when its owner cancels it, then it is cancelled.\n\
    - AC2 (INV-1): Given a paid order, when its owner cancels it, then it is refused.\n\n\
    ## Implementation context\n- AI_CONTEXT: controllers stay thin\n\
    - BUSINESS_CONTEXT INV-1: a paid order is refused before anything changes\n";

/// A Plan with a criterion on its own, a case table citing an invariant, and a diagram.
const CASES: &str = "## Ticket\nSHOP-214 — Cancel an order.\n\n\
    ## Intent\nA customer can cancel an order while it is unpaid.\n\n\
    ## Scope\n- app/Actions/CancelOrder.php\n\n\
    ## Open questions / answers\nNone.\n\n\
    ## Rejected alternatives\nNone.\n\n\
    ## Acceptance criteria\n\n\
    - AC1: Given a cancelled order, when its owner opens it, then it shows when it was cancelled.\n\
    - AC2: Given an order, when its owner cancels it, then the response depends on its status:\n\n  \
    | case | status  | inv   | → response |\n  \
    |------|---------|-------|------------|\n  \
    | R1   | pending |       | 200        |\n  \
    | R2   | paid    | INV-1 | 403        |\n\n\
    - AC3: Given an order, when its owner cancels it, then its status changes only as drawn:\n\n  \
    ```mermaid\n  stateDiagram-v2\n      [*] --> pending\n      \
    pending --> cancelled: T1 cancel, unpaid\n  ```\n\n\
    ## Implementation context\n- AI_CONTEXT: controllers stay thin\n\
    - BUSINESS_CONTEXT INV-1: a paid order is refused before anything changes\n";

struct Project {
    dir: TempDir,
}

impl Project {
    fn new(config: &str) -> Self {
        let project = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        project.write("invar.yaml", config);
        project.write("BUSINESS_CONTEXT.md", BUSINESS);
        project
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn invar(&self, args: &[&str]) -> Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(self.root())
            .args(args)
            .assert()
    }

    fn render(&self, extra: &[&str]) -> Assert {
        let mut args = vec!["plan", "render", "SHOP-214", "--json"];
        args.extend_from_slice(extra);
        self.invar(&args)
    }

    fn hash_of(&self, text: &str) -> String {
        self.write("to-hash.txt", text);
        let out = stdout(&self.invar(&["hash", "to-hash.txt"]).success());
        fs::remove_file(self.root().join("to-hash.txt")).unwrap();
        out.trim().to_owned()
    }

    fn draft(&self, body: &str) {
        self.write(
            SPEC,
            &format!(
                "---\nTicket: SHOP-214\nModule: orders\nStatus: draft\nApproved-by:\n\
                 Approved-at:\nApproved-checksum:\n---\n\n{body}"
            ),
        );
    }

    /// `body` approved by rade with `Acceptance: required`, as `plan approve` records it.
    fn approve(&self, body: &str) {
        let checksum = self.hash_of(&format!("Acceptance: required\n{body}"));
        self.write(
            SPEC,
            &format!(
                "---\nTicket: SHOP-214\nModule: orders\nStatus: approved\nApproved-by: rade\n\
                 Approved-at: 2026-10-05\nApproved-checksum: {checksum}\n\
                 Acceptance: required\n---\n\n{body}"
            ),
        );
    }
}

fn stdout(assert: &Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn stderr(assert: &Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).unwrap()
}

/// Compare with `tests/snapshots/<name>`; `INVAR_BLESS_SNAPSHOTS=1` writes it.
fn assert_snapshot(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("INVAR_BLESS_SNAPSHOTS").is_some() {
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "cannot read the snapshot {} ({err}); run with INVAR_BLESS_SNAPSHOTS=1 to write it",
            path.display()
        )
    });
    assert_eq!(actual, expected, "the output differs from {name}");
}

/// The body rebuilt from the render (plan-render.md §4.4): the preamble, then each
/// section as `## <heading>\n`, its text and what follows it.
fn rebuilt(json: &str) -> String {
    let render: serde_json::Value = serde_json::from_str(json).unwrap();
    let mut body = render["preamble"].as_str().unwrap().to_owned();
    for section in render["sections"].as_array().unwrap() {
        body.push_str("## ");
        body.push_str(section["heading"].as_str().unwrap());
        body.push('\n');
        body.push_str(section["text"].as_str().unwrap());
        body.push_str(section["after"].as_str().unwrap());
    }
    body
}

/// The render of the Plan in `project` holds every byte the checksum covers: the body
/// rebuilt from it gives `checksum.current`, the approval digest of the Plan now, and for
/// a file with LF line endings and no trailing whitespace it is the body's bytes too.
fn assert_rebuilds(project: &Project, json: &str) {
    let body = rebuilt(json);
    let render: serde_json::Value = serde_json::from_str(json).unwrap();
    let covered = match render["acceptance"].as_str() {
        Some(value) => format!("Acceptance: {value}\n{body}"),
        None => body.clone(),
    };
    assert_eq!(
        project.hash_of(&covered),
        render["checksum"]["current"].as_str().unwrap(),
        "the rebuilt body is not what the checksum covers:\n{body}"
    );
    let text = fs::read_to_string(project.root().join(SPEC)).unwrap();
    if !text.contains('\r') {
        let after_header = text.splitn(3, "---\n").nth(2).unwrap();
        assert_eq!(body, after_header.trim_start_matches('\n'));
    }
}

/// The value of `"key": ` on its first line in `json`.
fn first(json: &str, key: &str) -> String {
    let marker = format!("\"{key}\": ");
    let line = json.lines().find(|line| line.contains(&marker)).unwrap();
    line.split_once(&marker)
        .unwrap()
        .1
        .trim_end_matches(',')
        .to_owned()
}

// --- the four states and the shapes ---------------------------------------------

#[test]
fn a_draft() {
    let project = Project::new(CONFIG);
    project.draft(PLAIN);
    let json = stdout(&project.render(&[]).success().stderr(""));
    assert_eq!(first(&json, "state"), "\"draft\"");
    assert_rebuilds(&project, &json);
    assert_snapshot("plan-render-draft.json", &json);
}

#[test]
fn an_approved_plan() {
    let project = Project::new(CONFIG);
    project.approve(PLAIN);
    let json = stdout(&project.render(&[]).success().stderr(""));
    assert_eq!(first(&json, "state"), "\"approved\"");
    assert_eq!(first(&json, "recorded"), first(&json, "current"));
    assert_rebuilds(&project, &json);
    assert_snapshot("plan-render-approved.json", &json);
}

#[test]
fn a_plan_changed_after_approval() {
    let project = Project::new(CONFIG);
    project.approve(PLAIN);
    let spec = project.root().join(SPEC);
    let text = fs::read_to_string(&spec)
        .unwrap()
        .replace("then it is cancelled.", "then it is cancelled at once.");
    fs::write(&spec, text).unwrap();
    let json = stdout(&project.render(&[]).success().stderr(""));
    assert_eq!(first(&json, "state"), "\"changed after approval\"");
    assert_ne!(first(&json, "recorded"), first(&json, "current"));
    assert_rebuilds(&project, &json);
    assert_snapshot("plan-render-changed.json", &json);
}

#[test]
fn a_plan_with_cases_and_a_diagram() {
    let project = Project::new(CONFIG);
    project.draft(CASES);
    let json = stdout(&project.render(&[]).success().stderr(""));
    assert!(json.contains("\"id\": \"AC2.R2\""), "{json}");
    assert!(json.contains("\"id\": \"AC3.T1\""), "{json}");
    assert!(
        json.contains(
            "\"source\": \"stateDiagram-v2\\n    [*] --> pending\\n    pending --> cancelled: \
             T1 cancel, unpaid\""
        ),
        "{json}"
    );
    assert_rebuilds(&project, &json);
    assert_snapshot("plan-render-cases.json", &json);
}

/// The cases Plan approved, its files locked by the real `acceptance lock` from a red run.
fn locked_with_cases() -> Project {
    let project = Project::new(CONFIG);
    project.approve(CASES);
    project.write("fake-runner.sh", "cp canned.xml \"$1\"\n");
    project.write(
        "tests/Acceptance/cancel_test.php",
        "<?php\n// invar-lock: SHOP-214\n\
         it('AC2.R1: cancels a pending order', fn () => expect(false)->toBeTrue());\n\
         it('AC2.R2: refuses a paid order', fn () => expect(false)->toBeTrue());\n\
         it('AC3.T1: pending becomes cancelled', fn () => expect(false)->toBeTrue());\n",
    );
    project.write(
        "tests/Acceptance/show_test.php",
        "<?php\n// invar-lock: SHOP-214\n\
         test('test_ac1_shows_when', fn () => expect(false)->toBeTrue());\n",
    );
    project.write(
        "canned.xml",
        &report(&[("failure", "failure", "failure", "failure")]),
    );
    project.invar(&["acceptance", "lock", "SHOP-214"]).success();
    project
}

/// A report of the four tests, each `""` for passed or the name of its outcome.
fn report(outcomes: &[(&str, &str, &str, &str)]) -> String {
    let names = [
        (
            "tests/Acceptance/cancel_test.php",
            "it AC2.R1: cancels a pending order",
        ),
        (
            "tests/Acceptance/cancel_test.php",
            "it AC2.R2: refuses a paid order",
        ),
        (
            "tests/Acceptance/cancel_test.php",
            "it AC3.T1: pending becomes cancelled",
        ),
        ("tests/Acceptance/show_test.php", "test_ac1_shows_when"),
    ];
    let mut cases = String::new();
    for (a, b, c, d) in outcomes {
        for ((file, name), outcome) in names.iter().zip([a, b, c, d]) {
            if *outcome == "absent" {
                continue;
            }
            let inner = if outcome.is_empty() {
                String::new()
            } else {
                format!("<{outcome}>Failed asserting that false is true.</{outcome}>")
            };
            cases.push_str(&format!(
                "<testcase name=\"{name}\" file=\"{file}\">{inner}</testcase>\n"
            ));
        }
    }
    format!("<testsuites><testsuite>\n{cases}</testsuite></testsuites>\n")
}

#[test]
fn a_plan_with_results() {
    let project = locked_with_cases();
    // AC2.R2 fails, AC3.T1 did not run, the rest passed.
    project.write("junit.xml", &report(&[("", "failure", "absent", "")]));
    let json = stdout(
        &project
            .render(&["--results", "junit.xml"])
            .success()
            .stderr(""),
    );
    for (id, result) in [
        ("AC1", "passed"),
        ("AC2.R1", "passed"),
        ("AC2.R2", "not passed"),
        ("AC3.T1", "not run"),
    ] {
        let after = json.split_once(&format!("\"id\": \"{id}\"")).unwrap().1;
        assert_eq!(first(after, "result"), format!("\"{result}\""), "{id}");
    }
    assert_rebuilds(&project, &json);
    assert_snapshot("plan-render-results.json", &json);
    // Without `--results` the same project has no result anywhere.
    let plain = stdout(&project.render(&[]).success());
    assert!(!plain.contains("\"result\": \""), "{plain}");
    assert!(plain.contains("\"tests\": [\n            \"tests/Acceptance/cancel_test.php\""));
}

#[test]
fn reports_that_hold_nothing_of_the_ticket_make_every_id_not_run() {
    let project = locked_with_cases();
    project.write("junit.xml", "<testsuites/>\n");
    let json = stdout(&project.render(&["--results", "junit.xml"]).success());
    assert_eq!(json.matches("\"result\": \"not run\"").count(), 4, "{json}");
    assert!(!json.contains("\"result\": \"passed\""), "{json}");
}

#[test]
fn a_draft_with_problems_is_rendered_with_them() {
    let project = Project::new(CONFIG);
    project.draft(&PLAIN.replace("- AC2 (INV-1):", "- AC3 (INV-1):"));
    let json = stdout(&project.render(&[]).success());
    assert!(!json.contains("\"problems\": []"), "{json}");
    assert!(json.contains("\"line\": 28,"), "{json}");
    assert!(json.contains("so `AC2` is missing"), "{json}");
    assert_eq!(first(&json, "state"), "\"draft\"");
}

// --- the same bytes, and the refusals -------------------------------------------

#[test]
fn the_same_files_give_the_same_bytes() {
    let project = locked_with_cases();
    project.write("junit.xml", &report(&[("", "failure", "", "")]));
    let first_run = project.render(&["--results", "junit.xml"]).success();
    let second_run = project.render(&["--results", "junit.xml"]).success();
    assert_eq!(
        first_run.get_output().stdout,
        second_run.get_output().stdout
    );
    // And from another directory, by path.
    let by_path = Command::cargo_bin("invar")
        .unwrap()
        .current_dir(project.root().join(DIR))
        .args(["plan", "render", "spec.md", "--json", "--results"])
        .arg(project.root().join("junit.xml"))
        .assert()
        .success();
    assert_eq!(by_path.get_output().stdout, first_run.get_output().stdout);
}

#[test]
fn a_missing_or_ambiguous_ticket_is_refused_as_plan_check_refuses_it() {
    let project = Project::new(CONFIG);
    project.draft(PLAIN);
    let render = project
        .invar(&["plan", "render", "SHOP-999", "--json"])
        .failure();
    let check = project.invar(&["plan", "check", "SHOP-999"]).failure();
    assert_eq!(stderr(&render), stderr(&check));
    assert_eq!(
        render.get_output().status.code(),
        check.get_output().status.code()
    );
    assert_eq!(stdout(&render), "");

    project.write(
        ".invar/plans/SHOP-214-other/spec.md",
        &fs::read_to_string(project.root().join(SPEC)).unwrap(),
    );
    let render = project.render(&[]).failure();
    let check = project.invar(&["plan", "check", "SHOP-214"]).failure();
    assert_eq!(stderr(&render), stderr(&check));
    assert_eq!(
        render.get_output().status.code(),
        check.get_output().status.code()
    );
    assert_eq!(stdout(&render), "");
}

#[test]
fn the_json_flag_is_required() {
    let project = Project::new(CONFIG);
    project.draft(PLAIN);
    let refused = project.invar(&["plan", "render", "SHOP-214"]).failure();
    assert!(stderr(&refused).contains("--json"), "{}", stderr(&refused));
    assert_eq!(stdout(&refused), "");
}

#[test]
fn a_header_that_cannot_be_read_is_refused_with_plan_validates_report() {
    let project = Project::new(CONFIG);
    project.write(SPEC, "no header here\n");
    let refused = project.invar(&["plan", "render", SPEC, "--json"]).failure();
    // The problems as `plan check` prints them when it refuses an invalid Plan, and no JSON.
    let check = project.invar(&["plan", "check", SPEC]).failure();
    assert_eq!(stdout(&refused), stdout(&check));
    assert!(!stdout(&refused).contains('{'), "{}", stdout(&refused));
    assert!(
        stderr(&refused).contains("the header cannot be read as a Plan header"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn results_that_cannot_be_read_or_with_no_section_are_refused() {
    let project = locked_with_cases();
    let refused = project.render(&["--results", "missing.xml"]).failure();
    assert!(
        stderr(&refused).contains("missing.xml"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(stdout(&refused), "");

    let project = Project::new("");
    project.draft(PLAIN);
    project.write("junit.xml", "<testsuites/>\n");
    let refused = project.render(&["--results", "junit.xml"]).failure();
    assert!(
        stderr(&refused).contains("no `acceptance:` section"),
        "{}",
        stderr(&refused)
    );
    // Without `--results`, no section is no error: every list of tests is empty.
    let json = stdout(&project.render(&[]).success());
    assert!(json.contains("\"tests_without_ids\": []"), "{json}");
}

#[test]
fn the_audit_lines_are_the_gates_once_an_audit_ran() {
    let project = Project::new(CONFIG);
    project.draft(PLAIN);
    let begin = ["plan", "audit", "begin", "SHOP-214"];
    project.invar(&begin).success();
    project.write(
        ".invar/out/SHOP-214-audit/findings.md",
        "finding: criterion-cannot-pass | blocking | Acceptance criteria | ticket | AC1 cannot\n",
    );
    let json = stdout(&project.render(&[]).success());
    assert!(
        json.contains(
            "\"audit\": [\n    \"plan audit: NOT READY (1 blocking), for this version of the Plan\"\n  ],"
        ),
        "{json}"
    );
    // After the audit, a change to the criteria is said, as the gate says it.
    let spec = project.root().join(SPEC);
    let text = fs::read_to_string(&spec)
        .unwrap()
        .replace("is refused.", "is refused at once.");
    fs::write(&spec, text).unwrap();
    let json = stdout(&project.render(&[]).success());
    assert!(
        json.contains(
            "\"audit\": [\n    \"plan audit: NOT READY (1 blocking), but the Plan changed after it\",\n    \
             \"plan audit: the Acceptance criteria changed since the audit began\"\n  ],"
        ),
        "{json}"
    );
}

#[test]
fn text_before_the_first_section_and_after_a_level_1_heading_is_in_the_render() {
    let project = Project::new(CONFIG);
    let body = format!(
        "# Cancel an unpaid order\n\nA note for the reviewer.\n\n{}",
        PLAIN.replace(
            "## Scope\n",
            "# Appendix\n\nWritten by the planner.\n\n## Scope\n"
        )
    );
    project.draft(&body);
    let json = stdout(&project.render(&[]).success());
    let render: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        render["preamble"],
        "# Cancel an unpaid order\n\nA note for the reviewer.\n\n"
    );
    // The level-1 heading ends `## Intent`: its text is the section's, and what follows
    // is in `after`, so no other command's idea of the section changes.
    let intent = &render["sections"][1];
    assert_eq!(intent["heading"], "Intent");
    assert_eq!(
        intent["text"],
        "A customer can cancel an order they have not paid for.\n\n"
    );
    assert_eq!(intent["after"], "# Appendix\n\nWritten by the planner.\n\n");
    assert_eq!(render["sections"][0]["after"], "");
    assert_rebuilds(&project, &json);
    // And approved, the checksum it records is the one the rebuilt body gives.
    project.approve(&body);
    let json = stdout(&project.render(&[]).success());
    assert_eq!(first(&json, "state"), "\"approved\"");
    assert_rebuilds(&project, &json);
}

#[test]
fn a_crlf_plan_rebuilds_to_what_the_checksum_covers() {
    let project = Project::new(CONFIG);
    let body = format!("# Title  \n\n{PLAIN}")
        .replace('\n', "\r\n")
        .replace("## Scope\r\n", "## Scope   \r\n");
    project.draft(&body);
    let spec = project.root().join(SPEC);
    let text = fs::read_to_string(&spec)
        .unwrap()
        .replace("---\n\n## ", "---\r\n\r\n## ");
    fs::write(&spec, text).unwrap();
    let json = stdout(&project.render(&[]).success());
    assert!(json.contains("\"heading\": \"Scope\""), "{json}");
    assert_rebuilds(&project, &json);
}

#[test]
fn results_has_help_of_its_own_and_refuses_nothing_for_what_it_says() {
    let project = Project::new(CONFIG);
    let help = stdout(&project.invar(&["plan", "render", "--help"]).success());
    let flat = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(
            "they are read to show each criterion, case and transition as `passed`, `not \
             passed` or `not run`"
        ),
        "{help}"
    );
    assert!(
        flat.contains("Nothing is refused because of what they say"),
        "{help}"
    );
    assert!(!flat.contains("must have passed"), "{help}");
    assert!(flat.contains("--report-root"), "{help}");
    // `verify`'s help is unchanged: there the reports are a check.
    let verify = stdout(&project.invar(&["acceptance", "verify", "--help"]).success());
    assert!(verify.contains("must have passed"), "{verify}");
}

#[test]
fn the_contracts_example_is_the_results_snapshot_byte_for_byte() {
    let contract = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/plan-render.md"),
    )
    .unwrap();
    let example = contract
        .split_once("## 10. Example")
        .unwrap()
        .1
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("```\n")
        .unwrap()
        .0;
    let snapshot = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/plan-render-results.json"),
    )
    .unwrap();
    assert_eq!(example, snapshot);
}
