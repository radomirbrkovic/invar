//! End-to-end tests for the gate on a Plan a review returned to draft (#186,
//! plan-header.md §5.3 step 4, decision-entry.md §7): what changed since the approval
//! the `revised` entry cancelled, read from git, and `## Changes from review` after
//! the criteria. `git` runs for real, with a configuration of its own.

use std::fs;
use std::path::PathBuf;
use std::process::Command as Process;

use assert_cmd::Command;
use tempfile::TempDir;

const SPEC: &str = ".invar/plans/PROJ-412-reserve-stock/spec.md";

const AC2: &str = "- AC2: Given 1 in stock, when I order 2, then the order is refused.";

fn plan_text(criteria: &str, extra: &str) -> String {
    format!(
        "---\nTicket: PROJ-412\nModule: orders\nStatus: draft\nApproved-by:\n\
         Approved-at:\nApproved-checksum:\n---\n\n\
         ## Ticket\nPROJ-412 — Reserve stock when an order is placed.\n\n\
         ## Intent\nStock is reserved at order time.\n\n\
         ## Scope\n`orders` only.\n\n\
         ## Open questions / answers\nNone were needed.\n\n\
         ## Rejected alternatives\nNone considered.\n\n\
         ## Acceptance criteria\n\n\
         - AC1: Given 3 in stock, when I order 2, then 1 remains available.\n\
         {criteria}\n\n{extra}\
         ## Implementation context\n- AI_CONTEXT: controllers stay thin\n"
    )
}

struct Project {
    dir: TempDir,
}

impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let project = Self { dir };
        fs::write(project.root().join("invar.yaml"), "").unwrap();
        fs::write(project.gitconfig(), "").unwrap();
        project.git(&["init", "-q", "-b", "main"]);
        project.git(&["config", "--global", "user.name", "rade"]);
        project.git(&["config", "--global", "user.email", "rade@example.com"]);
        project.write_spec(&plan_text(AC2, ""));
        project.commit_all("plan PROJ-412");
        project
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn gitconfig(&self) -> PathBuf {
        self.dir.path().join(".test-gitconfig")
    }

    fn write_spec(&self, text: &str) {
        let spec = self.root().join(SPEC);
        fs::create_dir_all(spec.parent().unwrap()).unwrap();
        fs::write(spec, text).unwrap();
    }

    fn read_spec(&self) -> String {
        fs::read_to_string(self.root().join(SPEC)).unwrap()
    }

    /// The Plan as it is now, with its header kept and `criteria` and `extra` in its
    /// body: what the planner writes when it revises a reset Plan.
    fn revise(&self, criteria: &str, extra: &str) {
        let header = self.read_spec().split_once("\n---\n").unwrap().0.to_owned();
        let body = plan_text(criteria, extra)
            .split_once("\n---\n")
            .unwrap()
            .1
            .to_owned();
        self.write_spec(&format!("{header}\n---\n{body}"));
    }

    fn git_env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("GIT_CONFIG_GLOBAL", self.gitconfig().display().to_string()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("HOME", self.root().display().to_string()),
        ]
    }

    fn git(&self, args: &[&str]) {
        let status = Process::new("git")
            .args(args)
            .current_dir(self.root())
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .envs(self.git_env())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn invar(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .current_dir(self.root())
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("XDG_CONFIG_HOME")
            .envs(self.git_env())
            .args(args)
            .assert()
    }

    fn approve(&self) -> String {
        let assert = self.invar(&["plan", "approve", "PROJ-412"]).success();
        String::from_utf8(assert.get_output().stdout.clone()).unwrap()
    }

    fn record(&self, kind: &str) -> String {
        self.invar(&[
            "decision",
            "record",
            "--ticket",
            "PROJ-412",
            "--type",
            kind,
            "-m",
            "The review.",
        ])
        .success();
        let mut entries: Vec<String> = fs::read_dir(self.root().join(".invar/decisions"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        entries.sort();
        format!(".invar/decisions/{}", entries.last().unwrap())
    }

    fn approved_checksum(&self) -> String {
        self.read_spec()
            .lines()
            .find_map(|line| line.strip_prefix("Approved-checksum: "))
            .unwrap()
            .to_owned()
    }
}

const RC: &str = "## Changes from review\n\
    - RC1 (https://github.com/example/shop/pull/88#discussion_r103): log the order id.\n\n";

#[test]
fn the_gate_shows_what_the_review_changed_then_the_criteria_then_the_changes() {
    let project = Project::new();
    project.approve();
    project.commit_all("approve PROJ-412");
    let entry = project.record("revised");
    project.revise(
        "- AC2: Given 1 in stock, when I order 2, then the order is refused with 422.",
        RC,
    );

    let out = project.approve();
    let changed = format!("Changed since the approval that {entry} cancelled (",);
    let at = out.find(&changed).unwrap_or_else(|| panic!("{out}"));
    let rest = &out[at..];
    assert!(
        rest.contains(
            "):\n  changed  AC2\n    was: Given 1 in stock, when I order 2, then the order is \
             refused.\n  added    RC1\n\nAcceptance criteria of PROJ-412"
        ),
        "{out}"
    );
    let criteria = out.find("Acceptance criteria of PROJ-412").unwrap();
    let changes = out
        .find(
            "Changes from review of PROJ-412 — fixes no criterion covers; the review judges \
             each:\n\n  - RC1 (https://github.com/example/shop/pull/88#discussion_r103): log the \
             order id.\n",
        )
        .unwrap_or_else(|| panic!("{out}"));
    assert!(at < criteria && criteria < changes, "{out}");
    assert!(project.read_spec().contains("Status: approved"));
}

#[test]
fn an_approval_that_was_never_committed_cannot_be_shown_and_refuses_nothing() {
    let project = Project::new();
    project.approve();
    let checksum = project.approved_checksum();
    let entry = project.record("revised");
    project.revise(AC2, RC);

    let out = project.approve();
    assert!(
        out.contains(&format!(
            "What changed since the approval that {entry} cancelled cannot be shown: no commit \
             reachable from HEAD has {SPEC} approved with {checksum}\n"
        )),
        "{out}"
    );
    assert!(project.read_spec().contains("Status: approved"));
}

#[test]
fn an_unchanged_plan_says_nothing_changed() {
    let project = Project::new();
    project.approve();
    project.commit_all("approve PROJ-412");
    let entry = project.record("revised");

    let out = project.approve();
    let line = out
        .lines()
        .find(|line| line.starts_with("Changed since"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.starts_with(&format!(
        "Changed since the approval that {entry} cancelled ("
    )));
    assert!(
        line.ends_with(
            "): nothing — this is the Plan the entry cancelled; the review's comments are not in it"
        ),
        "{line}"
    );
}

#[test]
fn after_a_newer_failed_entry_nothing_is_shown() {
    let project = Project::new();
    project.approve();
    project.commit_all("approve PROJ-412");
    project.record("revised");
    project.approve();
    project.commit_all("approve PROJ-412 again");
    project.record("failed");
    project.revise(AC2, RC);

    let out = project.approve();
    assert!(!out.contains("since the approval that"), "{out}");
}

#[test]
fn a_draft_no_entry_reset_shows_nothing() {
    let project = Project::new();
    let out = project.approve();
    assert!(!out.contains("since the approval that"), "{out}");
    assert!(!out.contains("Changes from review of"), "{out}");
}
