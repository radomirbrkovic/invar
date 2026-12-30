//! `invar test-plan check`: the one state the writer of the tests may start from (§5.4).

use std::fmt;
use std::path::PathBuf;

use crate::diagnostics::Diagnostics;
use crate::format::plan::Plan;
use crate::format::test_plan::{Source, Status, TestPlan};

use super::validate::{against_source, read_plan};
use super::{Paths, Prior, Problems, classify, stored};

/// A test plan that passed.
#[derive(Debug)]
pub struct Passed {
    pub plan: TestPlan,
    pub by: String,
    pub at: String,
    pub checksum: String,
    /// `source.ref`.
    pub source: Source,
    /// `source.md`.
    pub source_plan: Plan,
}

#[derive(Debug)]
pub enum Refusal {
    /// The test plan or its source pair is not valid in form, or they disagree.
    Invalid(Problems),
    /// The source pair holds, and is another Plan than the one the test plan names
    /// (§5.4, *from 1.3.0*).
    Stale {
        path: PathBuf,
        ticket: String,
        approved: bool,
        named: Box<Source>,
        stored: Box<Source>,
    },
    Draft {
        path: PathBuf,
    },
    Unrecorded {
        path: PathBuf,
        missing: Vec<&'static str>,
    },
    Changed {
        path: PathBuf,
        by: String,
        at: String,
        recorded: String,
        current: String,
    },
}

/// How `check` classifies a test plan: the state a viewer shows (`test-plan-render.md`
/// §4.1). One classification, `check`'s, never a second one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Approved,
    Draft,
    Unrecorded,
    Changed,
    Stale,
    Invalid,
}

impl State {
    /// What `check` says of `result`.
    pub fn of(result: &Result<Passed, Refusal>) -> Self {
        match result {
            Ok(_) => Self::Approved,
            Err(Refusal::Draft { .. }) => Self::Draft,
            Err(Refusal::Unrecorded { .. }) => Self::Unrecorded,
            Err(Refusal::Changed { .. }) => Self::Changed,
            Err(Refusal::Stale { .. }) => Self::Stale,
            Err(Refusal::Invalid(_)) => Self::Invalid,
        }
    }

    /// The words of `test-plan-render.md` §4.1.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Draft => "draft",
            Self::Unrecorded => "approved without its values",
            Self::Changed => "changed after approval",
            Self::Stale => "stale source",
            Self::Invalid => "invalid",
        }
    }
}

/// Check the test plan of `paths` (§5.4). It does not apply §8 again (D-12).
pub fn check(paths: &Paths) -> Result<Passed, Refusal> {
    let mut problems = Problems::default();
    let (plan, _) = read_plan(paths, &mut problems);
    let stored = stored::load(paths, &mut problems);
    if let (Some(plan), Some(stored)) = (&plan, &stored)
        && problems.is_empty()
        && plan.header().source.checksum != stored.source.checksum
    {
        return Err(Refusal::Stale {
            path: paths.test_plan.clone(),
            ticket: paths.ticket.clone(),
            approved: plan.header().status == Status::Approved,
            named: Box::new(plan.header().source.clone()),
            stored: Box::new(stored.source.clone()),
        });
    }
    if let (Some(plan), Some(stored)) = (&plan, &stored) {
        let mut found = Diagnostics::new();
        against_source(plan, stored, &mut found);
        problems.add(&paths.test_plan, found);
    }
    let (Some(plan), Some(stored), true) = (plan, stored, problems.is_empty()) else {
        return Err(Refusal::Invalid(problems));
    };
    let current = plan.approval_digest();
    match classify(plan.header(), &current) {
        Prior::Current { by, at } => Ok(Passed {
            checksum: current,
            plan,
            by,
            at,
            source: stored.source,
            source_plan: stored.plan,
        }),
        Prior::Draft => Err(Refusal::Draft {
            path: paths.test_plan.clone(),
        }),
        Prior::Unrecorded { missing } => Err(Refusal::Unrecorded {
            path: paths.test_plan.clone(),
            missing,
        }),
        Prior::Changed { by, at, recorded } => Err(Refusal::Changed {
            path: paths.test_plan.clone(),
            by,
            at,
            recorded,
            current,
        }),
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(problems) => {
                let count = problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "the test plan cannot be checked ({count} {noun}): fix every problem listed \
                     above — `invar test-plan validate` checks them"
                )
            }
            Self::Stale {
                path,
                ticket,
                approved,
                named,
                stored,
            } => {
                let pair = |source: &Source| {
                    format!(
                        "{} ({}#{} at {})",
                        source.checksum, source.repository, source.pr, source.commit
                    )
                };
                if *approved {
                    write!(
                        f,
                        "{}: stale source — the test plan was approved for the Plan {}, and the \
                         stored Plan is {}. See what changed with `invar test-plan diff \
                         {ticket}`; to test the new Plan, run `/invar:test-plan {ticket} <PR \
                         link> --refresh` (test-plan.md §5.4, §16)",
                        path.display(),
                        pair(named),
                        pair(stored)
                    )
                } else {
                    write!(
                        f,
                        "{}: stale source — the test plan is a draft written for the Plan {}, \
                         and the stored Plan is {}. The test-designer updates it from `invar \
                         test-plan diff {ticket}`, and the tester approves it again \
                         (test-plan.md §5.4, §16)",
                        path.display(),
                        pair(named),
                        pair(stored)
                    )
                }
            }
            Self::Draft { path } => write!(
                f,
                "{}: the test plan is a draft. Tests are written from an approved test plan: \
                 the tester approves it with `invar test-plan approve` (test-plan.md §5.3)",
                path.display()
            ),
            Self::Unrecorded { path, missing } => write!(
                f,
                "{}: the header says `Status: approved`, but {} {} empty, so no `invar \
                 test-plan approve` recorded this approval (test-plan.md §5.1)",
                path.display(),
                missing
                    .iter()
                    .map(|key| format!("`{key}`"))
                    .collect::<Vec<_>>()
                    .join(" and "),
                if missing.len() == 1 { "is" } else { "are" }
            ),
            Self::Changed {
                path,
                by,
                at,
                recorded,
                current,
            } => write!(
                f,
                "{}: the test plan changed after {by} approved it on {at} (approved \
                 {recorded}, now {current}). Its body or its `Source-` lines are not what was \
                 approved; the tester approves it again with `invar test-plan approve \
                 --reapprove` (test-plan.md §5.3)",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Refusal {}
