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
}

pub fn run(args: Args) -> Result<()> {
    let (_, cwd, paths) = locate(&args.ticket)?;
    let origin = Origin {
        repository: args.repository,
        pr: args.pr,
        commit: args.commit,
    };
    let outcome = match store(&paths, &args.plan, &origin) {
        Ok(outcome) => outcome,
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
    match outcome {
        Outcome::Stored { checksum } => println!("stored: {shown} ({checksum})"),
        Outcome::Unchanged { checksum } => {
            println!("unchanged: {shown} ({checksum}); nothing to do")
        }
        Outcome::Replaced { old, new } => println!("replaced: {shown} ({old} → {new})"),
        Outcome::Restored { checksum } => {
            println!("restored: {shown} ({checksum}), the Plan the approved test plan names")
        }
    }
    println!(
        "  source.ref: {}#{} at {}",
        origin.repository, origin.pr, origin.commit
    );
    Ok(())
}
