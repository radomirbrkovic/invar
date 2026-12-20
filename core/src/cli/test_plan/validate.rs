//! `invar test-plan validate <TICKET>`.
//!
//! One `path:line: problem` line per problem, in whichever file it is (the test plan,
//! `source.md`, `source.ref`, invar.yaml), then one `path:line: warning: …` line per
//! warning, then `ok: <path>` when there is no problem.

use anyhow::{Result, bail};

use crate::test_plan::validate::validate;

use super::{locate, print_problems, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to check: `.invar/tests/<TICKET>/test-plan.md`.
    pub ticket: String,
}

pub fn run(args: Args) -> Result<()> {
    let (root, cwd, paths) = locate(&args.ticket)?;
    let config = crate::cli::config(&root)?;
    let report = validate(&root, &config, &paths);
    print_problems(&report.problems, &cwd);
    print_problems(&report.warnings, &cwd);
    if report.is_valid() {
        println!("ok: {}", target::shown(&paths.test_plan, &cwd));
        return Ok(());
    }
    let count = report.problems.len();
    bail!(
        "the test plan of {} is not valid ({count} {}); fix every problem listed above, then \
         run `invar test-plan validate {}` again",
        paths.ticket,
        if count == 1 { "problem" } else { "problems" },
        paths.ticket
    )
}
