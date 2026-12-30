//! `invar test-plan done`: closes a ticket's test plan by deleting it (§17).
//!
//! The tester's command, the counterpart of `invar done` in a test repository, and never
//! an agent's (`plan guard` denies it). [`prepare`] refuses with nothing changed; then
//! [`Pending::close`], in this order:
//!
//! 1. delete `test-plan.md`, `source.md`, `source.ref` and `changes.txt`, those that are
//!    there, by exact path. Nothing else in the directory is Invar's, so nothing else is
//!    touched; the directory goes only when it is then empty.
//! 2. stage those deletions.
//! 3. when a commit is to be made, commit them alone (`git commit --only`), by the rules
//!    `invar done` follows ([`crate::done::commit`]), and read what the commit holds.
//!
//! When the ticket has no test plan and `source` stored a Plan for one, the same steps
//! delete the three stored files alone (§17.4): there is nothing to check, and the Plan can
//! be fetched again.
//!
//! No test is deleted, renamed or edited, and no test is run.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::done::commit::{self, AskedBy, Contents, Obstacle, Own, Prepared, Request};
use crate::format::config::Config;
use crate::format::test_plan::{PlanRef, Status, TestPlan};
use crate::fs::ProjectRoot;
use crate::git::{self, GitError, Operation, WorkTree};

use super::check::{Passed, Refusal, check};
use super::coverage::{self, Standing};
use super::results::{self, Report, Reports};
use super::{Paths, found, how_to_start, read_text, tickets, tickets_with_only_stored};

/// What is deleted, for the words of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    TestPlan,
    /// The stored files alone, of a ticket with no test plan (§17.4).
    StoredPlan,
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TestPlan => "the test plan",
            Self::StoredPlan => "the stored Plan",
        })
    }
}

/// What may be closed: every check passed, and nothing is changed yet.
#[derive(Debug)]
pub struct Pending<'a> {
    root: &'a ProjectRoot,
    paths: &'a Paths,
    /// The files to delete, relative to the root, whether or not they are there.
    own: Vec<PathBuf>,
    /// The test plan; `None` when there is none, and only the stored files go.
    pub checked: Option<Checked>,
    commit: Option<Prepared>,
}

/// A test plan that passed every check.
#[derive(Debug)]
pub struct Checked {
    passed: Passed,
    standings: Vec<(PlanRef, Standing)>,
    /// With `--results`, what they say: every test case passed.
    pub results: Option<Report>,
    /// Files under `tests.dir` that name the ticket and have uncommitted changes, or why
    /// that could not be read.
    pub uncommitted_tests: Result<Vec<String>, String>,
}

/// Whether the deletion was staged.
#[derive(Debug, PartialEq, Eq)]
pub enum Staged {
    Yes,
    /// The project is not in a git work tree; what git said.
    NotARepository(String),
}

/// Whether the deletion was committed.
#[derive(Debug, PartialEq, Eq)]
pub enum Committed {
    NotAsked,
    Yes {
        message: String,
        /// `HEAD` is detached, so the commit is on no branch.
        detached: bool,
        /// The files whose deletion was committed, relative to the root.
        files: Vec<PathBuf>,
        /// What the commit holds, or why it could not be read.
        contents: Result<Contents, String>,
    },
    /// The last commit holds none of the files.
    NothingToCommit,
    /// The default of `/invar:test-done`, outside a git repository.
    NoRepository,
}

/// What closing did.
#[derive(Debug)]
pub struct Closed {
    pub what: What,
    /// The names of the files deleted.
    pub removed: Vec<String>,
    /// What is still in the ticket's directory, relative to it. Empty when the directory
    /// went too.
    pub kept: Vec<String>,
    pub staged: Staged,
    pub committed: Committed,
}

/// Check that the test plan of `paths` may be closed. Changes nothing.
///
/// `discard` deletes a test plan whose text the last commit does not hold; `request` is
/// the commit to make, if any; with `reports`, every test case must have passed in them.
pub fn prepare<'a>(
    root: &'a ProjectRoot,
    config: &Config,
    paths: &'a Paths,
    discard: bool,
    request: Option<&Request>,
    reports: Option<&Reports>,
) -> Result<Pending<'a>, DoneError> {
    let relative = |files: &[&Path]| -> Vec<PathBuf> {
        files
            .iter()
            .map(|path| path.strip_prefix(root.path()).unwrap_or(path).to_owned())
            .collect()
    };
    let prepare_commit = |what, own: &[PathBuf]| {
        let own: Vec<&Path> = own.iter().map(PathBuf::as_path).collect();
        request
            .map(|request| commit::prepare(root.path(), &own, request))
            .transpose()
            .map_err(|obstacle| DoneError::Commit { what, obstacle })
    };
    if paths.has_only_stored() {
        if reports.is_some() {
            return Err(DoneError::NothingToCheck {
                ticket: paths.ticket.clone(),
            });
        }
        // Not `test-plan.md`: one deleted by hand and still in the last commit was never
        // checked, and its deletion is not this command's to commit.
        let own = relative(&paths.stored());
        return Ok(Pending {
            commit: prepare_commit(What::StoredPlan, &own)?,
            root,
            paths,
            own,
            checked: None,
        });
    }
    if paths.has_no_test_plan() {
        return Err(DoneError::NoTestPlan {
            ticket: paths.ticket.clone(),
            others: Open::of(root),
        });
    }
    let own = relative(&paths.own());

    // 1. What `check` requires.
    let passed = check(paths).map_err(|refusal| DoneError::Check {
        draft: is_draft(paths).then(|| Draft::of(root, &own)),
        refusal: Box::new(refusal),
    })?;

    // 2. git is where the test plan stays readable, whatever is done with the deletion.
    if !discard {
        committed_as_it_is(root, paths, &own[0])?;
    }

    // 3. Asked for, the results decide.
    let results = match reports {
        None => None,
        Some(reports) => {
            let report = results::of(root.path(), &paths.ticket, &passed, reports)
                .map_err(DoneError::Reports)?;
            if !report.passed {
                return Err(DoneError::NotPassed {
                    ticket: paths.ticket.clone(),
                    report,
                });
            }
            Some(report)
        }
    };

    // 4. What would stop the commit.
    let commit = prepare_commit(What::TestPlan, &own)?;

    let standings = coverage::standings(&passed.plan, &passed.source_plan.criteria());
    Ok(Pending {
        root,
        paths,
        own,
        checked: Some(Checked {
            uncommitted_tests: uncommitted_tests(root, config, &paths.ticket)
                .map_err(|err| err.to_string()),
            passed,
            standings,
            results,
        }),
        commit,
    })
}

impl Checked {
    pub fn plan(&self) -> &TestPlan {
        &self.passed.plan
    }

    pub fn coverage_lines(&self) -> Vec<String> {
        coverage::lines(&self.standings)
    }

    pub fn coverage_summary(&self) -> String {
        coverage::summary_line(&self.standings)
    }

    pub fn has_no_test_case(&self) -> bool {
        coverage::has_no_test_case(&self.passed.plan)
    }
}

impl Pending<'_> {
    /// Delete, stage, and commit when that was asked.
    pub fn close(self) -> Result<Closed, DoneError> {
        let what = match self.checked {
            Some(_) => What::TestPlan,
            None => What::StoredPlan,
        };
        let removed = remove(self.root.path(), &self.own)?;
        let kept = remove_directory(&self.paths.dir);

        let failed = |source| DoneError::Stage {
            what,
            files: self.own.clone(),
            source,
        };
        let staged = match git::work_tree(self.root.path()).map_err(failed)? {
            WorkTree::Outside(said) => Staged::NotARepository(said),
            _ => {
                for path in &self.own {
                    git::stage_removal(self.root.path(), path).map_err(failed)?;
                }
                Staged::Yes
            }
        };

        let committed = match self.commit {
            None => Committed::NotAsked,
            Some(Prepared::NoRepository) => Committed::NoRepository,
            Some(Prepared::NothingToCommit) => Committed::NothingToCommit,
            Some(Prepared::Under { message, detached }) => {
                commit_deletion(self.root, what, &self.own, message, detached)?
            }
        };
        Ok(Closed {
            what,
            removed,
            kept,
            staged,
            committed,
        })
    }
}

/// Commit the deletion of those of `own` the last commit holds: git refuses to commit a
/// path it does not know, and a file never committed has nothing to delete there.
fn commit_deletion(
    root: &ProjectRoot,
    what: What,
    own: &[PathBuf],
    message: String,
    detached: bool,
) -> Result<Committed, DoneError> {
    let refused = |files: Vec<PathBuf>, message: String| {
        move |source| DoneError::CommitRefused {
            what,
            files,
            message,
            source,
        }
    };
    let mut held = Vec::new();
    for path in own {
        if git::head_holds(root.path(), path).map_err(refused(own.to_vec(), message.clone()))? {
            held.push(path.clone());
        }
    }
    let files: Vec<&Path> = held.iter().map(PathBuf::as_path).collect();
    git::commit_paths(root.path(), &files, &message)
        .map_err(refused(held.clone(), message.clone()))?;
    // The commit is made: not being able to read it is no reason to report a failure.
    let contents = commit::inspect(root.path(), Own::Files(&files)).map_err(|err| err.to_string());
    Ok(Committed::Yes {
        message,
        detached,
        files: held,
        contents,
    })
}

/// Delete those of `own` that are there, all of them or none: when one cannot be, the
/// ones already deleted are written back.
fn remove(root: &Path, own: &[PathBuf]) -> Result<Vec<String>, DoneError> {
    let failed = |path: &Path, source| DoneError::Remove {
        path: path.to_owned(),
        source,
    };
    let mut there = Vec::new();
    for relative in own {
        let path = root.join(relative);
        match fs::read(&path) {
            Ok(bytes) => there.push((relative, path, bytes)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(failed(relative, err)),
        }
    }
    for (at, (relative, path, _)) in there.iter().enumerate() {
        if let Err(err) = fs::remove_file(path) {
            for (_, path, bytes) in &there[..at] {
                let _ = fs::write(path, bytes);
            }
            return Err(failed(relative, err));
        }
    }
    Ok(there
        .iter()
        .filter_map(|(relative, _, _)| relative.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect())
}

/// Remove `dir` when it is empty; otherwise what is in it, relative to it.
fn remove_directory(dir: &Path) -> Vec<String> {
    // `remove_dir` refuses a directory that is not empty.
    if fs::remove_dir(dir).is_ok() {
        return Vec::new();
    }
    let mut kept = Vec::new();
    list(dir, "", &mut kept);
    kept.sort();
    kept
}

fn list(dir: &Path, prefix: &str, kept: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let before = kept.len();
            list(&entry.path(), &format!("{name}/"), kept);
            if kept.len() == before {
                kept.push(format!("{name}/"));
            }
        } else {
            kept.push(name);
        }
    }
}

/// Refuse unless the last commit holds the test plan with the text it has now. A line
/// ending git changed on the way in or out is no difference.
fn committed_as_it_is(root: &ProjectRoot, paths: &Paths, relative: &Path) -> Result<(), DoneError> {
    let git = |source| DoneError::Commit {
        what: What::TestPlan,
        obstacle: Obstacle::Git(source),
    };
    let refused = |why| {
        Err(DoneError::NotCommitted {
            path: relative.to_owned(),
            ticket: paths.ticket.clone(),
            why,
        })
    };
    if let WorkTree::Outside(_) = git::work_tree(root.path()).map_err(git)? {
        return refused(NotCommitted::NoRepository);
    }
    let Some(held) = at_head(root, relative).map_err(git)? else {
        return refused(NotCommitted::Never);
    };
    let now = fs::read(&paths.test_plan).map_err(|source| DoneError::Remove {
        path: relative.to_owned(),
        source,
    })?;
    if unix_lines(&held) == unix_lines(&now) {
        Ok(())
    } else {
        refused(NotCommitted::Changed)
    }
}

/// The bytes of `relative` in the last commit, when there is one and it holds the file.
fn at_head(root: &ProjectRoot, relative: &Path) -> Result<Option<Vec<u8>>, GitError> {
    if !git::head_holds(root.path(), relative)? {
        return Ok(None);
    }
    git::file_at(root.path(), "HEAD", &relative.to_string_lossy())
}

fn unix_lines(bytes: &[u8]) -> Vec<u8> {
    let mut lines = Vec::with_capacity(bytes.len());
    for (at, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(at + 1) != Some(&b'\n') {
            lines.push(*byte);
        }
    }
    lines
}

/// The files under `tests.dir` that name `ticket` and have uncommitted changes, relative
/// to the root. None outside a repository, or without a usable `tests` section.
fn uncommitted_tests(
    root: &ProjectRoot,
    config: &Config,
    ticket: &str,
) -> Result<Vec<String>, GitError> {
    let Some(Ok(tests)) = &config.tests else {
        return Ok(Vec::new());
    };
    if let WorkTree::Outside(_) = git::work_tree(root.path())? {
        return Ok(Vec::new());
    }
    // `git status` names a path from the top of the repository.
    let prefix = git::prefix(root.path())?;
    let changed: Vec<String> = git::uncommitted(root.path())?
        .iter()
        .filter_map(|path| Some(path.to_str()?.strip_prefix(&prefix)?.to_owned()))
        .collect();
    Ok(found::files_naming(root.path(), &tests.dir, ticket)
        .into_iter()
        .filter(|file| changed.contains(file))
        .collect())
}

/// Whether the test plan says it is a draft, whatever else is wrong with it.
fn is_draft(paths: &Paths) -> bool {
    read_text(&paths.test_plan)
        .is_ok_and(|text| TestPlan::check(&text).status == Some(Status::Draft))
}

/// How a draft nobody will finish is deleted: the files git tracks, and the others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub tracked: Vec<PathBuf>,
    /// Of `tracked`, the ones whose text now, or as staged, the last commit does not hold.
    pub lost: Vec<PathBuf>,
    /// `git rm` refuses without `-f`: a file is not, byte for byte, both what is staged and
    /// what the last commit holds.
    pub force: bool,
    pub untracked: Vec<PathBuf>,
}

impl Draft {
    fn of(root: &ProjectRoot, own: &[PathBuf]) -> Self {
        let in_git =
            git::work_tree(root.path()).is_ok_and(|tree| !matches!(tree, WorkTree::Outside(_)));
        let mut draft = Self::default();
        for path in own {
            let Ok(now) = fs::read(root.path().join(path)) else {
                continue;
            };
            let staged = if in_git {
                git::file_in_index(root.path(), &path.to_string_lossy()).unwrap_or_default()
            } else {
                None
            };
            let Some(staged) = staged else {
                draft.untracked.push(path.clone());
                continue;
            };
            // What cannot be read from git is taken as not held.
            let held = at_head(root, path).unwrap_or_default();
            draft.force |= held.as_ref() != Some(&now) || held.as_ref() != Some(&staged);
            let held = held.map(|held| unix_lines(&held));
            if held.as_ref() != Some(&unix_lines(&now))
                || held.as_ref() != Some(&unix_lines(&staged))
            {
                draft.lost.push(path.clone());
            }
            draft.tracked.push(path.clone());
        }
        draft
    }
}

impl fmt::Display for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "To give the draft up instead, ")?;
        if !self.tracked.is_empty() {
            write!(
                f,
                "run, from the project root, `git rm {}-- {}`",
                if self.force { "-f " } else { "" },
                joined(&self.tracked)
            )?;
            if !self.lost.is_empty() {
                write!(
                    f,
                    " (this deletes text that git holds no copy of: the last commit does not \
                     hold {} as it is now)",
                    listed(&self.lost)
                )?;
            }
        }
        if !self.untracked.is_empty() {
            if !self.tracked.is_empty() {
                write!(f, " and ")?;
            }
            write!(
                f,
                "delete {}, which git does not track, so no copy is left",
                listed(&self.untracked)
            )?;
        }
        Ok(())
    }
}

/// Paths in a sentence.
fn listed(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Paths as arguments of a command, relative to the project root.
pub fn joined(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Why git holds no copy of the test plan as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotCommitted {
    Never,
    Changed,
    NoRepository,
}

/// Why the test plan was not closed. Unless it says otherwise, nothing was deleted.
#[derive(Debug)]
pub enum DoneError {
    /// No ticket was given.
    NoTicket {
        tickets: Open,
    },
    NoTestPlan {
        ticket: String,
        others: Open,
    },
    /// `--results`, for a ticket with stored files and no test plan.
    NothingToCheck {
        ticket: String,
    },
    /// What `check` refuses.
    Check {
        refusal: Box<Refusal>,
        /// Set when the test plan is a draft.
        draft: Option<Draft>,
    },
    /// The last commit does not hold the test plan's current text.
    NotCommitted {
        path: PathBuf,
        ticket: String,
        why: NotCommitted,
    },
    /// A report cannot be read.
    Reports(results::ReportError),
    /// With `--results`, a test case that has not passed, or a stale report.
    NotPassed {
        ticket: String,
        report: Report,
    },
    /// What stops the commit.
    Commit {
        what: What,
        obstacle: Obstacle,
    },
    /// A file could not be read or deleted; the ones deleted before it were put back.
    Remove {
        path: PathBuf,
        source: io::Error,
    },
    /// The files are deleted, and the deletion could not be staged.
    Stage {
        what: What,
        files: Vec<PathBuf>,
        source: GitError,
    },
    /// The deletion is staged, and git refused the commit.
    CommitRefused {
        what: What,
        files: Vec<PathBuf>,
        message: String,
        source: GitError,
    },
}

/// The tickets this command can be run on.
#[derive(Debug)]
pub struct Open {
    with_test_plan: Vec<String>,
    only_stored: Vec<String>,
}

impl Open {
    pub fn of(root: &ProjectRoot) -> Self {
        Self {
            with_test_plan: tickets(root),
            only_stored: tickets_with_only_stored(root),
        }
    }
}

impl fmt::Display for Open {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.with_test_plan.is_empty() {
            write!(f, "no ticket has a test plan in .invar/tests/")?;
        } else {
            write!(
                f,
                "the tickets that have a test plan: {}",
                self.with_test_plan.join(", ")
            )?;
        }
        if !self.only_stored.is_empty() {
            write!(
                f,
                "; with no test plan, only a stored Plan: {}",
                self.only_stored.join(", ")
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for DoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTicket { tickets } => write!(
                f,
                "no ticket given; {tickets}. Name the one to close: `/invar:test-done <TICKET>`. \
                 It is never taken from the branch name. Nothing was deleted"
            ),
            Self::NoTestPlan { ticket, others } => write!(
                f,
                "there is no test plan for {ticket}, so there is nothing to close; {others}. A \
                 new one is started with {}",
                how_to_start(ticket)
            ),
            Self::NothingToCheck { ticket } => write!(
                f,
                "there is no test plan for {ticket}, only a stored Plan, so `--results` has no \
                 test case to check. Without it, `/invar:test-done {ticket}` removes the stored \
                 Plan. Nothing was deleted"
            ),
            Self::Check { refusal, draft } => {
                write!(f, "{refusal}.")?;
                if let Some(draft) = draft {
                    write!(f, " {draft}.")?;
                }
                write!(f, " Nothing was deleted")
            }
            Self::NotCommitted { path, ticket, why } => {
                let path = path.display();
                match why {
                    NotCommitted::Never => write!(
                        f,
                        "{path} is in no commit of this branch's last state (`HEAD`), so \
                         deleting it would lose it: git holds no copy"
                    )?,
                    NotCommitted::Changed => write!(
                        f,
                        "{path} is not what the last commit holds, so deleting it would lose \
                         the text it has now: git holds no copy of it"
                    )?,
                    NotCommitted::NoRepository => write!(
                        f,
                        "the project is not in a git repository, so deleting {path} would lose \
                         it: nothing holds a copy"
                    )?,
                }
                if *why == NotCommitted::NoRepository {
                    write!(f, ". To delete it all the same")?;
                } else {
                    write!(
                        f,
                        ". Commit it first, then close it; or, to delete it all the same"
                    )?;
                }
                write!(
                    f,
                    ", use `/invar:test-done {ticket} --discard-uncommitted`. Nothing was \
                     deleted"
                )
            }
            Self::Reports(err) => write!(f, "{err}\nNothing was deleted"),
            Self::NotPassed { ticket, .. } => write!(
                f,
                "not every test case of {ticket} passed in the reports, as the lines above say. \
                 Run the tests again, or close without `--results`. Nothing was deleted"
            ),
            Self::Commit { what, obstacle } => match obstacle {
                Obstacle::EmptyMessage => write!(
                    f,
                    "`--commit` needs the commit message, such as `--commit \"chore: remove the \
                     test plan of SHOP-214\"`. Nothing was deleted"
                ),
                Obstacle::OutsideRepository { by, said } => write!(
                    f,
                    "{} a git repository, and the project is not in one ({said}). Use \
                     `--no-commit`. Nothing was deleted",
                    match by {
                        AskedBy::Configured => "`-c` needs",
                        AskedBy::Setting => "`done.commit: true` in invar.yaml needs",
                        AskedBy::Message | AskedBy::SlashCommand => "`--commit` needs",
                    }
                ),
                Obstacle::InProgress(operation) => in_progress(f, *what, *operation),
                Obstacle::OnNoBranch => write!(
                    f,
                    "HEAD is not on a branch (detached), so the commit that deletes {what} \
                     would be on no branch. Check out the branch first, then close it; or \
                     use `-c` to commit here all the same, or `--no-commit` to only stage the \
                     deletion. Nothing was deleted"
                ),
                Obstacle::Git(source) => write!(f, "{source}. Nothing was deleted"),
            },
            Self::Remove { path, source } => write!(
                f,
                "cannot delete {}: {source}. Nothing was deleted",
                path.display()
            ),
            Self::Stage {
                what,
                files,
                source,
            } => write!(
                f,
                "{what} was deleted, but the deletion could not be staged: {source}. \
                 Stage it yourself, from the project root: `git rm --cached --ignore-unmatch -- \
                 {}`",
                joined(files)
            ),
            Self::CommitRefused {
                what,
                files,
                message,
                source,
            } => write!(
                f,
                "{what} was deleted and the deletion is staged, but the commit was \
                 refused: {source}. Fix what git says, then commit it yourself, from the project \
                 root: `git commit --only -m {message:?} -- {}`",
                joined(files)
            ),
        }
    }
}

fn in_progress(f: &mut fmt::Formatter<'_>, what: What, operation: Operation) -> fmt::Result {
    write!(
        f,
        "a {operation} is in progress, and the deletion of {what} cannot be committed \
         alone during it. Finish it first (`git status` says how), then run this again; or \
         use `--no-commit`, which only stages the deletion. Nothing was deleted"
    )
}

// No `source()`: every message already carries its cause, and `main` prints the chain.
impl std::error::Error for DoneError {}
