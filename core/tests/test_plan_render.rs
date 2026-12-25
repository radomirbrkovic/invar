//! End-to-end tests for `invar test-plan render --json` and `invar test-plan list --json`
//! (`contracts/formats/test-plan-render.md`): the real binary in a test repository, the
//! examples of `test-plan.md` §12, and the bytes pinned under `tests/snapshots/`.

mod common;

use std::fs;
use std::path::Path;
use std::time::Instant;

use common::{Project, stdout};
use predicates::str::contains;
use serde_json::Value;

const TEST_PLAN: &str = ".invar/tests/SHOP-214/test-plan.md";
const SOURCE: &str = ".invar/tests/SHOP-214/source.md";
const PLAN_FILE: &str = "pr/spec.md";
const SOURCE_CHECKSUM: &str =
    "sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3";

// --- the contract's examples ----------------------------------------------------

fn contract(name: &str) -> String {
    let path = format!("{}/../contracts/formats/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"))
}

fn block(doc: &str, number: &str, fence: &str) -> String {
    let heading = format!("### {number} ");
    let start = doc
        .find(&heading)
        .unwrap_or_else(|| panic!("no example {number}"));
    let mut lines = doc[start..].lines().skip(1);
    lines.by_ref().find(|line| line.starts_with(fence)).unwrap();
    let mut text = String::new();
    for line in lines {
        if line == fence {
            return text;
        }
        text.push_str(line);
        text.push('\n');
    }
    panic!("example {number}: the block is not closed");
}

fn example(number: &str) -> String {
    let text = block(&contract("test-plan.md"), number, "```");
    if number == "12.2" {
        let draft = block(&contract("test-plan.md"), "12.1", "```");
        let body = draft.match_indices("---\n").nth(1).unwrap().0 + 4;
        return format!("{text}{}", &draft[body..]);
    }
    text
}

fn config() -> String {
    let doc = contract("test-plan.md");
    let start = doc.find("## 12. Examples").unwrap();
    let from = doc[start..].find("```yaml\n").unwrap() + start + "```yaml\n".len();
    let to = doc[from..].find("```").unwrap() + from;
    doc[from..to].to_owned()
}

fn source_plan() -> String {
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    draft.replacen(
        "Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n---\n",
        &format!(
            "Status: approved\nApproved-by: rade\nApproved-at: 2026-12-18\n\
             Approved-checksum: {SOURCE_CHECKSUM}\nAcceptance: skipped\n---\n"
        ),
        1,
    )
}

fn store(project: &Project, commit: &str, refresh: bool) -> assert_cmd::assert::Assert {
    let mut args = vec![
        "test-plan",
        "source",
        "SHOP-214",
        "--plan",
        PLAN_FILE,
        "--repository",
        "example/shop",
        "--pr",
        "88",
        "--commit",
        commit,
    ];
    if refresh {
        args.push("--refresh");
    }
    project.invar(&args)
}

/// A test repository with the source pair of 12.12 stored, and `test_plan`.
fn with_test_plan(test_plan: &str) -> Project {
    let project = Project::new(&config());
    project.write(PLAN_FILE, &source_plan());
    store(&project, "b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3", false).success();
    project.write(TEST_PLAN, test_plan);
    project
}

/// The tests of 12.1, titled as the e2e-writer titles them.
fn with_tests(project: &Project) {
    project.write(
        "tests/orders/cancel.spec.ts",
        "import { test } from '@playwright/test';\n\
         \n\
         test('SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1]', async () => {});\n\
         test.describe('orders', () => {\n\
         \x20 test('SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2]', async () => {});\n\
         });\n\
         test('SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3]', async () => {});\n",
    );
    project.write(
        "tests/orders/history.spec.ts",
        "test('SHOP-214 T4: the history shows the cancel [AC3]', async () => {});\n",
    );
}

fn real_report(project: &Project, report: &str, name: &str) {
    let path = format!(
        "{}/../contracts/fixtures/junit/real/{report}",
        env!("CARGO_MANIFEST_DIR")
    );
    project.write(name, &fs::read_to_string(&path).unwrap());
}

fn render(project: &Project, extra: &[&str]) -> String {
    let mut args = vec!["test-plan", "render", "SHOP-214", "--json"];
    args.extend(extra);
    stdout(&project.invar(&args).success())
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn row<'a>(render: &'a Value, id: &str) -> &'a Value {
    render["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no row {id}"))
}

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

// --- render ---------------------------------------------------------------------

#[test]
fn render_of_12_2_with_the_real_report_is_the_snapshot() {
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    real_report(&project, "playwright-1.66.1-file.xml", "results/junit.xml");
    let out = render(&project, &["--results", "results/junit.xml"]);
    assert_snapshot("test-plan-render-results.json", &out);
    let root = project.root();
    assert!(!out.contains(root.to_str().unwrap()), "an absolute path");
}

#[test]
fn the_contract_example_is_the_snapshot() {
    let contract = contract("test-plan-render.md");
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
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/test-plan-render-results.json"),
    )
    .unwrap();
    assert_eq!(example, snapshot);
}

#[test]
fn each_result_is_the_line_results_prints() {
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    real_report(&project, "playwright-1.66.1-file.xml", "r.xml");
    let rendered = json(&render(&project, &["--results", "r.xml"]));
    let printed = stdout(
        &project
            .invar(&["test-plan", "results", "SHOP-214", "--results", "r.xml"])
            .failure(),
    );
    let mut lines = printed.lines();
    assert_eq!(rendered["results"]["summary"], lines.next().unwrap());
    // The test plan's line and the report's.
    assert!(lines.next().unwrap().starts_with("test plan: "));
    assert_eq!(
        lines.next().unwrap(),
        "report: r.xml, made 2026-12-21T09:50:20Z"
    );
    assert_eq!(
        rendered["results"]["report_files"],
        serde_json::json!([{ "path": "r.xml", "time": "2026-12-21T09:50:20Z", "state": "fresh" }])
    );
    for (row, line) in rendered["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "test case")
        .zip(lines)
    {
        assert_eq!(row["result"]["line"], line);
        assert!(line.starts_with(&format!(
            "{} {}",
            row["id"].as_str().unwrap(),
            row["result"]["state"].as_str().unwrap()
        )));
    }
    assert_eq!(rendered["results"]["passed"], 2);
    assert_eq!(rendered["results"]["total"], 4);
    assert_eq!(rendered["results"]["notes"].as_array().unwrap().len(), 5);
}

#[test]
fn render_of_a_draft_withholds_results_and_reads_no_report() {
    let project = with_test_plan(&example("12.1"));
    let rendered = json(&render(&project, &["--results", "no-such-report.xml"]));
    assert_eq!(rendered["state"], "draft");
    assert_eq!(rendered["status"], "draft");
    assert_eq!(rendered["tests_dir"], "tests");
    assert_eq!(rendered["approved_by"], Value::Null);
    assert_eq!(rendered["checksum"]["recorded"], Value::Null);
    assert!(
        rendered["checksum"]["current"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );
    assert_eq!(rendered["problems"], Value::Array(vec![]));
    assert_eq!(rendered["results"]["reports"], 1);
    assert_eq!(rendered["results"]["summary"], Value::Null);
    assert!(
        rendered["results"]["withheld"]
            .as_str()
            .unwrap()
            .contains("this one is draft")
    );
    assert_eq!(row(&rendered, "T1")["result"], Value::Null);
    // Without --results, no results at all.
    assert_eq!(json(&render(&project, &[]))["results"], Value::Null);
}

#[test]
fn render_lists_every_kind_of_row() {
    let project = with_test_plan(&example("12.1"));
    let rendered = json(&render(&project, &[]));
    let excluded = row(&rendered, "-");
    assert_eq!(excluded["kind"], "excluded");
    assert_eq!(excluded["covers"], serde_json::json!(["AC1.R3"]));
    assert!(
        excluded["reason"]
            .as_str()
            .unwrap()
            .starts_with("lower-level: ")
    );
    assert_eq!(excluded["type"], "");
    let t3 = row(&rendered, "T3");
    assert_eq!(t3["kind"], "test case");
    assert_eq!(t3["reason"], Value::Null);
    assert_eq!(
        t3["extends"],
        serde_json::json!({ "path": "tests/orders/cancel.spec.ts", "exists": false })
    );
    assert_eq!(
        rendered["warnings"][0]["path"],
        ".invar/tests/SHOP-214/test-plan.md"
    );
    assert!(
        rendered["warnings"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("`tests/orders/cancel.spec.ts` names no file")
    );

    let draft = example("12.1");
    let start = draft.find("| id |").unwrap();
    let end = draft.find("\n\n## Notes").unwrap();
    let table = block(&contract("test-plan.md"), "12.19", "```");
    let retired = with_test_plan(&format!(
        "{}{}{}",
        &draft[..start],
        table.trim_end(),
        &draft[end..]
    ));
    let rendered = json(&render(&retired, &[]));
    let rows: Vec<&Value> = rendered["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "retired")
        .collect();
    assert_eq!(rows.len(), 1, "{rendered}");
    assert_eq!(rows[0]["covers"], serde_json::json!([]));
    assert!(rows[0]["reason"].as_str().unwrap().starts_with("removed"));
}

#[test]
fn render_of_an_invalid_test_plan_keeps_its_body_and_problems() {
    let broken = example("12.1").replacen("| T2 | AC1.R2, AC2.T2 |", "| T9 | AC1.R2, AC2.T2 |", 1);
    let project = with_test_plan(&broken);
    let rendered = json(&render(&project, &[]));
    assert_eq!(rendered["state"], "invalid");
    assert_eq!(rendered["status"], "draft");
    assert_eq!(rendered["rows"], Value::Array(vec![]));
    assert_eq!(rendered["checksum"]["current"], Value::Null);
    assert!(
        rendered["body"]
            .as_str()
            .unwrap()
            .starts_with("## Test cases\n")
    );
    let problem = &rendered["problems"][0];
    assert_eq!(problem["path"], TEST_PLAN);
    assert!(problem["line"].as_u64().is_some());
}

#[test]
fn render_says_changed_after_approval_and_both_checksums() {
    let project = with_test_plan(&format!("{}- One more note.\n", example("12.2")));
    let rendered = json(&render(&project, &[]));
    assert_eq!(rendered["state"], "changed after approval");
    assert_eq!(rendered["status"], "approved");
    assert_eq!(rendered["approved_by"], "rade");
    assert_ne!(
        rendered["checksum"]["recorded"],
        rendered["checksum"]["current"]
    );
}

#[test]
fn render_says_approved_without_its_values() {
    let project = with_test_plan(&example("12.1").replacen("Status: draft", "Status: approved", 1));
    assert_eq!(
        json(&render(&project, &[]))["state"],
        "approved without its values"
    );
}

#[test]
fn render_says_stale_source_with_both_sources() {
    let project = with_test_plan(&example("12.2"));
    // Another Plan of the ticket: 9.15 with one more line, stored under --refresh.
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let revised = format!("{draft}\nRevised after review.\n");
    let body =
        revised[revised.match_indices("---\n").nth(1).unwrap().0 + 4..].trim_start_matches('\n');
    project.write(
        "scratch/digest.txt",
        &format!("Acceptance: skipped\n{body}"),
    );
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    let checksum = hashed.split_whitespace().next().unwrap().to_owned();
    fs::remove_dir_all(project.root().join("scratch")).unwrap();
    project.write(
        PLAN_FILE,
        &revised.replacen(
            "Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n---\n",
            &format!(
                "Status: approved\nApproved-by: rade\nApproved-at: 2026-12-19\n\
                 Approved-checksum: {checksum}\nAcceptance: skipped\n---\n"
            ),
            1,
        ),
    );
    store(&project, "9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b", true).success();
    let rendered = json(&render(&project, &[]));
    assert_eq!(rendered["state"], "stale source");
    assert_eq!(rendered["status"], "draft");
    assert_eq!(rendered["source"]["named"]["checksum"], SOURCE_CHECKSUM);
    assert_eq!(rendered["source"]["stored"]["checksum"], checksum.as_str());
    assert_eq!(rendered["source"]["named"]["repository"], "example/shop");
    assert_eq!(rendered["source"]["named"]["pr"], "88");
}

#[test]
fn render_of_a_damaged_pair_is_invalid_and_keeps_the_named_source() {
    let project = with_test_plan(&example("12.2"));
    project.write(SOURCE, &format!("{}\nEdited.\n", source_plan()));
    let rendered = json(&render(&project, &[]));
    assert_eq!(rendered["state"], "invalid");
    assert_eq!(rendered["source"]["stored"], Value::Null);
    assert_eq!(rendered["source"]["named"]["pr"], "88");
    assert!(
        rendered["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["path"] == SOURCE)
    );
}

// --- the titles found -----------------------------------------------------------

#[test]
fn a_title_is_found_at_its_file_and_line() {
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    let rendered = json(&render(&project, &[]));
    assert_eq!(
        row(&rendered, "T1")["found"],
        serde_json::json!([{ "path": "tests/orders/cancel.spec.ts", "line": 3 }])
    );
    assert_eq!(
        row(&rendered, "T2")["found"],
        serde_json::json!([{ "path": "tests/orders/cancel.spec.ts", "line": 5 }])
    );
    assert_eq!(row(&rendered, "-")["found"], serde_json::json!([]));
}

#[test]
fn several_titles_are_all_listed_and_none_is_none() {
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    project.write(
        "tests/orders/copy.spec.ts",
        "test('SHOP-214 T1: copied [AC1.R1, AC2.T1]', () => {});\n",
    );
    fs::remove_file(project.root().join("tests/orders/history.spec.ts")).unwrap();
    let rendered = json(&render(&project, &[]));
    assert_eq!(row(&rendered, "T1")["found"].as_array().unwrap().len(), 2);
    assert_eq!(row(&rendered, "T4")["found"], serde_json::json!([]));
}

#[test]
fn a_title_no_row_counts_is_a_note_and_other_lines_are_not_read() {
    let project = with_test_plan(&example("12.2"));
    project.write(
        "tests/notes.spec.ts",
        "// SHOP-214 T3 reuses the shippedOrder fixture\n\
         test('SHOP-214 T3: wrong covers [AC1.R4]', () => {});\n\
         test('SHOP-214 T9: no such row [AC1]', () => {});\n\
         test('SHOP-2140 T1: another ticket [AC1.R1, AC2.T1]', () => {});\n",
    );
    let rendered = json(&render(&project, &[]));
    let notes: Vec<&str> = rendered["found_notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with(
        "tests/notes.spec.ts:2: the title there names SHOP-214 T3 with the covers [AC1.R4]"
    ));
    assert!(notes[1].starts_with(
        "tests/notes.spec.ts:3: the title there names SHOP-214 T9, which is not a test case"
    ));
    assert_eq!(row(&rendered, "T1")["found"], serde_json::json!([]));
}

#[test]
fn a_row_extending_a_file_outside_tests_dir_is_searched_there() {
    let table = example("12.2").replacen(
        "| tests/orders/cancel.spec.ts   |",
        "| e2e/legacy/cancel.spec.ts     |",
        1,
    );
    // The approval no longer holds: that is a state, and the search does not care.
    let project = with_test_plan(&table);
    project.write(
        "e2e/legacy/cancel.spec.ts",
        "\n\ntest('SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3]', () => {});\n",
    );
    let rendered = json(&render(&project, &[]));
    let t3 = row(&rendered, "T3");
    assert_eq!(
        t3["extends"],
        serde_json::json!({ "path": "e2e/legacy/cancel.spec.ts", "exists": true })
    );
    assert_eq!(
        t3["found"],
        serde_json::json!([{ "path": "e2e/legacy/cancel.spec.ts", "line": 3 }])
    );
}

#[test]
fn a_file_above_one_mib_is_not_searched() {
    let project = with_test_plan(&example("12.2"));
    let title = "test('SHOP-214 T1: big [AC1.R1, AC2.T1]', () => {});\n";
    let padding = "// x\n".repeat(1024 * 1024 / 5 + 1);
    project.write("tests/big.spec.ts", &format!("{title}{padding}"));
    project.write("tests/small.spec.ts", title);
    let rendered = json(&render(&project, &[]));
    assert_eq!(
        row(&rendered, "T1")["found"],
        serde_json::json!([{ "path": "tests/small.spec.ts", "line": 1 }])
    );
}

#[test]
fn the_search_stays_quick_on_a_few_hundred_files() {
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    let filler = "test('SHOP-300 T1: another ticket [AC1]', () => {});\n".repeat(200);
    for index in 0..400 {
        project.write(
            &format!("tests/many/{:03}/spec{index}.spec.ts", index % 20),
            &filler,
        );
    }
    let started = Instant::now();
    let rendered = json(&render(&project, &[]));
    let took = started.elapsed();
    assert_eq!(row(&rendered, "T4")["found"].as_array().unwrap().len(), 1);
    assert!(took.as_secs() < 5, "render took {took:?}");
}

// --- refusals -------------------------------------------------------------------

#[test]
fn render_refuses_no_test_plan_a_bad_ticket_and_an_unreadable_report() {
    let project = Project::new(&config());
    project
        .invar(&["test-plan", "render", "SHOP-214", "--json"])
        .failure()
        .stderr(contains("there is no test plan for SHOP-214"));
    project
        .invar(&["test-plan", "render", "../SHOP-214", "--json"])
        .failure()
        .stderr(contains("is not a ticket id"));
    project
        .invar(&["test-plan", "render", "SHOP-214"])
        .failure()
        .stderr(contains("--json"));

    let approved = with_test_plan(&example("12.2"));
    approved
        .invar(&[
            "test-plan",
            "render",
            "SHOP-214",
            "--json",
            "--results",
            "missing.xml",
        ])
        .failure()
        .stderr(contains("missing.xml: there is no such file"));
}

// --- list -----------------------------------------------------------------------

fn list(project: &Project) -> String {
    stdout(&project.invar(&["test-plan", "list", "--json"]).success())
}

#[test]
fn list_is_the_snapshot() {
    let project = with_test_plan(&example("12.2"));
    project.write(".invar/tests/SHOP-300/test-plan.md", &example("12.1"));
    project.write(".invar/tests/SHOP-301/source.ref", "only a source\n");
    project.write(".invar/tests/notes/test-plan.md", "not a ticket\n");
    assert_snapshot("test-plan-list.json", &list(&project));
}

#[test]
fn list_says_whether_the_tests_section_is_there_and_usable() {
    let project = Project::new("");
    let listed = json(&list(&project));
    assert_eq!(listed["tests_section"]["state"], "missing");
    assert_eq!(listed["test_plans"], Value::Array(vec![]));

    let unusable = Project::new("tests:\n  types: [ui]\n");
    let listed = json(&list(&unusable));
    assert_eq!(listed["tests_section"]["state"], "unusable");
    assert!(
        !listed["tests_section"]["problems"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn list_gives_each_state_and_the_problem_count() {
    let project = with_test_plan(&example("12.1"));
    let listed = json(&list(&project));
    assert_eq!(listed["test_plans"][0]["state"], "draft");
    assert_eq!(listed["test_plans"][0]["problem_count"], 0);
    project.write(
        "invar.yaml",
        &config().replace("[orders, checkout, account]", "[checkout]"),
    );
    let listed = json(&list(&project));
    assert_eq!(listed["test_plans"][0]["state"], "draft");
    assert_eq!(listed["test_plans"][0]["problem_count"], 4);
}

#[test]
fn tests_dir_is_null_without_a_usable_tests_section() {
    let project = with_test_plan(&example("12.2"));
    project.write("invar.yaml", "tests:\n  types: [ui]\n");
    assert_eq!(json(&render(&project, &[]))["tests_dir"], Value::Null);
}

// --- the age of a report (test-plan-render.md §6, *new in 1.1.0*) --------------------

#[test]
fn a_stale_report_is_named_and_no_row_shows_passed_from_it() {
    // 12.2 is approved at 09:12:05 UTC on 2026-12-21; the report is from the day before.
    let project = with_test_plan(&example("12.2"));
    with_tests(&project);
    let report = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../contracts/fixtures/junit/real/playwright-1.66.1-file.xml"),
    )
    .unwrap()
    .replace("2026-12-21T09:50:20.338Z", "2026-12-20T09:50:20.338Z");
    project.write("results/old.xml", &report);
    let rendered = json(&render(&project, &["--results", "results/old.xml"]));
    assert_eq!(rendered["approved_time"], "2026-12-21T09:12:05Z");
    assert_eq!(
        rendered["results"]["report_files"],
        serde_json::json!([{
            "path": "results/old.xml",
            "time": "2026-12-20T09:50:20Z",
            "state": "stale"
        }])
    );
    assert_eq!(
        rendered["results"]["summary"],
        "results: SHOP-214 — 0 of 4 test cases passed, from 1 report, and it is stale"
    );
    assert_eq!(rendered["results"]["passed"], 0);
    assert_eq!(rendered["results"]["notes"], serde_json::json!([]));
    for row in rendered["rows"].as_array().unwrap() {
        if row["kind"] == "test case" {
            assert_eq!(row["result"]["state"], "not run (stale report)", "{row}");
            assert_eq!(row["result"]["tests"].as_array().unwrap().len(), 1, "{row}");
        }
    }
}

#[test]
fn a_report_of_unknown_age_and_an_old_approval_give_warnings_and_unknown() {
    let old = example("12.2").replacen("Approved-time: 2026-12-21T09:12:05Z\n", "", 1);
    let project = with_test_plan(&old);
    with_tests(&project);
    real_report(&project, "playwright-1.66.1-file.xml", "results/junit.xml");
    let rendered = json(&render(&project, &["--results", "results/junit.xml"]));
    assert_eq!(rendered["state"], "approved");
    assert_eq!(rendered["approved_time"], serde_json::Value::Null);
    assert_eq!(
        rendered["results"]["report_files"],
        serde_json::json!([{
            "path": "results/junit.xml",
            "time": "2026-12-21T09:50:20Z",
            "state": "unknown"
        }])
    );
    let warnings = rendered["results"]["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("no `Approved-time`"));
    assert_eq!(rendered["results"]["passed"], 2);
}

// --- open questions (test-plan-render.md §4.6, *new in 1.2.0*) -----------------------

#[test]
fn the_open_questions_are_rendered_with_their_lines_and_whether_answered() {
    let draft = example("12.1").replace(
        "## Open questions\n- None.\n",
        "## Open questions\n- Q: Refunds? Assumed: no. A: No.\n- Q: Does plan A: the cheapest one, apply? Assumed: yes.\n",
    );
    let project = with_test_plan(&draft);
    let rendered = json(&render(&project, &[]));
    let line = draft
        .lines()
        .position(|l| l.starts_with("- Q: Refunds?"))
        .unwrap()
        + 1;
    assert_eq!(
        rendered["open_questions"],
        serde_json::json!([
            { "line": line, "text": "Q: Refunds? Assumed: no. A: No.", "answered": true },
            {
                "line": line + 1,
                "text": "Q: Does plan A: the cheapest one, apply? Assumed: yes.",
                "answered": false
            }
        ])
    );
    assert_eq!(rendered["accepted_open_questions"], Value::Null);

    project
        .invar(&[
            "test-plan",
            "approve",
            "SHOP-214",
            "--accept-open-questions",
        ])
        .success();
    let rendered = json(&render(&project, &[]));
    assert_eq!(rendered["state"], "approved");
    assert_eq!(rendered["accepted_open_questions"], 1);
}

#[test]
fn a_test_plan_with_no_test_case_renders_no_test_case_to_check_and_never_passed() {
    // 12.1 with every id excluded, approved by the real command (test-plan.md §15, 1.6.0).
    let draft = example("12.1");
    let start = draft.find("| id |").unwrap();
    let end = draft.find("\n\n## Notes").unwrap();
    let table = "| id | covers        | type | area | level | test | run |\n\
                 |----|---------------|------|------|-------|------|-----|\n\
                 | -  | AC1, AC2, AC3 |      |      |       | accepted-risk: two internal users |     |";
    let project = with_test_plan(&format!("{}{table}{}", &draft[..start], &draft[end..]));
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    project.write(
        "r.xml",
        "<testsuites><testsuite name=\"none\"></testsuite></testsuites>\n",
    );
    let rendered = json(&render(&project, &["--results", "r.xml"]));
    let results = &rendered["results"];
    assert_eq!(
        results["summary"],
        "results: SHOP-214 — no test case to check: every id of the Plan is excluded, from 1 report"
    );
    assert_eq!(results["passed"], 0);
    assert_eq!(results["total"], 0);
    let warnings = results["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w
            .as_str()
            .unwrap()
            .starts_with("no test case to check: the test plan excludes every id")),
        "{warnings:?}"
    );
    // No value says `passed`: only the key `passed`, a number, has the word.
    assert!(!results["summary"].as_str().unwrap().contains("passed"));
    assert!(
        warnings
            .iter()
            .all(|w| !w.as_str().unwrap().contains("passed"))
    );
}
