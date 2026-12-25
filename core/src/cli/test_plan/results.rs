//! `invar test-plan results <TICKET> --results <REPORT>...`: each test case of an approved
//! test plan, passed or not, in the team's own JUnit reports (test-plan.md §15).

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::acceptance::results::resolve;
use crate::test_plan::check::{Refusal, check};
use crate::test_plan::results::{self, Approval, Reports};

use super::{locate, print_problems};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to report on: `.invar/tests/<TICKET>/test-plan.md`.
    pub ticket: String,

    /// JUnit XML reports from your own run of the tests, such as Playwright's
    /// `results/junit.xml`. One or more files; every one must be readable. `file` need not
    /// be in them: Playwright writes it only with `addFileAttribute`, from 1.66.
    #[arg(long = "results", value_name = "REPORT", num_args = 1.., required = true)]
    pub results: Vec<PathBuf>,

    /// The absolute path at which the tests saw this repository's root, when a report's
    /// `file` is an absolute path under another one, such as `/project` in a container.
    #[arg(long, value_name = "DIR")]
    pub report_root: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<ExitCode> {
    let (root, cwd, paths) = locate(&args.ticket)?;
    if let Some(dir) = &args.report_root
        && !dir.is_absolute()
    {
        bail!(
            "`--report-root {}` is not an absolute path; give the repository root as the \
             tests saw it, such as `/project`",
            dir.display()
        );
    }
    let passed = match check(&paths) {
        Ok(passed) => passed,
        Err(Refusal::Invalid(problems)) => {
            print_problems(&problems, &cwd);
            return Err(Refusal::Invalid(problems).into());
        }
        Err(refusal) => return Err(refusal.into()),
    };
    let reports = Reports {
        paths: args
            .results
            .iter()
            .map(|path| resolve(&cwd, path))
            .collect(),
        report_root: args.report_root,
    };
    let read = results::read(root.path(), &reports)?;
    let approval = Approval {
        at: &passed.at,
        time: passed.plan.header().approved_time.as_deref(),
        source: &passed.source,
    };
    let report = results::report(&paths.ticket, passed.plan.rows(), &read, approval);
    for line in &report.lines {
        println!("{line}");
    }
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    for note in &report.notes {
        eprintln!("note: {note}");
    }
    Ok(if report.passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
