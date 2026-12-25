//! `invar test-plan approve`: the tester's gate (§5.3).

use std::fmt;
use std::path::PathBuf;

use crate::diagnostics::Diagnostics;
use crate::format::config::Config;
use crate::format::test_plan::exclusion::{KINDS, kind_of};
use crate::format::test_plan::{PlanRef, Question, RowId, TestPlan};
use crate::fs::ProjectRoot;

use super::coverage::{Standing, standings};
use super::validate::{Report, exclusions, validate};
use super::{Paths, Prior, Problems, classify, read_text};

/// What `prepare` decided.
#[derive(Debug)]
pub enum Decision {
    /// Approved, and unchanged since: nothing to do.
    AlreadyApproved {
        path: PathBuf,
        by: String,
        at: String,
    },
    Approve(Box<Pending>),
}

/// An approval ready to be shown and written.
#[derive(Debug)]
pub struct Pending {
    path: PathBuf,
    /// The file as it was read, to refuse a write over a change made after it was shown.
    text: String,
    plan: TestPlan,
    checksum: String,
    standings: Vec<(PlanRef, Standing)>,
    replaces: Option<Prior>,
    /// How many unanswered questions the tester accepted, when more than none.
    accepted: Option<u32>,
    /// `--accept-open-questions` was given, and no question was unanswered.
    nothing_to_accept: bool,
}

/// Validate, compare with an earlier approval, then the open questions (§5.3 steps 1, 2
/// and 2a). An unanswered question refuses the approval unless `accept`.
pub fn prepare(
    root: &ProjectRoot,
    config: &Config,
    paths: &Paths,
    reapprove: bool,
    accept: bool,
) -> Result<Decision, ApproveError> {
    let report = validate(root, config, paths);
    if !report.is_valid() {
        return Err(ApproveError::Invalid(Box::new(report)));
    }
    let (Some(plan), Some(stored), Some(text)) = (report.plan, report.stored, report.text) else {
        unreachable!("a valid report holds the test plan, its source and its text");
    };
    let checksum = plan.approval_digest();
    let prior = classify(plan.header(), &checksum);
    let replaces = match prior {
        Prior::Draft => None,
        Prior::Current { by, at } if !reapprove => {
            return Ok(Decision::AlreadyApproved {
                path: paths.test_plan.clone(),
                by,
                at,
            });
        }
        other @ (Prior::Changed { .. } | Prior::Unrecorded { .. }) if !reapprove => {
            return Err(ApproveError::NeedsReapprove {
                path: paths.test_plan.clone(),
                prior: other,
                current: checksum,
            });
        }
        other => Some(other),
    };
    // A new approval holds every reason to its kind, also one approved before 1.6.0, for
    // which `validate` only warns (§5.3 step 2, D-31).
    if replaces.is_some() {
        let mut kinds = Diagnostics::new();
        exclusions(&plan, Some(&stored.plan), &mut kinds);
        if !kinds.is_empty() {
            let mut problems = Problems::default();
            problems.add(&paths.test_plan, kinds);
            return Err(ApproveError::Reasons(Box::new(Report {
                problems,
                warnings: Problems::default(),
                plan: None,
                stored: None,
                text: None,
            })));
        }
    }
    let unanswered = plan.questions().iter().filter(|q| !q.answered()).count();
    if unanswered > 0 && !accept {
        return Err(ApproveError::OpenQuestions {
            path: paths.test_plan.clone(),
            ticket: paths.ticket.clone(),
            questions: plan.questions().to_vec(),
        });
    }
    let accepted = u32::try_from(unanswered).ok().filter(|count| *count > 0);
    let standings = standings(&plan, &stored.plan.criteria());
    Ok(Decision::Approve(Box::new(Pending {
        path: paths.test_plan.clone(),
        text,
        plan,
        checksum,
        standings,
        replaces,
        accepted,
        nothing_to_accept: accept && unanswered == 0,
    })))
}

impl Pending {
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn plan(&self) -> &TestPlan {
        &self.plan
    }

    pub fn checksum(&self) -> &str {
        &self.checksum
    }

    /// The questions of `## Open questions`, answered or not (§6.7).
    pub fn questions(&self) -> &[Question] {
        self.plan.questions()
    }

    /// How many unanswered questions this approval accepts, when more than none.
    pub fn accepted(&self) -> Option<u32> {
        self.accepted
    }

    /// `--accept-open-questions` was given, and there was nothing to accept.
    pub fn nothing_to_accept(&self) -> bool {
        self.nothing_to_accept
    }

    /// The earlier approval this one replaces, with `--reapprove`.
    pub fn replaces(&self) -> Option<&Prior> {
        self.replaces.as_ref()
    }

    /// One line per criterion, case and transition of the source Plan, in Plan order,
    /// with what covers it or the reason it is excluded (§5.3 step 4).
    pub fn coverage_lines(&self) -> Vec<String> {
        let width = self
            .standings
            .iter()
            .map(|(id, _)| id.to_string().len())
            .max()
            .unwrap_or(0);
        self.standings
            .iter()
            .map(|(id, standing)| {
                let id = format!("{:width$}", id.to_string());
                match standing {
                    Standing::Covered(by) => format!("{id}  {}", by.join(", ")),
                    Standing::Excluded(reason) => format!("{id}  excluded: {reason}"),
                    // `prepare` refuses a test plan that leaves an id neither.
                    Standing::Neither => format!("{id}  NOT COVERED"),
                }
            })
            .collect()
    }

    /// `Coverage: <n> ids covered, <m> excluded (<k> <kind>, …)`: the ids of the source Plan
    /// by how they stand, the excluded ones by the kind of their reason, in the order of
    /// the list (§5.3 step 4, *from 1.6.0*).
    pub fn coverage_summary(&self) -> String {
        let covered = self
            .standings
            .iter()
            .filter(|(_, standing)| matches!(standing, Standing::Covered(_)))
            .count();
        let reasons: Vec<&str> = self
            .standings
            .iter()
            .filter_map(|(_, standing)| match standing {
                Standing::Excluded(reason) => Some(reason.as_str()),
                _ => None,
            })
            .collect();
        let ids = if covered == 1 { "id" } else { "ids" };
        let mut line = format!(
            "Coverage: {covered} {ids} covered, {} excluded",
            reasons.len()
        );
        let by_kind: Vec<String> = KINDS
            .iter()
            .filter_map(|kind| {
                let count = reasons
                    .iter()
                    .filter(|reason| kind_of(reason).ok() == Some(*kind))
                    .count();
                (count > 0).then(|| format!("{count} {kind}"))
            })
            .collect();
        if !by_kind.is_empty() {
            line.push_str(&format!(" ({})", by_kind.join(", ")));
        }
        line
    }

    /// Whether the table has no test case: only rows with id `-` and retired rows (§5.3,
    /// *from 1.6.0*).
    pub fn has_no_test_case(&self) -> bool {
        !self
            .plan
            .rows()
            .iter()
            .any(|row| matches!(row.id, RowId::Test(_)))
    }

    /// Check the approver, the date and the time before anything is shown.
    pub fn check_values(&self, by: &str, at: &str, time: &str) -> Result<(), ApproveError> {
        self.plan
            .clone()
            .approve(by, at, time, self.accepted, &self.checksum)
            .map_err(ApproveError::Unwritable)
    }

    /// Write the approval (§5.3 step 5), refused if the file changed after it was read.
    pub fn commit(mut self, by: &str, at: &str, time: &str) -> Result<TestPlan, ApproveError> {
        let now = read_text(&self.path).map_err(|err| ApproveError::Write {
            path: self.path.clone(),
            reason: err.to_string(),
        })?;
        if now != self.text {
            return Err(ApproveError::ChangedMeanwhile { path: self.path });
        }
        self.plan
            .approve(by, at, time, self.accepted, &self.checksum)
            .map_err(ApproveError::Unwritable)?;
        self.plan
            .write(&self.path)
            .map_err(|err| ApproveError::Write {
                path: self.path.clone(),
                reason: err.to_string(),
            })?;
        let written = read_text(&self.path)
            .ok()
            .and_then(|text| TestPlan::parse(&text).ok());
        match written {
            Some(read)
                if read.body() == self.plan.body()
                    && read.approval_digest() == self.checksum
                    && read.header() == self.plan.header() =>
            {
                Ok(read)
            }
            _ => Err(ApproveError::NotPreserved { path: self.path }),
        }
    }
}

#[derive(Debug)]
pub enum ApproveError {
    /// `test-plan validate` does not pass. The report says why.
    Invalid(Box<Report>),
    /// A reapproval of a test plan approved before 1.6.0 whose reasons do not hold §6.5's
    /// kinds (D-31). The report says which.
    Reasons(Box<Report>),
    /// Approved, and the approval no longer holds: `--reapprove` is required.
    NeedsReapprove {
        path: PathBuf,
        prior: Prior,
        current: String,
    },
    /// A question of `## Open questions` has no answer, and they were not accepted
    /// (§5.3 step 2a, *from 1.5.0*).
    OpenQuestions {
        path: PathBuf,
        ticket: String,
        questions: Vec<Question>,
    },
    ChangedMeanwhile {
        path: PathBuf,
    },
    Unwritable(String),
    Write {
        path: PathBuf,
        reason: String,
    },
    NotPreserved {
        path: PathBuf,
    },
}

impl fmt::Display for ApproveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(report) => {
                let count = report.problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "the test plan is not valid ({count} {noun}), so it cannot be approved; fix \
                     every problem listed above — `invar test-plan validate` checks them — then \
                     approve again"
                )
            }
            Self::Reasons(report) => {
                let count = report.problems.len();
                let noun = if count == 1 {
                    "reason does"
                } else {
                    "reasons do"
                };
                write!(
                    f,
                    "{count} {noun} not hold the kinds of test-plan.md §6.5, so nothing was \
                     approved: the test plan was approved before reasons had kinds, and a new \
                     approval holds it to them (D-31). Give each reason listed above its kind, \
                     then approve again with `--reapprove`"
                )
            }
            Self::NeedsReapprove {
                path,
                prior,
                current,
            } => {
                write!(f, "{}: ", path.display())?;
                match prior {
                    Prior::Changed { by, at, recorded } => write!(
                        f,
                        "the test plan changed after {by} approved it on {at} (approved \
                         {recorded}, now {current}). An approval covers what was read, so it is \
                         not renewed silently: read the test plan again, then approve it with \
                         `--reapprove`"
                    ),
                    Prior::Unrecorded { missing } => write!(
                        f,
                        "the header says `Status: approved`, but {} {} empty, so no `invar \
                         test-plan approve` recorded this approval (test-plan.md §5.1). Read the \
                         test plan, then approve it with `--reapprove` to record a real approval",
                        missing
                            .iter()
                            .map(|key| format!("`{key}`"))
                            .collect::<Vec<_>>()
                            .join(" and "),
                        if missing.len() == 1 { "is" } else { "are" }
                    ),
                    Prior::Draft | Prior::Current { .. } => {
                        write!(f, "cannot be approved in its current state")
                    }
                }
            }
            Self::OpenQuestions {
                path,
                ticket,
                questions,
            } => {
                let count = questions.iter().filter(|q| !q.answered()).count();
                let (noun, has) = if count == 1 {
                    ("open question has", "it")
                } else {
                    ("open questions have", "each")
                };
                write!(
                    f,
                    "{}: {count} {noun} no answer, so nothing was approved: the tests would be \
                     written on an assumption nobody confirmed. Answer {has} in the file after \
                     `A:` (test-plan.md §6.7) and approve again, or accept the assumptions as \
                     they stand with `invar test-plan approve {ticket} --accept-open-questions`",
                    path.display()
                )
            }
            Self::ChangedMeanwhile { path } => write!(
                f,
                "{} changed while it was being approved, so the table shown may not be the one \
                 in the file; nothing was written — approve again",
                path.display()
            ),
            Self::Unwritable(reason) => write!(f, "cannot record the approval: {reason}"),
            Self::Write { path, reason } => write!(f, "cannot write {}: {reason}", path.display()),
            Self::NotPreserved { path } => write!(
                f,
                "{} does not read back as written; check the file before using it — this is a \
                 bug in invar, please report it",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ApproveError {}
