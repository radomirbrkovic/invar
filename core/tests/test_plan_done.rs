//! End-to-end tests for `invar test-plan done` (`contracts/formats/test-plan.md` §17), and
//! for planning a closed ticket again (§13.3 step 5): the real binary in real git
//! repositories, with the examples of §12 read from the contract.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::assert::Assert;
use common::{BRANCH, Project, stdout};
use predicates::prelude::*;
use predicates::str::contains;

const DIR: &str = ".invar/tests/SHOP-214";
const TEST_PLAN: &str = ".invar/tests/SHOP-214/test-plan.md";
const SOURCE: &str = ".invar/tests/SHOP-214/source.md";
const SOURCE_REF: &str = ".invar/tests/SHOP-214/source.ref";
const CHANGES: &str = ".invar/tests/SHOP-214/changes.txt";
const NOTES: &str = ".invar/tests/SHOP-214/notes.md";
const SPEC_TS: &str = "tests/orders/cancel.spec.ts";
const COMMIT: &str = "b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3";
const SOURCE_CHECKSUM: &str =
    "sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3";
const MESSAGE: &str = "Remove test plan SHOP-214";

/// What a commit of the three files' deletion holds, in git's order.
const THREE: &str = "D\t.invar/tests/SHOP-214/source.md\n\
                     D\t.invar/tests/SHOP-214/source.ref\n\
                     D\t.invar/tests/SHOP-214/test-plan.md\n";

// --- the contract's examples ------------------------------------------------------------

fn contract(name: &str) -> String {
    let path = format!("{}/../contracts/formats/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{path}: {err}"))
}

/// The first block fenced by `fence` after the heading `### <number> …`.
fn block(doc: &str, number: &str, fence: &str) -> String {
    let after = doc.split_once(&format!("### {number} ")).unwrap().1;
    let from = after.find(&format!("\n{fence}")).unwrap() + 1;
    let body = after[from..].split_once('\n').unwrap().1;
    body.split_once(&format!("\n{fence}\n"))
        .unwrap()
        .0
        .to_owned()
        + "\n"
}

fn draft() -> String {
    block(&contract("test-plan.md"), "12.1", "```")
}

/// Example 12.2: its header, and the body of 12.1.
fn approved() -> String {
    let draft = draft();
    let body = draft.match_indices("---\n").nth(1).unwrap().0 + 4;
    block(&contract("test-plan.md"), "12.2", "```") + &draft[body..]
}

/// `plan-header.md` example 9.15, approved: the source Plan of the examples.
fn source_plan() -> String {
    let header = "Status: draft\nApproved-by:\nApproved-at:\nApproved-checksum:\n---\n";
    let draft = block(&contract("plan-header.md"), "9.15", "````");
    assert!(draft.contains(header));
    draft.replacen(
        header,
        &format!(
            "Status: approved\nApproved-by: rade\nApproved-at: 2026-12-18\n\
             Approved-checksum: {SOURCE_CHECKSUM}\nAcceptance: skipped\n---\n"
        ),
        1,
    )
}

fn config(extra: &str) -> String {
    format!(
        "{extra}tests:\n  dir: tests\n  types: [ui, api]\n  areas: [orders, checkout, account]\n  \
         levels: [smoke, regression]\n  run: [ci, nightly]\n"
    )
}

/// A report made after 12.2's approval, in which every test case passed, but T3 when
/// `failing`.
fn report(failing: bool) -> String {
    let t3 = if failing {
        r#"><failure message="409"/></testcase>"#
    } else {
        "/>"
    };
    format!(
        r#"<testsuites><testsuite name="orders" timestamp="2027-06-01T10:00:00Z">
<testcase name="SHOP-214 T1: cancels [AC1.R1, AC2.T1]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T2: refuses a paid order [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts"/>
<testcase name="SHOP-214 T3: refuses a shipped order [AC1.R4, AC2.T3]" classname="orders/cancel.spec.ts"{t3}
<testcase name="SHOP-214 T4: shows the cancel [AC3]" classname="orders/history.spec.ts"/>
</testsuite></testsuites>
"#
    )
}

// --- a test repository ------------------------------------------------------------------

/// The ticket's files, and a test of it, not committed.
fn uncommitted(extra: &str, test_plan: &str) -> Project {
    let project = Project::new(&config(extra));
    project.write("pr/spec.md", &source_plan());
    source(&project, false).success();
    fs::remove_dir_all(project.root().join("pr")).unwrap();
    project.write(TEST_PLAN, test_plan);
    project.write(
        SPEC_TS,
        "test('SHOP-214 T1: cancels [AC1.R1, AC2.T1]', async () => {});\n",
    );
    project
}

/// An approved test plan, committed, with `extra` in `invar.yaml`.
fn with(extra: &str) -> Project {
    let project = uncommitted(extra, &approved());
    project.commit_all("SHOP-214: end-to-end tests");
    project
}

fn closable() -> Project {
    with("")
}

fn source(project: &Project, refresh: bool) -> Assert {
    let mut args = vec![
        "test-plan",
        "source",
        "SHOP-214",
        "--plan",
        "pr/spec.md",
        "--repository",
        "example/shop",
        "--pr",
        "88",
        "--commit",
        COMMIT,
    ];
    if refresh {
        args.push("--refresh");
    }
    project.invar(&args)
}

fn done(project: &Project, args: &[&str]) -> Assert {
    let mut all = vec!["test-plan", "done"];
    all.extend_from_slice(args);
    project.invar(&all)
}

fn stderr(out: &Assert) -> String {
    String::from_utf8(out.get_output().stderr.clone()).unwrap()
}

fn exists(project: &Project, path: &str) -> bool {
    project.root().join(path).exists()
}

fn staged(project: &Project) -> String {
    project.git(&["diff", "--cached", "--name-status", "--no-renames"])
}

fn committed(project: &Project) -> String {
    project.git(&["show", "--format=", "--name-status", "--no-renames", "HEAD"])
}

fn subject(project: &Project) -> String {
    project.git(&["log", "-1", "--format=%s"]).trim().to_owned()
}

/// The three files' deletion is the last commit, alone, under `message`.
fn assert_committed_alone(project: &Project, message: &str) {
    assert!(!exists(project, DIR));
    assert_eq!(subject(project), message);
    assert_eq!(committed(project), THREE);
}

/// Everything a refusal must leave as it was: every file of the work tree outside `.git`,
/// what git says of them, and the last commit.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    files: Vec<(PathBuf, Vec<u8>)>,
    status: String,
    head: String,
}

fn snapshot(project: &Project) -> Snapshot {
    fn walk(dir: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap() == ".git" {
                continue;
            }
            if path.is_dir() {
                walk(&path, files);
            } else {
                files.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }
    let mut files = Vec::new();
    walk(&project.root(), &mut files);
    files.sort();
    Snapshot {
        files,
        status: project.git(&["status", "--porcelain=v1"]),
        head: project.head(),
    }
}

/// `args` are refused, in a terminal (stderr, exit 1) and through the slash command
/// (stdout, exit 0), each saying every one of `says`, with nothing changed.
fn assert_refused(project: &Project, args: &[&str], says: &[&str]) {
    let before = snapshot(project);
    let terminal = done(project, args).code(1);
    let mut skill = args.to_vec();
    skill.push("--skill");
    let slash = done(project, &skill).code(0).stderr("");
    for (said, whole) in [
        (stderr(&terminal), stderr(&terminal)),
        (stdout(&slash), stdout(&slash)),
    ] {
        assert!(said.contains("error: "), "{whole}");
        for expected in says {
            assert!(whole.contains(expected), "no {expected:?} in {whole}");
        }
    }
    for said in [stdout(&terminal), stdout(&slash)] {
        assert!(!said.contains("removed:"), "{said}");
    }
    assert_eq!(snapshot(project), before);
}

// --- closing ----------------------------------------------------------------------------

/// The issue's "How to check it is done". With `--nocapture`, the output of each command.
#[test]
fn the_slash_command_deletes_the_files_and_commits_the_deletion_alone() {
    let project = closable();
    project.write("staged.txt", "unrelated\n");
    project.git(&["add", "staged.txt"]);

    let out = done(&project, &["--skill", "SHOP-214"])
        .success()
        .stderr("");
    let said = stdout(&out);
    let show = project.git(&["show", "--name-status", "HEAD"]);
    let status = project.git(&["status", "--short"]);
    let list = stdout(&project.invar(&["test-plan", "list", "--json"]).success());
    println!("$ /invar:test-done SHOP-214\n{said}");
    println!("$ git show --name-status HEAD\n{show}");
    println!("$ git status --short\n{status}");
    let ls = std::process::Command::new("ls")
        .arg(DIR)
        .current_dir(project.root())
        .output()
        .unwrap();
    println!(
        "$ ls {DIR}\n{}{}",
        String::from_utf8_lossy(&ls.stdout),
        String::from_utf8_lossy(&ls.stderr)
    );
    println!("$ invar test-plan list --json\n{list}");

    assert_committed_alone(&project, MESSAGE);
    assert_eq!(status, "A  staged.txt\n");
    assert!(!ls.status.success());
    assert!(!list.contains("SHOP-214"), "{list}");
    let short = project.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        said.lines().last().unwrap(),
        format!(
            "removed: {DIR} (committed: {MESSAGE}) — commit {}, not pushed: push it with the \
             branch",
            short.trim()
        )
    );
}

#[test]
fn it_shows_the_table_and_the_coverage_as_approve_does_then_the_results_then_the_result() {
    let project = uncommitted("", &draft());
    let shown_by_approve = stdout(
        &project
            .invar(&["test-plan", "approve", "SHOP-214"])
            .success(),
    );
    project.commit_all("SHOP-214: end-to-end tests");

    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).success());

    let part = |text: &str| {
        let from = text.find("  | id |").unwrap();
        let line = text.find("\nCoverage: ").unwrap() + 1;
        text[from..line + text[line..].find('\n').unwrap()].to_owned()
    };
    assert_eq!(part(&said), part(&shown_by_approve));
    let at = |what: &str| {
        said.find(what)
            .unwrap_or_else(|| panic!("no {what:?}: {said}"))
    };
    assert!(said.starts_with(&format!("Test cases of SHOP-214 ({TEST_PLAN}):\n")));
    assert!(at("Coverage of the source Plan:") < at("results: not checked"));
    assert!(at("results: not checked") < at("removed: "));
}

#[test]
fn a_tracked_modified_file_beside_the_test_plan_stays_and_stays_uncommitted() {
    let project = closable();
    project.write(NOTES, "Seen with the team.\n");
    project.commit_all("notes");
    project.write(NOTES, "Seen with the team. Edited since.\n");
    project.write(".invar/tests/SHOP-214/shots/1.png", "png\n");

    let out = done(&project, &["--skill", "SHOP-214"]).success();
    let said = stdout(&out);

    assert_eq!(committed(&project), THREE);
    assert_eq!(
        project.read(NOTES).unwrap(),
        "Seen with the team. Edited since.\n"
    );
    assert_eq!(
        project.git(&["status", "--porcelain=v1", "--untracked-files=all"]),
        format!(" M {NOTES}\n?? {DIR}/shots/1.png\n")
    );
    assert!(
        said.contains(&format!(
            "kept: notes.md, shots/1.png in {DIR}: not Invar's, so the directory stays\n"
        )),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "removed: test-plan.md, source.md, source.ref of {DIR} (committed: {MESSAGE})"
        )),
        "{said}"
    );
    assert!(!said.contains("warning:"), "{said}");
}

#[test]
fn the_commit_leaves_staged_modified_and_untracked_files_as_they_were() {
    let project = closable();
    project.write("README.md", "Shop, changed\n");
    project.write("app/Models/Order.php", "<?php // staged\n");
    project.git(&["add", "app/Models/Order.php"]);
    project.write("app/Models/Order.php", "<?php // staged, then changed\n");
    project.write("new.txt", "new\n");
    let other = ".invar/tests/SHOP-300/notes.md";
    project.write(other, "another ticket\n");
    let before = project.git(&["status", "--porcelain=v1", "-uall"]);
    let index = project.git(&["diff", "--cached"]);

    done(&project, &["--skill", "SHOP-214"]).success();

    assert_committed_alone(&project, MESSAGE);
    assert_eq!(project.git(&["status", "--porcelain=v1", "-uall"]), before);
    assert_eq!(project.git(&["diff", "--cached"]), index);
    assert!(exists(&project, SPEC_TS));
    assert!(exists(&project, other));
}

#[test]
fn changes_txt_is_deleted_whether_git_tracks_it_or_not_and_a_missing_file_stops_nothing() {
    // Tracked.
    let project = closable();
    project.write(CHANGES, "changed\n");
    project.commit_all("changes");
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_eq!(committed(&project), format!("D\t{CHANGES}\n{THREE}"));

    // Never tracked: deleted, and the commit is made of the others.
    let project = closable();
    project.write(CHANGES, "changed\n");
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_committed_alone(&project, MESSAGE);
    assert_eq!(project.git(&["status", "--short"]), "");

    // Staged, and in no commit: taken out of the index too.
    let project = closable();
    project.write(CHANGES, "changed\n");
    project.git(&["add", CHANGES]);
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_committed_alone(&project, MESSAGE);
    assert_eq!(project.git(&["status", "--short"]), "");

    // Tracked, and already deleted by hand: its deletion belongs to the ticket.
    let project = closable();
    project.write(CHANGES, "changed\n");
    project.commit_all("changes");
    fs::remove_file(project.root().join(CHANGES)).unwrap();
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_eq!(committed(&project), format!("D\t{CHANGES}\n{THREE}"));

    // The source pair, stored and never committed.
    let project = uncommitted("", &approved());
    project.git(&["add", TEST_PLAN, SPEC_TS]);
    project.git(&["commit", "-q", "-m", "only the test plan"]);
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_eq!(committed(&project), format!("D\t{TEST_PLAN}\n"));
    assert!(!exists(&project, DIR));
    assert_eq!(project.git(&["status", "--short"]), "");
}

#[test]
fn in_a_project_below_the_top_of_the_repository_only_its_own_files_go() {
    let project = closable();
    // The whole project moves into e2e/, and the top gets a directory of the same name.
    fs::create_dir(project.root().join("e2e")).unwrap();
    for name in [".invar", "invar.yaml", "tests"] {
        project.git(&["mv", name, "e2e/"]);
    }
    project.write(TEST_PLAN, "not this one\n");
    project.commit_all("moved");
    let test = format!("e2e/{SPEC_TS}");
    let text = project.read(&test).unwrap();
    project.write(&test, &format!("{text}// SHOP-214, edited\n"));

    let out = assert_cmd::Command::cargo_bin("invar")
        .unwrap()
        .current_dir(project.root().join("e2e"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", project.dir.path().join("gitconfig"))
        .args(["test-plan", "done", "--skill", "SHOP-214"])
        .assert()
        .success();
    let said = stdout(&out);

    assert_eq!(committed(&project), THREE.replace("D\t", "D\te2e/"));
    assert!(exists(&project, TEST_PLAN));
    assert!(!exists(&project, &format!("e2e/{DIR}")));
    assert!(!said.contains("holds more than"), "{said}");
    assert!(
        said.contains(&format!(
            "warning: uncommitted changes in tests that name SHOP-214: {SPEC_TS}."
        )),
        "{said}"
    );
}

#[test]
fn a_test_that_names_the_ticket_and_is_not_committed_is_named_in_a_warning() {
    let project = closable();
    let changed = "test('SHOP-214 T1: cancels, edited [AC1.R1, AC2.T1]', async () => {});\n";
    project.write(SPEC_TS, changed);
    project.write("tests/orders/new.spec.ts", "// SHOP-214 T2\n");
    project.write("tests/orders/other.spec.ts", "// SHOP-2140 T2\n");
    project.write("elsewhere.ts", "// SHOP-214 T2\n");

    let out = done(&project, &["--skill", "SHOP-214"]).success();
    let said = stdout(&out);
    assert!(
        said.contains(&format!(
            "warning: uncommitted changes in tests that name SHOP-214: {SPEC_TS}, \
             tests/orders/new.spec.ts. They are left as they are"
        )),
        "{said}"
    );
    assert!(said.find("warning:").unwrap() < said.find("removed:").unwrap());
    assert_committed_alone(&project, MESSAGE);
    assert_eq!(project.read(SPEC_TS).unwrap(), changed);
}

#[test]
fn in_a_terminal_the_warnings_are_on_stderr() {
    let project = closable();
    project.write(SPEC_TS, "// SHOP-214 T1, edited\n");
    let out = done(&project, &["SHOP-214"]).success();
    assert!(!stdout(&out).contains("warning:"));
    assert!(stderr(&out).contains("warning: uncommitted changes in tests"));
}

// --- what decides the commit: the table of invar-yaml.md §3.5 ---------------------------

#[test]
fn each_row_of_the_commit_table() {
    const NAMED: &str = "done:\n  test_plan_commit_message: \"chore: close {ticket}\"\n";
    const ON: &str = "done:\n  commit: true\n";
    const OFF: &str = "done:\n  commit: false\n";
    let off_named = format!("{OFF}  test_plan_commit_message: \"chore: close {{ticket}}\"\n");
    // The key of `invar done` is not this command's.
    let other_key = format!("{ON}  commit_message: \"chore: the Plan\"\n");
    for (extra, args, message) in [
        // 1. `--commit <MESSAGE>`, whatever the setting.
        ("", &["--commit", "mine"][..], Some("mine")),
        (OFF, &["--commit", "mine", "--skill"], Some("mine")),
        (NAMED, &["--commit", "mine"], Some("mine")),
        // 2. `-c`: the configured message.
        ("", &["-c"], Some(MESSAGE)),
        (OFF, &["-c", "--skill"], Some(MESSAGE)),
        (&off_named, &["-c"], Some("chore: close SHOP-214")),
        // 3. `--no-commit`.
        (ON, &["--no-commit"], None),
        ("", &["--no-commit", "--skill"], None),
        // 4. `done.commit`.
        (ON, &[], Some(MESSAGE)),
        (&other_key, &[], Some(MESSAGE)),
        (OFF, &["--skill"], None),
        // 5. The slash command, with nothing said.
        ("", &["--skill"], Some(MESSAGE)),
        (NAMED, &["--skill"], Some("chore: close SHOP-214")),
        // 6. A terminal or CI, with nothing said.
        ("", &[], None),
        (NAMED, &[], None),
    ] {
        let project = with(extra);
        let before = project.head();
        let mut all = vec!["SHOP-214"];
        all.extend_from_slice(args);
        let said = stdout(&done(&project, &all).success());
        match message {
            Some(message) => {
                assert_committed_alone(&project, message);
                assert!(said.contains(&format!("removed: {DIR} (committed: {message}) — ")));
            }
            None => {
                assert_eq!(project.head(), before, "{extra} {args:?}");
                assert_eq!(staged(&project), THREE, "{extra} {args:?}");
                assert!(!exists(&project, DIR));
                assert!(
                    said.ends_with(&format!(
                        "removed: {DIR} (staged; commit it with the rest of the branch)\n"
                    )),
                    "{said}"
                );
            }
        }
    }
}

#[test]
fn two_commit_flags_together_are_refused() {
    let project = closable();
    for args in [
        &["SHOP-214", "-c", "--no-commit"][..],
        &["SHOP-214", "--commit", "x", "-c"],
        &["SHOP-214", "--commit", "x", "--no-commit"],
    ] {
        let before = snapshot(&project);
        done(&project, args).code(1).stdout("");
        let mut skill = args.to_vec();
        skill.push("--skill");
        done(&project, &skill)
            .code(0)
            .stdout(contains("error: ").and(contains("cannot be used with")));
        assert_eq!(snapshot(&project), before);
    }
}

#[test]
fn an_argument_error_reaches_the_tester_through_the_slash_command() {
    let project = closable();
    for args in [
        &["--skill", "SHOP-214", "--bogus"][..],
        &["--skill", "SHOP-214", "--report-root", "/project"],
        &["--skill", "SHOP-214", "SHOP-300"],
    ] {
        done(&project, args).code(0).stdout(contains("error: "));
    }
    done(&project, &["SHOP-214", "--bogus"]).code(1).stdout("");
    assert!(exists(&project, TEST_PLAN));
}

#[test]
fn an_empty_commit_message_is_refused() {
    assert_refused(
        &closable(),
        &["SHOP-214", "--commit", " "],
        &["`--commit` needs the commit message", "Nothing was deleted"],
    );
}

// --- refusals, with nothing deleted ------------------------------------------------------

#[test]
fn without_a_ticket_it_lists_the_tickets_that_have_a_test_plan_and_never_reads_the_branch() {
    let project = closable();
    assert!(BRANCH.contains("SHOP-214"));
    project.write(".invar/tests/SHOP-300/test-plan.md", "---\n");
    project.write(".invar/tests/SHOP-301/source.md", "no test plan\n");
    project.write(".invar/tests/SHOP-302/notes.md", "nothing of Invar's\n");
    assert_refused(
        &project,
        &[],
        &[
            "no ticket given; the tickets that have a test plan: SHOP-214, SHOP-300; with no test \
             plan, only a stored Plan: SHOP-301. ",
            "/invar:test-done <TICKET>",
        ],
    );
    let project = Project::new(&config(""));
    assert_refused(&project, &[], &["no ticket has a test plan"]);
}

#[test]
fn a_ticket_with_no_test_plan_or_that_is_not_one_is_refused() {
    let project = closable();
    assert_refused(
        &project,
        &["SHOP-300"],
        &[
            "there is no test plan for SHOP-300",
            "the tickets that have a test plan: SHOP-214",
            "`/invar:test-plan SHOP-300 <PR link>`",
        ],
    );
    assert_refused(&project, &["../SHOP-214"], &["is not a ticket id"]);
}

#[test]
fn a_draft_is_refused_with_the_command_that_gives_it_up() {
    let project = uncommitted("", &draft());
    project.commit_all("draft");
    project.write(CHANGES, "never tracked\n");
    assert_refused(
        &project,
        &["SHOP-214"],
        &[
            "the test plan is a draft",
            &format!("`git rm -- {TEST_PLAN} {SOURCE} {SOURCE_REF}`"),
            &format!("delete {CHANGES}, which git does not track"),
            "Nothing was deleted",
        ],
    );

    // A draft that is not valid either is still one to give up.
    let project = uncommitted("", &draft().replace("## Test cases", "## Cases"));
    project.commit_all("draft");
    assert_refused(&project, &["SHOP-214"], &["`git rm -- "]);

    // Never committed: git has nothing to remove.
    let project = uncommitted("", &draft());
    let said = stderr(&done(&project, &["SHOP-214"]).code(1));
    assert!(
        said.contains(&format!("delete {TEST_PLAN}, {SOURCE}")),
        "{said}"
    );
    assert!(!said.contains("git rm"), "{said}");
}

/// Each state a draft can be in, the command of the message run as it is written.
#[test]
fn the_command_that_gives_a_draft_up_works_in_every_state_and_says_what_it_loses() {
    let lost = "this deletes text that git holds no copy of";
    let give_up = |project: &Project| {
        let said = stderr(&done(project, &["SHOP-214"]).code(1));
        run_said(project, &said, "from the project root, `");
        assert!(!exists(project, DIR), "{said}");
        said
    };

    // Committed and unchanged.
    let project = uncommitted("", &draft());
    project.commit_all("draft");
    let said = give_up(&project);
    assert_eq!(staged(&project), THREE);
    assert!(
        !said.contains(lost) && !said.contains("git rm -f"),
        "{said}"
    );

    // Committed, and then edited; the edit staged or not.
    for stage in [false, true] {
        let project = uncommitted("", &draft());
        project.commit_all("draft");
        project.write(TEST_PLAN, &format!("{}- One more note.\n", draft()));
        if stage {
            project.git(&["add", TEST_PLAN]);
        }
        let said = give_up(&project);
        assert_eq!(staged(&project), THREE);
        assert!(
            said.contains(&format!(
                "{lost}: the last commit does not hold {TEST_PLAN} as it is now"
            )),
            "{said}"
        );
    }

    // Staged, and in no commit.
    let project = uncommitted("", &draft());
    project.git(&["add", "."]);
    let said = give_up(&project);
    assert!(!staged(&project).contains(DIR));
    assert!(
        said.contains(&format!(
            "{lost}: the last commit does not hold {TEST_PLAN}, {SOURCE}, {SOURCE_REF} as"
        )),
        "{said}"
    );
}

#[test]
fn what_check_refuses_is_refused() {
    let project = closable();
    project.write(TEST_PLAN, &format!("{}- One more note.\n", approved()));
    project.commit_all("changed");
    assert_refused(
        &project,
        &["SHOP-214"],
        &["the test plan changed after rade approved it"],
    );
    assert!(!stderr(&done(&project, &["SHOP-214"])).contains("git rm"));

    let project = closable();
    fs::remove_file(project.root().join(SOURCE_REF)).unwrap();
    assert_refused(
        &project,
        &["SHOP-214"],
        &["the test plan cannot be checked"],
    );

    let project = closable();
    let source = project.read(SOURCE).unwrap();
    project.write(SOURCE, &format!("{source}\nEdited.\n"));
    assert_refused(
        &project,
        &["SHOP-214"],
        &["the test plan cannot be checked"],
    );
    let said = stdout(&done(&project, &["SHOP-214", "--skill"]));
    assert!(
        said.contains("source.md changed after it was stored"),
        "{said}"
    );
}

/// Example 12.2 approved, and approved again: the same text but its approver, which no
/// digest covers.
fn other_approver() -> String {
    let text = approved();
    assert!(text.contains("Approved-by: rade\n"));
    text.replacen("Approved-by: rade\n", "Approved-by: mira\n", 1)
}

#[test]
fn a_test_plan_the_last_commit_does_not_hold_is_refused_unless_discarded() {
    // Never committed, only staged, and changed since the commit.
    let never = uncommitted("", &approved());
    let only_staged = uncommitted("", &approved());
    only_staged.git(&["add", "-A"]);
    let changed = closable();
    changed.write(TEST_PLAN, &other_approver());
    for (project, says) in [
        (&never, "is in no commit"),
        (&only_staged, "is in no commit"),
        (&changed, "is not what the last commit holds"),
    ] {
        for flags in [
            &["SHOP-214"][..],
            &["SHOP-214", "-c"],
            &["SHOP-214", "--no-commit"],
        ] {
            assert_refused(
                project,
                flags,
                &[
                    says,
                    "would lose",
                    "`/invar:test-done SHOP-214 --discard-uncommitted`",
                    "Nothing was deleted",
                ],
            );
        }
    }

    done(&never, &["--skill", "SHOP-214", "--discard-uncommitted"])
        .success()
        .stdout(contains(format!(
            "removed: {DIR} (the last commit does not hold it, so there was nothing to commit)"
        )));
    assert!(!exists(&never, DIR));
    done(
        &only_staged,
        &["--skill", "SHOP-214", "--discard-uncommitted"],
    )
    .success();
    assert!(!staged(&only_staged).contains(DIR));
    done(&changed, &["--skill", "SHOP-214", "--discard-uncommitted"]).success();
    assert_committed_alone(&changed, MESSAGE);
}

#[test]
fn line_endings_git_changed_are_no_difference() {
    // The blob has LF, and the file CRLF, as a checkout with core.autocrlf has it.
    let project = closable();
    let text = project.read(TEST_PLAN).unwrap();
    assert!(!text.contains('\r'));
    project.write(TEST_PLAN, &text.replace('\n', "\r\n"));
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_committed_alone(&project, MESSAGE);
}

#[test]
fn outside_a_repository_it_is_refused_unless_discarded() {
    let outside = |extra: &str| {
        let project = uncommitted(extra, &approved());
        fs::remove_dir_all(project.root().join(".git")).unwrap();
        project
    };
    let project = outside("");
    for args in [
        &["SHOP-214"][..],
        &["SHOP-214", "--no-commit"],
        &["SHOP-214", "--skill"],
    ] {
        let out = done(&project, args);
        let said = stdout(&out) + &stderr(&out);
        assert!(
            said.contains("error: the project is not in a git repository"),
            "{said}"
        );
        assert!(said.contains("--discard-uncommitted"), "{said}");
        for file in [TEST_PLAN, SOURCE, SOURCE_REF] {
            assert!(exists(&project, file));
        }
    }
    // A commit someone asked for is still refused.
    for (project, flags, says) in [
        (outside(""), &["-c"][..], "`-c` needs a git repository"),
        (
            outside(""),
            &["--commit", "x"],
            "`--commit` needs a git repository",
        ),
        (
            outside("done:\n  commit: true\n"),
            &[],
            "`done.commit: true` in invar.yaml needs",
        ),
    ] {
        let mut args = vec!["SHOP-214", "--discard-uncommitted"];
        args.extend_from_slice(flags);
        done(&project, &args).code(1).stderr(contains(says));
        assert!(exists(&project, TEST_PLAN));
    }
    // The slash command's default is a warning, and so is a deletion nobody can stage.
    done(&project, &["SHOP-214", "--discard-uncommitted", "--skill"])
        .success()
        .stdout(contains("warning: nothing was committed or staged"))
        .stdout(contains(format!("removed: {DIR}\n")));
    assert!(!exists(&project, DIR));
    done(&outside(""), &["SHOP-214", "--discard-uncommitted"])
        .success()
        .stderr(contains("warning: nothing was committed or staged"));
}

#[test]
fn in_a_repository_with_no_commit_the_test_plan_is_in_none() {
    let project = uncommitted("", &approved());
    fs::remove_dir_all(project.root().join(".git")).unwrap();
    project.git(&["init", "-q", "-b", "main", "."]);
    done(&project, &["SHOP-214", "--skill"])
        .success()
        .stdout(contains("error: ").and(contains("is in no commit")));
    assert!(exists(&project, TEST_PLAN));
}

// --- --results ---------------------------------------------------------------------------

#[test]
fn with_results_every_test_case_must_have_passed() {
    let project = closable();
    project.write("junit.xml", &report(true));
    assert_refused(
        &project,
        &["SHOP-214", "--results", "junit.xml"],
        &[
            "not every test case of SHOP-214 passed",
            "Nothing was deleted",
        ],
    );
    let said = stdout(&done(
        &project,
        &["SHOP-214", "--skill", "--results", "junit.xml"],
    ));
    let rows = stdout(
        &project
            .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
            .code(1),
    );
    assert!(said.starts_with(&rows), "the lines of `results`: {said}");

    // Every test case passed in one report, and another was made before the approval.
    project.write("junit.xml", &report(false));
    project.write(
        "old.xml",
        &report(false).replace("2027-06-01", "2020-06-01"),
    );
    assert_refused(
        &project,
        &["SHOP-214", "--results", "junit.xml", "old.xml"],
        &["not every test case of SHOP-214 passed"],
    );
    assert_refused(
        &project,
        &["SHOP-214", "--results", "missing.xml"],
        &["cannot read the test results", "Nothing was deleted"],
    );
    assert_refused(
        &project,
        &[
            "SHOP-214",
            "--results",
            "junit.xml",
            "--report-root",
            "project",
        ],
        &["is not an absolute path"],
    );

    let said =
        stdout(&done(&project, &["--skill", "SHOP-214", "--results", "junit.xml"]).success());
    assert!(
        said.contains("results: SHOP-214 — 4 of 4 test cases passed"),
        "{said}"
    );
    assert!(!said.contains("not checked"), "{said}");
    assert_committed_alone(&project, MESSAGE);
}

#[test]
fn a_test_plan_with_no_test_case_is_a_warning() {
    let excluded = || {
        let draft = draft();
        let start = draft.find("| id |").unwrap();
        let end = draft.find("\n\n## Notes").unwrap();
        let header: Vec<&str> = draft[start..].lines().take(2).collect();
        let columns = header[0].matches('|').count() - 1;
        let names: Vec<&str> = header[0].split('|').map(str::trim).collect();
        let cells: Vec<&str> = names[1..=columns]
            .iter()
            .map(|name| match *name {
                "id" => "-",
                "covers" => "AC1, AC2, AC3",
                "test" => "accepted-risk: used by two internal people",
                _ => "",
            })
            .collect();
        let table = format!("{}\n{}\n| {} |", header[0], header[1], cells.join(" | "));
        let project = uncommitted("", &format!("{}{table}{}", &draft[..start], &draft[end..]));
        project
            .invar(&["test-plan", "approve", "SHOP-214"])
            .success();
        project.commit_all("SHOP-214");
        project
    };
    done(&excluded(), &["--skill", "SHOP-214"])
        .success()
        .stdout(contains("warning: SHOP-214 has no test case"));

    let project = excluded();
    project.write(
        "junit.xml",
        "<testsuites><testsuite name=\"none\"/></testsuites>\n",
    );
    done(&project, &["--skill", "SHOP-214", "--results", "junit.xml"])
        .success()
        .stdout(contains("warning: no test case to check"))
        .stdout(contains("removed: "));
}

// --- hooks -------------------------------------------------------------------------------

#[cfg(unix)]
fn pre_commit(project: &Project, script: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let hook = project.root().join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The command between the backticks that follow `before` in `said`, run by a shell.
fn run_said(project: &Project, said: &str, before: &str) {
    let command = said
        .split_once(before)
        .unwrap()
        .1
        .split_once('`')
        .unwrap()
        .0;
    let output = std::process::Command::new("sh")
        .args(["-c", command])
        .current_dir(project.root())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", project.dir.path().join("gitconfig"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{command}: {output:?}");
}

#[test]
#[cfg(unix)]
fn a_file_a_hook_adds_is_named_even_one_in_the_tickets_directory_and_the_way_out_works() {
    let project = closable();
    project.write(NOTES, "notes\n");
    project.commit_all("notes");
    project.write(NOTES, "edited\n");
    project.write("staged.txt", "staged\n");
    project.git(&["add", "staged.txt"]);
    pre_commit(
        &project,
        &format!("echo x > log.txt; git add log.txt {NOTES}"),
    );

    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).success());
    assert!(
        said.contains(&format!(
            "warning: the commit holds more than the deletion of the test plan. A git hook of the \
             project added: {NOTES}, log.txt."
        )),
        "{said}"
    );
    assert!(said.lines().last().unwrap().starts_with("removed: "));

    fs::remove_file(project.root().join(".git/hooks/pre-commit")).unwrap();
    project.git(&["reset", "--soft", "HEAD~1"]);
    run_said(&project, &said, "commit again: `");
    assert_eq!(committed(&project), THREE);
    assert_eq!(subject(&project), MESSAGE);
    assert!(staged(&project).contains("A\tstaged.txt"));
}

#[test]
#[cfg(unix)]
fn a_hook_that_refuses_leaves_the_deletion_staged_and_the_command_given_finishes_it() {
    let project = closable();
    pre_commit(&project, "echo 'no ticket in the message' >&2; exit 1");
    let before = project.head();

    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).code(0));
    assert!(said.contains("error: the test plan was deleted and the deletion is staged"));
    assert!(said.contains("no ticket in the message"), "{said}");
    assert!(!said.contains("removed:"), "{said}");
    assert_eq!(project.head(), before);
    assert_eq!(staged(&project), THREE);
    assert!(!exists(&project, DIR));

    fs::remove_file(project.root().join(".git/hooks/pre-commit")).unwrap();
    run_said(&project, &said, "from the project root: `");
    assert_committed_alone(&project, MESSAGE);
}

#[test]
#[cfg(unix)]
fn a_file_that_cannot_be_deleted_leaves_every_file_there() {
    use std::os::unix::fs::PermissionsExt as _;
    let project = closable();
    let dir = project.root().join(DIR);
    let mode = |mode| fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    if fs::write(dir.join("probe"), "").is_ok() {
        mode(0o755);
        eprintln!("skipped: this user writes into a read-only directory");
        return;
    }
    let before = snapshot(&project);
    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).code(0));
    mode(0o755);
    assert!(said.contains("error: cannot delete "), "{said}");
    assert!(said.contains("Nothing was deleted"), "{said}");
    assert_eq!(snapshot(&project), before);
}

// --- during a merge, rebase, cherry-pick or revert, and on a detached HEAD ---------------

/// `README.md` of `project` changed one way here and another way on `other`.
fn with_a_conflict(project: Project) -> Project {
    project.git(&["checkout", "-q", "-b", "other"]);
    for text in ["theirs\n", "theirs again\n"] {
        project.write("README.md", text);
        project.commit_all("theirs");
    }
    project.git(&["checkout", "-q", BRANCH]);
    project.write("README.md", "ours\n");
    project.commit_all("ours");
    project
}

/// Each git operation, and the command that stops at the conflict of `with_a_conflict`.
const OPERATIONS: [(&str, &[&str]); 4] = [
    ("merge", &["merge", "other"]),
    ("rebase", &["rebase", "other"]),
    ("cherry-pick", &["cherry-pick", "other"]),
    ("revert", &["revert", "--no-edit", "other~1"]),
];

/// Run one of `OPERATIONS`, with the identity of the test repository, until it stops.
fn stop_at_the_conflict(project: &Project, operation: &str, args: &[&str]) {
    let stopped = std::process::Command::new("git")
        .args(args)
        .current_dir(project.root())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", project.dir.path().join("gitconfig"))
        .env("GIT_EDITOR", "true")
        .output()
        .unwrap();
    assert!(!stopped.status.success(), "{operation} did not stop");
}

#[test]
fn a_run_that_would_commit_is_refused_during_each_git_operation() {
    for (operation, args) in OPERATIONS {
        let project = with_a_conflict(closable());
        stop_at_the_conflict(&project, operation, args);

        for flags in [&["SHOP-214", "-c"][..], &["SHOP-214", "--commit", "x"]] {
            assert_refused(
                &project,
                flags,
                &[
                    &format!("a {operation} is in progress"),
                    "Finish it first",
                    "`--no-commit`",
                ],
            );
        }
        done(&project, &["--skill", "SHOP-214"])
            .success()
            .stdout(contains(format!("error: a {operation} is in progress")));
        assert!(exists(&project, TEST_PLAN));

        // Staging alone is no commit.
        let head = project.head();
        done(&project, &["--skill", "SHOP-214", "--no-commit"])
            .success()
            .stdout(contains(format!("removed: {DIR} (staged")));
        assert_eq!(project.head(), head);
        assert!(!exists(&project, DIR));
    }
}

#[test]
fn on_a_detached_head_only_a_commit_asked_for_is_made() {
    let detached = |extra| {
        let project = with(extra);
        project.git(&["checkout", "-q", "--detach"]);
        project
    };
    let project = detached("");
    let before = snapshot(&project);
    done(&project, &["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: HEAD is not on a branch (detached)"))
        .stdout(contains("Nothing was deleted"));
    assert_eq!(snapshot(&project), before);

    done(&project, &["--skill", "SHOP-214", "--no-commit"]).success();
    assert_eq!(staged(&project), THREE);

    for (extra, args) in [
        ("", &["SHOP-214", "--skill", "-c"][..]),
        ("", &["SHOP-214", "--skill", "--commit", MESSAGE]),
        ("done:\n  commit: true\n", &["SHOP-214", "--skill"]),
    ] {
        let project = detached(extra);
        let said = stdout(&done(&project, args).success());
        assert!(
            said.ends_with("not pushed, and on no branch: HEAD is detached\n"),
            "{said}"
        );
        assert_committed_alone(&project, MESSAGE);
    }
}

// --- planning a closed ticket again ------------------------------------------------------

#[test]
fn storing_a_plan_for_a_closed_ticket_lists_the_tests_that_already_name_it() {
    let project = closable();
    project.write(
        "tests/orders/history.spec.ts",
        "// SHOP-214 is about cancelling\n\
         // SHOP-214 AC1.T2 names no test case\n\
         test(\"SHOP-214 T4: shows the cancel [AC3]\", async () => {});\n\
         test(\"SHOP-2140 T4: another ticket [AC3]\", async () => {});\n",
    );
    project.write(
        "elsewhere.ts",
        "test('SHOP-214 T9: not under tests.dir [AC3]')\n",
    );
    project.commit_all("more tests");
    done(&project, &["--skill", "SHOP-214"]).success();

    project.write("pr/spec.md", &source_plan());
    let listed = format!(
        "earlier tests: 2 test titles under tests, in files that name SHOP-214, already have a \
         test case id, from an earlier test plan. A new one starts at T1 again, so `invar test-plan results` can take \
         an old test for a new test case, and the e2e-writer can overwrite it:\n  \
         {SPEC_TS}:1  SHOP-214 T1: cancels [AC1.R1, AC2.T1]\n  \
         tests/orders/history.spec.ts:3  SHOP-214 T4: shows the cancel [AC3]\n"
    );
    let said = stdout(&source(&project, false).success());
    assert!(said.starts_with("stored: "), "{said}");
    assert!(said.ends_with(&listed), "{said}");
    // Asked again, while there is still no test plan, it says so again.
    let said = stdout(&source(&project, false).success());
    assert!(
        said.starts_with("unchanged: ") && said.ends_with(&listed),
        "{said}"
    );

    // With a test plan, a draft or an approved one, it is as before.
    project.write(TEST_PLAN, &draft());
    assert!(!stdout(&source(&project, false).success()).contains("earlier tests:"));
    project.write(TEST_PLAN, &approved());
    for refresh in [false, true] {
        let said = stdout(&source(&project, refresh).success());
        assert!(
            !said.contains("earlier tests:") && !said.contains("no test plan:"),
            "{said}"
        );
    }
}

/// The form the e2e-writer uses in a describe block: the ticket is on another line.
#[test]
fn storing_a_plan_lists_titles_whose_ticket_is_on_the_describe_block() {
    let project = Project::new(&config(""));
    project.write(
        "tests/orders/refuse.spec.ts",
        "test.describe('SHOP-214', () => {\n\
         \x20 test('T2: refuses a paid order [AC1.R2, AC2.T2]', () => {})\n\
         \x20 test('T3: tagged [AC1.R4]', { tag: ['@ci'] }, () => {})\n\
         \x20 test('UTF-8 names > T4: exports [AC3]', () => {})\n\
         \x20 test('T5: as SHOP-300 T1 did [AC3]', () => {})\n\
         \x20 test('SHOP-300 T6: another ticket [AC1]', () => {})\n\
         \x20 test('CART-7 T7: another project [AC1]', () => {})\n\
         \x20 test('T8: no covers', () => {})\n\
         \x20 test('T9: not covers [slow]', () => {})\n\
         \x20 test('no id [AC1.T3]', () => {})\n\
         })\n",
    );
    project.write(
        "tests/orders/other.spec.ts",
        "test.describe('SHOP-2140', () => {\n  test('T2: of another ticket [AC1]')\n})\n",
    );
    project.write("pr/spec.md", &source_plan());
    let said = stdout(&source(&project, false).success());
    let file = "tests/orders/refuse.spec.ts";
    let titles = said.split_once("earlier tests: 4 test titles").unwrap().1;
    assert_eq!(
        titles.split_once('\n').unwrap().1,
        format!(
            "  {file}:2  T2: refuses a paid order [AC1.R2, AC2.T2]\n  \
             {file}:3  T3: tagged [AC1.R4]\n  \
             {file}:4  T4: exports [AC3]\n  \
             {file}:5  T5: as SHOP-300 T1 did [AC3]\n"
        ),
        "{said}"
    );
}

#[test]
fn a_ticket_no_test_names_lists_nothing() {
    let project = Project::new(&config(""));
    project.write("pr/spec.md", &source_plan());
    source(&project, false)
        .success()
        .stdout(contains("earlier tests:").not())
        .stderr("");
}

#[test]
fn refresh_and_results_on_a_closed_ticket_name_the_command_that_starts_a_test_plan() {
    let project = closable();
    done(&project, &["--skill", "SHOP-214"]).success();
    let start = "`/invar:test-plan SHOP-214 <PR link>`";

    project
        .invar(&["test-plan", "results", "SHOP-214", "--results", "junit.xml"])
        .code(1)
        .stdout("")
        .stderr(contains("error: there is no test plan for SHOP-214").and(contains(start)));

    project.write("pr/spec.md", &source_plan());
    let said = stdout(&source(&project, true).success());
    let line = said
        .lines()
        .find(|line| line.starts_with("no test plan: SHOP-214 has none"))
        .unwrap_or_else(|| panic!("{said}"));
    assert!(line.contains(start), "{line}");
    assert!(
        line.contains("remove the stored Plan with `/invar:test-done SHOP-214`"),
        "{line}"
    );
}

// --- a stored Plan with no test plan -----------------------------------------------------

/// What a commit of the stored pair's deletion holds.
const PAIR: &str = "D\t.invar/tests/SHOP-214/source.md\n\
                    D\t.invar/tests/SHOP-214/source.ref\n";

/// A ticket closed, and its Plan stored again by `source --refresh`, not committed.
fn stored_again(extra: &str) -> Project {
    let project = with(extra);
    done(&project, &["--skill", "SHOP-214"]).success();
    project.write("pr/spec.md", &source_plan());
    source(&project, true).success();
    fs::remove_dir_all(project.root().join("pr")).unwrap();
    assert!(exists(&project, SOURCE) && exists(&project, SOURCE_REF));
    project
}

fn stored_again_and_committed(extra: &str) -> Project {
    let project = stored_again(extra);
    project.commit_all("stored again");
    project
}

#[test]
fn a_stored_plan_with_no_test_plan_is_removed_and_the_output_says_so() {
    let project = stored_again_and_committed("");
    project.write("staged.txt", "unrelated\n");
    project.git(&["add", "staged.txt"]);
    let said = stdout(
        &done(&project, &["--skill", "SHOP-214"])
            .success()
            .stderr(""),
    );
    assert!(
        said.starts_with(&format!(
            "removed: source.md, source.ref of {DIR}, the stored Plan only: there was no test \
             plan (committed: {MESSAGE}) — commit "
        )) && said.lines().count() == 1,
        "{said}"
    );
    assert!(!exists(&project, DIR));
    assert_eq!(subject(&project), MESSAGE);
    assert_eq!(committed(&project), PAIR);
    assert_eq!(project.git(&["status", "--short"]), "A  staged.txt\n");

    // Never committed: deleted without `--discard-uncommitted`, and there is no commit.
    let project = stored_again("");
    let head = project.head();
    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).success());
    assert!(said.contains("there was no test plan"), "{said}");
    assert!(said.contains("nothing to commit"), "{said}");
    assert!(!exists(&project, DIR));
    assert_eq!(project.head(), head);
    assert_eq!(project.git(&["status", "--short"]), "");

    // In a terminal, only staged, as with a test plan.
    let project = stored_again_and_committed("");
    let head = project.head();
    done(&project, &["SHOP-214"])
        .success()
        .stdout(contains("(staged; "));
    assert_eq!(staged(&project), PAIR);
    assert_eq!(project.head(), head);
}

#[test]
fn any_one_of_the_stored_files_is_enough_and_other_files_are_kept() {
    for file in [SOURCE, SOURCE_REF, CHANGES] {
        let project = Project::new(&config(""));
        project.write(file, "left\n");
        project.write(NOTES, "notes\n");
        project.commit_all("left");
        let said = stdout(&done(&project, &["--skill", "SHOP-214"]).success());
        assert_eq!(committed(&project), format!("D\t{file}\n"));
        assert!(said.contains("kept: notes.md in "), "{said}");
        assert!(exists(&project, NOTES));
    }

    // A test plan deleted by hand was not checked, so its deletion is not committed.
    let project = closable();
    fs::remove_file(project.root().join(TEST_PLAN)).unwrap();
    done(&project, &["--skill", "SHOP-214"]).success();
    assert_eq!(committed(&project), PAIR);
    assert_eq!(
        project.git(&["status", "--short"]),
        format!(" D {TEST_PLAN}\n")
    );
}

#[test]
fn with_results_a_stored_plan_with_no_test_plan_is_refused() {
    let project = stored_again_and_committed("");
    project.write("junit.xml", &report(false));
    assert_refused(
        &project,
        &["SHOP-214", "--results", "junit.xml"],
        &[
            "there is no test plan for SHOP-214, only a stored Plan",
            "`--results` has no test case to check",
            "Nothing was deleted",
        ],
    );
}

#[test]
fn a_stored_plan_follows_the_rules_for_git_operations_and_a_detached_head() {
    for (operation, args) in OPERATIONS {
        let project = with_a_conflict(stored_again_and_committed(""));
        stop_at_the_conflict(&project, operation, args);
        assert_refused(
            &project,
            &["SHOP-214", "-c"],
            &[
                &format!("a {operation} is in progress"),
                "the deletion of the stored Plan",
                "Nothing was deleted",
            ],
        );
        done(&project, &["--skill", "SHOP-214", "--no-commit"]).success();
        assert!(!exists(&project, DIR));
    }

    let project = stored_again_and_committed("");
    project.git(&["checkout", "-q", "--detach"]);
    let before = snapshot(&project);
    done(&project, &["--skill", "SHOP-214"])
        .success()
        .stdout(contains("the commit that deletes the stored Plan"));
    assert_eq!(snapshot(&project), before);
    done(&project, &["--skill", "SHOP-214", "-c"])
        .success()
        .stdout(contains("on no branch: HEAD is detached"));
    assert_eq!(committed(&project), PAIR);
}

#[test]
#[cfg(unix)]
fn a_hook_that_refuses_the_removal_of_a_stored_plan_leaves_a_command_that_finishes_it() {
    let project = stored_again_and_committed("");
    pre_commit(&project, "exit 1");
    let said = stdout(&done(&project, &["--skill", "SHOP-214"]).code(0));
    assert!(
        said.contains("error: the stored Plan was deleted and the deletion is staged"),
        "{said}"
    );
    fs::remove_file(project.root().join(".git/hooks/pre-commit")).unwrap();
    run_said(&project, &said, "from the project root: `");
    assert_eq!(committed(&project), PAIR);
}
