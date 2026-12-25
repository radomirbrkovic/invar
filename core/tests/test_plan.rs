//! End-to-end tests for `invar test-plan source`, `validate`, `approve`, `check`,
//! `results` and `diff` (`contracts/formats/test-plan.md` §5.3, §5.4, §8, §13, §15, §16): the real binary in a test
//! repository, with the examples of §12 read from the contract.

mod common;

use std::fs;

use common::{Project, stdout};
use predicates::prelude::*;
use predicates::str::contains;

const TEST_PLAN: &str = ".invar/tests/SHOP-214/test-plan.md";
const SOURCE: &str = ".invar/tests/SHOP-214/source.md";
const SOURCE_REF: &str = ".invar/tests/SHOP-214/source.ref";
const PLAN_FILE: &str = "pr/spec.md";

const REPOSITORY: &str = "example/shop";
const PR: &str = "88";
const COMMIT: &str = "b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3";
/// The approval digest of `plan-header.md` example 9.15 with `Acceptance: skipped`.
const SOURCE_CHECKSUM: &str =
    "sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3";
/// Example 12.1 back from an approval: as written, with the `Approved-time` key the
/// approval added, emptied (§13.3).
fn draft_after_approval() -> String {
    example("12.1").replacen("Approved-at:\n", "Approved-at:\nApproved-time:\n", 1)
}

/// The approval digest of example 12.1, as 12.2 records it.
const APPROVED_CHECKSUM: &str =
    "sha256:0a9c500d14f8b4286d31d5fa7063b7b82414aee8be6fb6e072689f8c5e6d0a64";

/// The reason of 12.1's `-` row before reasons had kinds (test-plan.md 1.5.0).
const OLD_REASON: &str = "covered by the developer's locked acceptance tests: another team's \
                          order cannot be reached from a customer's session";

/// Example 12.2 as test-plan.md 1.5.0 had it: approved before 1.6.0, its `-` row's reason
/// with no kind, and its own approval digest (D-31).
fn approved_before_kinds() -> String {
    example("12.2")
        .replace(
            "lower-level: the 404 for another team's order is covered by the application's own \
             request tests",
            OLD_REASON,
        )
        .replace(
            APPROVED_CHECKSUM,
            "sha256:a37a8b816e77c835ee3e8b09ac061f996b30db200bbbd700370ff7c867bc9594",
        )
}

// --- the contract's examples ----------------------------------------------------

fn contract(name: &str) -> String {
    let path = format!("{}/../contracts/formats/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"))
}

/// The first fenced block after the heading `### <number> …` of `doc`, opened by a
/// line that starts with `fence`.
fn block(doc: &str, number: &str, fence: &str) -> String {
    let heading = format!("### {number} ");
    let start = doc
        .find(&heading)
        .unwrap_or_else(|| panic!("no example {number}"));
    let mut lines = doc[start..].lines().skip(1);
    lines
        .by_ref()
        .find(|line| line.starts_with(fence))
        .unwrap_or_else(|| panic!("no block in example {number}"));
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
        // Only the header is shown: the body is 12.1's.
        let draft = block(&contract("test-plan.md"), "12.1", "```");
        let body = draft.match_indices("---\n").nth(1).unwrap().0 + 4;
        return format!("{text}{}", &draft[body..]);
    }
    text
}

/// The `invar.yaml` of the examples of §12.
fn config() -> String {
    let doc = contract("test-plan.md");
    let start = doc.find("## 12. Examples").unwrap();
    let from = doc[start..].find("```yaml\n").unwrap() + start + "```yaml\n".len();
    let to = doc[from..].find("```").unwrap() + from;
    doc[from..to].to_owned()
}

/// The minimal `tests` section, as invar-yaml.md §3.11 writes it, without its comments.
fn minimal_section() -> String {
    let doc = contract("invar-yaml.md");
    let start = doc.find("### 3.11 ").unwrap();
    let from = doc[start..].find("```yaml\n").unwrap() + start + "```yaml\n".len();
    let to = doc[from..].find("```").unwrap() + from;
    doc[from..to]
        .lines()
        .map(|line| line.split(" #").next().unwrap().trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `plan-header.md` example 9.15, approved with `Acceptance: skipped`: the source Plan of
/// every example.
fn source_plan() -> String {
    approve_plan(
        &block(&contract("plan-header.md"), "9.15", "````"),
        SOURCE_CHECKSUM,
    )
}

fn approve_plan(draft: &str, checksum: &str) -> String {
    let draft_header = "Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n---\n";
    assert!(draft.contains(draft_header), "not a draft Plan");
    draft.replacen(
        draft_header,
        &format!(
            "Status: approved\nApproved-by: rade\nApproved-at: 2026-12-18\n\
             Approved-checksum: {checksum}\nAcceptance: skipped\n---\n"
        ),
        1,
    )
}

/// 9.15 with one more line in its body, approved: another Plan for the same ticket.
fn revised_plan(project: &Project) -> (String, String) {
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let revised = format!("{draft}\nRevised after review.\n");
    let body =
        revised[revised.match_indices("---\n").nth(1).unwrap().0 + 4..].trim_start_matches('\n');
    // The approval digest is the §4d digest of `Acceptance: skipped`, a newline and the
    // canonical body (plan-header.md D-19); `invar hash` digests the canonical text.
    project.write(
        "scratch/digest.txt",
        &format!("Acceptance: skipped\n{body}"),
    );
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    let checksum = hashed.split_whitespace().next().unwrap().to_owned();
    fs::remove_dir_all(project.root().join("scratch")).unwrap();
    (approve_plan(&revised, &checksum), checksum)
}

/// A test repository holding the examples' `invar.yaml`.
fn project() -> Project {
    Project::new(&config())
}

fn source(project: &Project) -> assert_cmd::assert::Assert {
    project.invar(&[
        "test-plan",
        "source",
        "SHOP-214",
        "--plan",
        PLAN_FILE,
        "--repository",
        REPOSITORY,
        "--pr",
        PR,
        "--commit",
        COMMIT,
    ])
}

/// A project with the source pair of 12.12 stored, and `test_plan` as the test plan.
fn with_test_plan(test_plan: &str) -> Project {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    source(&project).success();
    project.write(TEST_PLAN, test_plan);
    project
}

/// Example 12.1 with its table replaced by `table`.
fn with_table(table: &str) -> String {
    let draft = example("12.1");
    let start = draft.find("| id |").unwrap();
    let end = draft.find("\n\n## Notes").unwrap();
    format!("{}{}{}", &draft[..start], table.trim_end(), &draft[end..])
}

fn table_of(number: &str) -> String {
    let text = example(number);
    let start = text.find("| id |").unwrap();
    text[start..].to_owned()
}

fn header_value(text: &str, key: &str) -> String {
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .to_owned()
}

// --- source ---------------------------------------------------------------------

#[test]
fn source_stores_the_plan_byte_for_byte_and_the_ref_of_12_12() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    source(&project)
        .success()
        .stdout(contains(format!("stored: {SOURCE} ({SOURCE_CHECKSUM})")))
        .stdout(contains(format!(
            "source.ref: {REPOSITORY}#{PR} at {COMMIT}"
        )));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
}

#[test]
fn source_keeps_crlf_and_a_bom_as_given() {
    let project = project();
    let plan = format!("\u{FEFF}{}", source_plan().replace('\n', "\r\n"));
    project.write(PLAN_FILE, &plan);
    source(&project).success();
    assert_eq!(
        fs::read(project.root().join(SOURCE)).unwrap(),
        plan.as_bytes()
    );
}

#[test]
fn source_twice_is_unchanged() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    source(&project).success();
    source(&project).success().stdout(contains(format!(
        "unchanged: {SOURCE} ({SOURCE_CHECKSUM}); nothing to do"
    )));
}

#[test]
fn source_refuses_each_bad_value_by_its_flag() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    project
        .invar(&[
            "test-plan",
            "source",
            "SHOP-214",
            "--plan",
            PLAN_FILE,
            "--repository",
            "shop",
            "--pr",
            "088",
            "--commit",
            "b479e65",
        ])
        .failure()
        .stderr(contains("`--repository`"))
        .stderr(contains("`--pr`"))
        .stderr(contains("`--commit`"));
    assert!(project.read(SOURCE).is_none());
}

#[test]
fn source_refuses_a_ticket_that_is_not_one() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    project
        .invar(&[
            "test-plan",
            "source",
            "../SHOP-214",
            "--plan",
            PLAN_FILE,
            "--repository",
            REPOSITORY,
            "--pr",
            PR,
            "--commit",
            COMMIT,
        ])
        .failure()
        .stderr(contains("is not a ticket id"));
}

#[test]
fn source_refuses_a_missing_plan_file() {
    let project = project();
    source(&project)
        .failure()
        .stderr(contains("pr/spec.md does not exist"));
}

#[test]
fn source_refuses_a_file_that_is_not_a_plan() {
    let project = project();
    project.write(PLAN_FILE, "# Cancel an order\n");
    source(&project)
        .failure()
        .stderr(contains("is not a valid Plan"));
    assert!(project.read(SOURCE).is_none());
}

#[test]
fn source_refuses_a_draft_plan() {
    let project = project();
    project.write(
        PLAN_FILE,
        &block(&contract("plan-header.md"), "9.15", "````"),
    );
    source(&project)
        .failure()
        .stderr(contains("the Plan is a draft"));
}

#[test]
fn source_refuses_a_plan_changed_after_approval() {
    let project = project();
    project.write(PLAN_FILE, &format!("{}\nEdited.\n", source_plan()));
    source(&project)
        .failure()
        .stderr(contains("the Plan changed after it was approved"));
}

#[test]
fn source_refuses_an_approval_no_command_recorded() {
    let project = project();
    let plan = source_plan().replacen(
        &format!("Approved-checksum: {SOURCE_CHECKSUM}"),
        "Approved-checksum:",
        1,
    );
    project.write(PLAN_FILE, &plan);
    source(&project)
        .failure()
        .stderr(contains("without `Approved-checksum`"));
}

#[test]
fn source_refuses_the_plan_of_another_ticket() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    project
        .invar(&[
            "test-plan",
            "source",
            "SHOP-215",
            "--plan",
            PLAN_FILE,
            "--repository",
            REPOSITORY,
            "--pr",
            PR,
            "--commit",
            COMMIT,
        ])
        .failure()
        .stderr(contains("is the Plan of SHOP-214, not of SHOP-215"));
}

#[test]
fn source_replaces_the_plan_under_no_test_plan_and_says_both_checksums() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    source(&project).success();
    let (revised, checksum) = revised_plan(&project);
    project.write(PLAN_FILE, &revised);
    source(&project).success().stdout(contains(format!(
        "replaced: {SOURCE} ({SOURCE_CHECKSUM} → {checksum})"
    )));
    assert_eq!(project.read(SOURCE).unwrap(), revised);
    assert_eq!(
        header_value(&project.read(SOURCE_REF).unwrap(), "Source-checksum"),
        checksum
    );
}

#[test]
fn source_replaces_the_plan_under_a_draft_test_plan() {
    let project = with_test_plan(&example("12.1"));
    let (revised, checksum) = revised_plan(&project);
    project.write(PLAN_FILE, &revised);
    source(&project).success().stdout(contains(format!(
        "replaced: {SOURCE} ({SOURCE_CHECKSUM} → {checksum})"
    )));
}

/// Example 12.14.
#[test]
fn source_refuses_a_new_plan_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    let (revised, checksum) = revised_plan(&project);
    project.write(PLAN_FILE, &revised);
    source(&project)
        .failure()
        .stderr(contains("the test plan is approved"))
        .stderr(contains(SOURCE_CHECKSUM))
        .stderr(contains(checksum.as_str()))
        .stderr(contains("--refresh"));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
}

#[test]
fn source_refuses_another_pull_request_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    project
        .invar(&[
            "test-plan",
            "source",
            "SHOP-214",
            "--plan",
            PLAN_FILE,
            "--repository",
            REPOSITORY,
            "--pr",
            "89",
            "--commit",
            COMMIT,
        ])
        .failure()
        .stderr(contains("the test plan is approved"));
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
}

/// What `check` refuses after the source files of an approved test plan were lost, and
/// `source` with the same Plan and values restores (D-10).
fn restored(project: &Project) {
    project.invar(&["test-plan", "check", "SHOP-214"]).failure();
    source(project).success().stdout(contains(format!(
        "restored: {SOURCE} ({SOURCE_CHECKSUM}), the Plan the approved test plan names"
    )));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn source_restores_a_deleted_source_md_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    fs::remove_file(project.root().join(SOURCE)).unwrap();
    restored(&project);
}

#[test]
fn source_restores_a_damaged_source_md_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    project.write(SOURCE, &format!("{}\nEdited.\n", source_plan()));
    restored(&project);
}

#[test]
fn source_restores_a_damaged_source_ref_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    project.write(SOURCE_REF, &example("12.13"));
    restored(&project);
}

#[test]
fn source_refuses_the_same_plan_at_another_commit_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    fs::remove_file(project.root().join(SOURCE)).unwrap();
    let other = "0123456789abcdef0123456789abcdef01234567";
    project
        .invar(&[
            "test-plan",
            "source",
            "SHOP-214",
            "--plan",
            PLAN_FILE,
            "--repository",
            REPOSITORY,
            "--pr",
            PR,
            "--commit",
            other,
        ])
        .failure()
        .stderr(contains("the test plan is approved"))
        .stderr(contains(format!(
            "It names {SOURCE_CHECKSUM} ({REPOSITORY}#{PR} at {COMMIT})"
        )))
        .stderr(contains(format!(
            "this one is {SOURCE_CHECKSUM} ({REPOSITORY}#{PR} at {other})"
        )));
    assert!(project.read(SOURCE).is_none());
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
}

#[test]
fn source_under_an_approved_test_plan_passes_when_nothing_changes() {
    let project = with_test_plan(&example("12.2"));
    source(&project).success().stdout(contains("unchanged:"));
}

#[test]
fn source_treats_a_test_plan_whose_status_cannot_be_read_as_approved() {
    let project = with_test_plan(&example("12.1").replacen("Status: draft", "Status: ready", 1));
    let (revised, _) = revised_plan(&project);
    project.write(PLAN_FILE, &revised);
    source(&project)
        .failure()
        .stderr(contains("cannot be read, so it is treated as approved"));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
}

// --- validate -------------------------------------------------------------------

#[test]
fn validate_passes_12_1_and_warns_of_the_tests_it_cannot_find() {
    let project = with_test_plan(&example("12.1"));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success()
        .stdout(contains(format!("ok: {TEST_PLAN}")));
    let out = stdout(&out);
    assert!(
        out.contains("warning: `tests/orders/cancel.spec.ts` names no file in the test repository")
    );
    assert!(out.contains("`tests/orders/history.spec.ts`"));

    project.write("tests/orders/cancel.spec.ts", "// cancel\n");
    project.write("tests/orders/history.spec.ts", "// history\n");
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success();
    assert!(!stdout(&out).contains("warning"), "{}", stdout(&out));
}

#[test]
fn validate_passes_12_3() {
    let project = with_test_plan(&with_table(&table_of("12.3")));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success()
        .stdout(contains(format!("ok: {TEST_PLAN}")));
}

/// Example 12.11.
#[test]
fn validate_refuses_12_11_against_the_source_plan() {
    let project = with_test_plan(&with_table(&table_of("12.11")));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure()
        .stderr(contains("is not valid"));
    let out = stdout(&out);
    assert!(
        out.contains("`AC1.R5` is not an id of the source Plan"),
        "{out}"
    );
    for id in ["AC1.R1", "AC1.R2", "AC1.R3", "AC1.R4", "AC2.T3"] {
        assert!(
            out.contains(&format!(
                "`{id}` of the source Plan is neither covered nor excluded"
            )),
            "{id}: {out}"
        );
    }
    assert!(out.contains("`payments` is not in `tests.areas`"), "{out}");
    assert!(!out.contains("`AC2.T1` of the source Plan"), "{out}");
}

#[test]
fn validate_refuses_a_form_problem_at_its_line() {
    let project = with_test_plan(&with_table(&table_of("12.4")));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(
        stdout(&out).contains(&format!("{TEST_PLAN}:")),
        "{}",
        stdout(&out)
    );
}

#[test]
fn validate_refuses_a_missing_test_plan() {
    let project = project();
    project.write(PLAN_FILE, &source_plan());
    source(&project).success();
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(stdout(&out).contains("there is no test plan for SHOP-214"));
}

#[test]
fn validate_refuses_a_test_plan_with_no_source() {
    let project = project();
    project.write(TEST_PLAN, &example("12.1"));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    let out = stdout(&out);
    assert!(
        out.contains(&format!("{SOURCE}: the source Plan is not stored")),
        "{out}"
    );
    assert!(
        out.contains(&format!("{SOURCE_REF}: the source Plan is not stored")),
        "{out}"
    );
}

/// Example 12.13.
#[test]
fn validate_refuses_a_source_ref_out_of_order() {
    let project = with_test_plan(&example("12.1"));
    project.write(SOURCE_REF, &example("12.13"));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(
        stdout(&out).contains(&format!("{SOURCE_REF}:1:")),
        "{}",
        stdout(&out)
    );
}

#[test]
fn validate_refuses_a_pair_that_disagrees() {
    let project = with_test_plan(&example("12.1"));
    let (revised, _) = revised_plan(&project);
    project.write(SOURCE, &revised);
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(
        stdout(&out).contains("the two files disagree"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn validate_refuses_a_source_md_changed_after_it_was_stored() {
    let project = with_test_plan(&example("12.1"));
    project.write(SOURCE, &format!("{}\nEdited.\n", source_plan()));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(stdout(&out).contains("source.md changed after it was stored"));
}

#[test]
fn validate_refuses_source_values_that_differ_from_source_ref() {
    let project = with_test_plan(&example("12.1").replacen("Source-pr: 88", "Source-pr: 89", 1));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(
        stdout(&out).contains(&format!(
            "{TEST_PLAN}:4: `Source-pr` is `89`, and source.ref says `88`"
        )),
        "{}",
        stdout(&out)
    );
}

#[test]
fn validate_refuses_a_test_plan_of_another_ticket() {
    let project =
        with_test_plan(&example("12.1").replacen("Ticket: SHOP-214", "Ticket: SHOP-215", 1));
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    assert!(
        stdout(&out).contains("`Ticket` is `SHOP-215`"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn validate_refuses_without_a_tests_section() {
    let project = with_test_plan(&example("12.1"));
    project.write("invar.yaml", "");
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    let out = stdout(&out);
    assert!(
        out.contains("invar.yaml: there is no `tests` section, and the test-plan commands"),
        "{out}"
    );
    assert!(out.contains(&format!("\n\n{}", minimal_section())), "{out}");
}

#[test]
fn validate_refuses_an_unusable_tests_section() {
    let project = with_test_plan(&example("12.1"));
    project.write("invar.yaml", "tests:\n  dir: tests\n");
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    let out = stdout(&out);
    assert!(
        out.contains("invar.yaml: the `tests` section cannot be used, and the test-plan"),
        "{out}"
    );
    assert!(out.contains(&format!("\n\n{}", minimal_section())), "{out}");
    assert!(
        out.contains("invar.yaml: `tests.types` is required"),
        "{out}"
    );
}

// --- approve --------------------------------------------------------------------

#[test]
fn approve_shows_the_table_and_the_coverage_then_records_12_2() {
    let project = with_test_plan(&example("12.1"));
    let out = project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    let out = stdout(&out);
    assert!(
        out.contains(&format!("Test cases of SHOP-214 ({TEST_PLAN})")),
        "{out}"
    );
    assert!(out.contains("  | T1 | AC1.R1, AC2.T1 |"), "{out}");
    assert!(out.contains("  AC1     T1, T2, T3"), "{out}");
    assert!(
        out.contains("  AC1.R3  excluded: lower-level: the 404"),
        "{out}"
    );
    assert!(out.contains("  AC3     T4"), "{out}");
    assert!(out.contains(&format!("approved: {TEST_PLAN}")), "{out}");
    assert!(
        out.contains(&format!("  Approved-checksum: {APPROVED_CHECKSUM}")),
        "{out}"
    );

    // The time git's committer clock gives, in UTC (`common`: 10:00 at +02:00), and the
    // same moment's local date.
    assert!(
        out.contains("  Approved-time: 2026-10-05T08:00:00Z (UTC;"),
        "{out}"
    );

    // 12.2, but for who approved it and when.
    let written = project.read(TEST_PLAN).unwrap();
    let expected = example("12.2")
        .replacen("Approved-by: rade", "Approved-by: dev", 1)
        .replacen("Approved-at: 2026-12-21", "Approved-at: 2026-10-05", 1)
        .replacen(
            "Approved-time: 2026-12-21T09:12:05Z",
            "Approved-time: 2026-10-05T08:00:00Z",
            1,
        );
    assert_eq!(written, expected);
}

#[test]
fn approve_keeps_crlf() {
    let project = with_test_plan(&example("12.1").replace('\n', "\r\n"));
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    let written = project.read(TEST_PLAN).unwrap();
    assert!(written.contains("Status: approved\r\n"));
    assert_eq!(
        written.matches('\n').count(),
        written.matches("\r\n").count()
    );
}

/// The line and exit code of `plan approve` on an unchanged approval
/// (`core/src/cli/plan/approve.rs`).
#[test]
fn approve_on_an_unchanged_approval_does_nothing() {
    let project = with_test_plan(&example("12.2"));
    let before = project.read(TEST_PLAN).unwrap();
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success()
        .stdout(format!(
            "already approved: {TEST_PLAN} — by rade on 2026-12-21, and the body is \
             unchanged; nothing to do\n"
        ));
    assert_eq!(project.read(TEST_PLAN).unwrap(), before);
}

#[test]
fn approve_refuses_a_changed_approval_without_reapprove() {
    let changed = example("12.2").replacen("| ci      |\n", "| nightly |\n", 1);
    assert_ne!(changed, example("12.2"));
    let project = with_test_plan(&changed);
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .failure()
        .stderr(contains(
            "the test plan changed after rade approved it on 2026-12-21",
        ))
        .stderr(contains("`--reapprove`"));
    assert_eq!(project.read(TEST_PLAN).unwrap(), changed);

    project
        .invar(&["test-plan", "approve", "SHOP-214", "--reapprove"])
        .success()
        .stdout(contains(
            "re-approving: the test plan changed after rade approved it on 2026-12-21",
        ))
        .stdout(contains(format!("approved: {TEST_PLAN}")));
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn approve_refuses_an_invalid_test_plan_with_its_problems() {
    let project = with_test_plan(&with_table(&table_of("12.11")));
    let out = project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan is not valid"));
    assert!(stdout(&out).contains("`AC1.R5` is not an id of the source Plan"));
    assert_eq!(
        header_value(&project.read(TEST_PLAN).unwrap(), "Status"),
        "draft"
    );
}

/// `/invar:test-approve`: a refusal comes back on stdout with exit 0, so the skill's block
/// keeps it (plugin/NOTES.md §15).
#[test]
fn approve_with_skill_reports_a_refusal_on_stdout_and_exits_0() {
    let project = with_test_plan(&with_table(&table_of("12.11")));
    let out = project
        .invar(&["test-plan", "approve", "--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: the test plan is not valid"));
    assert!(stdout(&out).contains("`AC1.R5` is not an id of the source Plan"));

    // And an argument clap refuses.
    project
        .invar(&["test-plan", "approve", "SHOP-214", "--reaprove", "--skill"])
        .success()
        .stdout(contains("error:"))
        .stdout(contains("--reaprove"));
    // Without `--skill`, nothing changes.
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .failure()
        .stderr(contains("error: the test plan is not valid"));
    assert_eq!(
        header_value(&project.read(TEST_PLAN).unwrap(), "Status"),
        "draft"
    );
}

#[test]
fn approve_with_skill_records_as_without_it() {
    let project = with_test_plan(&example("12.1"));
    project
        .invar(&["test-plan", "approve", "--skill", "SHOP-214"])
        .success()
        .stdout(contains(format!("approved: {TEST_PLAN}")));
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn approve_refuses_a_test_plan_with_no_source() {
    let project = project();
    project.write(TEST_PLAN, &example("12.1"));
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .failure()
        .stdout(contains("the source Plan is not stored"));
}

// --- check ----------------------------------------------------------------------

#[test]
fn check_passes_12_2_and_prints_the_body() {
    let project = with_test_plan(&example("12.2"));
    let out = project.invar(&["test-plan", "check", "SHOP-214"]).success();
    let out = stdout(&out);
    let first = out.lines().next().unwrap();
    assert_eq!(
        first,
        format!(
            "ok: {TEST_PLAN} — approved by rade on 2026-12-21, unchanged since \
             ({APPROVED_CHECKSUM}); source {REPOSITORY}#{PR} at {COMMIT}"
        )
    );
    let body = &example("12.2")[example("12.2").find("## Test cases").unwrap()..];
    assert!(out.ends_with(body), "{out}");
}

#[test]
fn check_refuses_a_draft() {
    let project = with_test_plan(&example("12.1"));
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan is a draft"));
}

#[test]
fn check_refuses_a_test_plan_changed_after_approval() {
    let project = with_test_plan(&format!("{}- One more note.\n", example("12.2")));
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan changed after rade approved it"));
}

#[test]
fn check_refuses_a_source_line_changed_after_approval_in_both_files() {
    let project = with_test_plan(&example("12.2").replacen("Source-pr: 88", "Source-pr: 89", 1));
    project.write(SOURCE_REF, &example("12.12").replacen("88", "89", 1));
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan changed after rade approved it"));
}

#[test]
fn check_refuses_a_source_pair_that_does_not_hold() {
    let project = with_test_plan(&example("12.2"));
    project.write(SOURCE, &format!("{}\nEdited.\n", source_plan()));
    let out = project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan cannot be checked"));
    assert!(stdout(&out).contains("source.md changed after it was stored"));
}

#[test]
fn check_refuses_a_missing_test_plan() {
    let project = project();
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stdout(contains("there is no test plan for SHOP-214"));
}

#[test]
fn check_does_not_apply_section_8_again() {
    // Approved under these lists; then `orders` leaves them, and `check` still passes.
    let project = with_test_plan(&example("12.2"));
    project.write(
        "invar.yaml",
        &config().replace("[orders, checkout, account]", "[checkout]"),
    );
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure();
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

// --- results --------------------------------------------------------------------

/// A real report of `contracts/fixtures/junit/real/`, copied into `project` as `name`.
fn real_report(project: &Project, report: &str, name: &str) {
    let path = format!(
        "{}/../contracts/fixtures/junit/real/{report}",
        env!("CARGO_MANIFEST_DIR")
    );
    project.write(name, &fs::read_to_string(&path).unwrap());
}

#[test]
fn results_reads_the_real_playwright_report_as_example_12_15_says() {
    let project = with_test_plan(&example("12.2"));
    real_report(&project, "playwright-1.66.1-file.xml", "results/junit.xml");
    let out = project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "results/junit.xml",
        ])
        .code(1);
    let expected = block(&contract("test-plan.md"), "12.15", "```");
    assert_eq!(stdout(&out), expected);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    // A note each for T5, T9, T6, T7 and the second T2; nothing for SHOP-300 or a `T1`
    // with no ticket, and no `error:`.
    let notes: Vec<&str> = stderr.lines().collect();
    assert_eq!(notes.len(), 5, "{stderr}");
    assert!(
        notes
            .iter()
            .all(|line| line.starts_with("note: SHOP-214 T"))
    );
    for id in ["T5", "T9", "T6", "T7"] {
        assert!(
            stderr.contains(&format!(
                "names SHOP-214 {id}, which is not a test case of the test plan"
            )),
            "{stderr}"
        );
    }
    assert!(
        stderr
            .contains("names SHOP-214 T2 with the covers [AC1.R2], and T2 covers [AC1.R2, AC2.T2]")
    );
    assert!(!stderr.contains("SHOP-300") && !stderr.contains("error:"));
}

#[test]
fn results_reads_the_report_without_file_and_with_it_as_one_suite() {
    // One run with `addFileAttribute` and one without: the same tests, by `classname` and
    // `name`, each with four runs, and never `several`.
    let project = with_test_plan(&example("12.2"));
    real_report(&project, "playwright-1.66.1.xml", "a.xml");
    real_report(&project, "playwright-1.66.1-file.xml", "b.xml");
    let out = project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "a.xml",
            "b.xml",
        ])
        .code(1);
    let out = stdout(&out);
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        [
            "results: SHOP-214 — 2 of 4 test cases passed, from 2 reports",
            "test plan: approved 2026-12-21T09:12:05Z, for example/shop#88 at \
             b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3",
            "report: a.xml, made 2026-12-21T09:50:17Z",
            "report: b.xml, made 2026-12-21T09:50:20Z",
            "T1 passed: SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1] \
             (tests/orders/cancel.spec.ts), 4 runs",
            "T2 failed: orders › cancel › SHOP-214 T2: a paid pending order cannot be \
             cancelled [AC1.R2, AC2.T2] (tests/orders/cancel.spec.ts), failure in 2 of 4 runs \
             (mobile): the 403 on a small screen",
            "T3 failed: SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3] \
             (tests/orders/cancel.spec.ts), failure in 4 of 4 runs (desktop, mobile): the \
             cancel of a shipped order",
            "T4 passed: SHOP-214 › T4: the history shows the cancel [AC3] \
             (tests/orders/history.spec.ts), 4 runs",
        ]
    );
}

#[test]
fn results_without_file_shows_the_classname() {
    let project = with_test_plan(&example("12.2"));
    real_report(&project, "playwright-1.66.1.xml", "a.xml");
    let out = project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "a.xml"])
        .code(1);
    assert!(
        stdout(&out).contains(
            "T4 passed: SHOP-214 › T4: the history shows the cancel [AC3] \
             (orders/history.spec.ts), 2 runs"
        ),
        "{}",
        stdout(&out)
    );
}

/// A report in which every test case of 12.2 passed, T2 skipped on one project.
const ALL_PASSED: &str = r#"<testsuites>
<testsuite name="orders/cancel.spec.ts" hostname="desktop">
<testcase name="SHOP-214 T1: cancels [AC1.R1, AC2.T1]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T2: refuses [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T3: refuses [AC1.R4, AC2.T3]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T4: shows [AC3]" classname="orders/history.spec.ts"/>
</testsuite>
<testsuite name="orders/cancel.spec.ts" hostname="mobile">
<testcase name="SHOP-214 T2: refuses [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts"><skipped/></testcase>
</testsuite>
</testsuites>
"#;

#[test]
fn results_exits_0_when_every_test_case_passed() {
    let project = with_test_plan(&example("12.2"));
    project.write("junit.xml", ALL_PASSED);
    let out = project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .success();
    let out = stdout(&out);
    assert!(out.starts_with("results: SHOP-214 — 4 of 4 test cases passed, from 1 report\n"));
    assert!(out.contains(
        "T2 passed: SHOP-214 T2: refuses [AC1.R2, AC2.T2] (orders/cancel.spec.ts), 2 runs, \
         skipped in 1 of 2 runs (mobile)"
    ));
}

#[test]
fn results_refuses_what_check_refuses_and_reads_no_report() {
    let project = with_test_plan(&example("12.1"));
    project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "missing.xml",
        ])
        .code(1)
        .stdout("")
        .stderr(contains("error: ").and(contains("the test plan is a draft")));
    let project = with_test_plan(&format!("{}- One more note.\n", example("12.2")));
    project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "missing.xml",
        ])
        .code(1)
        .stderr(contains("the test plan changed after rade approved it"));
}

#[test]
fn results_refuses_every_report_it_cannot_read_and_reports_nothing() {
    let project = with_test_plan(&example("12.2"));
    project.write("empty.xml", "");
    project.write("bad.xml", "this is not xml");
    project.write("good.xml", ALL_PASSED);
    let out = project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "good.xml",
            "missing.xml",
            "empty.xml",
            "bad.xml",
        ])
        .code(1)
        .stdout("");
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(stderr.starts_with("error: cannot read the test results, and nothing was reported:"));
    for (file, says) in [
        ("missing.xml", "there is no such file"),
        ("empty.xml", "the report is empty"),
        ("bad.xml", "not well-formed XML"),
    ] {
        assert!(
            stderr
                .lines()
                .any(|line| line.contains(file) && line.contains(says)),
            "{stderr}"
        );
    }
    assert!(!stderr.contains("good.xml"));
}

#[test]
fn results_maps_an_absolute_file_with_the_report_root_and_refuses_one_outside() {
    let project = with_test_plan(&example("12.2"));
    project.write(
        "junit.xml",
        &ALL_PASSED.replace(
            r#"classname="orders/history.spec.ts""#,
            r#"classname="orders/history.spec.ts" file="/project/tests/orders/history.spec.ts""#,
        ),
    );
    project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .code(1)
        .stderr(contains("give that path with `--report-root`"));
    let out = project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "junit.xml",
            "--report-root",
            "/project",
        ])
        .success();
    assert!(stdout(&out).contains("(tests/orders/history.spec.ts), 1 run"));
    project
        .invar(&[
            "test-plan",
            "results",
            "SHOP-214",
            "--results",
            "junit.xml",
            "--report-root",
            "project",
        ])
        .code(1)
        .stderr(contains("`--report-root project` is not an absolute path"));
}

#[test]
fn results_needs_a_report() {
    let project = with_test_plan(&example("12.2"));
    project
        .invar(&["test-plan", "results", "SHOP-214"])
        .code(1)
        .stderr(contains("--results <REPORT>"));
}

// --- refresh and diff (§13.3, §16) ------------------------------------------------

const NEW_COMMIT: &str = "9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b";
/// The approval digest of the revised Plan of 12.16, with `Acceptance: skipped`.
const REVISED_CHECKSUM: &str =
    "sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61";
const PREVIOUS_FILE: &str = "previous/spec.md";
const CHANGES: &str = ".invar/tests/SHOP-214/changes.txt";

/// The revised Plan of example 12.16: 9.15 with the case table of 12.16, approved.
fn revised_9_15() -> String {
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let start = draft.find("  | case |").unwrap();
    let end = draft[start..].find("\n\n").unwrap() + start + 1;
    let table = block(&contract("test-plan.md"), "12.16", "```");
    approve_plan(
        &format!("{}{}{}", &draft[..start], table, &draft[end..]),
        REVISED_CHECKSUM,
    )
}

fn source_at(project: &Project, commit: &str, refresh: bool) -> assert_cmd::assert::Assert {
    let mut args = vec![
        "test-plan",
        "source",
        "SHOP-214",
        "--plan",
        PLAN_FILE,
        "--repository",
        REPOSITORY,
        "--pr",
        PR,
        "--commit",
        commit,
    ];
    if refresh {
        args.push("--refresh");
    }
    project.invar(&args)
}

/// 12.2 approved, then the revised Plan of 12.16 stored with `--refresh`.
fn refreshed() -> Project {
    let project = with_test_plan(&example("12.2"));
    project.write(PLAN_FILE, &revised_9_15());
    source_at(&project, NEW_COMMIT, true).success();
    project
}

fn diff(project: &Project, previous: Option<&str>) -> assert_cmd::assert::Assert {
    let mut args = vec!["test-plan", "diff", "SHOP-214"];
    if let Some(previous) = previous {
        args.extend(["--previous", previous]);
    }
    project.invar(&args)
}

#[test]
fn the_revised_plan_of_12_16_has_the_checksum_it_states() {
    let project = project();
    let plan = revised_9_15();
    let body = &plan[plan.match_indices("---\n").nth(1).unwrap().0 + 4..];
    project.write(
        "scratch/digest.txt",
        &format!("Acceptance: skipped\n{}", body.trim_start_matches('\n')),
    );
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    assert_eq!(hashed.split_whitespace().next().unwrap(), REVISED_CHECKSUM);
}

/// Example 12.16: the test plan back to draft, its `Source-` lines and body kept.
#[test]
fn source_refresh_stores_a_new_plan_and_returns_the_test_plan_to_draft() {
    let project = with_test_plan(&example("12.2"));
    project.write(PLAN_FILE, &revised_9_15());
    let out = source_at(&project, NEW_COMMIT, true).success();
    assert_eq!(
        stdout(&out),
        block(&contract("test-plan.md"), "12.16", "````")
    );
    assert_eq!(project.read(SOURCE).unwrap(), revised_9_15());
    let draft = example("12.2")
        .replacen("Status: approved", "Status: draft", 1)
        .replacen("Approved-by: rade", "Approved-by:", 1)
        .replacen("Approved-at: 2026-12-21", "Approved-at:", 1)
        .replacen("Approved-time: 2026-12-21T09:12:05Z", "Approved-time:", 1)
        .replacen(
            &format!("Approved-checksum: {APPROVED_CHECKSUM}"),
            "Approved-checksum:",
            1,
        );
    assert_eq!(project.read(TEST_PLAN).unwrap(), draft);
    assert_eq!(draft, draft_after_approval());
}

#[test]
fn source_refresh_keeps_crlf_and_comments_of_the_test_plan() {
    let approved = example("12.2")
        .replacen("Status: approved", "Status: approved # the tester's", 1)
        .replace('\n', "\r\n");
    let project = with_test_plan(&approved);
    project.write(PLAN_FILE, &revised_9_15());
    source_at(&project, NEW_COMMIT, true).success();
    let draft = project.read(TEST_PLAN).unwrap();
    assert!(
        draft.contains("Status: draft # the tester's\r\n"),
        "{draft}"
    );
    assert!(draft.contains("Approved-by:\r\n"));
    assert!(draft.contains(&format!("Source-checksum: {SOURCE_CHECKSUM}\r\n")));
}

#[test]
fn source_refresh_with_the_same_plan_changes_nothing() {
    let project = with_test_plan(&example("12.2"));
    let before = project.read(TEST_PLAN).unwrap();
    let out = source_at(&project, NEW_COMMIT, true).success();
    assert!(stdout(&out).starts_with(&format!(
        "unchanged: {SOURCE} ({SOURCE_CHECKSUM}) is the Plan the test plan names, read at {COMMIT}; nothing to refresh"
    )));
    assert_eq!(project.read(TEST_PLAN).unwrap(), before);
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn source_refresh_under_a_draft_replaces_and_names_the_previous_plan() {
    let project = with_test_plan(&example("12.1"));
    project.write(PLAN_FILE, &revised_9_15());
    let out = source_at(&project, NEW_COMMIT, true).success();
    let out = stdout(&out);
    assert!(out.starts_with(&format!(
        "replaced: {SOURCE} ({SOURCE_CHECKSUM} → {REVISED_CHECKSUM})"
    )));
    assert!(out.contains(&format!(
        "previous: {REPOSITORY}#{PR} at {COMMIT} ({SOURCE_CHECKSUM})"
    )));
    assert_eq!(project.read(TEST_PLAN).unwrap(), example("12.1"));
}

#[test]
fn source_refresh_under_no_test_plan_stores() {
    let project = project();
    project.write(PLAN_FILE, &revised_9_15());
    let out = source_at(&project, NEW_COMMIT, true).success();
    assert!(stdout(&out).starts_with("stored:"));
    assert!(!stdout(&out).contains("previous:"));
}

#[test]
fn source_without_refresh_still_refuses_a_new_plan_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    project.write(PLAN_FILE, &revised_9_15());
    source_at(&project, NEW_COMMIT, false)
        .failure()
        .stderr(contains("not replaced without `--refresh`"));
    assert_eq!(project.read(TEST_PLAN).unwrap(), example("12.2"));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
}

#[test]
fn source_refresh_refuses_a_test_plan_whose_status_cannot_be_read() {
    let project = with_test_plan(&example("12.2").replacen("Status: approved", "Status: done", 1));
    project.write(PLAN_FILE, &revised_9_15());
    source_at(&project, NEW_COMMIT, true)
        .failure()
        .stderr(contains("It cannot be refreshed"));
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
}

/// The pair cannot be written after the test plan returned to draft: a draft and the
/// pair it was approved for, which a second `--refresh` completes (§13.3 step 4, D-18).
#[test]
fn source_refresh_that_cannot_write_the_pair_leaves_a_draft_and_the_old_pair() {
    let project = with_test_plan(&example("12.2"));
    project.write(PLAN_FILE, &revised_9_15());
    let staging = project
        .root()
        .join(".invar/tests/SHOP-214/.source.md.invar-tmp");
    fs::create_dir(&staging).unwrap();
    source_at(&project, NEW_COMMIT, true)
        .failure()
        .stderr(contains("cannot store the Plan"));
    assert_eq!(project.read(TEST_PLAN).unwrap(), draft_after_approval());
    assert_eq!(project.read(SOURCE).unwrap(), source_plan());
    assert_eq!(project.read(SOURCE_REF).unwrap(), example("12.12"));
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains("the test plan is a draft"));

    fs::remove_dir(&staging).unwrap();
    let out = source_at(&project, NEW_COMMIT, true).success();
    assert!(stdout(&out).starts_with("replaced:"));
    assert!(stdout(&out).contains(&format!("previous: {REPOSITORY}#{PR} at {COMMIT}")));
    diff(&project, None).success();
}

/// Example 12.17.
#[test]
fn diff_with_the_previous_plan_says_what_changed_as_12_17() {
    let project = refreshed();
    project.write(PREVIOUS_FILE, &source_plan());
    let out = diff(&project, Some(PREVIOUS_FILE)).success();
    let expected = block(&contract("test-plan.md"), "12.17", "```");
    assert_eq!(stdout(&out), expected);
    assert_eq!(project.read(CHANGES).unwrap(), expected);
}

#[test]
fn diff_refuses_a_previous_plan_that_is_not_the_approved_one() {
    let project = refreshed();
    project.write(PREVIOUS_FILE, &revised_9_15());
    diff(&project, Some(PREVIOUS_FILE))
        .failure()
        .stderr(contains(format!(
            "its `Approved-checksum` is {REVISED_CHECKSUM}, and the test plan was written for {SOURCE_CHECKSUM}"
        )));
    assert!(project.read(CHANGES).is_none());
}

#[test]
fn diff_refuses_a_previous_plan_changed_after_approval() {
    let project = refreshed();
    project.write(PREVIOUS_FILE, &format!("{}\nEdited.\n", source_plan()));
    diff(&project, Some(PREVIOUS_FILE))
        .failure()
        .stderr(contains("the Plan changed after it was approved"));
}

#[test]
fn diff_without_a_previous_plan_says_it_is_not_available() {
    let project = refreshed();
    diff(&project, None)
        .success()
        .stdout(contains("the previous Plan is not available"))
        .stdout(contains(SOURCE_CHECKSUM))
        .stdout(contains("Review every row and note"));
    assert!(project.read(CHANGES).is_none());
}

#[test]
fn diff_finds_the_previous_plan_in_the_test_repositorys_history() {
    let project = with_test_plan(&example("12.2"));
    project.commit_all("the approved test plan of SHOP-214");
    project.write(PLAN_FILE, &revised_9_15());
    source_at(&project, NEW_COMMIT, true).success();
    let out = stdout(&diff(&project, None).success());
    let expected = block(&contract("test-plan.md"), "12.17", "```");
    let rev = project.git(&["rev-parse", "HEAD"]);
    let mut lines = out.lines();
    assert_eq!(lines.next(), expected.lines().next());
    assert_eq!(
        lines.next().unwrap(),
        format!(
            "previous Plan: source.md at {} of this repository",
            rev.trim()
        )
    );
    assert_eq!(
        lines.collect::<Vec<_>>(),
        expected.lines().skip(2).collect::<Vec<_>>()
    );
}

#[test]
fn diff_prints_changes_txt_after_the_designer_copied_source_ref() {
    let project = refreshed();
    project.write(PREVIOUS_FILE, &source_plan());
    let first = stdout(&diff(&project, Some(PREVIOUS_FILE)).success());
    // The designer copies source.ref into the header: the test plan names the new Plan.
    let draft = project
        .read(TEST_PLAN)
        .unwrap()
        .replacen(COMMIT, NEW_COMMIT, 1)
        .replacen(SOURCE_CHECKSUM, REVISED_CHECKSUM, 1);
    project.write(TEST_PLAN, &draft);
    fs::remove_file(project.root().join(PREVIOUS_FILE)).unwrap();
    assert_eq!(stdout(&diff(&project, None).success()), first);
}

#[test]
fn diff_ignores_changes_txt_for_another_plan() {
    let project = refreshed();
    project.write(PREVIOUS_FILE, &source_plan());
    diff(&project, Some(PREVIOUS_FILE)).success();
    project.write(
        CHANGES,
        &project
            .read(CHANGES)
            .unwrap()
            .replace(REVISED_CHECKSUM, SOURCE_CHECKSUM),
    );
    diff(&project, None)
        .success()
        .stdout(contains("the previous Plan is not available"));
}

#[test]
fn diff_when_the_test_plan_names_the_stored_plan_compares_nothing() {
    let project = with_test_plan(&example("12.2"));
    diff(&project, None)
        .success()
        .stdout(contains("the test plan names the stored Plan"));
}

#[test]
fn diff_of_a_renumbered_plan_reads_each_id_as_changed() {
    // AC2 removed: AC3 becomes AC2, and AC3 is gone.
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let start = draft.find("- AC2:").unwrap();
    let end = draft.find("- AC3:").unwrap();
    let renumbered =
        format!("{}{}", &draft[..start], &draft[end..]).replacen("- AC3:", "- AC2:", 1);
    let project = with_test_plan(&example("12.2"));
    project.write(PLAN_FILE, &approve_plan(&renumbered, SOURCE_CHECKSUM));
    let body = renumbered[renumbered.match_indices("---\n").nth(1).unwrap().0 + 4..]
        .trim_start_matches('\n')
        .to_owned();
    project.write(
        "scratch/digest.txt",
        &format!("Acceptance: skipped\n{body}"),
    );
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    let checksum = hashed.split_whitespace().next().unwrap().to_owned();
    project.write(PLAN_FILE, &approve_plan(&renumbered, &checksum));
    source_at(&project, NEW_COMMIT, true).success();
    project.write(PREVIOUS_FILE, &source_plan());
    let out = stdout(&diff(&project, Some(PREVIOUS_FILE)).success());
    assert!(out.contains(": 1 changed, 0 added, 4 removed\n"), "{out}");
    assert!(
        out.contains("changed AC2, covered by T1, T2, T3\n"),
        "{out}"
    );
    assert!(out.contains("removed AC2.T1, covered by T1\n"), "{out}");
    assert!(out.contains("removed AC3, covered by T4\n"), "{out}");
}

#[test]
fn check_names_a_stale_source_under_an_approved_test_plan() {
    let project = with_test_plan(&example("12.2"));
    // The pair replaced outside `source`: it holds, and is another Plan.
    project.write(SOURCE, &revised_9_15());
    project.write(
        SOURCE_REF,
        &example("12.12").replacen(COMMIT, NEW_COMMIT, 1).replacen(
            SOURCE_CHECKSUM,
            REVISED_CHECKSUM,
            1,
        ),
    );
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains(
            "stale source — the test plan was approved for the Plan",
        ))
        .stderr(contains(SOURCE_CHECKSUM))
        .stderr(contains(REVISED_CHECKSUM))
        .stderr(contains("invar test-plan diff SHOP-214"))
        .stderr(contains("--refresh"));
    project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "none.xml"])
        .failure()
        .stderr(contains("stale source"));
}

#[test]
fn check_names_a_stale_source_under_a_refreshed_draft() {
    let project = refreshed();
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .failure()
        .stderr(contains(
            "stale source — the test plan is a draft written for the Plan",
        ))
        .stderr(contains("invar test-plan diff SHOP-214"));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure()
        .stdout(contains(
            "`invar test-plan diff SHOP-214` says what changed",
        ));
}

/// Example 12.18, and the whole round: approve, refresh, diff, the designer's edit,
/// validate, approve again.
#[test]
fn the_full_refresh_round_ends_in_a_new_approval() {
    let project = with_test_plan(&example("12.1"));
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    project.write(PLAN_FILE, &revised_9_15());
    let out = stdout(&source_at(&project, NEW_COMMIT, true).success());
    assert!(out.starts_with("refreshed:"));
    project.write(PREVIOUS_FILE, &source_plan());
    diff(&project, Some(PREVIOUS_FILE)).success();

    project.write(TEST_PLAN, &example("12.18"));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success();
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
    // What changed is still there for whoever reads the test plan's PR.
    diff(&project, None)
        .success()
        .stdout(contains("changed AC1.R2"));
}

// --- retired rows (test-plan.md §6.6, D-24) -------------------------------------

const V2_COMMIT: &str = "c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f6";
const V3_COMMIT: &str = "d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f607";

/// `draft`, a Plan of SHOP-214, approved with `Acceptance: skipped` and its own digest.
fn approved(project: &Project, draft: &str) -> String {
    let body = draft[draft.match_indices("---\n").nth(1).unwrap().0 + 4..].trim_start_matches('\n');
    project.write(
        "scratch/digest.txt",
        &format!("Acceptance: skipped\n{body}"),
    );
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    let checksum = hashed.split_whitespace().next().unwrap().to_owned();
    fs::remove_dir_all(project.root().join("scratch")).unwrap();
    approve_plan(draft, &checksum)
}

/// 9.15 without its last case (`AC1.R4`), its last transition (`AC2.T3`) and its last
/// criterion (`AC3`): no other id moves.
fn plan_v2() -> String {
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let draft = draft.replacen(
        "  | R4   | shipped | no   | owner      | 409        | unchanged |\n",
        "",
        1,
    );
    let draft = draft.replacen("      shipped --> shipped: T3 cancel refused\n", "", 1);
    let start = draft.find("- AC3: ").unwrap();
    let end = draft.find("## Implementation context").unwrap();
    format!("{}{}", &draft[..start], &draft[end..])
}

/// `plan_v2` with `AC3` back, as 9.15 writes it.
fn plan_v3() -> String {
    plan_v2().replacen(
        "## Implementation context",
        "- AC3: Given an order I cancelled, when I open my order history, then it is\n  \
         listed with status `cancelled`.\n\n## Implementation context",
        1,
    )
}

/// The table of 12.1 after `plan_v2`: `T3`, in the middle, and `T4`, the last row, are
/// retired, and no id moves.
const RETIRED_V2: &str = "\
| id | covers         | type | area   | level      | test                                     | run |
|----|----------------|------|--------|------------|------------------------------------------|-----|
| T1 | AC1.R1, AC2.T1 | ui   | orders | smoke      | new                                      | ci  |
| T2 | AC1.R2, AC2.T2 | api  | orders | regression | new                                      | ci  |
| T3 | -              |      |        |            | removed: AC1.R4 and AC2.T3 are no longer in the Plan |     |
| -  | AC1.R3         |      |        |            | lower-level: the application's request tests cover it | |
| T4 | -              |      |        |            | removed: AC3 is no longer in the Plan    |     |
";

/// `RETIRED_V2` after `plan_v3`: `AC3` is back, in a new row with the next id.
fn retired_v3() -> String {
    format!("{RETIRED_V2}| T5 | AC3           | ui   | orders | regression | new | nightly |\n")
}

/// The test plan of 12.1 with `table`, its `Source-` lines naming `commit` and the Plan
/// stored by `source`.
fn test_plan_for(project: &Project, table: &str, commit: &str) -> String {
    let stored = fs::read_to_string(project.root().join(SOURCE_REF)).unwrap();
    let checksum = header_value(&stored, "Source-checksum");
    with_table(table)
        .replacen(COMMIT, commit, 1)
        .replacen(SOURCE_CHECKSUM, &checksum, 1)
}

/// 12.2 approved under 9.15, then refreshed to `plan_v2`.
fn refreshed_to_v2() -> Project {
    let project = with_test_plan(&example("12.2"));
    let v2 = approved(&project, &plan_v2());
    project.write(PLAN_FILE, &v2);
    source_at(&project, V2_COMMIT, true).success();
    project
}

#[test]
fn a_middle_row_and_the_last_row_are_retired_then_a_row_is_added_and_no_id_moves() {
    let project = refreshed_to_v2();
    project.write(PREVIOUS_FILE, &source_plan());
    let out = stdout(&diff(&project, Some(PREVIOUS_FILE)).success());
    for removed in [
        "removed AC1.R4, covered by T3",
        "removed AC2.T3, covered by T3",
        "removed AC3, covered by T4",
    ] {
        assert!(out.contains(removed), "{out}");
    }

    // The designer retires T3 and T4; T1, T2 and the `-` row stay where they were.
    let v2 = test_plan_for(&project, RETIRED_V2, V2_COMMIT);
    project.write(TEST_PLAN, &v2);
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success();
    let approve = stdout(
        &project
            .invar(&["test-plan", "approve", "SHOP-214"])
            .success(),
    );
    // The coverage names no retired row: it covers nothing.
    let coverage = &approve
        [approve.find("Coverage of the source Plan:").unwrap()..approve.find("approved:").unwrap()];
    assert!(coverage.contains("AC2.T2  T2"), "{approve}");
    assert!(
        !coverage.contains("T3") && !coverage.contains("T4"),
        "{approve}"
    );
    project.invar(&["test-plan", "check", "SHOP-214"]).success();

    // AC3 comes back: a new row, T5, and T4 stays retired.
    let v3 = approved(&project, &plan_v3());
    project.write(PLAN_FILE, &v3);
    source_at(&project, V3_COMMIT, true).success();
    project.write(
        TEST_PLAN,
        &test_plan_for(&project, &retired_v3(), V3_COMMIT),
    );
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success();
    let text = fs::read_to_string(project.root().join(TEST_PLAN)).unwrap();
    let ids: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("| T") || line.starts_with("| -"))
        .map(|line| line.split('|').nth(1).unwrap().trim())
        .collect();
    assert_eq!(ids, ["T1", "T2", "T3", "-", "T4", "T5"]);
}

#[test]
fn a_retired_id_given_to_the_new_row_is_refused() {
    let project = refreshed_to_v2();
    let v3 = approved(&project, &plan_v3());
    project.write(PLAN_FILE, &v3);
    source_at(&project, V3_COMMIT, false).success();
    let table = RETIRED_V2.replacen(
        "| T4 | -              |      |        |            | removed: AC3 is no longer in the Plan    |     |\n",
        "| T4 | -              |      |        |            | removed: AC3 is no longer in the Plan    |     |\n\
         | T4 | AC3 | ui | orders | regression | new | nightly |\n",
        1,
    );
    project.write(TEST_PLAN, &test_plan_for(&project, &table, V3_COMMIT));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure()
        .stdout(contains("`T4` appears twice"));
}

#[test]
fn a_deleted_retired_row_is_refused_as_a_gap() {
    let project = refreshed_to_v2();
    let table = RETIRED_V2.replacen(
        "| T3 | -              |      |        |            | removed: AC1.R4 and AC2.T3 are no longer in the Plan |     |\n",
        "",
        1,
    );
    project.write(TEST_PLAN, &test_plan_for(&project, &table, V2_COMMIT));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure()
        .stdout(contains("`T4` is out of sequence"))
        .stdout(contains("stays in the table as a retired row"));
}

#[test]
fn results_does_not_list_a_retired_row_and_notes_its_test() {
    let project = refreshed_to_v2();
    project.write(TEST_PLAN, &test_plan_for(&project, RETIRED_V2, V2_COMMIT));
    project
        .invar(&["test-plan", "approve", "SHOP-214"])
        .success();
    project.write(
        "junit.xml",
        r#"<testsuites>
<testsuite name="orders">
<testcase name="SHOP-214 T1: cancels [AC1.R1, AC2.T1]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T2: refuses [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T3: refuses a shipped order [AC1.R4, AC2.T3]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T4: shows [AC3]" classname="orders/history.spec.ts"/>
</testsuite>
</testsuites>
"#,
    );
    let out = project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .success();
    let lines: Vec<String> = stdout(&out).lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(
        lines[0],
        "results: SHOP-214 — 2 of 2 test cases passed, from 1 report"
    );
    assert!(lines[3].starts_with("T1 passed") && lines[4].starts_with("T2 passed"));
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    for id in ["T3", "T4"] {
        assert!(
            stderr.contains(&format!(
                "names SHOP-214 {id}, which the test plan has retired"
            )),
            "{stderr}"
        );
    }
}

#[test]
fn a_retired_row_covers_nothing() {
    // An id only a retired row stood for is neither covered nor excluded.
    let project = with_test_plan(&with_table(
        "| id | covers | type | area | level | test | run |\n\
         |----|--------|------|------|-------|------|-----|\n\
         | T1 | AC1.R1, AC1.R2, AC1.R3, AC1.R4, AC2.T1, AC2.T2, AC2.T3 | ui | orders | smoke | new | ci |\n\
         | T2 | - | | | | removed: AC3 is no longer tested | |\n",
    ));
    project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .failure()
        .stdout(contains(
            "`AC3` of the source Plan is neither covered nor excluded",
        ));
}

// --- results: the age of a report (§15, *from 1.4.0*) ------------------------------

/// 9.15 with `AC1.R2` answering 409, not 403: only the text of a covered id changes, so
/// no test's ticket, id or covers does.
fn plan_409() -> String {
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let row = "  | R2   | pending | yes  | owner      | 403        | unchanged |";
    assert!(draft.contains(row));
    draft.replacen(row, &row.replacen("403", "409", 1), 1)
}

/// A report in which every test case of 12.1 passed, its suite written with
/// `attributes`, such as ` timestamp="…"`.
fn passing_report(attributes: &str) -> String {
    format!(
        r#"<testsuites>
<testsuite name="orders"{attributes}>
<testcase name="SHOP-214 T1: cancels [AC1.R1, AC2.T1]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T2: refuses a paid order [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T3: refuses a shipped order [AC1.R4, AC2.T3]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T4: shows the cancel [AC3]" classname="orders/history.spec.ts"/>
</testsuite>
</testsuites>
"#
    )
}

fn made_at(timestamp: &str) -> String {
    passing_report(&format!(r#" timestamp="{timestamp}""#))
}

fn results(project: &Project, reports: &[&str]) -> assert_cmd::assert::Assert {
    let mut args = vec!["test-plan", "results", "SHOP-214", "--results"];
    args.extend(reports);
    project.invar(&args)
}

fn approve_at(project: &Project, time: &str, reapprove: bool) -> assert_cmd::assert::Assert {
    let mut args = vec!["test-plan", "approve", "SHOP-214"];
    if reapprove {
        args.push("--reapprove");
    }
    project.invar_at(time, &args)
}

fn stderr_of(out: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(out.get_output().stderr.clone()).unwrap()
}

/// The issue's four steps (#265), within one day: an old report must not read as passed
/// after the test plan was refreshed and approved again, and a new run reads as before.
#[test]
fn an_old_report_after_a_refresh_and_a_new_approval_is_stale_within_one_day() {
    // 1. Approved at 09:00; a run at 09:30 passes every test case.
    let project = with_test_plan(&example("12.1"));
    approve_at(&project, "2026-12-25T09:00:00Z", false).success();
    project.write("results/junit.xml", &made_at("2026-12-25T09:30:00.120Z"));
    let out = results(&project, &["results/junit.xml"]).success();
    assert_eq!(
        stdout(&out).lines().take(3).collect::<Vec<_>>(),
        [
            "results: SHOP-214 — 4 of 4 test cases passed, from 1 report",
            "test plan: approved 2026-12-25T09:00:00Z, for example/shop#88 at \
             b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3",
            "report: results/junit.xml, made 2026-12-25T09:30:00Z",
        ]
    );

    // 2. The Plan changes: `AC1.R2` answers 409, not 403.
    let revised = approved(&project, &plan_409());
    project.write(PLAN_FILE, &revised);

    // 3. `source --refresh` returns the test plan to draft, its `Approved-time` emptied;
    //    the tester updates the `Source-` lines and approves it again at 14:00. No test
    //    is changed or run.
    source_at(&project, V2_COMMIT, true).success();
    let draft = project.read(TEST_PLAN).unwrap();
    assert_eq!(header_value(&draft, "Status"), "draft");
    assert!(draft.contains("\nApproved-time:\n"), "{draft}");
    let checksum = header_value(&project.read(SOURCE_REF).unwrap(), "Source-checksum");
    project.write(
        TEST_PLAN,
        &draft
            .replacen(COMMIT, V2_COMMIT, 1)
            .replacen(SOURCE_CHECKSUM, &checksum, 1),
    );
    approve_at(&project, "2026-12-25T14:00:00Z", false)
        .success()
        .stdout(contains("  Approved-at: 2026-12-25\n"))
        .stdout(contains("  Approved-time: 2026-12-25T14:00:00Z (UTC;"));

    // 4. The old report is stale: named with both times, no row passes on it, exit 1.
    let out = results(&project, &["results/junit.xml"]).code(1);
    assert_eq!(
        stdout(&out).lines().collect::<Vec<_>>(),
        [
            "results: SHOP-214 — 0 of 4 test cases passed, from 1 report, and it is stale",
            "test plan: approved 2026-12-25T14:00:00Z, for example/shop#88 at \
             c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f6",
            "stale report: results/junit.xml, made 2026-12-25T09:30:00Z, before the approval \
             at 2026-12-25T14:00:00Z; its tests are not counted: run them again",
            "T1 not run (stale report): SHOP-214 T1: cancels [AC1.R1, AC2.T1] \
             (orders/cancel.spec.ts), only in a stale report",
            "T2 not run (stale report): SHOP-214 T2: refuses a paid order [AC1.R2, AC2.T2] \
             (orders/cancel.spec.ts), only in a stale report",
            "T3 not run (stale report): SHOP-214 T3: refuses a shipped order [AC1.R4, AC2.T3] \
             (orders/cancel.spec.ts), only in a stale report",
            "T4 not run (stale report): SHOP-214 T4: shows the cancel [AC3] \
             (orders/history.spec.ts), only in a stale report",
        ]
    );
    assert_eq!(stderr_of(&out), "");

    // A run after the approval reads as it always did: 15:05 at +01:00 is 14:05 UTC.
    project.write("results/junit.xml", &made_at("2026-12-25T15:05:00+01:00"));
    let out = results(&project, &["results/junit.xml"]).success();
    let out = stdout(&out);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "results: SHOP-214 — 4 of 4 test cases passed, from 1 report",
            "test plan: approved 2026-12-25T14:00:00Z, for example/shop#88 at \
             c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f6",
            "report: results/junit.xml, made 2026-12-25T14:05:00Z",
        ]
    );
    assert!(
        lines[3..].iter().all(|line| line.contains(" passed: ")),
        "{out}"
    );
}

#[test]
fn a_report_made_in_the_second_of_the_approval_is_stale_and_one_a_second_later_is_not() {
    let project = with_test_plan(&example("12.1"));
    approve_at(&project, "2026-12-25T10:00:00Z", false).success();
    project.write("same.xml", &made_at("2026-12-25T10:00:00.999Z"));
    project.write("next.xml", &made_at("2026-12-25T10:00:01Z"));
    results(&project, &["same.xml"]).code(1).stdout(contains(
        "stale report: same.xml, made 2026-12-25T10:00:00Z, before the \
             approval at 2026-12-25T10:00:00Z",
    ));
    results(&project, &["next.xml"])
        .success()
        .stdout(contains("report: next.xml, made 2026-12-25T10:00:01Z\n"));
}

#[test]
fn with_several_reports_the_stale_one_is_named_fails_the_results_and_passes_no_row() {
    let project = with_test_plan(&example("12.1"));
    approve_at(&project, "2026-12-25T10:00:00Z", false).success();
    project.write("old.xml", &made_at("2026-12-24T17:00:00Z"));
    // The new run has no T1.
    let new = made_at("2026-12-25T11:00:00Z");
    let new = new
        .lines()
        .filter(|line| !line.contains("SHOP-214 T1:"))
        .collect::<Vec<_>>()
        .join("\n");
    project.write("new.xml", &new);
    let out = results(&project, &["old.xml", "new.xml"]).code(1);
    let out = stdout(&out);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "results: SHOP-214 — 3 of 4 test cases passed, from 2 reports, 1 of them stale"
    );
    assert!(lines[2].starts_with("stale report: old.xml, made 2026-12-24T17:00:00Z"));
    assert_eq!(lines[3], "report: new.xml, made 2026-12-25T11:00:00Z");
    assert!(
        lines[4].starts_with("T1 not run (stale report): SHOP-214 T1: cancels"),
        "{out}"
    );
    assert!(
        lines[5..].iter().all(|line| line.contains(" passed: ")),
        "{out}"
    );

    // Every row passes in the new run: the stale report still fails the results.
    project.write("new.xml", &made_at("2026-12-25T11:00:00Z"));
    let out = results(&project, &["old.xml", "new.xml"]).code(1);
    assert!(stdout(&out).starts_with(
        "results: SHOP-214 — 4 of 4 test cases passed, from 2 reports, 1 of them stale\n"
    ));
}

#[test]
fn a_report_without_a_timestamp_or_without_a_zone_warns_and_exits_as_before() {
    let project = with_test_plan(&example("12.2"));
    for (report, why) in [
        (passing_report(""), "its suites have no `timestamp`"),
        (
            made_at("2026-12-21T08:00:00"),
            "its `timestamp` `2026-12-21T08:00:00` has no time zone, and none is assumed",
        ),
    ] {
        project.write("junit.xml", &report);
        let out = results(&project, &["junit.xml"]).success();
        assert!(
            stdout(&out)
                .contains("\nreport: junit.xml, made at a time it does not say, its age unknown\n"),
            "{}",
            stdout(&out)
        );
        assert_eq!(
            stderr_of(&out),
            format!(
                "warning: the age of junit.xml cannot be checked: {why}, so a run from before \
                 the approval counts as a current one\n"
            )
        );
    }
}

#[test]
fn a_test_plan_approved_before_approved_time_is_approved_warns_and_reapprove_records_it() {
    let old = example("12.2").replacen("Approved-time: 2026-12-21T09:12:05Z\n", "", 1);
    let project = with_test_plan(&old);
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .success()
        .stdout(contains("ok: "));
    project.write("junit.xml", &made_at("2026-12-01T08:00:00Z"));
    let out = results(&project, &["junit.xml"]).success();
    assert!(stdout(&out).contains(
        "\ntest plan: approved on 2026-12-21, at a time not recorded, for example/shop#88"
    ));
    let warning = stderr_of(&out);
    assert!(warning.starts_with("warning: the age of the reports cannot be checked"));
    assert!(warning.contains("`invar test-plan approve SHOP-214 --reapprove` records it"));

    // `--reapprove` records the time, and the same report is then stale.
    approve_at(&project, "2026-12-22T10:00:00Z", true).success();
    assert_eq!(
        header_value(&project.read(TEST_PLAN).unwrap(), "Approved-time"),
        "2026-12-22T10:00:00Z"
    );
    results(&project, &["junit.xml"])
        .code(1)
        .stdout(contains("stale report: junit.xml"));
}

// --- approve: open questions (§5.3 step 2a, §6.7, *from 1.5.0*) ---------------------

const ANSWERED: &str =
    "- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.";
const UNANSWERED: &str = "- Q: Does the history show who cancelled? Assumed: the customer only.";

/// Example 12.1 with `## Open questions` holding `section`, its lines.
fn with_questions(section: &str) -> String {
    let draft = example("12.1");
    assert!(draft.contains("## Open questions\n- None.\n"));
    draft.replace(
        "## Open questions\n- None.\n",
        &format!("## Open questions\n{section}"),
    )
}

/// The 1-based line of the line of `text` that starts with `start`.
fn line_of(text: &str, start: &str) -> usize {
    text.lines()
        .position(|line| line.starts_with(start))
        .unwrap()
        + 1
}

fn approve_args(project: &Project, extra: &[&str]) -> assert_cmd::assert::Assert {
    let mut args = vec!["test-plan", "approve", "SHOP-214"];
    args.extend(extra);
    project.invar(&args)
}

#[test]
fn approve_with_no_section_an_empty_one_or_none_is_as_before() {
    let draft = example("12.1");
    for text in [
        draft.replace("\n## Open questions\n- None.\n", ""),
        draft.replace("## Open questions\n- None.\n", "## Open questions\n"),
        draft.clone(),
        draft.replace("- None.\n", "None\n"),
    ] {
        let project = with_test_plan(&text);
        let out = approve_args(&project, &[]).success();
        let out = stdout(&out);
        assert!(!out.contains("Open questions of"), "{out}");
        assert!(out.contains(&format!("approved: {TEST_PLAN}\n")), "{out}");
        assert!(
            !project
                .read(TEST_PLAN)
                .unwrap()
                .contains("Accepted-open-questions")
        );
    }
}

#[test]
fn approve_shows_an_answered_question_and_records_the_approval() {
    let text = with_questions(&format!("{ANSWERED}\n"));
    let project = with_test_plan(&text);
    let out = approve_args(&project, &[]).success();
    let out = stdout(&out);
    let line = line_of(&text, "- Q: Is a refund");
    assert!(
        out.contains(&format!(
            "Open questions of SHOP-214 (1, 0 unanswered):\n\n  {TEST_PLAN}:{line}  answered    \
             Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.\n"
        )),
        "{out}"
    );
    // Before the result.
    assert!(out.find("Open questions of").unwrap() < out.find("approved: ").unwrap());
    assert!(out.contains(&format!("approved: {TEST_PLAN}\n")));
}

#[test]
fn approve_refuses_an_unanswered_question_lists_it_and_records_nothing() {
    let text = with_questions(&format!("{ANSWERED}\n{UNANSWERED}\n"));
    let project = with_test_plan(&text);
    let out = approve_args(&project, &[]).code(1);
    let printed = stdout(&out);
    let answered = line_of(&text, "- Q: Is a refund");
    let unanswered = line_of(&text, "- Q: Does the history");
    assert_eq!(
        printed,
        format!(
            "Open questions of SHOP-214 (2, 1 unanswered):\n\n  {TEST_PLAN}:{answered}  answered  \
             \x20 Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.\n  \
             {TEST_PLAN}:{unanswered}  unanswered  Q: Does the history show who cancelled? \
             Assumed: the customer only.\n\n"
        )
    );
    let stderr = stderr_of(&out);
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(
        stderr.contains("1 open question has no answer, so nothing was approved"),
        "{stderr}"
    );
    assert!(stderr.contains("invar test-plan approve SHOP-214 --accept-open-questions"));
    assert_eq!(project.read(TEST_PLAN).unwrap(), text);

    // With `--skill`, the refusal is on stdout and the exit code 0, as for the others.
    let out = approve_args(&project, &["--skill"]).success();
    let printed = stdout(&out);
    assert!(
        printed.contains("unanswered  Q: Does the history"),
        "{printed}"
    );
    assert!(printed.contains("error: "), "{printed}");
    assert!(
        printed.contains("1 open question has no answer"),
        "{printed}"
    );
    assert_eq!(project.read(TEST_PLAN).unwrap(), text);
}

#[test]
fn approve_reads_plan_a_inside_a_sentence_and_a_placeholder_as_unanswered() {
    for question in [
        "- Q: Does plan A: the cheapest one, apply to refunds? Assumed: yes.",
        "- Q: Is stock released at once? Assumed: yes. A: TODO",
        "Refunds are still open with the team, assumed none.",
    ] {
        let project = with_test_plan(&with_questions(&format!("{question}\n")));
        approve_args(&project, &[])
            .code(1)
            .stdout(contains("(1, 1 unanswered)"))
            .stderr(contains("1 open question has no answer"));
    }
}

#[test]
fn approve_accepting_open_questions_records_the_approval_and_the_count() {
    let text = with_questions(&format!(
        "{ANSWERED}\n{UNANSWERED}\n- BLOCKER: staff cancels? Assumed no.\n"
    ));
    let project = with_test_plan(&text);
    let out = approve_args(&project, &["--accept-open-questions"]).success();
    let out = stdout(&out);
    assert!(
        out.contains("Open questions of SHOP-214 (3, 2 unanswered):"),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "approved: {TEST_PLAN}, with 2 open questions accepted unanswered: the tests are \
             written on what it assumes\n"
        )),
        "{out}"
    );
    assert!(out.contains("  Accepted-open-questions: 2\n"), "{out}");
    let written = project.read(TEST_PLAN).unwrap();
    assert_eq!(header_value(&written, "Status"), "approved");
    assert_eq!(header_value(&written, "Accepted-open-questions"), "2");
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn approve_accepting_with_nothing_unanswered_says_so_and_records_no_count() {
    let project = with_test_plan(&with_questions(&format!("{ANSWERED}\n")));
    let out = approve_args(&project, &["--accept-open-questions"]).success();
    let out = stdout(&out);
    assert!(
        out.contains(
            "note: no open question is unanswered; `--accept-open-questions` accepts nothing\n"
        ),
        "{out}"
    );
    assert!(out.contains(&format!("approved: {TEST_PLAN}\n")), "{out}");
    assert!(
        !project
            .read(TEST_PLAN)
            .unwrap()
            .contains("Accepted-open-questions")
    );
}

#[test]
fn reapprove_of_a_test_plan_that_gained_an_unanswered_question_follows_the_same_rule() {
    let text = with_questions(&format!("{ANSWERED}\n"));
    let project = with_test_plan(&text);
    approve_args(&project, &[]).success();
    let approved = project.read(TEST_PLAN).unwrap();
    project.write(TEST_PLAN, &format!("{approved}{UNANSWERED}\n"));
    approve_args(&project, &["--reapprove"])
        .code(1)
        .stdout(contains("(2, 1 unanswered)"))
        .stderr(contains("1 open question has no answer"));
    assert_eq!(
        header_value(&project.read(TEST_PLAN).unwrap(), "Status"),
        "approved"
    );
    approve_args(&project, &["--reapprove", "--accept-open-questions"])
        .success()
        .stdout(contains("re-approving: the test plan changed after"))
        .stdout(contains("  Accepted-open-questions: 1\n"));
    project.invar(&["test-plan", "check", "SHOP-214"]).success();
}

#[test]
fn validate_warns_for_each_unanswered_question_and_still_passes() {
    let text = with_questions(&format!(
        "{ANSWERED}\n{UNANSWERED}\n\nRefunds are still open with the team.\n"
    ));
    let project = with_test_plan(&text);
    let out = project
        .invar(&["test-plan", "validate", "SHOP-214"])
        .success();
    let out = stdout(&out);
    let unanswered = line_of(&text, "- Q: Does the history");
    let prose = line_of(&text, "Refunds are still open");
    assert!(
        out.contains(&format!(
            "{TEST_PLAN}:{unanswered}: warning: open question with no answer: Q: Does the \
             history show who cancelled? Assumed: the customer only.; the tester answers it \
             after `A:` before approving, or accepts it with `invar test-plan approve SHOP-214 \
             --accept-open-questions` (test-plan.md §6.7)\n"
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "{TEST_PLAN}:{prose}: warning: this is not a list item, so it is read as an open \
             question with no answer: Refunds are still open with the team.; write each \
             question as `- Q: … Assumed: …`, and the tester answers it"
        )),
        "{out}"
    );
    assert_eq!(out.matches("read as an open question").count(), 1, "{out}");
    assert_eq!(
        out.matches("warning: open question with no answer").count(),
        1,
        "{out}"
    );
    assert!(out.ends_with(&format!("ok: {TEST_PLAN}\n")), "{out}");
}

#[test]
fn a_test_plan_approved_before_open_questions_were_checked_still_passes_check() {
    // Approved with its questions accepted, then the count removed: what an approval
    // before 1.5.0 left. The count is not in the digest.
    let project = with_test_plan(&with_questions(&format!("{UNANSWERED}\n")));
    approve_args(&project, &["--accept-open-questions"]).success();
    let approved = project.read(TEST_PLAN).unwrap();
    let before = approved.replace("Accepted-open-questions: 1\n", "");
    assert_ne!(before, approved);
    project.write(TEST_PLAN, &before);
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .success()
        .stdout(contains("ok: "));
    // Unchanged since: `approve` has nothing to do, open question or not.
    approve_args(&project, &[])
        .success()
        .stdout(contains("already approved: "));
}

// --- the kinds of an exclusion, and no test case (#268) ---------------------------------

/// The table of the first reproduction of #268: one `-` row for the whole Plan.
fn everything_excluded(reason: &str) -> String {
    with_table(&format!(
        "| id | covers        | type | area | level | test | run |\n\
         |----|---------------|------|------|-------|------|-----|\n\
         | -  | AC1, AC2, AC3 |      |      |       | {reason} |     |\n"
    ))
}

/// 12.1 with the reason of its `-` row replaced by `reason`.
fn with_reason(reason: &str) -> String {
    let draft = example("12.1");
    let old = "lower-level: the 404 for another team's order is covered by the application's own \
               request tests";
    assert!(draft.contains(old));
    draft.replace(old, reason)
}

/// A project whose stored Plan is 9.15 approved with `acceptance` as its `Acceptance`
/// value (`""` for a Plan approved before plan-header.md 1.7.0), and `test_plan`.
fn with_acceptance(acceptance: &str, test_plan: &str) -> Project {
    let project = project();
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    let body = draft[draft.match_indices("---\n").nth(1).unwrap().0 + 4..].trim_start_matches('\n');
    // The digest covers the `Acceptance` value when there is one (plan-header.md D-19).
    let digested = if acceptance.is_empty() {
        body.to_owned()
    } else {
        format!("Acceptance: {acceptance}\n{body}")
    };
    project.write("scratch/digest.txt", &digested);
    let hashed = stdout(&project.invar(&["hash", "scratch/digest.txt"]).success());
    let checksum = hashed.split_whitespace().next().unwrap().to_owned();
    fs::remove_dir_all(project.root().join("scratch")).unwrap();
    let plan = approve_plan(&draft, &checksum).replacen(
        "Acceptance: skipped\n",
        &format!("Acceptance: {acceptance}\n").replace(": \n", ":\n"),
        1,
    );
    project.write(PLAN_FILE, &plan);
    source(&project).success();
    let test_plan = test_plan.replace(SOURCE_CHECKSUM, &checksum);
    project.write(TEST_PLAN, &test_plan);
    project
}

fn validate(project: &Project) -> assert_cmd::assert::Assert {
    project.invar(&["test-plan", "validate", "SHOP-214"])
}

#[test]
fn a_single_row_excluding_the_whole_plan_with_later_is_refused_at_its_line() {
    // #268, the first reproduction: any word passed as a reason.
    let text = everything_excluded("later");
    let project = with_test_plan(&text);
    let line = line_of(&text, "| -  | AC1, AC2, AC3");
    let out = validate(&project).code(1);
    let printed = format!("{}{}", stdout(&out), stderr_of(&out));
    assert!(
        printed.contains(&format!(
            "{TEST_PLAN}:{line}: the reason of a row with id `-` starts with its kind, one of \
             `locked-acceptance`, `lower-level`, `not-reachable`, `no-environment`, \
             `accepted-risk`, then `: ` and why in words"
        )),
        "{printed}"
    );
    assert!(printed.contains("found `later`"), "{printed}");
    approve_args(&project, &[]).code(1);
    assert_eq!(project.read(TEST_PLAN).unwrap(), text);
}

#[test]
fn a_test_plan_with_no_test_case_warns_at_approve_and_results_never_says_passed() {
    let text = everything_excluded("accepted-risk: the cancel is used by two internal people");
    let project = with_test_plan(&text);
    validate(&project).success();
    let out = approve_args(&project, &[]).success();
    let printed = stdout(&out);
    let coverage = printed
        .find("Coverage: 0 ids covered, 10 excluded (10 accepted-risk)\n")
        .expect(&printed);
    let warning = printed
        .find(
            "warning: SHOP-214 has no test case: every id of the Plan is excluded, so no \
             end-to-end test will be written or run for it\n",
        )
        .expect(&printed);
    let approved = printed.find("approved: ").expect(&printed);
    assert!(coverage < warning && warning < approved, "{printed}");

    project.write(
        "junit.xml",
        "<testsuites><testsuite name=\"none\"></testsuite></testsuites>\n",
    );
    let out = project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .success();
    let (printed, stderr) = (stdout(&out), stderr_of(&out));
    assert!(
        printed.starts_with(
            "results: SHOP-214 — no test case to check: every id of the Plan is excluded, \
             from 1 report\n"
        ),
        "{printed}"
    );
    assert!(
        stderr.contains(
            "warning: no test case to check: the test plan excludes every id of its Plan"
        ),
        "{stderr}"
    );
    assert!(
        !printed.contains("passed") && !stderr.contains("passed"),
        "{printed}{stderr}"
    );
}

#[test]
fn approve_counts_the_ids_covered_and_excluded_by_kind() {
    let project = with_test_plan(&example("12.1"));
    let out = approve_args(&project, &[]).success();
    let printed = stdout(&out);
    assert!(
        printed.contains("\nCoverage: 9 ids covered, 1 excluded (1 lower-level)\n\n"),
        "{printed}"
    );
    assert!(!printed.contains("has no test case"), "{printed}");
    // Two kinds, counted in the order of the list.
    let text = with_table(
        "| id | covers                 | type | area   | level | test | run |\n\
         |----|------------------------|------|--------|-------|------|-----|\n\
         | T1 | AC1.R1, AC1.R2, AC2.T1 | ui   | orders | smoke | new  | ci  |\n\
         | -  | AC1.R3, AC1.R4         |      |        |       | accepted-risk: rare | |\n\
         | -  | AC2.T2, AC2.T3, AC3    |      |        |       | no-environment: no shipping stub | |\n",
    );
    let project = with_test_plan(&text);
    let printed = stdout(&approve_args(&project, &[]).success());
    assert!(
        printed.contains("Coverage: 5 ids covered, 5 excluded (3 no-environment, 2 accepted-risk)"),
        "{printed}"
    );
}

#[test]
fn each_reason_without_a_kind_of_the_list_and_words_is_refused_in_a_draft() {
    for (reason, message) in [
        ("later", "starts with its kind"),
        ("covered by the application's tests", "starts with its kind"),
        ("later: soon", "`later` is not a kind of exclusion"),
        (
            "Lower-level: the request tests",
            "`Lower-level` is not a kind of exclusion",
        ),
        (
            "lower-level:",
            "`lower-level:` gives no reason after its kind",
        ),
        (
            "accepted-risk: tbd",
            "`accepted-risk:` gives no reason after its kind",
        ),
        (
            "no-environment: n/a",
            "`no-environment:` gives no reason after its kind",
        ),
    ] {
        let text = with_reason(reason);
        let project = with_test_plan(&text);
        let line = line_of(&text, "| -  | AC1.R3");
        let out = validate(&project).code(1);
        let printed = format!("{}{}", stdout(&out), stderr_of(&out));
        assert!(
            printed.contains(&format!("{TEST_PLAN}:{line}: ")) && printed.contains(message),
            "{reason}: {printed}"
        );
    }
    for reason in [
        "not-reachable: only the scheduler calls it",
        "no-environment: no shipping stub",
        "accepted-risk: two internal users",
    ] {
        validate(&with_test_plan(&with_reason(reason))).success();
    }
}

#[test]
fn locked_acceptance_is_refused_unless_the_stored_plan_says_required() {
    // #268, the second reproduction: the reason claimed tests no one wrote.
    let text = with_reason("locked-acceptance: another team's order cannot be reached");
    let line = line_of(&text, "| -  | AC1.R3");

    let out = validate(&with_test_plan(&text)).code(1);
    let printed = format!("{}{}", stdout(&out), stderr_of(&out));
    assert!(
        printed.contains(&format!(
            "{TEST_PLAN}:{line}: `locked-acceptance` says the application's locked acceptance \
             tests cover these ids, and the stored Plan says `Acceptance: skipped`: none were \
             written"
        )),
        "{printed}"
    );

    let out = validate(&with_acceptance("", &text)).code(1);
    let printed = format!("{}{}", stdout(&out), stderr_of(&out));
    assert!(
        printed.contains(
            "and the stored Plan has no recorded acceptance decision (`Acceptance` is empty: \
             approved before plan-header.md 1.7.0, read as `skipped`): none were written"
        ),
        "{printed}"
    );

    validate(&with_acceptance("required", &text)).success();
}

#[test]
fn a_test_plan_approved_before_kinds_passes_check_and_results_and_only_a_reapproval_refuses() {
    let text = approved_before_kinds();
    let project = with_test_plan(&text);
    let line = line_of(&text, "| -  | AC1.R3");

    // `validate` warns, and passes.
    let out = validate(&project).success();
    let printed = format!("{}{}", stdout(&out), stderr_of(&out));
    assert!(
        printed.contains(&format!("{TEST_PLAN}:{line}: warning: the reason of a row")),
        "{printed}"
    );
    assert!(printed.contains("approving it again will"), "{printed}");

    // `check` and `results` as before.
    project
        .invar(&["test-plan", "check", "SHOP-214"])
        .success()
        .stdout(contains("ok: "));
    project.write("junit.xml", ALL_PASSED);
    let out = project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .success();
    assert!(stdout(&out).starts_with("results: SHOP-214 — 4 of 4 test cases passed"));

    // `approve` has nothing to do; `--reapprove` is a new approval, and refuses.
    approve_args(&project, &[])
        .success()
        .stdout(contains("already approved: "));
    let out = approve_args(&project, &["--reapprove"]).code(1);
    let (printed, stderr) = (stdout(&out), stderr_of(&out));
    assert!(
        printed.contains(&format!(
            "{TEST_PLAN}:{line}: the reason of a row with id `-`"
        )),
        "{printed}"
    );
    assert!(
        stderr.contains(
            "error: 1 reason does not hold the kinds of test-plan.md §6.5, so nothing was approved"
        ),
        "{stderr}"
    );
    assert_eq!(project.read(TEST_PLAN).unwrap(), text);
}
