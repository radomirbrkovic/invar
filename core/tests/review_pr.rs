//! End-to-end tests for `invar review-pr` and `invar review-input --base` (#234): a
//! repository with a base branch and a pull request's head fetched under
//! `refs/invar/review/<N>/`, as the skill fetches it, and the developer on `main`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::TempDir;

const SPEC: &str = ".invar/plans/SHOP-214-cancel-unpaid-order/spec.md";
const ACTION: &str = "app/Actions/Orders/CancelOrder.php";
const LOG: &str = ".invar/decisions/2026-12-01-SHOP-100.md";
const PR: &str = "7";

fn contract_example(number: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/plan-header.md");
    let text = fs::read_to_string(path).unwrap();
    let after = text.split_once(&format!("### {number} ")).unwrap().1;
    let body = after.split_once("```markdown\n").unwrap().1;
    body.split_once("\n```\n").unwrap().0.to_owned() + "\n"
}

/// Example 9.1's body under example 9.2's header: approved, and current.
fn approved_plan() -> String {
    contract_example("9.2") + contract_example("9.1").split_once("\n---\n").unwrap().1
}

const CONTEXT: &str = "<!-- invar-context: v1 -->\n# AI context\n\n- Controllers stay thin.\n";

/// A repository whose `main` holds the base, a branch holding the pull request's head
/// (the Plan, the code and a decision entry, committed), both fetched to
/// `refs/invar/review/7/`, and `main` checked out.
struct Repo {
    dir: TempDir,
    base: String,
    head: String,
}

impl Repo {
    fn new() -> Self {
        Self::with(|_| {})
    }

    /// [`Repo::new`], with `change` made on the pull request's branch before its commit.
    fn with(change: impl Fn(&Repo)) -> Self {
        let mut repo = Self {
            dir: tempfile::tempdir().unwrap(),
            base: String::new(),
            head: String::new(),
        };
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo.write("invar.yaml", "");
        repo.write("AI_CONTEXT.md", CONTEXT);
        repo.write(ACTION, "<?php\n\nclass CancelOrder\n{\n}\n");
        repo.commit("initial");
        repo.base = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["checkout", "--quiet", "-b", "SHOP-214-cancel-unpaid-order"]);
        repo.write(SPEC, &approved_plan());
        repo.write(LOG, "# A decision the reviewer never reads\n");
        repo.write(
            ACTION,
            "<?php\n\nclass CancelOrder\n{\n    public function handle(Order $order): void\n    {\n        $order->cancel();\n    }\n}\n",
        );
        change(&repo);
        repo.commit("SHOP-214: cancel an unpaid order");
        repo.head = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["checkout", "--quiet", "main"]);
        repo.git(&["update-ref", "refs/invar/review/7/head", &repo.head]);
        repo.git(&["update-ref", "refs/invar/review/7/base", &repo.base]);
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
    fn git(&self, args: &[&str]) -> String {
        let output = Process::new("git")
            .args(args)
            .current_dir(self.root())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    fn invar_in(&self, dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .assert()
    }

    fn invar(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        self.invar_in(&self.root(), args)
    }

    fn worktree_with(&self, extra: &[&str]) -> assert_cmd::assert::Assert {
        let mut args = vec![
            "review-pr",
            "worktree",
            "--pr",
            PR,
            "--head",
            &self.head,
            "--base",
            &self.base,
        ];
        args.extend(extra);
        self.invar(&args)
    }

    /// `review-pr worktree`, which must pass; the worktree's path.
    fn worktree(&self) -> PathBuf {
        let out = stdout_of(&self.worktree_with(&[]).success());
        PathBuf::from(value(&out, "Worktree"))
    }

    fn reviews_dir(&self) -> PathBuf {
        self.root().join(".git/invar/review")
    }
}

fn stdout_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn value(out: &str, key: &str) -> String {
    out.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_else(|| panic!("no {key}: in {out}"))
        .to_owned()
}

// --- remote ---------------------------------------------------------------------------

#[test]
fn remote_names_the_remote_of_the_repository_in_any_url_form() {
    let repo = Repo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:Example/Shop.git"]);
    repo.git(&["remote", "add", "fork", "https://github.com/someone/shop"]);
    repo.invar(&["review-pr", "remote", "example/shop"])
        .success()
        .stdout("origin\n");
    repo.invar(&["review-pr", "remote", "someone/shop"])
        .success()
        .stdout("fork\n");
    repo.invar(&["review-pr", "remote", "other/shop"])
        .failure()
        .stderr(contains("no remote of this repository is other/shop"))
        .stderr(contains("origin (git@github.com:Example/Shop.git)"));
    repo.git(&[
        "remote",
        "add",
        "upstream",
        "ssh://git@github.com:22/example/shop.git",
    ]);
    repo.invar(&["review-pr", "remote", "example/shop"])
        .failure()
        .stderr(contains(
            "several remotes are example/shop: origin, upstream",
        ));
}

// --- worktree -------------------------------------------------------------------------

#[test]
fn worktree_holds_the_head_without_the_decision_log_and_leaves_the_branch_alone() {
    let repo = Repo::new();
    let out = stdout_of(&repo.worktree_with(&[]).success());
    let path = PathBuf::from(value(&out, "Worktree"));
    assert_eq!(value(&out, "Ticket"), "SHOP-214");
    assert_eq!(value(&out, "Head"), repo.head);
    assert_eq!(value(&out, "Base"), repo.base);
    assert!(path.starts_with(repo.reviews_dir()), "{}", path.display());
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(&format!("7-{}-", &repo.head[..12]))
    );
    assert!(path.join(SPEC).is_file());
    assert!(
        fs::read_to_string(path.join(ACTION))
            .unwrap()
            .contains("cancel()")
    );
    assert!(!path.join(".invar/decisions").exists());
    // The developer's branch and working tree are as they were.
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    assert!(!repo.root().join(SPEC).exists());
    // And its configuration is untouched: no sparse checkout turned on.
    assert!(
        !fs::read_to_string(repo.root().join(".git/config"))
            .unwrap()
            .contains("worktreeConfig")
    );
}

#[test]
fn worktree_runs_no_hook_and_no_lfs_filter() {
    let repo = Repo::with(|repo| {
        repo.write(
            ".gitattributes",
            "*.bin filter=lfs diff=lfs merge=lfs -text\n",
        );
        repo.write(
            "assets/logo.bin",
            "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 3\n",
        );
    });
    let marks = repo.root().join("marks");
    fs::create_dir_all(&marks).unwrap();
    let smudge = format!("sh -c 'touch {}/smudge; cat'", marks.display());
    let process = format!("sh -c 'touch {}/process; exit 1'", marks.display());
    repo.git(&["config", "filter.lfs.smudge", &smudge]);
    repo.git(&["config", "filter.lfs.process", &process]);
    repo.git(&["config", "filter.lfs.required", "true"]);
    let hook = repo.root().join(".git/hooks/post-checkout");
    fs::write(
        &hook,
        format!("#!/bin/sh\ntouch {}/hook\n", marks.display()),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let path = repo.worktree();
    let pointer = fs::read_to_string(path.join("assets/logo.bin")).unwrap();
    assert!(pointer.starts_with("version https://git-lfs"), "{pointer}");
    for mark in ["smudge", "process", "hook"] {
        assert!(!marks.join(mark).exists(), "{mark} ran");
    }

    // The filter and the hook are real: a plain checkout of the head runs them.
    let control = repo.root().join("control");
    let _ = Process::new("git")
        .args(["worktree", "add", "--detach", "--quiet"])
        .arg(&control)
        .arg(&repo.head)
        .current_dir(repo.root())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        marks.join("process").exists(),
        "the control checkout ran no filter"
    );
}

#[test]
fn worktree_refuses_a_head_that_moved_and_a_base_that_moved_saying_which() {
    let repo = Repo::new();
    let other = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["update-ref", "refs/invar/review/7/head", &other]);
    repo.worktree_with(&[]).failure().stderr(contains(format!(
        "the head moved: GitHub named head {}, and refs/invar/review/7/head is {other}",
        repo.head
    )));

    let repo = Repo::new();
    repo.git(&["update-ref", "refs/invar/review/7/base", &repo.head]);
    repo.worktree_with(&[])
        .failure()
        .stderr(contains("the base moved: GitHub named base"));
    assert!(!repo.reviews_dir().exists() || fs::read_dir(repo.reviews_dir()).unwrap().count() == 0);
}

#[test]
fn worktree_refuses_a_pull_request_not_fetched() {
    let repo = Repo::new();
    repo.git(&["update-ref", "-d", "refs/invar/review/7/head"]);
    repo.worktree_with(&[]).failure().stderr(contains(
        "refs/invar/review/7/head is not here: fetch the pull request first",
    ));
}

#[test]
fn worktree_takes_the_ticket_given() {
    let repo = Repo::new();
    let out = stdout_of(&repo.worktree_with(&["--ticket", "SHOP-214"]).success());
    assert_eq!(value(&out, "Ticket"), "SHOP-214");
}

#[test]
fn worktree_never_takes_the_ticket_from_the_developers_tree() {
    // The developer's tree has a Plan of another ticket; the head's is reviewed.
    let repo = Repo::new();
    repo.write(".invar/plans/SHOP-300-other/spec.md", &approved_plan());
    let out = stdout_of(&repo.worktree_with(&[]).success());
    assert_eq!(value(&out, "Ticket"), "SHOP-214");
}

#[test]
fn worktree_refuses_a_ticket_the_head_has_no_plan_of_and_removes_itself() {
    let repo = Repo::new();
    repo.worktree_with(&["--ticket", "SHOP-999"])
        .failure()
        .stderr(contains(format!("no Plan of SHOP-999 at {}", repo.head)))
        .stderr(contains("a review of the pull request belongs before it"))
        .stderr(contains("the review worktree was removed"));
    assert_eq!(fs::read_dir(repo.reviews_dir()).unwrap().count(), 0);
    assert!(!repo.git(&["worktree", "list"]).contains("invar/review"));
}

#[test]
fn worktree_after_the_cycle_was_closed_says_the_review_belongs_before() {
    let repo = Repo::with(|repo| {
        fs::remove_dir_all(repo.root().join(".invar/plans")).unwrap();
    });
    repo.worktree_with(&[])
        .failure()
        .stderr(contains(format!(
            "there is no Plan in .invar/plans/ at {}",
            repo.head
        )))
        .stderr(contains("removes the Plan in the same pull request"));
    assert_eq!(fs::read_dir(repo.reviews_dir()).unwrap().count(), 0);
}

#[test]
fn worktree_with_several_plans_lists_them_and_chooses_none() {
    let repo = Repo::with(|repo| {
        repo.write(".invar/plans/SHOP-300-other/spec.md", &approved_plan());
    });
    repo.worktree_with(&[])
        .failure()
        .stderr(contains("2 Plans are in .invar/plans/"))
        .stderr(contains("SHOP-214-cancel-unpaid-order"))
        .stderr(contains("SHOP-300-other"))
        .stderr(contains("/invar:review <ticket> --pr <link>"));
    assert_eq!(fs::read_dir(repo.reviews_dir()).unwrap().count(), 0);
}

#[test]
fn worktree_removes_what_an_earlier_review_of_the_pull_request_left() {
    let repo = Repo::new();
    let first = repo.worktree();
    let stray = repo.reviews_dir().join("7-left-behind");
    fs::create_dir_all(&stray).unwrap();
    let other = repo.reviews_dir().join("8-another-review");
    fs::create_dir_all(&other).unwrap();
    let second = repo.worktree();
    assert!(!first.exists() && !stray.exists());
    assert!(second.exists());
    // Another pull request's review may be running in another session.
    assert!(other.exists());
}

// --- remove ---------------------------------------------------------------------------

#[test]
fn remove_removes_the_worktree_and_its_refs() {
    let repo = Repo::new();
    let path = repo.worktree();
    let shown = path.display().to_string();
    repo.invar(&["review-pr", "remove", &shown])
        .success()
        .stdout(contains("removed: "));
    assert!(!path.exists());
    assert!(!repo.git(&["worktree", "list"]).contains("invar/review"));
    assert_eq!(repo.git(&["for-each-ref", "refs/invar/review/"]), "");
}

#[test]
fn remove_refuses_a_path_that_is_not_a_review_worktree() {
    let repo = Repo::new();
    repo.invar(&["review-pr", "remove", "app"])
        .failure()
        .stderr(contains("is not a review worktree"));
    assert!(repo.root().join(ACTION).exists());
}

#[test]
fn remove_all_removes_every_review_worktree_and_ref() {
    let repo = Repo::new();
    let path = repo.worktree();
    repo.git(&["update-ref", "refs/invar/review/9/head", &repo.head]);
    repo.invar(&["review-pr", "remove", "--all"]).success();
    assert!(!path.exists());
    assert_eq!(repo.git(&["for-each-ref", "refs/invar/review/"]), "");
}

// --- review-input --base ----------------------------------------------------------------

#[test]
fn review_input_in_the_worktree_diffs_against_the_base_and_names_the_commit() {
    let repo = Repo::new();
    let path = repo.worktree();
    let out = stdout_of(
        &repo
            .invar_in(&path, &["review-input", "SHOP-214", "--base", &repo.base])
            .success(),
    );
    assert!(
        out.contains(&format!("Commit reviewed: {}", repo.head)),
        "{out}"
    );
    assert!(out.contains("Plan checksum: sha256:"), "{out}");
    assert!(
        out.contains(&format!("=== diff against {} ", repo.base)),
        "{out}"
    );
    assert!(out.contains("$order->cancel();"), "{out}");
    assert!(out.contains("Controllers stay thin."), "{out}");
    assert!(!out.contains("Note: "), "{out}");
    assert!(!out.contains("A decision the reviewer never reads"));
}

#[test]
fn review_input_reads_the_rules_from_the_base_when_the_pull_request_changes_them() {
    let repo = Repo::with(|repo| {
        repo.write(
            "AI_CONTEXT.md",
            "<!-- invar-context: v1 -->\n# AI context\n\n- Anything goes.\n",
        );
    });
    let path = repo.worktree();
    let out = stdout_of(
        &repo
            .invar_in(&path, &["review-input", "SHOP-214", "--base", &repo.base])
            .success(),
    );
    assert!(
        out.contains(&format!(
            "Note: the branch changes AI_CONTEXT.md; this review input holds it as it is at the \
             base, {}, which is what the branch is judged by",
            &repo.base[..12]
        )),
        "{out}"
    );
    // The base's rules are the binding context; the head's appear only in the diff.
    let diff = out.find("=== diff against").unwrap();
    assert!(out[..diff].contains("Controllers stay thin."), "{out}");
    assert!(!out[..diff].contains("Anything goes."), "{out}");
    assert!(out[diff..].contains("+- Anything goes."), "{out}");
}

#[test]
fn review_input_refuses_a_base_that_is_not_a_commit() {
    let repo = Repo::new();
    let path = repo.worktree();
    repo.invar_in(
        &path,
        &["review-input", "SHOP-214", "--base", "no-such-branch"],
    )
    .failure()
    .stderr(contains(
        "the base branch `no-such-branch` is not a branch or commit",
    ));
}

// --- payload --------------------------------------------------------------------------

fn report(head: &str) -> String {
    format!(
        "REVIEW SHOP-214 at {head} (Plan sha256:b017737bb6bfa67784b6eb2979946c4703c7e28f37ee363501ca0b886978aea5)\n\
         \n\
         ## Acceptance criteria\n\
         AC1: met — an unpaid order is cancelled\n   \
         Evidence: {ACTION}:7 — `$order->cancel()`\n\
         AC2: not met — the \"reserved\" stock is released\n   \
         Evidence: {ACTION}:6 — no `release()` call; nothing \\ here\n\
         AC3: unclear — the history lists it\n   \
         Why: no test reads the history\n\
         \n\
         ## Changes outside Scope\n\
         - {ACTION}:40 — a line the diff does not show\n\
         \n\
         ## Conventions in AI_CONTEXT.md the change appears to break\n\
         None found.\n"
    )
}

/// `review-pr payload` on `report`, written to a file outside the repository, as the
/// skill writes it.
fn payload_of(repo: &Repo, report: &str) -> assert_cmd::assert::Assert {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("report.md");
    fs::write(&file, report).unwrap();
    Command::cargo_bin("invar")
        .unwrap()
        .current_dir(repo.root())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("review-pr")
        .arg("payload")
        .arg("--report")
        .arg(&file)
        .args(["--commit", &repo.head, "--base", &repo.base])
        .assert()
}

#[test]
fn payload_is_one_comment_review_with_a_finding_inline_and_the_rest_in_the_body() {
    let repo = Repo::new();
    let out = stdout_of(&payload_of(&repo, &report(&repo.head)).success());
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["event"], "COMMENT");
    assert_eq!(json["commit_id"], repo.head.as_str());
    let body = json["body"].as_str().unwrap();
    assert!(body.starts_with(
        "**invar reviewer, advisory and automated: not a person's review or approval.** Plan \
         SHOP-214 sha256:b017737b"
    ));
    assert!(body.contains(&format!("commit {}, base {}", repo.head, repo.base)));
    assert!(body.contains("\nMet: AC1\n"), "{body}");
    assert!(
        body.contains("### Acceptance criteria\n\nAC3: unclear"),
        "{body}"
    );
    assert!(body.contains(&format!("- {ACTION}:40 — a line the diff does not show")));
    assert!(!body.contains("None found"));

    let comments = json["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 1, "{comments:?}");
    assert_eq!(comments[0]["path"], ACTION);
    assert_eq!(comments[0]["line"], 6);
    assert_eq!(comments[0]["side"], "RIGHT");
    assert_eq!(
        comments[0]["body"],
        format!(
            "**invar reviewer** — Acceptance criteria\n\nAC2: not met — the \"reserved\" stock is \
             released\n   Evidence: {ACTION}:6 — no `release()` call; nothing \\ here"
        )
    );
    assert!(!out.contains("APPROVE") && !out.contains("REQUEST_CHANGES"));
}

#[test]
fn payload_refuses_a_report_of_another_commit() {
    let repo = Repo::new();
    payload_of(&repo, &report(&repo.base))
        .failure()
        .stderr(contains(format!(
            "the report is of commit {}, not {}",
            repo.base, repo.head
        )));
}

#[test]
fn payload_refuses_what_is_not_a_report() {
    let repo = Repo::new();
    payload_of(&repo, "The Plan is a draft.\n")
        .failure()
        .stderr(contains(
            "the report's first line is `The Plan is a draft.`",
        ));
    payload_of(
        &repo,
        &format!(
            "REVIEW SHOP-214 at {} (Plan sha256:00)\nNothing is committed yet.\n",
            repo.head
        ),
    )
    .failure()
    .stderr(contains("the report has no `## ` section"));
}

#[test]
fn payload_reads_the_diff_while_the_refs_are_kept_after_the_worktree_is_removed() {
    let repo = Repo::new();
    let path = repo.worktree();
    let shown = path.display().to_string();
    repo.invar(&["review-pr", "remove", &shown, "--keep-refs"])
        .success()
        .stdout(contains("the pull request's refs are kept"));
    assert!(!path.exists());
    assert_eq!(
        repo.git(&["rev-parse", "refs/invar/review/7/head"]),
        repo.head
    );
    payload_of(&repo, &report(&repo.head)).success();

    // Posted or declined: the refs go.
    repo.invar(&["review-pr", "remove", "--pr", PR]).success();
    assert_eq!(repo.git(&["for-each-ref", "refs/invar/review/"]), "");
}

#[test]
fn remove_pr_removes_only_that_pull_requests_worktrees_and_refs() {
    let repo = Repo::new();
    let path = repo.worktree();
    let other = repo.reviews_dir().join("8-another-review");
    fs::create_dir_all(&other).unwrap();
    repo.git(&["update-ref", "refs/invar/review/8/head", &repo.head]);
    repo.invar(&["review-pr", "remove", "--pr", PR]).success();
    assert!(!path.exists());
    assert!(other.exists());
    assert_eq!(
        repo.git(&["for-each-ref", "--format=%(refname)", "refs/invar/review/"]),
        "refs/invar/review/8/head"
    );
}

#[test]
fn payload_says_so_when_the_pull_requests_commits_are_gone() {
    let repo = Repo::new();
    let gone = "1234567890abcdef1234567890abcdef12345678";
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("report.md");
    fs::write(&file, report(gone)).unwrap();
    repo.invar_in(
        &repo.root(),
        &[
            "review-pr",
            "payload",
            "--report",
            file.to_str().unwrap(),
            "--commit",
            gone,
            "--base",
            &repo.base,
        ],
    )
    .failure()
    .stderr(contains(format!(
        "the pull request's commits are no longer here ({gone} is missing); run /invar:review \
         again"
    )));
}

#[test]
fn payload_reads_the_report_from_a_file_and_never_from_stdin() {
    let repo = Repo::new();
    repo.invar(&[
        "review-pr",
        "payload",
        "--report",
        "-",
        "--commit",
        &repo.head,
        "--base",
        &repo.base,
    ])
    .failure()
    .stderr(contains("cannot read the report -"));
}
