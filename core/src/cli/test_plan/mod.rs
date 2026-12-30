//! `invar test-plan …`: the test plan of one ticket, in a test repository
//! (`contracts/formats/test-plan.md`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context as _, Result};
use clap::Subcommand;

use crate::format::test_plan::TestPlan;
use crate::fs::{self, ProjectRoot};
use crate::test_plan::{Paths, Problems};

use super::plan::target;

mod approve;
mod check;
mod diff;
mod done;
mod list;
mod render;
mod results;
mod source;
mod validate;

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Store the approved Plan a test plan is written from: `source.md` and `source.ref`
    /// in `.invar/tests/<TICKET>/`.
    ///
    /// The skill fetches the Plan from the application's pull request; this checks it
    /// and stores it, byte for byte, with where it was read. The Plan must be approved
    /// and unchanged since, and be the ticket's. Under an approved test plan only the
    /// pair its `Source-` lines name is stored, to restore a missing or damaged one; any
    /// other is refused, naming both checksums, unless `--refresh` is given: then the test
    /// plan returns to draft, keeping its `Source-` lines, and the new Plan is stored.
    /// Prints `stored`, `unchanged`, `restored`, `refreshed`, or `replaced` with the
    /// earlier checksum and the new one; then `previous: …` when the test plan was written
    /// for another Plan than the stored one.
    Source(source::Args),

    /// Check a test plan: its form, its source files, its values against the `tests`
    /// lists of invar.yaml, and that every criterion, case and transition of the source
    /// Plan is covered or excluded (test-plan.md §7, §8, §13).
    ///
    /// Every problem is reported in one run, each as `path:line: what to change`. A
    /// `test` path that names no file is a warning, which refuses nothing. Exits
    /// non-zero when the test plan is invalid.
    Validate(validate::Args),

    /// Approve a test plan: the tester's gate.
    ///
    /// Validates it, prints its table of test cases and, for each criterion, case and
    /// transition of the source Plan, the test cases that cover it or why it is
    /// excluded, then sets `Status: approved` and records `Approved-by` (`git config
    /// user.name`), `Approved-at` (today) and `Approved-checksum` (the digest of the
    /// `Source-` lines and the body). Only those four values change.
    ///
    /// An approved test plan that changed since is refused unless `--reapprove` is
    /// given; one that is unchanged is left as it is. Writes no signature and commits
    /// nothing. The tester's command, from a terminal. No agent runs it.
    Approve(approve::Args),

    /// Check that a test plan is approved and unchanged since, and that its source Plan
    /// still holds: the gate before any test is written.
    ///
    /// Prints `ok: <path> — approved by <name> on <date>, unchanged since (<checksum>);
    /// source <repository>#<pr> at <commit>`, then the test plan's body as written.
    /// Refuses a draft, a test plan changed after approval, an approval no `invar
    /// test-plan approve` recorded, and a source pair that does not hold. Exits non-zero
    /// on refusal.
    Check(check::Args),

    /// Say, for each test case of an approved test plan, whether its test passed in your
    /// own JUnit reports (test-plan.md §15).
    ///
    /// First everything `check` requires. Then a test is matched to the row `T<n>` by its
    /// name: it names the ticket, exactly one test case id, and the row's `covers` in its
    /// last bracket, as in `SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]`. Prints
    /// a line per test case: `passed`, `failed`, `not run (skipped)`, `not run (no test)`
    /// or `several`. Tests of the ticket that no row counts are notes on stderr. Exits 0
    /// when every test case passed, 1 otherwise; a refusal is an `error:` on stderr.
    Results(results::Args),

    /// Close a ticket's test plan: delete `test-plan.md`, `source.md`, `source.ref` and
    /// `changes.txt` of `.invar/tests/<TICKET>/`, stage the deletion, and commit it when a
    /// flag or `done.commit` says so (test-plan.md §17). The tests stay.
    ///
    /// The tester's command, when the tests are written, committed and reviewed. First
    /// everything `check` requires; then the last commit must hold the test plan as it is
    /// now, since git is where it stays readable; and with `--results`, every test case
    /// must have passed, by the rules of `results`. A refusal deletes nothing. Prints the
    /// table of test cases and the coverage, as `approve` does. Any other file in the
    /// directory is kept, and named. For a ticket with no test plan, it removes the Plan that
    /// `source` stored, when there is one. No agent runs it.
    Done(done::Args),

    /// Say what changed in the Plan since the test plan was written for it: by id, the
    /// criteria, case rows and transitions added, removed or changed, each with the test
    /// cases that cover it or the `-` row that excludes it (test-plan.md §16).
    ///
    /// The previous Plan is `--previous`, fetched at the test plan's `Source-commit`, and
    /// is used only when its `Approved-checksum` is the test plan's `Source-checksum`.
    /// Without it, `changes.txt` written for the stored Plan is printed, or the Plan is
    /// looked for in this repository's history. Writes what it found to
    /// `.invar/tests/<TICKET>/changes.txt`. Exits 0 whatever changed; a refusal is an
    /// `error:` on stderr.
    Diff(diff::Args),

    /// List the test plans under `.invar/tests/` as JSON, each with its ticket, path, state
    /// and number of problems, and whether invar.yaml has a usable `tests` section
    /// (test-plan-render.md §8). For viewers, such as the VS Code extension.
    List(list::Args),

    /// Describe a test plan as JSON, for viewers such as the VS Code extension
    /// (test-plan-render.md): its state as `check` classifies it, its rows, its source, the
    /// problems `validate` reports, the file and line of each test case's title, and, with
    /// `--results`, each test case's result as `results` reads it.
    ///
    /// Exits 0 whatever the state and the results; refuses only a ticket that is not one, a
    /// missing or unreadable test plan, and a report that cannot be read.
    Render(render::Args),
}

pub fn run(command: Command) -> Result<ExitCode> {
    match command {
        Command::Source(args) => source::run(args).map(|()| ExitCode::SUCCESS),
        Command::Validate(args) => validate::run(args).map(|()| ExitCode::SUCCESS),
        Command::Approve(args) => approve::run(args).map(|()| ExitCode::SUCCESS),
        Command::Check(args) => check::run(args).map(|()| ExitCode::SUCCESS),
        Command::Results(args) => results::run(args),
        Command::Done(args) => done::run(args).map(|()| ExitCode::SUCCESS),
        Command::Diff(args) => diff::run(args).map(|()| ExitCode::SUCCESS),
        Command::List(args) => list::run(args).map(|()| ExitCode::SUCCESS),
        Command::Render(args) => render::run(args).map(|()| ExitCode::SUCCESS),
    }
}

/// The project root, the current directory, and the files of `ticket`.
fn locate(ticket: &str) -> Result<(ProjectRoot, PathBuf, Paths)> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let root = fs::project_root()?;
    let paths = Paths::of(&root, ticket)?;
    Ok((root, cwd, paths))
}

/// One `<path>:<line>: …` line per problem, each path as the developer would type it.
fn print_problems(problems: &Problems, cwd: &Path) {
    print!("{}", problems.render(|path| target::shown(path, cwd)));
}

/// `heading`, the table of test cases, then what covers each id of the source Plan: what
/// `approve` and `done` show the tester (test-plan.md §5.3 step 4, §17).
fn print_test_plan(heading: &str, plan: &TestPlan, coverage: &[String], summary: &str) {
    println!("{heading}\n");
    for line in plan.table().lines() {
        println!("  {line}");
    }
    println!();
    println!("Coverage of the source Plan:\n");
    for line in coverage {
        println!("  {line}");
    }
    println!();
    println!("{summary}\n");
}
