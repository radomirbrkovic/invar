//! `invar test-plan approve <TICKET> [--reapprove]`: the tester's gate (test-plan.md §5.3).

use anyhow::Result;

use crate::format::test_plan::Question;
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

    /// Approve though a question of `## Open questions` has no answer: the tests are then
    /// written on what the test plan assumed. Records how many were accepted.
    #[arg(long)]
    pub accept_open_questions: bool,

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

    let pending = match prepare(
        &root,
        &config,
        &paths,
        args.reapprove,
        args.accept_open_questions,
    ) {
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
        Err(err @ ApproveError::OpenQuestions { .. }) => {
            if let ApproveError::OpenQuestions { questions, .. } = &err {
                print_questions(
                    &paths.ticket,
                    &target::shown(&paths.test_plan, &cwd),
                    questions,
                );
            }
            return Err(err.into());
        }
        Err(ApproveError::Invalid(report)) => {
            print_problems(&report.problems, &cwd);
            print_problems(&report.warnings, &cwd);
            return Err(ApproveError::Invalid(report).into());
        }
        Err(ApproveError::Reasons(report)) => {
            print_problems(&report.problems, &cwd);
            return Err(ApproveError::Reasons(report).into());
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
    println!("{}\n", pending.coverage_summary());

    print_questions(&paths.ticket, &shown, pending.questions());
    if pending.nothing_to_accept() {
        println!(
            "note: no open question is unanswered; `--accept-open-questions` accepts nothing\n"
        );
    }
    if pending.has_no_test_case() {
        println!(
            "warning: {} has no test case: every id of the Plan is excluded, so no end-to-end \
             test will be written or run for it\n",
            paths.ticket
        );
    }

    let checksum = pending.checksum().to_owned();
    let accepted = pending.accepted();
    pending.commit(&by, &at, &time)?;
    match accepted {
        Some(count) => println!(
            "approved: {shown}, with {count} open {} accepted unanswered: the tests are \
             written on what it assumes",
            if count == 1 { "question" } else { "questions" }
        ),
        None => println!("approved: {shown}"),
    }
    println!("  Approved-by: {by}");
    println!("  Approved-at: {at}");
    println!(
        "  Approved-time: {time} (UTC; a test report made before it is stale for \
         `invar test-plan results`)"
    );
    if let Some(count) = accepted {
        println!("  Accepted-open-questions: {count}");
    }
    println!("  Approved-checksum: {checksum}");
    Ok(())
}

/// Every open question, answered or not, with where it is (test-plan.md §5.3 step 2a).
/// Nothing when there is none.
fn print_questions(ticket: &str, shown: &str, questions: &[Question]) {
    if questions.is_empty() {
        return;
    }
    let unanswered = questions.iter().filter(|q| !q.answered()).count();
    println!(
        "Open questions of {ticket} ({}, {unanswered} unanswered):\n",
        questions.len()
    );
    let width = questions
        .iter()
        .map(|q| q.line.to_string().len())
        .max()
        .unwrap_or(0);
    for question in questions {
        let state = if question.answered() {
            "answered  "
        } else {
            "unanswered"
        };
        println!(
            "  {shown}:{:<width$}  {state}  {}",
            question.line, question.text
        );
    }
    println!();
}
