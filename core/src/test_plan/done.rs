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
use super::{Paths, found, how_to_start, read_text, tickets};

/// A test plan that may be closed: every check passed, and nothing is changed yet.
#[derive(Debug)]
pub struct Pending<'a> {
    root: &'a ProjectRoot,
    paths: &'a Paths,
    /// Invar's files, relative to the root, whether or not they are there.
    own: Vec<PathBuf>,
    passed: Passed,
    standings: Vec<(PlanRef, Standing)>,
    /// With `--results`, what they say: every test case passed.
    pub results: Option<Report>,
    /// Files under `tests.dir` that name the ticket and have uncommitted changes, or why
    /// that could not be read.
    pub uncommitted_tests: Result<Vec<String>, String>,
    commit: Option<Prepared>,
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
    if paths.has_no_test_plan() {
        return Err(DoneError::NoTestPlan {
            ticket: paths.ticket.clone(),
            others: tickets(root),
        });
    }
    let own: Vec<PathBuf> = paths
        .own()
        .into_iter()
        .map(|path| path.strip_prefix(root.path()).unwrap_or(path).to_owned())
        .collect();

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
    let relative: Vec<&Path> = own.iter().map(PathBuf::as_path).collect();
    let commit = request
        .map(|request| commit::prepare(root.path(), &relative, request))
        .transpose()
        .map_err(DoneError::Commit)?;

    let standings = coverage::standings(&passed.plan, &passed.source_plan.criteria());
    Ok(Pending {
        uncommitted_tests: uncommitted_tests(root, config, &paths.ticket)
            .map_err(|err| err.to_string()),
        root,
        paths,
        own,
        passed,
        standings,
        results,
        commit,
    })
}

impl Pending<'_> {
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

    /// Delete, stage, and commit when that was asked.
    pub fn close(self) -> Result<Closed, DoneError> {
        let removed = remove(self.root.path(), &self.own)?;
        let kept = remove_directory(&self.paths.dir);

        let failed = |source| DoneError::Stage {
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
                commit_deletion(self.root, &self.own, message, detached)?
            }
        };
        Ok(Closed {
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
    own: &[PathBuf],
    message: String,
    detached: bool,
) -> Result<Committed, DoneError> {
    let refused = |files: Vec<PathBuf>, message: String| {
        move |source| DoneError::CommitRefused {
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
    let git = |source| DoneError::Commit(Obstacle::Git(source));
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
    if !git::head_holds(root.path(), relative).map_err(git)? {
        return refused(NotCommitted::Never);
    }
    let held = git::file_at(root.path(), "HEAD", &relative.to_string_lossy()).map_err(git)?;
    let now = fs::read(&paths.test_plan).map_err(|source| DoneError::Remove {
        path: relative.to_owned(),
        source,
    })?;
    if held.is_some_and(|held| unix_lines(&held) == unix_lines(&now)) {
        Ok(())
    } else {
        refused(NotCommitted::Changed)
    }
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub tracked: Vec<PathBuf>,
    pub untracked: Vec<PathBuf>,
}

impl Draft {
    fn of(root: &ProjectRoot, own: &[PathBuf]) -> Self {
        let in_git =
            git::work_tree(root.path()).is_ok_and(|tree| !matches!(tree, WorkTree::Outside(_)));
        let (tracked, untracked) = own
            .iter()
            .filter(|path| root.path().join(path).is_file())
            .cloned()
            .partition(|path| {
                in_git
                    && git::file_in_index(root.path(), &path.to_string_lossy())
                        .is_ok_and(|held| held.is_some())
            });
        Self { tracked, untracked }
    }
}

impl fmt::Display for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "To give the draft up instead, ")?;
        if !self.tracked.is_empty() {
            write!(f, "run `git rm -- {}`", joined(&self.tracked))?;
        }
        if !self.untracked.is_empty() {
            if !self.tracked.is_empty() {
                write!(f, " and ")?;
            }
            write!(
                f,
                "delete {}, which git does not track, so no copy is left",
                self.untracked
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )?;
        }
        Ok(())
    }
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
        tickets: Vec<String>,
    },
    NoTestPlan {
        ticket: String,
        others: Vec<String>,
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
    Commit(Obstacle),
    /// A file could not be read or deleted; the ones deleted before it were put back.
    Remove {
        path: PathBuf,
        source: io::Error,
    },
    /// The files are deleted, and the deletion could not be staged.
    Stage {
        files: Vec<PathBuf>,
        source: GitError,
    },
    /// The deletion is staged, and git refused the commit.
    CommitRefused {
        files: Vec<PathBuf>,
        message: String,
        source: GitError,
    },
}

fn have_one(tickets: &[String]) -> String {
    if tickets.is_empty() {
        "no ticket has a test plan in .invar/tests/".to_owned()
    } else {
        format!("the tickets that have a test plan: {}", tickets.join(", "))
    }
}

impl fmt::Display for DoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTicket { tickets } => write!(
                f,
                "no ticket given; {}. Name the one to close: `/invar:test-done <TICKET>`. It \
                 is never taken from the branch name. Nothing was deleted",
                have_one(tickets)
            ),
            Self::NoTestPlan { ticket, others } => write!(
                f,
                "there is no test plan for {ticket}, so there is nothing to close; {}. A new \
                 one is started with {}",
                have_one(others),
                how_to_start(ticket)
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
            Self::Commit(obstacle) => match obstacle {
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
                Obstacle::InProgress(operation) => in_progress(f, *operation),
                Obstacle::OnNoBranch => write!(
                    f,
                    "HEAD is not on a branch (detached), so the commit that deletes the test \
                     plan would be on no branch. Check out the branch first, then close it; or \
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
            Self::Stage { files, source } => write!(
                f,
                "the test plan was deleted, but the deletion could not be staged: {source}. \
                 Stage it yourself, from the project root: `git rm --cached --ignore-unmatch -- \
                 {}`",
                joined(files)
            ),
            Self::CommitRefused {
                files,
                message,
                source,
            } => write!(
                f,
                "the test plan was deleted and the deletion is staged, but the commit was \
                 refused: {source}. Fix what git says, then commit it yourself, from the project \
                 root: `git commit --only -m {message:?} -- {}`",
                joined(files)
            ),
        }
    }
}

fn in_progress(f: &mut fmt::Formatter<'_>, operation: Operation) -> fmt::Result {
    write!(
        f,
        "a {operation} is in progress, and the deletion of the test plan cannot be committed \
         alone during it. Finish it first (`git status` says how), then close the test plan; or \
         use `--no-commit`, which only stages the deletion. Nothing was deleted"
    )
}

// No `source()`: every message already carries its cause, and `main` prints the chain.
impl std::error::Error for DoneError {}
