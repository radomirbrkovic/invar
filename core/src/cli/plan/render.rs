//! `invar plan render <TICKET | PATH> --json [--results <REPORT>...]`
//! (`contracts/formats/plan-render.md`).
//!
//! The JSON on stdout, or a refusal on stderr: a ticket is resolved, and refused, as `plan
//! check` resolves it (D-5), and a Plan whose header cannot be read is refused with what
//! `plan validate` found. A Plan with problems is rendered with them (D-4).

use std::path::PathBuf;

use anyhow::{Context as _, Result};

use crate::cli::results::ResultsArgs;
use crate::render::{self, RenderError};

use super::target;
use super::validate::print_report;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// A ticket id (`PROJ-412`), or the path of a Plan: its `spec.md` or its
    /// directory, as for `invar plan check`.
    pub target: String,

    /// Print the render as JSON (plan-render.md). Required: it is the only form, and
    /// the flag keeps the bare command free for another one later.
    #[arg(long, required = true)]
    pub json: bool,

    /// JUnit XML reports, such as `junit.xml` from your own test run: they are read to
    /// show each criterion, case and transition as `passed`, `not passed` or `not run`,
    /// by the rule of `invar acceptance run`.
    ///
    /// Nothing is refused because of what they say: a failed or missing test is shown,
    /// not reported as an error. Only a report that cannot be read is refused. Without
    /// this flag, every result is `null`.
    #[arg(long = "results", value_name = "REPORT", num_args = 1..)]
    pub results: Vec<PathBuf>,

    /// The absolute path at which the tests saw the project root, when it is not this
    /// one: `/var/www/html` under Laravel Sail, as for `invar acceptance verify`.
    #[arg(long, value_name = "DIR", requires = "results")]
    pub report_root: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let (root, spec) = target::resolve(&args.target, &cwd)?;
    let config = crate::cli::config(&root)?;
    // Read as `verify` and `done` read them; only the help says what they are for here.
    let reports = ResultsArgs {
        results: args.results,
        report_root: args.report_root,
    }
    .reports(&cwd)?;
    match render::render(&root, &spec, &config, reports.as_ref()) {
        Ok(render) => {
            print!("{}", render.to_json());
            Ok(())
        }
        Err(RenderError::Unreadable(report)) => {
            print_report(&report, &cwd);
            Err(RenderError::Unreadable(report).into())
        }
        Err(err) => Err(err.into()),
    }
}
