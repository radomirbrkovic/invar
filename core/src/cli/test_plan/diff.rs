//! `invar test-plan diff <TICKET> [--previous <PATH>]` (test-plan.md §16).

use std::path::PathBuf;

use anyhow::Result;

use crate::test_plan::diff::{DiffError, Outcome, diff};

use super::{locate, print_problems, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose Plan changed: `.invar/tests/<TICKET>/`.
    pub ticket: String,

    /// The Plan the test plan was written for, as fetched at its `Source-commit`. Its
    /// `Approved-checksum` must be the test plan's `Source-checksum`. Without it,
    /// `changes.txt` for the stored Plan, or the test repository's own history.
    #[arg(long, value_name = "PATH")]
    pub previous: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let (root, cwd, paths) = locate(&args.ticket)?;
    match diff(&root, &paths, args.previous.as_deref()) {
        Ok(Outcome::Compared(text) | Outcome::Recorded(text)) => {
            print!("{text}");
            Ok(())
        }
        Ok(Outcome::Same { checksum }) => {
            println!(
                "diff: {} — the test plan names the stored Plan ({checksum}), and no \
                 changes.txt is for it: nothing to compare",
                args.ticket
            );
            Ok(())
        }
        Ok(Outcome::NotAvailable { named, stored }) => {
            println!(
                "diff: {} — the previous Plan is not available: the test plan was written for \
                 {} ({}#{} at {}), and neither `--previous` nor this repository's history holds \
                 it. The stored Plan is {}. Review every row and note of {} against source.md \
                 (test-plan.md §16.2)",
                args.ticket,
                named.checksum,
                named.repository,
                named.pr,
                named.commit,
                stored.checksum,
                target::shown(&paths.test_plan, &cwd)
            );
            Ok(())
        }
        Err(DiffError::Invalid(problems)) => {
            print_problems(&problems, &cwd);
            Err(DiffError::Invalid(problems).into())
        }
        Err(DiffError::NotAPlan { path, problems }) => {
            print!(
                "{}",
                problems.render(&PathBuf::from(target::shown(&path, &cwd)))
            );
            Err(DiffError::NotAPlan { path, problems }.into())
        }
        Err(err) => Err(err.into()),
    }
}
