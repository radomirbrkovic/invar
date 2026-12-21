//! `invar test-plan source <TICKET> --plan <PATH> --repository <owner/repo> --pr <N>
//! --commit <SHA>` (test-plan.md §13.3).

use std::path::PathBuf;

use anyhow::Result;

use crate::test_plan::source::{Origin, Outcome, SourceError, store};

use super::{locate, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket the Plan is for.
    pub ticket: String,

    /// The Plan, as fetched from the pull request: stored byte for byte.
    #[arg(long, value_name = "PATH")]
    pub plan: PathBuf,

    /// The application repository, `owner/repo`.
    #[arg(long, value_name = "OWNER/REPO")]
    pub repository: String,

    /// The number of the pull request the Plan was read from.
    #[arg(long, value_name = "N")]
    pub pr: String,

    /// The commit the Plan was read at: 40 or 64 lowercase hex digits.
    #[arg(long, value_name = "SHA")]
    pub commit: String,

    /// Under an approved test plan, store a new Plan and return the test plan to draft,
    /// for the tester to approve again. Its `Source-` lines keep naming the Plan it was
    /// approved for, which `invar test-plan diff` compares with (test-plan.md §13.3).
    #[arg(long)]
    pub refresh: bool,
}

pub fn run(args: Args) -> Result<()> {
    let (_, cwd, paths) = locate(&args.ticket)?;
    let origin = Origin {
        repository: args.repository,
        pr: args.pr,
        commit: args.commit,
    };
    let stored = match store(&paths, &args.plan, &origin, args.refresh) {
        Ok(stored) => stored,
        Err(SourceError::NotAPlan { path, problems }) => {
            print!(
                "{}",
                problems.render(&PathBuf::from(target::shown(&path, &cwd)))
            );
            return Err(SourceError::NotAPlan { path, problems }.into());
        }
        Err(err) => return Err(err.into()),
    };
    let shown = target::shown(&paths.source, &cwd);
    match stored.outcome {
        Outcome::Stored { checksum } => println!("stored: {shown} ({checksum})"),
        Outcome::Unchanged { checksum } => {
            println!("unchanged: {shown} ({checksum}); nothing to do")
        }
        Outcome::Replaced { old, new } => println!("replaced: {shown} ({old} → {new})"),
        Outcome::Restored { checksum } => {
            println!("restored: {shown} ({checksum}), the Plan the approved test plan names")
        }
        Outcome::Refreshed { old, new } => println!(
            "refreshed: {shown} ({old} → {new}); {} is a draft again, for the tester to \
             approve",
            target::shown(&paths.test_plan, &cwd)
        ),
        Outcome::SamePlan { checksum, named } => {
            println!(
                "unchanged: {shown} ({checksum}) is the Plan the test plan names, read at {}; \
                 nothing to refresh",
                named.commit
            );
            return Ok(());
        }
    }
    println!(
        "  source.ref: {}#{} at {}",
        origin.repository, origin.pr, origin.commit
    );
    if let Some(previous) = stored.previous {
        println!(
            "previous: {}#{} at {} ({})",
            previous.repository, previous.pr, previous.commit, previous.checksum
        );
    }
    Ok(())
}
