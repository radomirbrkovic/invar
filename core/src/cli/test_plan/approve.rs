//! `invar test-plan approve <TICKET> [--reapprove]`: the tester's gate (test-plan.md §5.3).

use anyhow::Result;

use crate::git;
use crate::test_plan::Prior;
use crate::test_plan::approve::{ApproveError, Decision, prepare};

use super::{locate, print_problems, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket whose test plan to approve: `.invar/tests/<TICKET>/test-plan.md`.
    pub ticket: String,

    /// Approve again a test plan that was approved and has changed since, or whose
    /// approval no `invar test-plan approve` recorded.
    #[arg(long)]
    pub reapprove: bool,

    /// Report as `/invar:test-approve` needs it: a refusal is printed on stdout as
    /// `error: …`, and the exit code is 0.
    ///
    /// A skill's shell block that exits non-zero is dropped by Claude Code with its
    /// output, so the refusal would never reach the tester.
    #[arg(long)]
    pub skill: bool,
}

pub fn run(args: Args) -> Result<()> {
    let skill = args.skill;
    crate::cli::for_skill(skill, approve(args))
}

fn approve(args: Args) -> Result<()> {
    let (root, cwd, paths) = locate(&args.ticket)?;
    let config = crate::cli::config(&root)?;

    let pending = match prepare(&root, &config, &paths, args.reapprove) {
        Ok(Decision::Approve(pending)) => pending,
        Ok(Decision::AlreadyApproved { path, by, at }) => {
            // The line `plan approve` prints in the same case (test-plan.md §5.3).
            println!(
                "already approved: {} — by {by} on {at}, and the body is unchanged; \
                 nothing to do",
                target::shown(&path, &cwd)
            );
            return Ok(());
        }
        Err(ApproveError::Invalid(report)) => {
            print_problems(&report.problems, &cwd);
            print_problems(&report.warnings, &cwd);
            return Err(ApproveError::Invalid(report).into());
        }
        Err(err) => return Err(err.into()),
    };

    // Read before anything is shown: a missing name is known now (§5.3 step 3). The
    // date and the time are one moment, git's committer clock (D-25).
    let by = git::user_name(root.path())?;
    let now = git::now(root.path())?;
    let (at, time) = (now.local_date(), now.utc_time());
    pending.check_values(&by, &at, &time)?;

    let shown = target::shown(pending.path(), &cwd);
    match pending.replaces() {
        Some(Prior::Changed { by, at, .. }) => {
            println!("re-approving: the test plan changed after {by} approved it on {at}\n")
        }
        Some(Prior::Current { by, at }) => {
            println!("re-approving: {by} approved it on {at}, and this replaces that\n")
        }
        Some(Prior::Unrecorded { .. }) => println!(
            "re-approving: the earlier approval was not recorded by `invar test-plan approve`\n"
        ),
        Some(Prior::Draft) | None => {}
    }
    println!(
        "Test cases of {} ({shown}) — the tests will be written from these:\n",
        paths.ticket
    );
    for line in pending.plan().table().lines() {
        println!("  {line}");
    }
    println!();
    println!("Coverage of the source Plan:\n");
    for line in pending.coverage_lines() {
        println!("  {line}");
    }
    println!();

    let checksum = pending.checksum().to_owned();
    pending.commit(&by, &at, &time)?;
    println!("approved: {shown}");
    println!("  Approved-by: {by}");
    println!("  Approved-at: {at}");
    println!(
        "  Approved-time: {time} (UTC; a test report made before it is stale for \
         `invar test-plan results`)"
    );
    println!("  Approved-checksum: {checksum}");
    Ok(())
}
