//! `invar done [TICKET | PATH] [-c | --commit <MESSAGE> | --no-commit] [--skill]`:
//! delete the Plan, stage the deletion, and commit it when a flag or
//! `done.commit` in `invar.yaml` says so. `--skill` is for `/invar:done`, whose
//! shell block is this one command; it also makes the commit the default
//! (`done/commit.rs`). `--results <REPORT>...`
//! is for a team that closes cycles in CI: the ticket's locked tests must have
//! passed in those JUnit reports.

use std::path::Path;

use anyhow::{Context as _, Result};

use crate::done::commit::{self, Contents, Flags};
use crate::done::{self, Committed, DoneError, Staged};
use crate::fs;
use crate::fs::plans::parse_dir_name;
use crate::gate::check::CheckError;
use crate::git;

use super::plan::{require_approved, target};
use super::results::ResultsArgs;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// A ticket id (`PROJ-412`), or the path of a Plan: its `spec.md` or its
    /// directory. Without it, the Plan whose ticket the current branch's name
    /// contains (`feat/PROJ-412-reserve-stock`).
    ///
    /// Anything containing `/`, ending in `.md`, or `.`/`..` is a path;
    /// everything else is looked up as a ticket under `.invar/plans/`.
    pub target: Option<String>,

    /// Also commit the deletion, alone, with this message:
    /// `--commit "chore: remove the Plan of PROJ-412"`.
    ///
    /// Only the Plan directory goes into the commit; anything else that is
    /// staged stays staged. The project's hooks, signing and identity apply.
    /// Nothing is pushed.
    #[arg(long, value_name = "MESSAGE", conflicts_with_all = ["configured", "no_commit"])]
    pub commit: Option<String>,

    /// Also commit the deletion, alone, under `done.commit_message` of
    /// `invar.yaml` (default "Remove plan {ticket}"), even when it sets
    /// `done.commit: false`. Takes no value: `-c PROJ-412` names the ticket.
    #[arg(short = 'c', conflicts_with = "no_commit")]
    pub configured: bool,

    /// Only stage the deletion, even when `invar.yaml` sets `done.commit:
    /// true`, and through `/invar:done`.
    #[arg(long)]
    pub no_commit: bool,

    /// Run as `/invar:done` does: a refusal is printed on stdout as `error: …`,
    /// and the exit code is 0; and the deletion is committed, as with `-c`, when
    /// neither a flag nor `done.commit` says otherwise.
    ///
    /// A skill's shell block that exits non-zero is dropped by Claude Code
    /// with its output, so the refusal would never reach the session.
    #[arg(long)]
    pub skill: bool,

    #[command(flatten)]
    pub results: ResultsArgs,
}

pub fn run(args: Args) -> Result<()> {
    let skill = args.skill;
    super::for_skill(skill, close(args))
}

fn close(args: Args) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let (root, spec) = match &args.target {
        Some(target) => target::resolve(target, &cwd)?,
        None => {
            let root = fs::project_root()?;
            let branch = git::current_branch(root.path())?.ok_or(DoneError::DetachedHead)?;
            let spec = done::plan_for_branch(&root, &branch)?;
            (root, spec)
        }
    };
    let config = super::config(&root)?;
    let flags = Flags {
        message: args.commit.as_deref(),
        configured: args.configured,
        no_commit: args.no_commit,
    };
    let message = config.done.message_for(&ticket_of(&spec));
    let commit = commit::resolve(flags, config.done.commit, args.skill, &message);
    let reports = args.results.reports(&cwd)?;

    let closed = match done::close(&root, &spec, &config, commit.as_ref(), reports.as_ref()) {
        Ok(closed) => closed,
        // The refusal for a Plan that is not valid in form says "fix every
        // problem listed above"; here is the list it points at.
        Err(DoneError::Check(CheckError::Invalid(report))) => {
            require_approved::print_problems(&report, &cwd);
            return Err(DoneError::Check(CheckError::Invalid(report)).into());
        }
        Err(err) => return Err(err.into()),
    };

    for warning in &closed.warnings {
        eprintln!("warning: {warning}");
    }
    for note in &closed.notes {
        eprintln!("note: {note}");
    }
    // On stdout, which is what `/invar:done` shows (D-31), and above the line it keys on.
    for line in &closed.unlocked {
        println!("{line}");
    }
    // A warning about the commit has to reach the session, and `/invar:done` shows
    // stdout. The `removed:` line stays the last one (acceptance-lock.md D-31).
    let warn = |warning: String| {
        if args.skill {
            println!("warning: {warning}");
        } else {
            eprintln!("warning: {warning}");
        }
    };
    let shown = target::shown(&closed.plan_dir, &cwd);
    match (&closed.staged, &closed.committed) {
        (
            _,
            Committed::Yes {
                message,
                detached,
                contents,
            },
        ) => {
            let commit = match contents {
                Ok(Contents { short, others }) => {
                    if !others.is_empty() {
                        warn(others_in_commit(others, message, &closed.relative));
                    }
                    format!("commit {short}, ")
                }
                Err(err) => {
                    warn(format!(
                        "the deletion is committed, but which files the commit holds could not \
                         be read: {err}. Check it with `git show --name-status`"
                    ));
                    String::new()
                }
            };
            let next = if *detached {
                "not pushed, and on no branch: HEAD is detached"
            } else {
                "not pushed: push it with the branch"
            };
            println!("removed: {shown} (committed: {message}) — {commit}{next}");
        }
        (_, Committed::NothingToCommit) => {
            println!(
                "removed: {shown} (the last commit does not hold it, so there was nothing to \
                 commit)"
            );
        }
        (staged, Committed::NoRepository) => {
            let said = match staged {
                Staged::NotARepository(said) => format!(" ({said})"),
                Staged::Yes => String::new(),
            };
            warn(format!(
                "nothing was committed or staged — the project is not in a git work tree{said}"
            ));
            println!("removed: {shown}");
        }
        (Staged::Yes, Committed::NotAsked) => {
            println!("removed: {shown} (staged; commit it with the rest of the branch)");
        }
        (Staged::NotARepository(said), Committed::NotAsked) => {
            println!("removed: {shown}");
            eprintln!("warning: not staged — the project is not in a git work tree ({said})");
        }
    }
    Ok(())
}

/// The warning for a commit that holds `others` too, and the way to take them out.
///
/// A hook of `git commit --only` adds to an index made for that commit, so undoing the
/// commit leaves the deletion staged and everything else as it was before.
fn others_in_commit(others: &[String], message: &str, plan_dir: &Path) -> String {
    format!(
        "the commit holds more than the deletion of the Plan. A git hook of the project added: \
         {}. invar does not change the commit. To take them out, before you push: `git reset \
         --soft HEAD~1` undoes the commit and keeps the deletion staged and your files as they \
         are; then stop the hook from adding them, and commit again: `git commit --only -m \
         {message:?} -- {}`",
        others.join(", "),
        plan_dir.display()
    )
}

/// The ticket of the Plan at `spec`, from the directory name:
/// `SHOP-214-cancel-unpaid-order`. A Plan always lives in one of that shape; the name
/// itself is the fallback.
fn ticket_of(spec: &Path) -> String {
    let dir_name = spec
        .parent()
        .and_then(|dir| dir.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    parse_dir_name(&dir_name)
        .map(|(ticket, _)| ticket.to_owned())
        .unwrap_or(dir_name)
}
