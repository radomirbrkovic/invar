//! `invar plan render <TICKET | PATH> --json [--results <REPORT>...]`
//! (`contracts/formats/plan-render.md`).
//!
//! The JSON on stdout, or a refusal on stderr: a ticket is resolved, and refused, as `plan
//! check` resolves it (D-5), and a Plan whose header cannot be read is refused with what
//! `plan validate` found. A Plan with problems is rendered with them (D-4).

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

    #[command(flatten)]
    pub results: ResultsArgs,
}

pub fn run(args: Args) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let (root, spec) = target::resolve(&args.target, &cwd)?;
    let config = crate::cli::config(&root)?;
    let reports = args.results.reports(&cwd)?;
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
