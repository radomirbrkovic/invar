//! `invar review-input` (M1-20): what the reviewer agent reads, assembled the
//! same way every time.
//!
//! The review is advisory (L-7): it never blocks `done` and never fails a
//! build, and no hook runs it. What it needs from the core is only that its
//! input is **fixed** — the same Plan and the same commits give the same bytes
//! — so that two reviews of one branch disagree because of the reviewer, never
//! because of what it was shown.
//!
//! The input is, in this order:
//!
//! 1. the approved Plan's **Intent, Scope, Acceptance criteria and
//!    Implementation context**, with **Changes from review** (#186) and
//!    **Acceptance tests to change** after the criteria when the Plan has them —
//!    what the branch is judged against.
//!    Not the pasted ticket, the questions or the rejected alternatives: they
//!    explain how the Plan came about, and a reviewer reading them starts to
//!    weigh the planner's reasons instead of the result;
//! 2. the **acceptance tests**, right after them: the Plan's `Acceptance`, and
//!    for `required` the files locked for the ticket that name each criterion, or
//!    each case and transition of one that has them (#183), the ids none names, and
//!    what the developer unlocked — read by
//!    [`pr_body::acceptance::gather`], the same reading the PR description
//!    shows. File paths, not test names: names are known only by running the
//!    tests, and nothing here runs anything. The reviewer reads the tests in
//!    each file and judges whether they assert their criterion (AT-14);
//! 3. the **binding context**, `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md`, as
//!    `context show --binding` prints it — the invariants a change can break,
//!    all of them: the reviewer checks every one, including those the Plan
//!    does not name (M1-26). When the invariants have ids, a list right after it
//!    marks each `(named in the Plan)` or `(not named in the Plan)`, read from the
//!    ids, so which heading a planner's miss goes under is not a judgement (#158);
//! 4. the **diff** of the branch against the base branch (`git::branch_diff`).
//!    Above [`DIFF_BUDGET`] characters the patch is left out and the changed
//!    files are listed with their line counts instead; the reviewer reads what
//!    it needs from the repository itself;
//! 5. the **tests changed on the branch** (#185): the changed files
//!    `review.test_paths` matches, each with its status, then their patch, under a
//!    budget of its own, so that a large change of code never pushes the tests
//!    out. A file locked for the ticket reviewed is listed and marked, and its
//!    patch left out: it is judged under the locked tests (invar-yaml.md §3.10).
//!
//! What it never contains: the decision log (`.invar/` is left out of the
//! diff, and the log is not read), and anything of the coder's session. The
//! reviewer's independence is the point of having one.

use std::fmt::Write as _;

use crate::acceptance::ids;
use crate::acceptance::verify::no_section_warning;
use crate::context::Binding;
use crate::context::invariants::Invariants;
use crate::format::glob;
use crate::format::lock;
use crate::format::plan::{ACCEPTANCE_TESTS_TO_CHANGE, CHANGES_FROM_REVIEW, Plan};
use crate::fs::ProjectRoot;
use crate::git::{self, ChangeKind, ChangedFile, GitError};
use crate::pr_body::acceptance::{LockedFile, Tests};
use crate::pr_body::strip_blank_edges;

#[cfg(test)]
mod tests;

/// The largest patch shown in full, in characters: about 10,000 tokens. A
/// larger one is listed by file instead, because a reviewer handed a patch it
/// cannot hold reads the beginning carefully and the end not at all.
pub const DIFF_BUDGET: usize = 40_000;

/// The Plan sections a review judges against, in the order shown.
const SECTIONS: [&str; 4] = [
    "Intent",
    "Scope",
    "Acceptance criteria",
    "Implementation context",
];

/// The branch's changes, as they will be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diff {
    /// Nothing committed on the branch since it left the base.
    Empty,
    /// The whole patch.
    Full(String),
    /// The patch was over the budget: the changed files instead.
    Files {
        /// How long the patch was, in characters.
        chars: usize,
        budget: usize,
        files: Vec<FileStat>,
    },
}

/// One changed file, from `git diff --numstat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStat {
    /// Lines added; `None` for a binary file.
    pub added: Option<u64>,
    /// Lines deleted; `None` for a binary file.
    pub deleted: Option<u64>,
    /// As git prints it; a rename reads `old => new`.
    pub path: String,
}

/// The branch's changes in `root` against `base`, within `budget`.
pub fn collect(root: &ProjectRoot, base: &str, budget: usize) -> Result<Diff, GitError> {
    let branch = git::branch_diff(root.path(), base)?;
    Ok(choose(branch.patch, &branch.numstat, budget))
}

/// The test files the branch changed (invar-yaml.md §3.10), as they will be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestChanges {
    /// `review.test_paths` is absent or empty.
    NotSet,
    /// The changed files the patterns match, sorted by path; none is the empty list.
    Changed {
        files: Vec<TestFile>,
        diffs: TestDiffs,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFile {
    pub change: ChangedFile,
    /// Whose locked test it is, read from its lock line.
    pub locked: Option<LockedFor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockedFor {
    /// The ticket reviewed: judged under the locked tests, not here (D-23).
    Reviewed,
    /// Another ticket, named (D-24).
    Other(String),
}

/// The patch of the listed files but those locked for the ticket reviewed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestDiffs {
    /// Every listed file is locked for the ticket reviewed, or none is listed.
    Nothing,
    Full(String),
    /// Over the budget: left out.
    Over {
        chars: usize,
        budget: usize,
    },
}

/// Which changed files of the branch in `root` are tests, by `patterns`, with their
/// patch within `budget`. `acceptance_dir` is where a lock line is looked for, when the
/// `acceptance` section is present; `ticket` is the ticket reviewed.
pub fn collect_tests(
    root: &ProjectRoot,
    base: &str,
    patterns: &[String],
    acceptance_dir: Option<&str>,
    ticket: &str,
    budget: usize,
) -> Result<TestChanges, GitError> {
    if patterns.is_empty() {
        return Ok(TestChanges::NotSet);
    }
    let dir = root.path();
    let fork = git::merge_base(dir, base)?;
    let mut files = Vec::new();
    for change in git::branch_files(dir, &fork)? {
        let is_test = |path: &str| glob::first_match(patterns, path).is_some();
        if !is_test(&change.path) && !change.old_path.as_deref().is_some_and(is_test) {
            continue;
        }
        let locked = match acceptance_dir {
            Some(acceptance) if under(&change.path, acceptance) => {
                // A deleted file's lock line is the one it had.
                let rev = if change.kind == ChangeKind::Deleted {
                    fork.as_str()
                } else {
                    "HEAD"
                };
                locked_for(git::file_at(dir, rev, &change.path)?.as_deref(), ticket)
            }
            _ => None,
        };
        files.push(TestFile { change, locked });
    }

    let mut shown: Vec<&str> = Vec::new();
    for file in files
        .iter()
        .filter(|file| file.locked != Some(LockedFor::Reviewed))
    {
        shown.extend(file.change.old_path.as_deref());
        shown.push(&file.change.path);
    }
    let diffs = if shown.is_empty() {
        TestDiffs::Nothing
    } else {
        let patch = git::branch_patch(dir, &fork, &shown)?;
        let chars = patch.chars().count();
        if patch.trim().is_empty() {
            TestDiffs::Nothing
        } else if chars <= budget {
            TestDiffs::Full(patch)
        } else {
            TestDiffs::Over { chars, budget }
        }
    };
    Ok(TestChanges::Changed { files, diffs })
}

/// Whether `path` is in the directory `dir`, both relative to the project root.
fn under(path: &str, dir: &str) -> bool {
    let dir = dir.trim_start_matches("./").trim_end_matches('/');
    dir.is_empty()
        || dir == "."
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Whose lock a file's lock line records. A pending line, or one that cannot be read,
/// marks nothing.
pub fn locked_for(bytes: Option<&[u8]>, ticket: &str) -> Option<LockedFor> {
    let line = lock::read(bytes?).ok()??;
    line.recorded.as_ref()?;
    Some(if line.ticket == ticket {
        LockedFor::Reviewed
    } else {
        LockedFor::Other(line.ticket)
    })
}

/// The whole patch when it fits in `budget` characters, the file list when it
/// does not.
pub fn choose(patch: String, numstat: &str, budget: usize) -> Diff {
    if patch.trim().is_empty() {
        return Diff::Empty;
    }
    let chars = patch.chars().count();
    if chars <= budget {
        return Diff::Full(patch);
    }
    Diff::Files {
        chars,
        budget,
        files: parse_numstat(numstat),
    }
}

/// `<added>\t<deleted>\t<path>` per line; `-` for both counts of a binary
/// file. A line of any other shape is skipped.
pub fn parse_numstat(text: &str) -> Vec<FileStat> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let added = parts.next()?;
            let deleted = parts.next()?;
            let path = parts.next()?;
            Some(FileStat {
                added: added.parse().ok(),
                deleted: deleted.parse().ok(),
                path: path.to_owned(),
            })
        })
        .collect()
}

/// The review input. A pure function of its arguments: nothing here reads the
/// clock, the environment or the file system.
///
/// What is reviewed, beside the Plan: the commit, and notes on what was read from
/// where (#234).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reviewed {
    /// The commit `HEAD` names.
    pub commit: String,
    /// One line each, after the header.
    pub notes: Vec<String>,
}

/// The caller decides that the Plan may be reviewed against — approved, and
/// unchanged since (`plan check`) — exactly as for `pr-body`.
#[allow(clippy::too_many_arguments)]
pub fn render(
    plan: &Plan,
    binding: &Binding,
    invariants: &Invariants,
    base: &str,
    diff: &Diff,
    tests: &Tests,
    test_changes: &TestChanges,
    reviewed: &Reviewed,
) -> String {
    let header = plan.header();
    let mut out = String::new();

    let _ = writeln!(out, "=== invar review input: {} ===", header.ticket);
    let _ = writeln!(
        out,
        "The Plan below was approved by {} on {} and has not changed since. Judge the \
         branch against it and the binding context, and nothing else: each acceptance \
         criterion{items} `met`, `not met` or `unclear`, with file:line \
         evidence; every invariant of BUSINESS_CONTEXT.md the \
         change appears to break, whether the Plan names it or not; changes outside Scope.",
        header.approved_by.as_deref().unwrap_or("(not approved)"),
        header.approved_at.as_deref().unwrap_or("(not approved)"),
        items = if plan.changes_from_review().is_some() {
            ", and each item of Changes from review,"
        } else {
            ""
        },
    );

    let _ = writeln!(
        out,
        "Commit reviewed: {}\nPlan checksum: {}",
        reviewed.commit,
        header
            .approved_checksum
            .as_deref()
            .unwrap_or("(not approved)")
    );
    for note in &reviewed.notes {
        let _ = writeln!(out, "Note: {note}");
    }

    for heading in SECTIONS {
        write_section(&mut out, plan, heading);
        if heading == "Acceptance criteria" {
            if plan.changes_from_review().is_some() {
                write_section(&mut out, plan, CHANGES_FROM_REVIEW);
            }
            if plan.acceptance_tests_to_change().is_some() {
                write_section(&mut out, plan, ACCEPTANCE_TESTS_TO_CHANGE);
            }
            write_acceptance(&mut out, plan, tests);
        }
    }

    let binding = binding.render();
    if !binding.is_empty() {
        out.push('\n');
        out.push_str(&binding);
        write_invariants(&mut out, plan, invariants);
    }

    out.push('\n');
    match diff {
        Diff::Empty => {
            let _ = writeln!(out, "=== diff against {base} ===");
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "Nothing is committed on this branch since it left `{base}` (`.invar/` left \
                 out). There is nothing to review yet: commit the change first."
            );
            let _ = writeln!(out);
            let _ = writeln!(out, "=== end of diff ===");
        }
        Diff::Full(patch) => {
            let _ = writeln!(
                out,
                "=== diff against {base} — what is committed on this branch since it left \
                 `{base}`; `.invar/` left out ==="
            );
            let _ = writeln!(out);
            out.push_str(patch);
            if !patch.ends_with('\n') {
                out.push('\n');
            }
            let _ = writeln!(out);
            let _ = writeln!(out, "=== end of diff ===");
        }
        Diff::Files {
            chars,
            budget,
            files,
        } => {
            let _ = writeln!(
                out,
                "=== changed files against {base} — the diff is {chars} characters, over the \
                 budget of {budget}, so it is not included: read the files you need from \
                 the repository ==="
            );
            let _ = writeln!(out);
            for file in files {
                let _ = match (file.added, file.deleted) {
                    (Some(added), Some(deleted)) => {
                        writeln!(out, "+{added} -{deleted}  {}", file.path)
                    }
                    _ => writeln!(out, "binary  {}", file.path),
                };
            }
            let _ = writeln!(out);
            let _ = writeln!(out, "=== end of changed files ===");
        }
    }
    write_test_changes(&mut out, base, &header.ticket, test_changes);
    out
}

/// `=== Tests changed on the branch ===` (invar-yaml.md §3.10).
fn write_test_changes(out: &mut String, base: &str, ticket: &str, changes: &TestChanges) {
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "=== Tests changed on the branch against {base} — the files review.test_paths \
         matches; .invar/ left out ==="
    );
    let _ = writeln!(out);
    match changes {
        TestChanges::NotSet => {
            let _ = writeln!(
                out,
                "review.test_paths is not set in invar.yaml, so no file is picked out as a \
                 test: take the test files from the diff of the branch, and say which ones you \
                 took."
            );
        }
        TestChanges::Changed { files, .. } if files.is_empty() => {
            let _ = writeln!(
                out,
                "No file matching review.test_paths changed on this branch."
            );
        }
        TestChanges::Changed { files, diffs } => {
            let counted = matches!(diffs, TestDiffs::Over { .. });
            for file in files {
                let change = &file.change;
                if counted {
                    let _ = match change.lines {
                        Some((added, deleted)) => write!(out, "+{added} -{deleted}  "),
                        None => write!(out, "binary  "),
                    };
                }
                let status = match change.kind {
                    ChangeKind::Added => "added",
                    ChangeKind::Modified => "modified",
                    ChangeKind::Deleted => "deleted",
                    ChangeKind::Renamed => "renamed",
                };
                let _ = match &change.old_path {
                    Some(old) => write!(out, "{status}  {old} → {}", change.path),
                    None => write!(out, "{status}  {}", change.path),
                };
                if change.lines.is_none() {
                    out.push_str(" — binary");
                }
                match &file.locked {
                    Some(LockedFor::Reviewed) => {
                        let _ = write!(
                            out,
                            " — locked for {ticket}, the ticket reviewed: judged under the \
                             locked tests, not here"
                        );
                    }
                    Some(LockedFor::Other(other)) => {
                        let _ = write!(out, " — locked for {other}");
                    }
                    None => {}
                }
                out.push('\n');
            }
            match diffs {
                TestDiffs::Nothing => {}
                TestDiffs::Full(patch) => {
                    let _ = writeln!(out);
                    out.push_str(patch);
                    if !patch.ends_with('\n') {
                        out.push('\n');
                    }
                }
                TestDiffs::Over { chars, budget } => {
                    let _ = writeln!(out);
                    let _ = writeln!(
                        out,
                        "The diffs are {chars} characters, over the budget of {budget}, so they \
                         are not included: read the files you need from the repository."
                    );
                }
            }
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "=== end of tests changed on the branch ===");
}

/// Each invariant of `BUSINESS_CONTEXT.md` by id, marked by whether the Plan's
/// Implementation context names it (#158). Nothing when the invariants have no ids.
fn write_invariants(out: &mut String, plan: &Plan, invariants: &Invariants) {
    let Some(list) = invariants.ids() else {
        return;
    };
    let refs = plan.invariant_refs();
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "=== invariants of BUSINESS_CONTEXT.md, by id — whether the Plan's Implementation \
         context names each ==="
    );
    let _ = writeln!(out);
    for invariant in list {
        let mark = if refs.names(invariant.number) {
            "named in the Plan"
        } else {
            "not named in the Plan"
        };
        let _ = writeln!(out, "- {} ({mark}): {}", invariant.id(), invariant.text);
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "=== end of invariants ===");
}

/// `=== Acceptance tests ===`: what the reviewer judges the locked tests by.
fn write_acceptance(out: &mut String, plan: &Plan, tests: &Tests) {
    let ticket = &plan.header().ticket;
    let _ = writeln!(out);
    let _ = writeln!(out, "=== Acceptance tests ===");
    let _ = writeln!(out);
    let locked = match tests {
        Tests::Skipped | Tests::NotRecorded => {
            let _ = writeln!(out, "Acceptance: skipped");
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "The ticket was approved without acceptance tests, so no test is locked for \
                 it. Judge the coder's own tests, if any, as before, and list the criteria no \
                 test covers, as information, not as a defect."
            );
            return;
        }
        Tests::RequiredWithoutConfig => {
            let _ = writeln!(out, "Acceptance: required");
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "{}: no locked tests can be shown.",
                no_section_warning(ticket)
            );
            return;
        }
        Tests::Required(locked) => locked,
    };

    let _ = writeln!(out, "Acceptance: required");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Per criterion, or per case and transition of a criterion that has them, the files \
         locked for {ticket} under `{}` whose text names it. Test names are not listed, since \
         only a run knows them: read the tests in each file, and judge whether each asserts its \
         criterion, or its case or transition — `asserts`, `weaker` or `unrelated`.",
        locked.dir
    );
    let _ = writeln!(out);
    for plan_id in ids::finest(&plan.criteria()) {
        let id = &plan_id.id;
        // A criterion with neither cases nor transitions is named by its own token, or
        // by one of a case, in a file locked before 1.7.0 (acceptance-lock.md D-43).
        let names = |file: &&LockedFile| {
            if id.contains('.') {
                file.ids.contains(id)
            } else {
                file.criteria.contains(id)
            }
        };
        let files: Vec<&str> = locked
            .files
            .iter()
            .filter(names)
            .map(|file| file.path.as_str())
            .collect();
        if files.is_empty() {
            let _ = writeln!(out, "- {id}: named by no locked file");
        } else {
            let _ = writeln!(out, "- {id}: {}", files.join(", "));
        }
    }

    let silent: Vec<&str> = locked
        .files
        .iter()
        .filter(|file| file.criteria.is_empty())
        .map(|file| file.path.as_str())
        .collect();
    if !silent.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Locked files that name no criterion:");
        for path in silent {
            let _ = writeln!(out, "- {path}");
        }
    }

    if !locked.unlocked.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "Unlocked by the developer during the cycle, after the coder objected to them: \
             read these with extra care, since a criterion is likeliest to have been softened \
             here."
        );
        let _ = writeln!(out);
        for line in &locked.unlocked {
            let _ = writeln!(out, "- {line}");
        }
    }
}

fn write_section(out: &mut String, plan: &Plan, heading: &str) {
    let _ = writeln!(out);
    let _ = writeln!(out, "=== Plan: {heading} ===");
    let _ = writeln!(out);
    out.push_str(&section(plan, heading));
    out.push('\n');
}

/// A section's text without the blank lines around it, line endings
/// normalized; `none` when the Plan has no such section or it is blank.
pub(crate) fn section(plan: &Plan, heading: &str) -> String {
    let normalized = plan
        .section(heading)
        .map(|text| text.replace("\r\n", "\n").replace('\r', "\n"));
    normalized
        .as_deref()
        .map(strip_blank_edges)
        .filter(|text| !text.is_empty())
        .unwrap_or("none")
        .to_owned()
}
