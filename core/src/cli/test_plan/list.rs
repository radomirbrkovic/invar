//! `invar test-plan list --json` (`contracts/formats/test-plan-render.md` §8): the test
//! plans of a test repository, each with its state, and whether `invar.yaml` has a usable
//! `tests` section.

use anyhow::Result;

use crate::fs;
use crate::test_plan::render::{list, to_json};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Print the list as JSON (test-plan-render.md §8). Required: it is the only form.
    #[arg(long, required = true)]
    pub json: bool,
}

pub fn run(_args: Args) -> Result<()> {
    let root = fs::project_root()?;
    let config = crate::cli::config(&root)?;
    print!("{}", to_json(&list(&root, &config)));
    Ok(())
}
