//! `invar test-plan check <TICKET>`: `ok: …` and the body on stdout when the approval
//! holds (test-plan.md §5.4); otherwise an error on stderr and a non-zero exit.

use anyhow::Result;

use crate::test_plan::check::{Refusal, check};

use super::{locate, print_problems, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to check: `.invar/tests/<TICKET>/test-plan.md`.
    pub ticket: String,
}

pub fn run(args: Args) -> Result<()> {
    let (_, cwd, paths) = locate(&args.ticket)?;
    match check(&paths) {
        Ok(passed) => {
            println!(
                "ok: {} — approved by {} on {}, unchanged since ({}); source {}#{} at {}",
                target::shown(&paths.test_plan, &cwd),
                passed.by,
                passed.at,
                passed.checksum,
                passed.source.repository,
                passed.source.pr,
                passed.source.commit
            );
            println!();
            print!("{}", passed.plan.body());
            Ok(())
        }
        Err(Refusal::Invalid(problems)) => {
            print_problems(&problems, &cwd);
            Err(Refusal::Invalid(problems).into())
        }
        Err(refusal) => Err(refusal.into()),
    }
}
