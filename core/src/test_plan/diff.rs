//! `invar test-plan diff`: what changed in the Plan between the one a test plan was
//! written for and the one stored beside it (§16).
//!
//! The previous Plan is never kept in the test repository: the skill fetches it from
//! the application's history, or the core finds it in the test repository's own (D-20).
//! Either way it is used only when its `Approved-checksum` is the one the test plan's
//! `Source-checksum` names, so the comparison is always with exactly that Plan.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostics;
use crate::format::header::write_atomically;
use crate::format::plan::{Criterion, Plan};
use crate::format::test_plan::{Part, PlanRef, Source, TestPlan};
use crate::fs::ProjectRoot;
use crate::gate::approval::{self, Prior};
use crate::git;

use super::coverage::{Standing, standing_of};
use super::validate::read_plan;
use super::{Paths, Problems, ReadError, read_text, stored};

/// What `diff` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Compared, and written to `changes.txt`: the text printed.
    Compared(String),
    /// `changes.txt`, as written, for the Plan stored now (§16.3).
    Recorded(String),
    /// The test plan names the stored Plan, and no `changes.txt` is for it.
    Same { checksum: String },
    /// The Plan the test plan names is neither given nor in the test repository's
    /// history (§16.2).
    NotAvailable { named: Source, stored: Source },
}

/// Where the previous Plan came from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum From {
    /// `--previous`: a path outside the repository, not worth recording.
    File,
    Git(String),
}

/// What changed in the Plan of `paths` (§16). `previous` is the Plan the test plan was
/// written for, as the skill fetched it; without it, `changes.txt` or the test
/// repository's history.
pub fn diff(
    root: &ProjectRoot,
    paths: &Paths,
    previous: Option<&Path>,
) -> Result<Outcome, DiffError> {
    let mut problems = Problems::default();
    let Some(stored) = stored::load(paths, &mut problems) else {
        return Err(DiffError::Invalid(problems));
    };
    let new = stored.source.clone();
    if previous.is_none()
        && let Some(recorded) = recorded(paths, &new.checksum)
    {
        return Ok(Outcome::Recorded(recorded));
    }
    let (plan, _) = read_plan(paths, &mut problems);
    let Some(plan) = plan else {
        return Err(DiffError::Invalid(problems));
    };
    let named = plan.header().source.clone();
    if named.checksum == new.checksum {
        return Ok(Outcome::Same {
            checksum: new.checksum,
        });
    }
    let (old_plan, from) = match previous {
        Some(path) => (given(path, &paths.ticket, &named.checksum)?, From::File),
        None => match in_history(root, paths, &named.checksum) {
            Some((plan, rev)) => (plan, From::Git(rev)),
            None => return Ok(Outcome::NotAvailable { named, stored: new }),
        },
    };
    let text = render(
        &paths.ticket,
        &named,
        &new,
        &from,
        &changes(&old_plan.criteria(), &stored.plan.criteria()),
        &plan,
    );
    write_atomically(&paths.changes, &text).map_err(|source| DiffError::Write {
        path: paths.changes.clone(),
        source,
    })?;
    Ok(Outcome::Compared(text))
}

/// `changes.txt`, when its first line names `checksum` after its arrow (§16.3).
fn recorded(paths: &Paths, checksum: &str) -> Option<String> {
    let text = read_text(&paths.changes).ok()?;
    (target(&text) == Some(checksum)).then_some(text)
}

/// The checksum after ` → ` on the first line of `changes.txt`.
pub fn target(text: &str) -> Option<&str> {
    let first = text.lines().next()?.strip_prefix("diff: ")?;
    first.split_once(" → ")?.1.split_whitespace().next()
}

/// The previous Plan the skill passed: a Plan of the ticket, approved, its checksum
/// holding, and the one the test plan names (§16.2).
fn given(path: &Path, ticket: &str, named: &str) -> Result<Plan, DiffError> {
    let text = read_text(path).map_err(DiffError::Unreadable)?;
    let plan = Plan::parse(&text).map_err(|problems| DiffError::NotAPlan {
        path: path.to_owned(),
        problems,
    })?;
    if plan.header().ticket != ticket {
        return Err(DiffError::OtherTicket {
            path: path.to_owned(),
            found: plan.header().ticket.clone(),
            wanted: ticket.to_owned(),
        });
    }
    match approval::classify(plan.header(), &approval::current_digest(&plan)) {
        Prior::Current { .. } => {}
        prior => {
            return Err(DiffError::NotApproved {
                path: path.to_owned(),
                prior,
            });
        }
    }
    let checksum = plan.header().approved_checksum.clone().unwrap_or_default();
    if checksum != named {
        return Err(DiffError::NotNamed {
            path: path.to_owned(),
            found: checksum,
            named: named.to_owned(),
        });
    }
    Ok(plan)
}

/// The newest `source.md` in the test repository's history whose checksum is `named`
/// and holds (§16.2). Any failure of git is no Plan: the answer is then "not available",
/// never a guess.
fn in_history(root: &ProjectRoot, paths: &Paths, named: &str) -> Option<(Plan, String)> {
    let relative = paths.source.strip_prefix(root.path()).ok()?;
    let relative = relative.to_str()?.replace('\\', "/");
    let revs = git::history_of(root.path(), &relative).ok()?;
    revs.into_iter().find_map(|rev| {
        let bytes = git::file_at(root.path(), &rev, &relative).ok()??;
        let text = String::from_utf8(bytes).ok()?;
        let plan = Plan::parse(&text).ok()?;
        let holds = matches!(
            approval::classify(plan.header(), &approval::current_digest(&plan)),
            Prior::Current { .. }
        );
        (holds
            && plan.header().ticket == paths.ticket
            && plan.header().approved_checksum.as_deref() == Some(named))
        .then_some((plan, rev))
    })
}

/// How one id changed (§16.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Changed { was: String, now: String },
    Added { now: String },
    Removed { was: String },
}

/// Every id whose text differs, in id order (§16.4).
pub fn changes(old: &[Criterion], new: &[Criterion]) -> Vec<(PlanRef, Change)> {
    let (old, new) = (texts(old), texts(new));
    let mut ids: Vec<&PlanRef> = old.keys().chain(new.keys()).collect();
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .filter_map(|id| {
            let change = match (old.get(id), new.get(id)) {
                (Some(was), Some(now)) if was == now => return None,
                (Some(was), Some(now)) => Change::Changed {
                    was: was.clone(),
                    now: now.clone(),
                },
                (None, Some(now)) => Change::Added { now: now.clone() },
                (Some(was), None) => Change::Removed { was: was.clone() },
                (None, None) => return None,
            };
            Some((*id, change))
        })
        .collect()
}

/// Whitespace runs as one space, none around (§16.4).
fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of every id of a Plan, as §16.4 compares it.
fn texts(criteria: &[Criterion]) -> BTreeMap<PlanRef, String> {
    let number = |id: &str, letter: &str| id.strip_prefix(letter).and_then(|n| n.parse().ok());
    let mut out = BTreeMap::new();
    for criterion in criteria {
        let Some(n) = number(&criterion.id, "AC") else {
            continue;
        };
        let cited = if criterion.invariants.is_empty() {
            String::new()
        } else {
            format!(
                "({}) ",
                criterion
                    .invariants
                    .iter()
                    .map(|inv| format!("INV-{inv}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        out.insert(
            PlanRef {
                criterion: n,
                part: None,
            },
            format!("{cited}{}", normalized(&criterion.text)),
        );
        for case in &criterion.cases {
            let Some(r) = number(&case.id, "R") else {
                continue;
            };
            let mut cells: Vec<String> = case
                .inputs
                .iter()
                .map(|cell| format!("{}={}", normalized(&cell.column), normalized(&cell.value)))
                .chain(case.results.iter().map(|cell| {
                    format!("→ {}={}", normalized(&cell.column), normalized(&cell.value))
                }))
                .collect();
            if case.inv_column {
                cells.push(format!(
                    "inv={}",
                    case.invariants
                        .iter()
                        .map(|inv| format!("INV-{inv}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            out.insert(
                PlanRef {
                    criterion: n,
                    part: Some(Part::Case(r)),
                },
                cells.join(" | "),
            );
        }
        for transition in &criterion.transitions {
            let Some(t) = number(&transition.id, "T") else {
                continue;
            };
            out.insert(
                PlanRef {
                    criterion: n,
                    part: Some(Part::Transition(t)),
                },
                format!(
                    "{} --> {}: {}",
                    normalized(&transition.from),
                    normalized(&transition.to),
                    normalized(&transition.text)
                ),
            );
        }
    }
    out
}

/// What `diff` prints and writes to `changes.txt` (§16.5).
fn render(
    ticket: &str,
    named: &Source,
    new: &Source,
    from: &From,
    changes: &[(PlanRef, Change)],
    plan: &TestPlan,
) -> String {
    let count = |wanted: fn(&Change) -> bool| changes.iter().filter(|(_, c)| wanted(c)).count();
    let pair = |source: &Source| {
        format!(
            "{} ({}#{} at {})",
            source.checksum, source.repository, source.pr, source.commit
        )
    };
    let mut out = format!(
        "diff: {ticket} — {} → {}: {} changed, {} added, {} removed\n",
        pair(named),
        pair(new),
        count(|c| matches!(c, Change::Changed { .. })),
        count(|c| matches!(c, Change::Added { .. })),
        count(|c| matches!(c, Change::Removed { .. })),
    );
    out.push_str(&match from {
        From::File => "previous Plan: given with `--previous`, its checksum the test plan's \
                       `Source-checksum`\n"
            .to_owned(),
        From::Git(rev) => format!("previous Plan: source.md at {rev} of this repository\n"),
    });
    if changes.is_empty() {
        out.push_str(
            "no criterion, case or transition changed: only the Plan's other text did. Read \
             the test plan's notes against source.md\n",
        );
    }
    for (id, change) in changes {
        let standing = match standing_of(plan, id) {
            Standing::Covered(by) => format!("covered by {}", by.join(", ")),
            Standing::Excluded(reason) => format!("excluded by a `-` row: {reason}"),
            Standing::Neither => "covered by nothing".to_owned(),
        };
        match change {
            Change::Changed { was, now } => {
                out.push_str(&format!(
                    "changed {id}, {standing}\n  was: {was}\n  now: {now}\n"
                ));
            }
            Change::Added { now } => {
                out.push_str(&format!("added {id}, {standing}\n  now: {now}\n"));
            }
            Change::Removed { was } => {
                out.push_str(&format!("removed {id}, {standing}\n  was: {was}\n"));
            }
        }
    }
    out
}

#[derive(Debug)]
pub enum DiffError {
    /// The test plan or its source pair cannot be read in full.
    Invalid(Problems),
    Unreadable(ReadError),
    NotAPlan {
        path: PathBuf,
        problems: Diagnostics,
    },
    OtherTicket {
        path: PathBuf,
        found: String,
        wanted: String,
    },
    NotApproved {
        path: PathBuf,
        prior: Prior,
    },
    NotNamed {
        path: PathBuf,
        found: String,
        named: String,
    },
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(problems) => {
                let count = problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "the test plan cannot be compared ({count} {noun}): fix every problem \
                     listed above — `invar test-plan validate` checks them"
                )
            }
            Self::Unreadable(err) => write!(f, "{err}"),
            Self::NotAPlan { path, problems } => {
                let count = problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "{} is not a valid Plan ({count} {noun}, listed above): `--previous` is the \
                     Plan the test plan was written for (test-plan.md §16.2)",
                    path.display()
                )
            }
            Self::OtherTicket {
                path,
                found,
                wanted,
            } => write!(
                f,
                "{} is the Plan of {found}, not of {wanted} (test-plan.md §16.2)",
                path.display()
            ),
            Self::NotApproved { path, prior } => write!(
                f,
                "{}: {}; `--previous` is the approved Plan the test plan was written for \
                 (test-plan.md §16.2)",
                path.display(),
                match prior {
                    Prior::Draft => "the Plan is a draft",
                    Prior::Unrecorded { .. } => "the Plan's approval values are missing",
                    Prior::Changed { .. } => "the Plan changed after it was approved",
                    Prior::Current { .. } => "the Plan cannot be read",
                }
            ),
            Self::NotNamed { path, found, named } => write!(
                f,
                "{}: its `Approved-checksum` is {found}, and the test plan was written for \
                 {named}. Only that Plan is compared with, byte for byte: fetch the Plan at \
                 the test plan's `Source-commit`, or run `invar test-plan diff` without \
                 `--previous` (test-plan.md §16.2)",
                path.display()
            ),
            Self::Write { path, source } => {
                write!(f, "cannot write {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for DiffError {}
