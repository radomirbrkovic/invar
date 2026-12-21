//! `invar test-plan render <TICKET> --json [--results <REPORT>...]`
//! (`contracts/formats/test-plan-render.md`).
//!
//! The JSON on stdout, whatever the test plan's state and whatever the reports say, or a
//! refusal on stderr: a ticket that is not one, no test plan, a file that cannot be read,
//! or a report that cannot be.

use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::acceptance::results::resolve;
use crate::test_plan::render::{render, to_json};
use crate::test_plan::results::Reports;

use super::locate;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to render: `.invar/tests/<TICKET>/test-plan.md`.
    pub ticket: String,

    /// Print the render as JSON (test-plan-render.md). Required: it is the only form.
    #[arg(long, required = true)]
    pub json: bool,

    /// JUnit XML reports from your own run of the tests, read as `invar test-plan results`
    /// reads them, to show each test case as passed, failed, not run or several. Read only
    /// for an approved test plan. A failed test is shown, never refused; only a report that
    /// cannot be read is.
    #[arg(long = "results", value_name = "REPORT", num_args = 1..)]
    pub results: Vec<PathBuf>,

    /// The absolute path at which the tests saw this repository's root, as for `invar
    /// test-plan results`.
    #[arg(long, value_name = "DIR", requires = "results")]
    pub report_root: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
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
    let config = crate::cli::config(&root)?;
    let reports = (!args.results.is_empty()).then(|| Reports {
        paths: args
            .results
            .iter()
            .map(|path| resolve(&cwd, path))
            .collect(),
        report_root: args.report_root,
    });
    let render = render(&root, &config, &paths, reports.as_ref())?;
    print!("{}", to_json(&render));
    Ok(())
}
