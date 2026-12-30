//! `invar test-plan done <TICKET> [--results <REPORT>...] [-c | --commit <MESSAGE> |
//! --no-commit]`: close a ticket's test plan (test-plan.md §17).

use std::path::PathBuf;

use anyhow::{Context as _, Result};

use crate::done::commit::{self, Contents, Flags};
use crate::fs;
use crate::test_plan::check::Refusal;
use crate::test_plan::done::{
    Checked, Closed, Committed, DoneError, Open, Staged, What, joined, prepare,
};

use super::results::reports;
use super::{locate, print_problems, print_test_plan, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to close: `.invar/tests/<TICKET>/test-plan.md`. When it
    /// has none, and a stored Plan was left there, that is what is removed.
    /// Required; without it, the refusal lists the tickets that have one.
    pub ticket: Option<String>,

    /// JUnit XML reports from your own run of the tests: close only when every test case
    /// passed in them, by the rules of `invar test-plan results`. Without it, no results
    /// are checked, and the output says so.
    #[arg(long = "results", value_name = "REPORT", num_args = 1..)]
    pub results: Vec<PathBuf>,

    /// The absolute path at which the tests saw this repository's root, when a report's
    /// `file` is an absolute path under another one, such as `/project` in a container.
    #[arg(long, value_name = "DIR", requires = "results")]
    pub report_root: Option<PathBuf>,

    /// Delete the test plan even when the last commit does not hold it as it is now. That
    /// text is then lost: git has no copy of it.
    #[arg(long)]
    pub discard_uncommitted: bool,

    /// Also commit the deletion, alone, with this message:
    /// `--commit "chore: remove the test plan of PROJ-412"`.
    ///
    /// Only the deletion of Invar's files goes into the commit; anything else that is
    /// staged stays staged. The project's hooks, signing and identity apply. Nothing is
    /// pushed.
    #[arg(long, value_name = "MESSAGE", conflicts_with_all = ["configured", "no_commit"])]
    pub commit: Option<String>,

    /// Also commit the deletion, alone, under `done.test_plan_commit_message` of
    /// `invar.yaml` (default "Remove test plan {ticket}"), even when it sets
    /// `done.commit: false`. Takes no value: `-c PROJ-412` names the ticket.
    #[arg(short = 'c', conflicts_with = "no_commit")]
    pub configured: bool,

    /// Only stage the deletion, even when `invar.yaml` sets `done.commit: true`, and
    /// through `/invar:test-done`.
    #[arg(long)]
    pub no_commit: bool,

    /// Run as `/invar:test-done` does: a refusal is printed on stdout as `error: …`, and
    /// the exit code is 0; and the deletion is committed, as with `-c`, when neither a
    /// flag nor `done.commit` says otherwise.
    ///
    /// A skill's shell block that exits non-zero is dropped by Claude Code with its
    /// output, so the refusal would never reach the tester.
    #[arg(long)]
    pub skill: bool,
}

pub fn run(args: Args) -> Result<()> {
    let skill = args.skill;
    crate::cli::for_skill(skill, close(args))
}

fn close(args: Args) -> Result<()> {
    let Some(ticket) = &args.ticket else {
        let tickets = Open::of(&fs::project_root()?);
        return Err(DoneError::NoTicket { tickets }.into());
    };
    let (root, cwd, paths) = locate(ticket)?;
    let config = crate::cli::config(&root).context("nothing was deleted")?;
    let flags = Flags {
        message: args.commit.as_deref(),
        configured: args.configured,
        no_commit: args.no_commit,
    };
    let message = config.done.test_plan_message_for(ticket);
    let request = commit::resolve(flags, config.done.commit, args.skill, &message);
    let reports = if args.results.is_empty() {
        None
    } else {
        Some(reports(&cwd, &args.results, args.report_root)?)
    };
    // `/invar:test-done` shows stdout, and a warning has to reach the tester. The
    // `removed:` line stays the last one.
    let warn = |warning: &str| {
        if args.skill {
            println!("warning: {warning}");
        } else {
            eprintln!("warning: {warning}");
        }
    };

    let pending = match prepare(
        &root,
        &config,
        &paths,
        args.discard_uncommitted,
        request.as_ref(),
        reports.as_ref(),
    ) {
        Ok(pending) => pending,
        Err(err) => {
            match &err {
                // The refusals point at what is listed above them.
                DoneError::Check { refusal, .. } => {
                    if let Refusal::Invalid(problems) = refusal.as_ref() {
                        print_problems(problems, &cwd);
                    }
                }
                DoneError::NotPassed { report, .. } => {
                    for line in &report.lines {
                        println!("{line}");
                    }
                    for warning in &report.warnings {
                        warn(warning);
                    }
                    for note in &report.notes {
                        warn(note);
                    }
                }
                _ => {}
            }
            return Err(err.into());
        }
    };

    let shown = target::shown(&paths.dir, &cwd);
    if let Some(checked) = &pending.checked {
        show(
            ticket,
            &target::shown(&paths.test_plan, &cwd),
            checked,
            warn,
        );
    }
    report(&pending.close()?, &shown, warn);
    Ok(())
}

/// The test plan, whether its results were checked, and the warnings.
///
/// Shown before anything is deleted: after a squash merge, git history may not hold the test
/// plan, and this is what the tester copies into the pull request.
fn show(ticket: &str, test_plan: &str, checked: &Checked, warn: impl Fn(&str)) {
    print_test_plan(
        &format!("Test cases of {ticket} ({test_plan}):"),
        checked.plan(),
        &checked.coverage_lines(),
        &checked.coverage_summary(),
    );
    match &checked.results {
        Some(report) => {
            for line in &report.lines {
                println!("{line}");
            }
        }
        None => println!(
            "results: not checked; `--results <REPORT>...` closes only when every test case \
             passed"
        ),
    }
    println!();

    if let Some(report) = &checked.results {
        for warning in report.warnings.iter().chain(&report.notes) {
            warn(warning);
        }
    } else if checked.has_no_test_case() {
        warn(&format!(
            "{ticket} has no test case: every id of the Plan is excluded"
        ));
    }
    match &checked.uncommitted_tests {
        Ok(files) if files.is_empty() => {}
        Ok(files) => warn(&format!(
            "uncommitted changes in tests that name {ticket}: {}. They are left as they are, and \
             are not in the commit that closes the test plan",
            files.join(", ")
        )),
        Err(err) => warn(&format!(
            "whether the tests of {ticket} are committed could not be read: {err}"
        )),
    }
}

/// The warnings about the commit and the files kept, then the `removed:` line.
fn report(closed: &Closed, shown: &str, warn: impl Fn(&str)) {
    if !closed.kept.is_empty() {
        println!(
            "kept: {} in {shown}: not Invar's, so the directory stays",
            closed.kept.join(", ")
        );
    }
    let what = match closed.what {
        What::StoredPlan => format!(
            "{} of {shown}, the stored Plan only: there was no test plan",
            closed.removed.join(", ")
        ),
        What::TestPlan if closed.kept.is_empty() => shown.to_owned(),
        What::TestPlan => format!("{} of {shown}", closed.removed.join(", ")),
    };
    let how = match (&closed.committed, &closed.staged) {
        (
            Committed::Yes {
                message,
                detached,
                files,
                contents,
            },
            _,
        ) => {
            let commit = match contents {
                Ok(Contents { short, others }) => {
                    if !others.is_empty() {
                        warn(&format!(
                            "the commit holds more than the deletion of {}. A git \
                             hook of the project added: {}. invar does not change the commit. To \
                             take them out, before you push, from the project root: `git reset \
                             --soft HEAD~1` undoes the commit and keeps the deletion staged and \
                             your files as they are; then stop the hook from adding them, and \
                             commit again: `git commit --only -m {message:?} -- {}`",
                            closed.what,
                            others.join(", "),
                            joined(files)
                        ));
                    }
                    format!("commit {short}, ")
                }
                Err(err) => {
                    warn(&format!(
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
            format!(" (committed: {message}) — {commit}{next}")
        }
        (Committed::NothingToCommit, _) => {
            " (the last commit does not hold it, so there was nothing to commit)".to_owned()
        }
        (Committed::NoRepository | Committed::NotAsked, Staged::NotARepository(said)) => {
            warn(&format!(
                "nothing was committed or staged: the project is not in a git work tree ({said})"
            ));
            String::new()
        }
        (Committed::NoRepository | Committed::NotAsked, Staged::Yes) => {
            " (staged; commit it with the rest of the branch)".to_owned()
        }
    };
    println!("removed: {what}{how}");
}
