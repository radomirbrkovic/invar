//! End-to-end tests for `invar done`: the real binary, a real project, and —
//! where staging is the point — a real git repository.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

const SPEC: &str = ".invar/plans/SHOP-214-cancel-unpaid-order/spec.md";
const PLAN_DIR: &str = ".invar/plans/SHOP-214-cancel-unpaid-order";
const DRAFT: &str = ".invar/plans/SHOP-214-cancel-unpaid-order/decision.md";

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

fn approved_plan() -> String {
    let draft = draft_plan();
    contract_example("9.2") + draft.split_once("\n---\n").unwrap().1
}

struct Project {
    dir: TempDir,
}

impl Project {
    fn new(plan: &str) -> Self {
        let project = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::write(project.root().join("invar.yaml"), "").unwrap();
        fs::write(
            project.root().join(".gitconfig-test"),
            "[user]\n\tname = Test\n\temail = test@example.com\n[commit]\n\tgpgsign = false\n",
        )
        .unwrap();
        let spec = project.root().join(SPEC);
        fs::create_dir_all(spec.parent().unwrap()).unwrap();
        fs::write(spec, plan).unwrap();
        project
    }

    /// The project as a repository: everything committed on `branch`.
    fn in_git(plan: &str, branch: &str) -> Self {
        Self::in_git_with_config(plan, branch, "")
    }

    /// As [`Self::in_git`], with `config` as `invar.yaml`.
    fn in_git_with_config(plan: &str, branch: &str, config: &str) -> Self {
        let project = Self::new(plan);
        fs::write(project.root().join("invar.yaml"), config).unwrap();
        project.git(&["init", "-q", "-b", branch]);
        project.git(&["add", "-A"]);
        project.git(&["commit", "-q", "-m", "initial"]);
        project
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.root().join(relative)).unwrap()
    }

    fn exists(&self, relative: &str) -> bool {
        self.root().join(relative).exists()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(self.root())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root().join(".gitconfig-test"))
            .env("HOME", self.root())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn done(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        self.done_in(&self.root(), args)
    }

    fn done_in(&self, dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
        let mut all = vec!["done"];
        all.extend_from_slice(args);
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root().join(".gitconfig-test"))
            .env("HOME", self.root())
            .args(&all)
            .assert()
    }
}

// --- success ------------------------------------------------------------------

#[test]
fn deletes_the_plan_and_stages_the_deletion() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");

    project
        .done(&["SHOP-214"])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR} (staged")))
        .stderr("");

    assert!(!project.exists(PLAN_DIR));
    // Staged as a deletion, nothing else touched.
    let staged = project.git(&["diff", "--cached", "--name-status"]);
    assert_eq!(staged, format!("D\t{SPEC}\n"));
    // No entry, no PR description.
    assert!(!project.exists(".invar/decisions"));
    assert!(!project.exists(".invar/out"));
}

#[test]
fn without_a_ticket_the_branch_names_the_plan() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");

    project
        .done(&[])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR}")));

    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn a_branch_that_names_no_plan_refuses_and_says_how_to_name_one() {
    let project = Project::in_git(&approved_plan(), "main");

    project
        .done(&[])
        .failure()
        .stderr(contains(
            "no Plan's ticket appears in the branch name `main`",
        ))
        .stderr(contains("invar done <TICKET>"));

    assert!(project.exists(SPEC));
}

#[test]
fn a_detached_head_needs_the_ticket() {
    // A CI checkout of a pull request is detached.
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    project.git(&["checkout", "-q", "--detach"]);

    project
        .done(&[])
        .failure()
        .stderr(contains("HEAD is not on a branch"));
    assert!(project.exists(SPEC));

    // Named, it closes.
    project.done(&["SHOP-214"]).success();
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn a_plan_never_committed_is_deleted_with_nothing_to_stage() {
    let project = Project::new(&approved_plan());
    project.git(&["init", "-q", "-b", "feat/SHOP-214-cancel"]);

    project.done(&["SHOP-214"]).success();

    assert!(!project.exists(PLAN_DIR));
    assert_eq!(project.git(&["diff", "--cached", "--name-status"]), "");
}

#[test]
fn outside_a_repository_it_deletes_and_warns_that_nothing_was_staged() {
    let project = Project::new(&approved_plan());

    project
        .done(&["SHOP-214"])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR}")))
        .stderr(contains("warning: not staged"));

    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn it_works_by_path_too() {
    let project = Project::new(&approved_plan());
    project.done(&[PLAN_DIR]).success();
    assert!(!project.exists(PLAN_DIR));
}

// --- refusals -------------------------------------------------------------------

#[test]
fn refuses_while_an_unapproved_draft_entry_is_in_the_plan_directory() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    let draft = "---\nticket: SHOP-214\nmodule: orders\ntype: confirmed\n---\n\nReviewed.\n";
    fs::write(project.root().join(DRAFT), draft).unwrap();

    project
        .done(&["SHOP-214"])
        .failure()
        .stderr(contains("Approve it with /invar:log-approve, or delete it"));

    assert_eq!(project.read(DRAFT), draft);
    assert!(project.exists(SPEC));
    assert_eq!(project.git(&["diff", "--cached", "--name-status"]), "");

    // Once it is gone, the Plan goes.
    fs::remove_file(project.root().join(DRAFT)).unwrap();
    project.done(&["SHOP-214"]).success();
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn refuses_on_a_draft_plan_and_changes_nothing() {
    let project = Project::new(&draft_plan());

    project
        .done(&["SHOP-214"])
        .failure()
        .stderr(contains("is still a draft"));

    assert!(project.exists(SPEC));
}

#[test]
fn a_refusal_is_printed_once() {
    // An error whose cause repeats its message would print it twice.
    let project = Project::new(&draft_plan());

    let assert = project.done(&["SHOP-214"]).failure();

    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert_eq!(stderr.matches("is still a draft").count(), 1, "{stderr}");
}

#[test]
fn a_plan_that_is_not_valid_lists_its_problems_and_changes_nothing() {
    // The refusal says "fix every problem listed above": the list has to be
    // there, on stdout, as `plan validate` prints it.
    let project = Project::new(
        &approved_plan().replace("## Acceptance criteria\n", "## Acceptance criterion\n"),
    );

    project
        .done(&["SHOP-214"])
        .failure()
        .stdout(contains("spec.md:"))
        .stdout(contains("Acceptance criteria"))
        .stderr(contains("the Plan is not valid"))
        .stderr(contains("listed above"));

    assert!(project.exists(SPEC));
}

#[test]
fn refuses_on_a_plan_changed_after_approval_and_changes_nothing() {
    let project = Project::new(&approved_plan());
    let edited = project
        .read(SPEC)
        .replace("refused with 403", "refused with 409");
    fs::write(project.root().join(SPEC), edited).unwrap();

    project
        .done(&["SHOP-214"])
        .failure()
        .stderr(contains("changed after it was approved"));

    assert!(project.exists(SPEC));
}

#[test]
fn refuses_on_an_acceptance_value_changed_after_approval_and_changes_nothing() {
    // plan-header.md example 9.10, and the same Plan with the decision flipped.
    let body = draft_plan().split_once("\n---\n").unwrap().1.to_owned();
    let approved = contract_example("9.10") + &body;
    let project = Project::new(&approved);
    let edited = approved.replace("Acceptance: required", "Acceptance: skipped");
    fs::write(project.root().join(SPEC), &edited).unwrap();

    project
        .done(&["SHOP-214"])
        .failure()
        .stderr(contains("changed after it was approved"));

    assert_eq!(project.read(SPEC), edited);
}

#[test]
fn the_message_flag_is_gone() {
    // `done` writes no entry, so it takes no entry text.
    let project = Project::new(&approved_plan());
    project
        .done(&["SHOP-214", "-m", "x"])
        .failure()
        .stderr(contains("Usage"));
    assert!(project.exists(SPEC));
}

// --- --commit <MESSAGE> ---------------------------------------------------------

#[test]
fn commit_commits_the_deletion_alone_under_the_message() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    // Something else is staged; it must stay out of the commit.
    fs::write(project.root().join("app.php"), "<?php\n").unwrap();
    project.git(&["add", "app.php"]);

    project
        .done(&["SHOP-214", "--commit", "chore: remove the Plan of SHOP-214"])
        .success()
        .stdout(contains(format!(
            "removed: {PLAN_DIR} (committed: chore: remove the Plan of SHOP-214)"
        )))
        .stderr("");

    assert!(!project.exists(PLAN_DIR));
    assert_eq!(
        project.git(&["log", "-1", "--format=%s"]),
        "chore: remove the Plan of SHOP-214\n"
    );
    assert_eq!(
        project.git(&["diff", "--name-status", "HEAD~1", "HEAD"]),
        format!("D\t{SPEC}\n")
    );
    // Still staged, still not committed.
    assert_eq!(
        project.git(&["diff", "--cached", "--name-status"]),
        "A\tapp.php\n"
    );
}

#[test]
fn commit_without_a_ticket_uses_the_branch() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    project
        .done(&["--commit", "chore: close SHOP-214"])
        .success();
    assert_eq!(
        project.git(&["log", "-1", "--format=%s"]),
        "chore: close SHOP-214\n"
    );
}

#[test]
fn commit_of_a_plan_git_never_tracked_makes_no_commit() {
    // The Plan is on disk, and git does not track it.
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    project.git(&["rm", "-r", "-q", "--cached", PLAN_DIR]);
    project.git(&["commit", "-q", "-m", "untrack"]);
    let before_done = project.git(&["rev-parse", "HEAD"]);

    project
        .done(&["SHOP-214", "--commit", "chore: remove"])
        .success()
        .stdout(contains("nothing to commit"));
    assert_eq!(project.git(&["rev-parse", "HEAD"]), before_done);
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn an_empty_commit_message_refuses_and_changes_nothing() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    project
        .done(&["SHOP-214", "--commit", "  "])
        .failure()
        .stderr(contains("`--commit` needs the commit message"));
    assert!(project.exists(SPEC));
}

#[test]
fn commit_outside_a_repository_refuses_and_changes_nothing() {
    let project = Project::new(&approved_plan());
    project
        .done(&["SHOP-214", "--commit", "chore: remove"])
        .failure()
        .stderr(contains("`--commit` needs a git repository"));
    assert!(project.exists(SPEC));
}

#[cfg(unix)]
#[test]
fn a_commit_a_hook_refuses_leaves_the_deletion_staged_and_says_how_to_finish() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    let hook = project.root().join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho 'no commits today' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let before = project.git(&["rev-parse", "HEAD"]);

    project
        .done(&["SHOP-214", "--commit", "chore: remove"])
        .failure()
        .stderr(contains("the commit was refused"))
        .stderr(contains("no commits today"))
        .stderr(contains("git commit --only"));

    // Never bypassed: no commit, the deletion staged for the developer.
    assert_eq!(project.git(&["rev-parse", "HEAD"]), before);
    assert!(!project.exists(PLAN_DIR));
    assert_eq!(
        project.git(&["diff", "--cached", "--name-status"]),
        format!("D\t{SPEC}\n")
    );
}

// --- done.commit in invar.yaml --------------------------------------------------

#[test]
fn done_commit_in_the_config_commits_under_the_default_message() {
    let project = Project::in_git_with_config(
        &approved_plan(),
        "feat/SHOP-214-cancel",
        "done:\n  commit: true\n",
    );
    // Something else is staged; it must stay out of the commit.
    fs::write(project.root().join("app.php"), "<?php\n").unwrap();
    project.git(&["add", "app.php"]);

    project
        .done(&["SHOP-214"])
        .success()
        .stdout(contains(format!(
            "removed: {PLAN_DIR} (committed: Remove plan SHOP-214)"
        )))
        .stderr("");

    assert_eq!(
        project.git(&["log", "-1", "--format=%s"]),
        "Remove plan SHOP-214\n"
    );
    assert_eq!(
        project.git(&["diff", "--name-status", "HEAD~1", "HEAD"]),
        format!("D\t{SPEC}\n")
    );
    assert_eq!(
        project.git(&["diff", "--cached", "--name-status"]),
        "A\tapp.php\n"
    );
}

#[test]
fn done_commit_message_in_the_config_names_the_ticket() {
    let project = Project::in_git_with_config(
        &approved_plan(),
        "feat/SHOP-214-cancel",
        "done:\n  commit: true\n  commit_message: \"chore({ticket}): remove the Plan\"\n",
    );

    // Without a ticket, the branch names the Plan; the message still names it.
    project.done(&[]).success();

    assert_eq!(
        project.git(&["log", "-1", "--format=%s"]),
        "chore(SHOP-214): remove the Plan\n"
    );
}

#[test]
fn the_command_line_wins_over_done_commit() {
    let config = "done:\n  commit: true\n";

    // --commit <MESSAGE>: that message, not the configured one.
    let project = Project::in_git_with_config(&approved_plan(), "feat/SHOP-214-cancel", config);
    project
        .done(&["SHOP-214", "--commit", "chore: close SHOP-214"])
        .success();
    assert_eq!(
        project.git(&["log", "-1", "--format=%s"]),
        "chore: close SHOP-214\n"
    );

    // --no-commit: staged only, no commit.
    let project = Project::in_git_with_config(&approved_plan(), "feat/SHOP-214-cancel", config);
    let before = project.git(&["rev-parse", "HEAD"]);
    project
        .done(&["SHOP-214", "--no-commit"])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR} (staged")));
    assert_eq!(project.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(
        project.git(&["diff", "--cached", "--name-status"]),
        format!("D\t{SPEC}\n")
    );
}

#[test]
fn without_done_commit_nothing_is_committed() {
    // An absent key is the previous behavior: staged, the commit is yours.
    let project = Project::in_git_with_config(
        &approved_plan(),
        "feat/SHOP-214-cancel",
        "done:\n  commit_message: Remove plan {ticket}\n",
    );
    let before = project.git(&["rev-parse", "HEAD"]);
    project
        .done(&["SHOP-214"])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR} (staged")));
    assert_eq!(project.git(&["rev-parse", "HEAD"]), before);
}

#[test]
fn commit_and_no_commit_together_are_refused() {
    let project = Project::new(&approved_plan());
    project
        .done(&["SHOP-214", "--commit", "x", "--no-commit"])
        .failure()
        .stderr(contains("cannot be used with"));
    assert!(project.exists(SPEC));
}

#[test]
fn done_commit_outside_a_repository_refuses_and_says_how_to_only_delete() {
    let project = Project::new(&approved_plan());
    fs::write(project.root().join("invar.yaml"), "done:\n  commit: true\n").unwrap();

    project
        .done(&["SHOP-214"])
        .failure()
        .stderr(contains("needs a git repository"))
        .stderr(contains("--no-commit"));
    assert!(project.exists(SPEC));

    project.done(&["SHOP-214", "--no-commit"]).success();
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn the_help_says_what_done_does_and_does_not_do() {
    Command::cargo_bin("invar")
        .unwrap()
        .args(["done", "--help"])
        .assert()
        .success()
        .stdout(contains("stage the deletion"))
        .stdout(contains("--commit <MESSAGE>"))
        .stdout(contains("--no-commit"))
        .stdout(contains("done.commit"))
        .stdout(contains("/invar:log-approve"))
        .stdout(contains("Writes no"));
}

// --- --skill (what /invar:done runs) ------------------------------------------------

#[test]
fn skill_reports_a_refusal_on_stdout_exits_0_and_deletes_nothing() {
    let project = Project::in_git(&draft_plan(), "feat/SHOP-214-cancel");
    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: "))
        .stdout(contains("removed:").not())
        .stderr("");
    assert!(project.exists(PLAN_DIR));
    // Without --skill the same refusal is an error.
    project.done(&["SHOP-214"]).failure();
}

#[test]
fn skill_closes_an_approved_plan() {
    let project = Project::in_git(&approved_plan(), "feat/SHOP-214-cancel");
    project
        .done(&["--skill"])
        .success()
        .stdout(contains(format!("removed: {PLAN_DIR} (committed: ")));
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn a_plan_approved_before_criteria_had_ids_closes() {
    // plan-header.md D-16: its cycle ends the way it began.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../contracts/fixtures/plan/approved-1.5.0-no-ids.md");
    let project = Project::new(&fs::read_to_string(path).unwrap());
    project.done(&["SHOP-214"]).success();
    assert!(!project.exists(PLAN_DIR));
}

// --- the default of the slash command, and -c (#280) ---------------------------------

const BRANCH: &str = "feat/SHOP-214-cancel";

impl Project {
    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    fn subject(&self) -> String {
        self.git(&["log", "-1", "--format=%s"])
    }

    /// What the last commit changed.
    fn committed(&self) -> String {
        self.git(&["show", "--format=", "--name-status", "--no-renames", "HEAD"])
    }

    fn staged(&self) -> String {
        self.git(&["diff", "--cached", "--name-status", "--no-renames"])
    }

    /// The deletion is the last commit, alone, under `message`.
    fn assert_committed_alone(&self, message: &str) {
        assert!(!self.exists(PLAN_DIR));
        assert_eq!(self.subject(), format!("{message}\n"));
        assert_eq!(self.committed(), format!("D\t{SPEC}\n"));
    }

    /// The deletion is staged, and `before` is still the last commit.
    fn assert_only_staged(&self, before: &str) {
        assert!(!self.exists(PLAN_DIR));
        assert_eq!(self.head(), before);
        assert_eq!(self.staged(), format!("D\t{SPEC}\n"));
    }

    #[cfg(unix)]
    fn pre_commit(&self, script: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        let hook = self.root().join(".git/hooks/pre-commit");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Run a git command expected to stop halfway, on a conflict.
    fn git_stops(&self, args: &[&str]) {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(self.root())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root().join(".gitconfig-test"))
            .env("HOME", self.root())
            .env("GIT_EDITOR", "true")
            .output()
            .unwrap();
        assert!(!output.status.success(), "git {args:?} did not stop");
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.root().join(name), text).unwrap();
    }

    /// `app.php` changed one way on the branch and another way on `other`, which has two
    /// commits; both hold the Plan.
    fn with_a_conflict() -> Self {
        let project = Self::in_git(&approved_plan(), BRANCH);
        project.write("app.php", "base\n");
        project.git(&["add", "app.php"]);
        project.git(&["commit", "-q", "-m", "app"]);
        project.git(&["checkout", "-q", "-b", "other"]);
        for text in ["theirs\n", "theirs again\n"] {
            project.write("app.php", text);
            project.git(&["commit", "-q", "-a", "-m", "theirs"]);
        }
        project.git(&["checkout", "-q", BRANCH]);
        project.write("app.php", "ours\n");
        project.git(&["commit", "-q", "-a", "-m", "ours"]);
        project
    }
}

#[test]
fn the_slash_command_commits_the_deletion_alone_with_no_configuration() {
    // The issue's "How to check it is done", with more than one other file.
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.write("app.php", "<?php\n");
    project.git(&["add", "app.php"]);
    project.git(&["commit", "-q", "-m", "app"]);
    project.write("app.php", "<?php // changed\n");
    project.write("staged.php", "<?php\n");
    project.git(&["add", "staged.php"]);
    project.write("untracked.php", "<?php\n");
    let before = project.git(&["status", "--short"]);
    let parent = project.head();

    let done = project.done(&["--skill", "SHOP-214"]).success().stderr("");
    let said = String::from_utf8(done.get_output().stdout.clone()).unwrap();
    let show = project.git(&["show", "--name-status", "--format=%h %s", "HEAD"]);
    let status = project.git(&["status", "--short"]);
    println!("{said}\n$ git show --name-status HEAD\n{show}\n$ git status --short\n{status}");

    let short = project.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(
        said,
        format!(
            "removed: {PLAN_DIR} (committed: Remove plan SHOP-214) — commit {}, not pushed: \
             push it with the branch\n",
            short.trim()
        )
    );
    project.assert_committed_alone("Remove plan SHOP-214");
    assert_eq!(project.git(&["rev-parse", "HEAD~1"]), parent);
    // The staged, the modified and the untracked file are as they were.
    assert_eq!(status, before);
    assert_eq!(project.read("app.php"), "<?php // changed\n");
}

#[test]
fn the_slash_command_without_a_ticket_commits_for_the_plan_the_branch_names() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.done(&["--skill"]).success();
    project.assert_committed_alone("Remove plan SHOP-214");
}

#[test]
fn the_slash_command_only_stages_with_no_commit_or_done_commit_false() {
    for (config, args) in [
        ("", vec!["--skill", "--no-commit"]),
        ("done:\n  commit: false\n", vec!["--skill"]),
    ] {
        let project = Project::in_git_with_config(&approved_plan(), BRANCH, config);
        let before = project.head();
        project
            .done(&args)
            .success()
            .stdout(contains(format!("removed: {PLAN_DIR} (staged")));
        project.assert_only_staged(&before);
    }
}

#[test]
fn the_slash_command_takes_the_configured_message_and_a_message_of_ones_own() {
    let config = "done:\n  commit_message: \"chore: close {ticket}\"\n";
    let project = Project::in_git_with_config(&approved_plan(), BRANCH, config);
    project.done(&["--skill"]).success();
    project.assert_committed_alone("chore: close SHOP-214");

    let project = Project::in_git_with_config(&approved_plan(), BRANCH, config);
    project
        .done(&["--skill", "SHOP-214", "--commit", "chore: my own"])
        .success();
    project.assert_committed_alone("chore: my own");
}

#[test]
fn c_commits_under_the_configured_message_and_never_takes_the_ticket() {
    for config in ["", "done:\n  commit: false\n"] {
        for args in [["-c", "SHOP-214"], ["SHOP-214", "-c"]] {
            // The branch names no Plan, so the ticket can only come from the arguments.
            let project = Project::in_git_with_config(&approved_plan(), "work", config);
            project.done(&args).success().stderr("");
            project.assert_committed_alone("Remove plan SHOP-214");
        }
    }
}

#[test]
fn done_commit_false_only_stages_in_a_terminal() {
    let project = Project::in_git_with_config(&approved_plan(), BRANCH, "done:\n  commit: false\n");
    let before = project.head();
    project.done(&["SHOP-214"]).success();
    project.assert_only_staged(&before);
}

#[test]
fn any_two_of_the_flags_are_refused_and_the_session_sees_it() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    let pairs: [&[&str]; 3] = [
        &["-c", "--no-commit"],
        &["-c", "--commit", "x"],
        &["--commit", "x", "--no-commit"],
    ];
    for pair in pairs {
        project
            .done(pair)
            .failure()
            .stderr(contains("cannot be used with"));
        // Claude Code drops the output of a block that exits non-zero.
        let mut skill = vec!["--skill"];
        skill.extend_from_slice(pair);
        project
            .done(&skill)
            .success()
            .stdout(predicates::str::starts_with("error: "))
            .stdout(contains("cannot be used with"))
            .stderr("");
        assert!(project.exists(SPEC));
        assert_eq!(project.staged(), "");
    }
}

#[test]
fn outside_a_repository_the_slash_commands_default_deletes_and_warns() {
    let project = Project::new(&approved_plan());
    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("warning: nothing was committed"))
        .stdout(contains(format!("\nremoved: {PLAN_DIR}\n")));
    assert!(!project.exists(PLAN_DIR));
}

#[test]
fn outside_a_repository_a_commit_asked_for_is_refused() {
    let project = Project::new(&approved_plan());
    project
        .done(&["SHOP-214", "-c"])
        .failure()
        .stderr(contains("`-c` needs a git repository"));
    for args in [&["--skill", "-c"][..], &["--skill", "--commit", "x"]] {
        let mut all = vec!["SHOP-214"];
        all.extend_from_slice(args);
        project
            .done(&all)
            .success()
            .stdout(contains("error: "))
            .stdout(contains("needs a git repository"));
    }
    project.write("invar.yaml", "done:\n  commit: true\n");
    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: "))
        .stdout(contains("needs a git repository"));
    assert!(project.exists(SPEC));
}

#[test]
fn a_plan_no_commit_holds_is_deleted_with_nothing_to_commit() {
    // Never tracked; then only staged, which `git commit --only` would refuse.
    for staged in [false, true] {
        let project = Project::in_git(&approved_plan(), BRANCH);
        project.git(&["rm", "-r", "-q", "--cached", PLAN_DIR]);
        project.git(&["commit", "-q", "-m", "untrack"]);
        if staged {
            project.git(&["add", PLAN_DIR]);
        }
        let before = project.head();
        project
            .done(&["--skill", "SHOP-214"])
            .success()
            .stdout(contains(format!("removed: {PLAN_DIR} (")))
            .stdout(contains("nothing to commit"));
        assert!(!project.exists(PLAN_DIR));
        assert_eq!(project.head(), before);
        assert_eq!(project.staged(), "");
    }
}

#[test]
fn a_repository_with_no_commit_yet_has_nothing_to_commit() {
    let project = Project::new(&approved_plan());
    project.git(&["init", "-q", "-b", "main"]);
    project.git(&["add", "-A"]);
    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("nothing to commit"));
    assert!(!project.exists(PLAN_DIR));
}

// --- what the commit holds, and the hooks ---------------------------------------------

#[cfg(unix)]
#[test]
fn files_a_hook_adds_are_named_and_the_way_out_works() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.write("app.php", "<?php\n");
    project.git(&["add", "app.php"]);
    project.pre_commit(
        "echo generated > gen.txt\necho '# x' >> invar.yaml\ngit add gen.txt invar.yaml",
    );

    let done = project.done(&["--skill", "SHOP-214"]).success();
    let said = String::from_utf8(done.get_output().stdout.clone()).unwrap();
    println!("{said}");
    let (warning, removed) = said.trim_end().rsplit_once('\n').unwrap();
    assert!(
        warning.starts_with("warning: the commit holds more"),
        "{said}"
    );
    assert!(warning.contains("added: gen.txt, invar.yaml."), "{said}");
    assert!(
        removed.starts_with(&format!("removed: {PLAN_DIR} (committed: ")),
        "{said}"
    );
    // Not rewritten.
    assert_eq!(
        project.committed(),
        format!("D\t{SPEC}\nA\tgen.txt\nM\tinvar.yaml\n")
    );

    // The commands of the warning, with the hook stopped as it says.
    assert!(warning.contains("`git reset --soft HEAD~1`"), "{said}");
    let again = "git commit --only -m \"Remove plan SHOP-214\" -- ";
    assert!(warning.contains(&format!("`{again}{PLAN_DIR}`")), "{said}");
    project.git(&["reset", "--soft", "HEAD~1"]);
    fs::remove_file(project.root().join(".git/hooks/pre-commit")).unwrap();
    project.git(&[
        "commit",
        "-q",
        "--only",
        "-m",
        "Remove plan SHOP-214",
        "--",
        PLAN_DIR,
    ]);
    project.assert_committed_alone("Remove plan SHOP-214");
    assert_eq!(project.staged(), "A\tapp.php\n");
    assert_eq!(project.read("gen.txt"), "generated\n");
}

#[cfg(unix)]
#[test]
fn in_a_terminal_the_warning_about_a_hook_is_on_stderr() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.pre_commit("echo generated > gen.txt\ngit add gen.txt");
    project
        .done(&["SHOP-214", "-c"])
        .success()
        .stdout(predicates::str::starts_with("removed: "))
        .stderr(contains("warning: the commit holds more"))
        .stderr(contains("gen.txt"));
}

#[cfg(unix)]
#[test]
fn a_hook_that_refuses_leaves_the_deletion_staged_and_the_command_finishes_it() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.pre_commit("echo 'no commits today' >&2\nexit 1");
    let before = project.head();

    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: "))
        .stdout(contains("no commits today"))
        .stdout(contains(format!(
            "`git commit --only -m \"Remove plan SHOP-214\" -- {PLAN_DIR}`"
        )))
        .stdout(contains("removed:").not());
    project.assert_only_staged(&before);

    fs::remove_file(project.root().join(".git/hooks/pre-commit")).unwrap();
    project.git(&[
        "commit",
        "-q",
        "--only",
        "-m",
        "Remove plan SHOP-214",
        "--",
        PLAN_DIR,
    ]);
    project.assert_committed_alone("Remove plan SHOP-214");
}

#[test]
fn in_a_project_below_the_top_of_the_repository_the_plan_is_not_taken_for_another_file() {
    let project = Project::new(&approved_plan());
    let top = project.root();
    fs::create_dir(top.join("app")).unwrap();
    fs::rename(top.join(".invar"), top.join("app/.invar")).unwrap();
    fs::rename(top.join("invar.yaml"), top.join("app/invar.yaml")).unwrap();
    project.git(&["init", "-q", "-b", BRANCH]);
    project.git(&["add", "-A"]);
    project.git(&["commit", "-q", "-m", "initial"]);

    project
        .done_in(&top.join("app"), &["--skill"])
        .success()
        .stdout(predicates::str::starts_with("removed: "))
        .stderr("");
    assert_eq!(project.committed(), format!("D\tapp/{SPEC}\n"));
}

// --- during a merge, rebase, cherry-pick or revert -----------------------------------------

impl Project {
    /// Every run that would commit is refused with the Plan in place, and one that only
    /// stages is not.
    fn assert_refused_during(&self, operation: &str) {
        let staged = self.staged();
        let head = self.head();
        for args in [
            &["--skill", "SHOP-214"][..],
            &["--skill", "SHOP-214", "-c"],
            &["--skill", "SHOP-214", "--commit", "x"],
        ] {
            self.done(args)
                .success()
                .stdout(contains(format!("error: a {operation} is in progress")))
                .stdout(contains("Finish it first"))
                .stdout(contains("`--no-commit`"))
                .stdout(contains("removed:").not());
        }
        self.done(&["SHOP-214", "-c"])
            .failure()
            .stderr(contains(format!("a {operation} is in progress")));
        assert!(self.exists(SPEC));
        assert_eq!(self.staged(), staged);
        assert_eq!(self.head(), head);

        self.done(&["--skill", "SHOP-214", "--no-commit"])
            .success()
            .stdout(contains(format!("removed: {PLAN_DIR} (staged")));
        assert!(!self.exists(PLAN_DIR));
        assert_eq!(self.head(), head);
    }
}

#[test]
fn a_run_that_would_commit_is_refused_during_a_merge() {
    let project = Project::with_a_conflict();
    project.git_stops(&["merge", "other"]);
    project.assert_refused_during("merge");
}

#[test]
fn a_run_that_would_commit_is_refused_during_a_rebase() {
    for backend in ["--merge", "--apply"] {
        let project = Project::with_a_conflict();
        project.git_stops(&["rebase", backend, "other"]);
        project.assert_refused_during("rebase");
    }
}

#[test]
fn a_run_that_would_commit_is_refused_during_a_cherry_pick() {
    let project = Project::with_a_conflict();
    project.git_stops(&["cherry-pick", "other"]);
    project.assert_refused_during("cherry-pick");
}

#[test]
fn a_run_that_would_commit_is_refused_between_two_picks_of_a_series() {
    // The developer committed the first themselves: no CHERRY_PICK_HEAD is left.
    let project = Project::with_a_conflict();
    project.git_stops(&["cherry-pick", "other~2..other"]);
    project.write("app.php", "resolved\n");
    project.git(&["commit", "-q", "-a", "-m", "resolved"]);
    project.assert_refused_during("cherry-pick");
}

#[test]
fn a_run_that_would_commit_is_refused_during_a_revert() {
    let project = Project::with_a_conflict();
    project.git_stops(&["revert", "--no-edit", "other~1"]);
    project.assert_refused_during("revert");
}

#[test]
fn an_operation_in_a_linked_work_tree_is_seen_there_and_only_there() {
    let project = Project::with_a_conflict();
    let linked = project.root().join("linked");
    project.git(&["worktree", "add", "-q", "-b", "side", "linked"]);
    let stopped = std::process::Command::new("git")
        .args(["merge", "other"])
        .current_dir(&linked)
        .env("GIT_CONFIG_GLOBAL", project.root().join(".gitconfig-test"))
        .output()
        .unwrap();
    assert!(!stopped.status.success());

    project
        .done_in(&linked, &["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: a merge is in progress"));
    assert!(linked.join(SPEC).exists());

    // The main work tree has nothing in progress.
    project.done(&["--skill", "SHOP-214"]).success();
    project.assert_committed_alone("Remove plan SHOP-214");
}

#[test]
fn a_cherry_pick_is_seen_in_a_repository_with_reftable_refs() {
    let project = Project::with_a_conflict();
    let migrated = std::process::Command::new("git")
        .args(["refs", "migrate", "--ref-format=reftable"])
        .current_dir(project.root())
        .env("GIT_CONFIG_GLOBAL", project.root().join(".gitconfig-test"))
        .output()
        .unwrap();
    if !migrated.status.success() {
        eprintln!("skipped: this git cannot migrate to reftable");
        return;
    }
    project.git_stops(&["cherry-pick", "other"]);
    assert!(!project.exists(".git/CHERRY_PICK_HEAD"));
    project.assert_refused_during("cherry-pick");
}

// --- on a detached HEAD ------------------------------------------------------------------

#[test]
fn on_a_detached_head_the_slash_commands_default_is_refused() {
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.git(&["checkout", "-q", "--detach"]);
    let before = project.head();

    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("error: HEAD is not on a branch"))
        .stdout(contains("Check out the branch first"))
        .stdout(contains("`-c`"))
        .stdout(contains("`--no-commit`"))
        .stdout(contains("removed:").not());
    assert!(project.exists(SPEC));
    assert_eq!(project.head(), before);
    assert_eq!(project.staged(), "");

    // The two ways the message offers: only staging, and the branch.
    project
        .done(&["--skill", "SHOP-214", "--no-commit"])
        .success();
    project.assert_only_staged(&before);
    project.git(&["reset", "-q", "--hard"]);
    project.git(&["checkout", "-q", BRANCH]);
    project.done(&["--skill", "SHOP-214"]).success();
    project.assert_committed_alone("Remove plan SHOP-214");
}

#[test]
fn on_a_detached_head_a_commit_asked_for_is_made_and_said_to_be_on_no_branch() {
    let setting = "done:\n  commit: true\n";
    let message = "Remove plan SHOP-214";
    let cases: [(&str, &[&str]); 5] = [
        ("", &["SHOP-214", "-c"]),
        ("", &["--skill", "SHOP-214", "-c"]),
        ("", &["SHOP-214", "--commit", message]),
        (setting, &["SHOP-214"]),
        (setting, &["--skill", "SHOP-214"]),
    ];
    for (config, args) in cases {
        let project = Project::in_git_with_config(&approved_plan(), BRANCH, config);
        project.git(&["checkout", "-q", "--detach"]);
        project
            .done(args)
            .success()
            .stdout(contains("not pushed, and on no branch: HEAD is detached"))
            .stdout(contains("push it with the branch").not())
            .stderr("");
        project.assert_committed_alone(message);
    }
}

#[test]
fn on_a_detached_head_a_plan_no_commit_holds_is_deleted() {
    // No commit would be made, so there is none to lose.
    let project = Project::in_git(&approved_plan(), BRANCH);
    project.git(&["rm", "-r", "-q", "--cached", PLAN_DIR]);
    project.git(&["commit", "-q", "-m", "untrack"]);
    project.git(&["checkout", "-q", "--detach"]);
    project
        .done(&["--skill", "SHOP-214"])
        .success()
        .stdout(contains("nothing to commit"));
    assert!(!project.exists(PLAN_DIR));
}
