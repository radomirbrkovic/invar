//! End-to-end tests for `invar review-input` (M1-20): the real binary, a real
//! git repository with a base branch and a feature branch.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::TempDir;

const SPEC: &str = ".invar/plans/SHOP-214-cancel-unpaid-order/spec.md";
const ACTION: &str = "app/Actions/Orders/CancelOrder.php";
const WHY: &str =
    "a review checks the branch against an approved specification, and this Plan is not one";

fn contract_example(number: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/plan-header.md");
    let text = fs::read_to_string(path).unwrap();
    let after = text.split_once(&format!("### {number} ")).unwrap().1;
    let body = after.split_once("```markdown\n").unwrap().1;
    body.split_once("\n```\n").unwrap().0.to_owned() + "\n"
}

fn draft_plan() -> String {
    contract_example("9.1")
}

/// Example 9.1's body under example 9.2's header: approved, and current.
fn approved_plan() -> String {
    contract_example("9.2") + draft_plan().split_once("\n---\n").unwrap().1
}

/// A repository with `main` holding the first version of the action, and a
/// branch `SHOP-214-cancel-unpaid-order` checked out on top of it.
struct Repo {
    dir: TempDir,
}

impl Repo {
    fn new(plan: &str) -> Self {
        Self::with_base(plan, "", &[])
    }

    /// [`Repo::new`] with `config` as `invar.yaml` and `files` on `main`.
    fn with_base(plan: &str, config: &str, files: &[(&str, &str)]) -> Self {
        let repo = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo.write("invar.yaml", config);
        repo.write(ACTION, "<?php\n\nclass CancelOrder\n{\n}\n");
        for (path, text) in files {
            repo.write(path, text);
        }
        repo.commit("initial");
        repo.git(&["checkout", "--quiet", "-b", "SHOP-214-cancel-unpaid-order"]);
        repo.write(SPEC, plan);
        repo
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// git with a fixed identity and none of this machine's own configuration.
    fn git(&self, args: &[&str]) {
        let status = Process::new("git")
            .args(args)
            .current_dir(self.root())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "--all", "--", ".", ":(exclude).invar"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// The branch's change: the action gets its body.
    fn implement(&self) {
        self.write(
            ACTION,
            "<?php\n\nclass CancelOrder\n{\n    public function handle(Order $order): void\n    {\n        $order->cancel();\n    }\n}\n",
        );
        self.commit("SHOP-214: cancel an unpaid order");
    }

    /// With none of this machine's git configuration, so that a snapshot holding a
    /// commit's blob hashes reads them as any machine would.
    fn review_input(&self) -> assert_cmd::assert::Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(self.root())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["review-input", "SHOP-214"])
            .assert()
    }
}

/// `text` with the commit `Commit reviewed:` names written `<commit>`: it depends on when
/// the test's commit was made.
fn without_commit(text: &str) -> String {
    text.lines()
        .map(|line| match line.strip_prefix("Commit reviewed: ") {
            Some(_) => "Commit reviewed: <commit>".to_owned(),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n")
        + if text.ends_with('\n') { "\n" } else { "" }
}

fn stdout_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

// --- what it prints -------------------------------------------------------------------

#[test]
fn it_prints_the_plan_the_binding_context_and_the_branch_diff() {
    let repo = Repo::new(&approved_plan());
    repo.write(
        "BUSINESS_CONTEXT.md",
        "<!-- invar-context: v1 -->\nEvery query is scoped to the current team.\n",
    );
    repo.commit("context");
    repo.implement();

    let out = stdout_of(&repo.review_input().success().stderr(""));

    let order = [
        "=== invar review input: SHOP-214 ===",
        "=== Plan: Intent ===",
        "=== Plan: Scope ===",
        "=== Plan: Acceptance criteria ===",
        "Given a pending, unpaid order of mine",
        "=== Plan: Implementation context ===",
        "Every query is scoped to the current team.",
        "=== diff against main",
        "diff --git a/app/Actions/Orders/CancelOrder.php b/app/Actions/Orders/CancelOrder.php",
        "+        $order->cancel();",
        "=== end of diff ===",
    ];
    let positions: Vec<usize> = order
        .iter()
        .map(|needle| {
            out.find(needle)
                .unwrap_or_else(|| panic!("no {needle:?} in:\n{out}"))
        })
        .collect();
    assert!(positions.windows(2).all(|w| w[0] < w[1]), "{out}");
    // The ticket text and the planner's reasoning are not review input.
    assert!(!out.contains("As a customer I want to cancel"), "{out}");
    assert!(!out.contains("Rejected alternatives"), "{out}");
}

#[test]
fn the_same_plan_and_commits_print_the_same_bytes() {
    let repo = Repo::new(&approved_plan());
    repo.implement();

    let a = repo.review_input().success().get_output().stdout.clone();
    let b = repo.review_input().success().get_output().stdout.clone();

    assert_eq!(a, b);
}

#[test]
fn the_developers_git_configuration_does_not_change_the_bytes() {
    let repo = Repo::new(&approved_plan());
    repo.implement();
    let plain = repo.review_input().success().get_output().stdout.clone();

    // Every setting the review diff pins, set the other way in the repository.
    fs::write(repo.root().join("order.txt"), "zzz\n").unwrap();
    for (key, value) in [
        ("color.ui", "always"),
        ("color.diff", "always"),
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.relative", "true"),
        ("diff.renames", "false"),
        ("diff.algorithm", "histogram"),
        ("diff.context", "10"),
        ("diff.orderFile", "order.txt"),
        ("core.quotepath", "true"),
    ] {
        repo.git(&["config", key, value]);
    }
    let configured = repo.review_input().success().get_output().stdout.clone();

    assert_eq!(
        String::from_utf8(plain).unwrap(),
        String::from_utf8(configured).unwrap()
    );
}

#[test]
fn the_decision_log_never_reaches_the_reviewer() {
    let repo = Repo::new(&approved_plan());
    repo.write(
        ".invar/decisions/2026-10-06-163712-orders-earlier.md",
        "---\nid: d-1234abcd\ndate: 2026-10-06T18:37:12+02:00\nticket: SHOP-1\nmodule: orders\n\
         type: note\n---\n\nLOG-ENTRY-TEXT\n",
    );
    repo.git(&["add", "--force", ".invar/decisions"]);
    repo.implement();

    let out = stdout_of(&repo.review_input().success());

    assert!(!out.contains("LOG-ENTRY-TEXT"), "{out}");
    assert!(!out.contains("diff --git a/.invar"), "{out}");
}

#[test]
fn uncommitted_changes_are_named_on_stderr_and_left_out() {
    let repo = Repo::new(&approved_plan());
    repo.implement();
    let committed = repo.review_input().success().get_output().stdout.clone();

    repo.write("app/Uncommitted.php", "<?php // NOT-COMMITTED\n");

    let assert = repo
        .review_input()
        .success()
        .stderr(contains("1 uncommitted change is not in the review input"));
    assert_eq!(assert.get_output().stdout, committed);
}

#[test]
fn a_branch_with_nothing_committed_says_so() {
    let repo = Repo::new(&approved_plan());

    repo.review_input().success().stdout(contains(
        "Nothing is committed on this branch since it left `main`",
    ));
}

#[test]
fn a_diff_over_the_budget_lists_the_files_instead() {
    let repo = Repo::new(&approved_plan());
    let big: String = (0..2_000)
        .map(|n| format!("line {n:05} of a large file\n"))
        .collect();
    repo.write("database/seeders/BigSeeder.php", &big);
    repo.implement();

    let out = stdout_of(&repo.review_input().success());

    assert!(out.contains("over the budget of 40000"), "{out}");
    assert!(
        out.contains("\n+2000 -0  database/seeders/BigSeeder.php\n"),
        "{out}"
    );
    assert!(
        out.contains("\n+4 -0  app/Actions/Orders/CancelOrder.php\n"),
        "{out}"
    );
    assert!(!out.contains("line 01999"), "the patch was included");
    assert!(!out.contains("diff --git"), "{out}");
}

#[test]
fn the_base_branch_comes_from_the_config() {
    let repo = Repo::new(&approved_plan());
    repo.write("invar.yaml", "git:\n  base_branch: develop\n");

    repo.review_input()
        .failure()
        .code(1)
        .stdout("")
        .stderr(contains(
            "the base branch `develop` is not a branch or commit",
        ))
        .stderr(contains("`git.base_branch`"));
}

#[test]
fn only_what_the_branch_added_since_it_left_the_base_is_compared() {
    // Work that landed on `main` after the branch was cut is not the branch's.
    let repo = Repo::new(&approved_plan());
    repo.implement();
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write("app/OnMainLater.php", "<?php // MAIN-ONLY\n");
    repo.commit("later on main");
    repo.git(&["checkout", "--quiet", "SHOP-214-cancel-unpaid-order"]);

    let out = stdout_of(&repo.review_input().success());

    assert!(!out.contains("MAIN-ONLY"), "{out}");
    assert!(out.contains("$order->cancel();"), "{out}");
}

// --- only an approved, unchanged Plan is reviewed against ------------------------------------

#[test]
fn a_draft_is_refused() {
    let repo = Repo::new(&draft_plan());
    repo.implement();

    repo.review_input()
        .failure()
        .code(1)
        .stdout("")
        .stderr(contains(WHY))
        .stderr(contains("is still a draft"));
}

#[test]
fn a_plan_changed_after_approval_is_refused() {
    let repo = Repo::new(&approved_plan().replace("refused with 403", "refused with 409"));
    repo.implement();

    repo.review_input()
        .failure()
        .code(1)
        .stdout("")
        .stderr(contains(WHY))
        .stderr(contains("changed after it was approved"));
}

// --- advisory: nothing depends on it ------------------------------------------------------

#[test]
fn done_does_not_depend_on_the_review() {
    // L-7: the review never blocks `done`. The plainest way that stays true is
    // that `done` does not call it, and the command module is not reachable
    // from it.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in ["done/mod.rs", "cli/done.rs"] {
        let text = fs::read_to_string(src.join(file)).unwrap();
        assert!(
            !text.contains("review_input") && !text.contains("review-input"),
            "{file} uses the review"
        );
    }
}

#[test]
fn done_closes_a_cycle_that_was_never_reviewed() {
    let repo = Repo::new(&approved_plan());
    repo.implement();

    Command::cargo_bin("invar")
        .unwrap()
        .current_dir(repo.root())
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_COMMITTER_NAME", "Test")
        .args(["done", "SHOP-214"])
        .assert()
        .success();
}

#[test]
fn the_help_says_it_is_advisory_and_never_shows_the_log() {
    Command::cargo_bin("invar")
        .unwrap()
        .args(["review-input", "--help"])
        .assert()
        .success()
        // Single words: clap may wrap the help between any two.
        .stdout(contains("Advisory"))
        .stdout(contains("draft"))
        .stdout(contains("40,000"));
}

// --- `## Acceptance tests to change` (plan-header.md §6.5) -----------------------

/// Example 9.1 with `content` as its `## Acceptance tests to change`, under
/// example 9.2's header with the checksum of this body: approved, and current.
fn approved_with_tests_to_change(content: &str) -> String {
    approved_with_sections(&format!("## Acceptance tests to change\n{content}\n"))
}

/// The approved Plan with `sections` right before `## Implementation context`.
fn approved_with_sections(sections: &str) -> String {
    let context = "## Implementation context\n";
    let draft = draft_plan().replacen(context, &format!("{sections}{context}"), 1);
    let body = draft.split_once("\n---\n").unwrap().1;

    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("body.md");
    fs::write(&file, body.trim_start_matches('\n')).unwrap();
    let output = Command::cargo_bin("invar")
        .unwrap()
        .arg("hash")
        .arg(&file)
        .output()
        .unwrap();
    let checksum = String::from_utf8(output.stdout).unwrap();

    let header = contract_example("9.12")
        .lines()
        .map(|line| match line.strip_prefix("Approved-checksum:") {
            Some(_) => format!("Approved-checksum: {}\n", checksum.trim()),
            None => format!("{line}\n"),
        })
        .collect::<String>();
    header + body
}

const TESTS_TO_CHANGE: &str = "- tests/Acceptance/Shop190PaidTest.php — change — its 403 no longer holds within 24 hours\n\
     - tests/Acceptance/Shop177RefundTest.php — delete — refunds moved to SHOP-301\n";

/// Compare `actual` with `tests/snapshots/<name>`, as `tests/pr_body.rs` does:
/// `INVAR_BLESS_SNAPSHOTS=1` rewrites it, and the diff is what gets read.
fn assert_snapshot(name: &str, actual: &str) {
    let actual = without_commit(actual);
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("INVAR_BLESS_SNAPSHOTS").is_some() {
        fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read the snapshot {} ({err})", path.display()))
        .replace("\r\n", "\n");
    assert_eq!(
        actual,
        expected,
        "the output differs from {}",
        path.display()
    );
}

#[test]
fn a_plan_with_tests_to_change_prints_exactly_the_stored_input() {
    // Nothing committed yet, so the snapshot holds no commit or blob hash that
    // this machine's git configuration could change.
    let repo = Repo::new(&approved_with_tests_to_change(TESTS_TO_CHANGE));
    let out = stdout_of(&repo.review_input().success());
    assert_snapshot("review-input-shop-214-tests-to-change.txt", &out);
}

#[test]
fn a_section_that_says_none_prints_as_a_plan_without_it() {
    let without = stdout_of(&Repo::new(&approved_plan()).review_input().success());
    assert!(!without.contains("Acceptance tests to change"), "{without}");

    let none = Repo::new(&approved_with_tests_to_change("_none_\n"));
    // The two Plans differ in a section that says nothing, so in their checksums too.
    let shown = |text: &str| {
        without_commit(text)
            .lines()
            .filter(|line| !line.starts_with("Plan checksum: "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        shown(&stdout_of(&none.review_input().success())),
        shown(&without)
    );
}

// --- the locked acceptance tests (AT-14) ------------------------------------------

const ACCEPTANCE_CONFIG: &str = "acceptance:\n  dir: tests/Acceptance\n  \
    run: [\"sh\", \"runner.sh\", \"{report}\", \"{files}\"]\n";

/// Example 9.1 approved with `--acceptance` (example 9.10): `required`, and current.
fn required_plan() -> String {
    contract_example("9.10") + draft_plan().split_once("\n---\n").unwrap().1
}

impl Repo {
    /// `text` under a lock line for `ticket`, with the digest `invar hash --lock`
    /// prints for it.
    fn write_locked(&self, relative: &str, ticket: &str, text: &str) {
        let pending = format!("<?php\n// invar-lock: {ticket}\n{text}");
        self.write(relative, &pending);
        let output = Command::cargo_bin("invar")
            .unwrap()
            .args(["hash", "--lock"])
            .arg(self.root().join(relative))
            .output()
            .unwrap();
        let digest = String::from_utf8(output.stdout).unwrap();
        self.write(
            relative,
            &pending.replace(
                &format!("invar-lock: {ticket}"),
                &format!("invar-lock: {ticket} {}", digest.trim()),
            ),
        );
    }

    /// A `required` Plan, two files locked for it that name AC1 to AC3 between them,
    /// one of them unlocked once by the developer, and nothing committed: the
    /// snapshot holds no hash this machine's git could change.
    fn with_locked_tests() -> Self {
        let repo = Self::new(&required_plan());
        repo.write("invar.yaml", ACCEPTANCE_CONFIG);
        repo.write_locked(
            "tests/Acceptance/Shop214CancelTest.php",
            "SHOP-214",
            "it('AC1: cancels and releases the stock', fn () => ...);\n\
             it('AC2 a paid order is refused', fn () => ...);\n",
        );
        repo.write_locked(
            "tests/Acceptance/Shop214OtherTeamTest.php",
            "SHOP-214",
            "it('ac_3: another team gets 404', fn () => ...);\n",
        );
        repo.write(
            ".invar/plans/SHOP-214-cancel-unpaid-order/unlocked",
            "round: 1\nclosed 1 tests/Acceptance/Shop214OtherTeamTest.php\n",
        );
        repo
    }
}

#[test]
fn required_prints_exactly_the_stored_input() {
    let repo = Repo::with_locked_tests();
    let out = stdout_of(&repo.review_input().success());
    assert_snapshot("review-input-shop-214-required.txt", &out);
}

#[test]
fn skipped_prints_exactly_the_stored_input() {
    // Example 9.2 says `Acceptance: skipped`.
    let repo = Repo::new(&approved_plan());
    repo.write("invar.yaml", ACCEPTANCE_CONFIG);
    let out = stdout_of(&repo.review_input().success());
    assert_snapshot("review-input-shop-214-skipped.txt", &out);
}

#[test]
fn the_locked_tests_are_shown_the_same_way_every_time() {
    let repo = Repo::with_locked_tests();
    let a = stdout_of(&repo.review_input().success());
    let b = stdout_of(&repo.review_input().success());
    assert_eq!(a, b);
}

#[test]
fn with_locked_tests_the_decision_log_still_never_reaches_the_reviewer() {
    let repo = Repo::with_locked_tests();
    repo.write(
        ".invar/decisions/2026-10-06-163712-orders-earlier.md",
        "---\nid: d-1234abcd\ndate: 2026-10-06T18:37:12+02:00\nticket: SHOP-214\nmodule: orders\n\
         type: note\nacceptance: required\n---\n\nLOG-ENTRY-TEXT AC4 tests/Acceptance/x.php\n",
    );
    let out = stdout_of(&repo.review_input().success());
    assert!(!out.contains("LOG-ENTRY-TEXT"), "{out}");
    assert!(out.contains("- AC4: named by no locked file"), "{out}");
}

// --- invariant ids (#158) ---------------------------------------------------------

/// The first ```markdown block under `### <number> ` of `business-context.md`.
fn business_example(number: &str) -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/business-context.md");
    let text = fs::read_to_string(path).unwrap();
    let after = text.split_once(&format!("### {number} ")).unwrap().1;
    let body = after.split_once("```markdown\n").unwrap().1;
    body.split_once("\n```\n").unwrap().0.to_owned() + "\n"
}

/// Example 9.13, which names and cites `INV-3`, under example 9.12's header with the
/// checksum of its body: approved, and current.
fn approved_with_invariant_ids() -> String {
    let body = contract_example("9.13")
        .split_once("\n---\n")
        .unwrap()
        .1
        .to_owned();
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("body.md");
    fs::write(&file, body.trim_start_matches('\n')).unwrap();
    let output = Command::cargo_bin("invar")
        .unwrap()
        .arg("hash")
        .arg(&file)
        .output()
        .unwrap();
    let checksum = String::from_utf8(output.stdout).unwrap();
    let header = contract_example("9.12")
        .lines()
        .map(|line| match line.strip_prefix("Approved-checksum:") {
            Some(_) => format!("Approved-checksum: {}\n", checksum.trim()),
            None => format!("{line}\n"),
        })
        .collect::<String>();
    header + &body
}

#[test]
fn each_invariant_is_marked_named_or_not_named_from_its_id() {
    let repo = Repo::new(&approved_with_invariant_ids());
    // Not committed, so the snapshot holds no hash this machine's git could change;
    // the file is read from the working tree all the same.
    repo.write("BUSINESS_CONTEXT.md", &business_example("8.1"));
    let out = stdout_of(&repo.review_input().success());

    let binding = out.find("=== end of BUSINESS_CONTEXT.md ===").unwrap();
    let marks = out
        .find("=== invariants of BUSINESS_CONTEXT.md, by id")
        .unwrap();
    assert!(
        binding < marks && marks < out.find("=== diff against").unwrap(),
        "{out}"
    );
    assert!(
        out.contains("- INV-3 (named in the Plan): every query on team data"),
        "{out}"
    );
    assert!(
        out.contains("- INV-1 (not named in the Plan): a paid order is never deleted"),
        "{out}"
    );
    assert!(
        out.contains("- INV-4 (not named in the Plan): an operator action"),
        "{out}"
    );
    assert_snapshot("review-input-shop-214-invariants.txt", &out);
}

#[test]
fn without_ids_nothing_is_marked() {
    let repo = Repo::new(&approved_plan());
    repo.write("BUSINESS_CONTEXT.md", &business_example("8.2"));
    repo.commit("context");
    let out = stdout_of(&repo.review_input().success().stderr(""));
    assert!(out.contains("Every query on team data is scoped"), "{out}");
    assert!(!out.contains("=== invariants of"), "{out}");
}

#[test]
fn ids_with_problems_are_not_marked_and_stderr_says_why() {
    let repo = Repo::new(&approved_with_invariant_ids());
    repo.write("BUSINESS_CONTEXT.md", &business_example("8.3"));
    repo.commit("context");
    let assert = repo.review_input().success();
    assert!(!stdout_of(&assert).contains("=== invariants of"));
    let err = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(err.contains("`invar plan validate` lists them"), "{err}");
}

// --- per case and transition (#183) -----------------------------------------------

/// Example 9.1 with AC2 as a case table and AC4 with a diagram, approved with
/// `--acceptance`, and current.
fn required_with_cases() -> String {
    let draft = draft_plan().replacen(
        "- AC2: Given a paid order of mine, when I try to cancel it, then the request is\n  \
         refused with 403 and the order is unchanged.\n",
        "- AC2: Given an order of mine, when I try to cancel it, then:\n\n  \
         | case | status  | → response |\n  \
         |------|---------|------------|\n  \
         | R1   | pending | 200        |\n  \
         | R2   | paid    | 403        |\n\n",
        1,
    );
    let draft = draft.replacen(
        "  listed with status `cancelled`.\n",
        "  listed with status `cancelled`:\n\n  \
         ```mermaid\n  stateDiagram-v2\n      pending --> cancelled: T1 cancel\n  ```\n",
        1,
    );
    assert_ne!(draft, draft_plan(), "the example changed");
    let body = draft.split_once("\n---\n").unwrap().1;
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("covered.md");
    fs::write(
        &file,
        format!("Acceptance: required\n{}", body.trim_start_matches('\n')),
    )
    .unwrap();
    let output = Command::cargo_bin("invar")
        .unwrap()
        .arg("hash")
        .arg(&file)
        .output()
        .unwrap();
    let checksum = String::from_utf8(output.stdout).unwrap();
    let header = contract_example("9.10")
        .lines()
        .map(|line| match line.strip_prefix("Approved-checksum:") {
            Some(_) => format!("Approved-checksum: {}\n", checksum.trim()),
            None => format!("{line}\n"),
        })
        .collect::<String>();
    header + body
}

#[test]
fn required_lists_the_files_per_case_and_transition_and_those_no_file_names() {
    let repo = Repo::new(&required_with_cases());
    repo.write("invar.yaml", ACCEPTANCE_CONFIG);
    repo.write_locked(
        "tests/Acceptance/Shop214CancelTest.php",
        "SHOP-214",
        "/** AC1, AC2: the criteria, word for word. */\n\
         it('AC1: cancels and releases the stock', fn () => ...);\n\
         it('AC2.R1: a pending order is cancelled', fn () => ...);\n\
         test('test_ac4_t1_cancels', fn () => ...);\n",
    );
    repo.write_locked(
        "tests/Acceptance/Shop214OtherTeamTest.php",
        "SHOP-214",
        "it('ac_3: another team gets 404', fn () => ...);\n\
         it('AC-2-R1: again, from the history', fn () => ...);\n",
    );
    let out = stdout_of(&repo.review_input().success());
    assert!(
        out.contains(
            "- AC1: tests/Acceptance/Shop214CancelTest.php\n\
             - AC2.R1: tests/Acceptance/Shop214CancelTest.php, \
             tests/Acceptance/Shop214OtherTeamTest.php\n\
             - AC2.R2: named by no locked file\n\
             - AC3: tests/Acceptance/Shop214OtherTeamTest.php\n\
             - AC4.T1: tests/Acceptance/Shop214CancelTest.php\n"
        ),
        "{out}"
    );
    // A criterion with cases has no line of its own in the listing.
    let listing = out.split_once("=== Acceptance tests ===").unwrap().1;
    let listing = listing.split_once("=== Plan:").unwrap().0;
    assert!(!listing.contains("- AC2:"), "{listing}");
    assert!(!listing.contains("- AC4:"), "{listing}");
    assert_snapshot("review-input-shop-214-cases.txt", &out);
}

// --- tests changed on the branch (#185) ----------------------------------------------

const TEST_PATHS: &str = "review:\n  test_paths: [\"tests/\"]\n";

fn tests_section(out: &str) -> &str {
    let at = out
        .find("=== Tests changed on the branch against main")
        .unwrap_or_else(|| panic!("no tests section in:\n{out}"));
    &out[at..]
}

const ORDER_TEST: &str = "<?php\n\nit('cancels an unpaid order', function () {\n    \
    expect(cancel($order)->status)->toBe('cancelled');\n});\n\n\
    it('refuses a paid order', function () {\n    \
    expect(fn () => cancel($paid))->toThrow(Refused::class);\n});\n";

const RENAMED_TEST: &str = "<?php\n\nit('lists the history', function () {\n    \
    expect(history())->toHaveCount(3);\n    expect(history()[0]->number)->toBe('ORD-1');\n});\n";

/// `main` holds three tests and another ticket's locked test; the branch loosens one
/// test, renames one, deletes one, changes the other ticket's, adds one locked for
/// SHOP-214 and changes the code, all committed, and leaves a note in `.invar/`.
fn with_changed_tests(config: &str) -> Repo {
    let repo = Repo::with_base(
        &required_plan(),
        &format!("{ACCEPTANCE_CONFIG}{config}"),
        &[
            ("tests/Unit/OrderTest.php", ORDER_TEST),
            ("tests/Unit/HistoryTest.php", RENAMED_TEST),
            (
                "tests/Unit/GoneTest.php",
                "<?php\n\nit('is gone', fn () => true);\n",
            ),
        ],
    );
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write_locked(
        "tests/Acceptance/Shop190PaidTest.php",
        "SHOP-190",
        "it('AC1: a paid order is refused', fn () => expect(status())->toBe(403));\n",
    );
    repo.commit("SHOP-190");
    repo.git(&["checkout", "--quiet", "SHOP-214-cancel-unpaid-order"]);
    repo.git(&["merge", "--quiet", "--ff-only", "main"]);

    repo.write(
        "tests/Unit/OrderTest.php",
        &ORDER_TEST.replace("toThrow(Refused::class)", "not->toBeNull()"),
    );
    repo.git(&[
        "mv",
        "tests/Unit/HistoryTest.php",
        "tests/Unit/OrderHistoryTest.php",
    ]);
    repo.git(&["rm", "--quiet", "tests/Unit/GoneTest.php"]);
    repo.write(
        "tests/Acceptance/Shop190PaidTest.php",
        &fs::read_to_string(repo.root().join("tests/Acceptance/Shop190PaidTest.php"))
            .unwrap()
            .replace("toBe(403)", "toBe(200)"),
    );
    repo.write_locked(
        "tests/Acceptance/Shop214CancelTest.php",
        "SHOP-214",
        "it('AC1: cancels and releases the stock', fn () => LOCKED_TEST_BODY);\n",
    );
    repo.write(
        ".invar/plans/SHOP-214-cancel-unpaid-order/tests/NoteTest.php",
        "INVAR-NOTE\n",
    );
    repo.implement();
    repo
}

#[test]
fn with_test_paths_prints_exactly_the_stored_input() {
    let repo = with_changed_tests(TEST_PATHS);
    let out = stdout_of(&repo.review_input().success());
    assert_snapshot("review-input-shop-214-test-paths.txt", &out);
}

#[test]
fn without_test_paths_prints_exactly_the_stored_input() {
    let repo = with_changed_tests("");
    let out = stdout_of(&repo.review_input().success());
    assert!(
        tests_section(&out).contains("review.test_paths is not set in invar.yaml"),
        "{out}"
    );
    assert_snapshot("review-input-shop-214-no-test-paths.txt", &out);
}

#[test]
fn each_changed_test_is_listed_with_its_status_and_lock() {
    let repo = with_changed_tests(TEST_PATHS);
    let out = stdout_of(&repo.review_input().success());
    let section = tests_section(&out);
    let list = section.split_once("===\n\n").unwrap().1;
    let list = list.split_once("\n\n").unwrap().0;
    assert_eq!(
        list,
        "modified  tests/Acceptance/Shop190PaidTest.php — locked for SHOP-190\n\
         added  tests/Acceptance/Shop214CancelTest.php — locked for SHOP-214, the ticket \
         reviewed: judged under the locked tests, not here\n\
         deleted  tests/Unit/GoneTest.php\n\
         renamed  tests/Unit/HistoryTest.php → tests/Unit/OrderHistoryTest.php\n\
         modified  tests/Unit/OrderTest.php"
    );
    // The loosened assertion, the deletion and the other ticket's change are shown.
    assert!(
        section.contains("-    expect(fn () => cancel($paid))->toThrow"),
        "{section}"
    );
    assert!(
        section.contains("+    expect(fn () => cancel($paid))->not->toBeNull()"),
        "{section}"
    );
    assert!(
        section.contains("-it('is gone', fn () => true);"),
        "{section}"
    );
    assert!(section.contains("toBe(200)"), "{section}");
    assert!(
        section.contains("rename from tests/Unit/HistoryTest.php"),
        "{section}"
    );
    // The ticket's own locked file is in the diff of the branch only; the code is not
    // in the section, nor is anything from `.invar/`.
    assert!(!section.contains("LOCKED_TEST_BODY"), "{section}");
    assert!(out.contains("LOCKED_TEST_BODY"), "{out}");
    assert!(!section.contains("CancelOrder"), "{section}");
    assert!(!out.contains("INVAR-NOTE"), "{out}");
}

#[test]
fn a_rename_into_the_tests_counts_when_either_name_matches() {
    let repo = Repo::with_base(
        &approved_plan(),
        "review:\n  test_paths: [\"tests/\"]\n",
        &[("spec/OrderSpec.php", RENAMED_TEST)],
    );
    fs::create_dir_all(repo.root().join("tests")).unwrap();
    repo.git(&["mv", "spec/OrderSpec.php", "tests/OrderTest.php"]);
    repo.implement();
    let out = stdout_of(&repo.review_input().success());
    assert!(
        tests_section(&out).contains("renamed  spec/OrderSpec.php → tests/OrderTest.php\n"),
        "{out}"
    );
}

#[test]
fn no_changed_test_is_said_in_one_line() {
    let repo = Repo::with_base(&approved_plan(), TEST_PATHS, &[]);
    repo.implement();
    let out = stdout_of(&repo.review_input().success());
    assert!(
        tests_section(&out).contains(
            "===\n\nNo file matching review.test_paths changed on this branch.\n\n=== end"
        ),
        "{out}"
    );
}

#[test]
fn tests_over_their_budget_are_counted_while_the_code_diff_is_shown() {
    let repo = Repo::with_base(&approved_plan(), TEST_PATHS, &[]);
    let big: String = (0..2_000)
        .map(|n| format!("it('case {n:05}', fn () => true);\n"))
        .collect();
    repo.write("tests/BigTest.php", &big);
    repo.write("tests/SmallTest.php", "<?php\n");
    repo.implement();
    let out = stdout_of(&repo.review_input().success());
    let section = tests_section(&out);
    assert!(
        section.contains("+2000 -0  added  tests/BigTest.php\n+1 -0  added  tests/SmallTest.php\n"),
        "{section}"
    );
    assert!(
        section.contains("over the budget of 40000, so they are not included"),
        "{section}"
    );
    assert!(!section.contains("diff --git"), "{section}");
    // The diff of the branch is over its own budget too, and says so on its own.
    assert!(out.contains("=== changed files against main"), "{out}");
}

#[test]
fn a_large_code_diff_does_not_push_the_tests_out() {
    let repo = Repo::with_base(&approved_plan(), TEST_PATHS, &[]);
    let big: String = (0..2_000)
        .map(|n| format!("line {n:05} of a large file\n"))
        .collect();
    repo.write("database/seeders/BigSeeder.php", &big);
    repo.write(
        "tests/OrderTest.php",
        "<?php\nit('TEST-BODY', fn () => true);\n",
    );
    repo.implement();
    let out = stdout_of(&repo.review_input().success());
    assert!(out.contains("=== changed files against main"), "{out}");
    assert!(
        tests_section(&out).contains("+it('TEST-BODY', fn () => true);"),
        "{out}"
    );
}

#[test]
fn the_patterns_are_relative_to_a_project_below_the_repository_top() {
    let top = tempfile::tempdir().unwrap();
    let top = top.path().canonicalize().unwrap();
    let git = |args: &[&str]| {
        let status = Process::new("git")
            .args(args)
            .current_dir(&top)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    let write = |relative: &str, text: &str| {
        let path = top.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    git(&["init", "--quiet", "--initial-branch=main"]);
    write("shop/invar.yaml", TEST_PATHS);
    write("shop/tests/OrderTest.php", "<?php\n");
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "-m", "initial"]);
    git(&["checkout", "--quiet", "-b", "feature"]);
    write(&format!("shop/{SPEC}"), &approved_plan());
    write(
        "shop/tests/OrderTest.php",
        "<?php\nit('works', fn () => true);\n",
    );
    write("tests/Outside.php", "<?php\n");
    git(&["add", "--all", "--", ".", ":(exclude)shop/.invar"]);
    git(&["commit", "--quiet", "-m", "change"]);

    let assert = Command::cargo_bin("invar")
        .unwrap()
        .current_dir(top.join("shop"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["review-input", "SHOP-214"])
        .assert()
        .success();
    let out = stdout_of(&assert);
    let section = tests_section(&out);
    assert!(
        section.contains("\nmodified  tests/OrderTest.php\n"),
        "{section}"
    );
    assert!(!section.contains("Outside"), "{section}");
}

// --- `## Changes from review` (plan-header.md §6.9, #186) ------------------------------

const CHANGES: &str = "## Changes from review\n\
    - RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 for a paid\n  \
    order names the refund page.\n\n";

#[test]
fn a_plan_with_changes_from_review_prints_them_after_the_criteria() {
    let plan = approved_with_sections(&format!(
        "{CHANGES}## Acceptance tests to change\n{TESTS_TO_CHANGE}\n"
    ));
    let out = stdout_of(&Repo::new(&plan).review_input().success());
    assert!(
        out.contains("each acceptance criterion, and each item of Changes from review, `met`"),
        "{out}"
    );
    assert_snapshot("review-input-shop-214-changes-from-review.txt", &out);
}

#[test]
fn a_plan_without_changes_from_review_prints_no_such_section() {
    let out = stdout_of(&Repo::new(&approved_plan()).review_input().success());
    assert!(!out.contains("Changes from review"), "{out}");
}
