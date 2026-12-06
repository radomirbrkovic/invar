//! `invar plan render --json` (#181, `contracts/formats/plan-render.md`; section numbers
//! below point into it): a deterministic description of a Plan, for viewers.
//!
//! **Computed once, elsewhere** (D-1). Nothing here decides anything a second way: the
//! state is `plan check`'s classification of the approval digest, the problems are `plan
//! validate`'s, the invariants are the gate's coverage, the audit lines are what `plan
//! approve` prints, the finest ids are `acceptance::ids`, the locked files are the ones the
//! results check reads, and a result is `acceptance run`'s status of an id. This module only
//! puts them into the shape of the contract.
//!
//! **Fixed bytes** (§7, D-6): typed structs, whose field order is the contract's, written by
//! `serde_json`'s pretty printer with two spaces, then one newline. No map, no time, no
//! absolute path. Every field is always written; an absent value is `null`.

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::acceptance::ids;
use crate::acceptance::results::{self, LockedFile, Reports, Status as RunStatus};
use crate::context::invariants::{self, Invariants};
use crate::format::config::Config;
use crate::format::plan::{Case, Cell, Criterion, Mode, Plan};
use crate::fs::ProjectRoot;
use crate::gate::approval::{self, Prior};
use crate::gate::invariants::coverage;
use crate::gate::validate::{self, Report as Validation};
use crate::plan_audit;

#[cfg(test)]
mod tests;

/// The version of the contract this module writes.
pub const VERSION: &str = "1.0.0";

/// The document (§3), keys in the contract's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Render {
    pub render: &'static str,
    pub ticket: String,
    pub path: String,
    pub state: &'static str,
    pub checksum: Checksum,
    pub approved_by: Option<String>,
    pub approved_at: Option<String>,
    pub acceptance: Option<&'static str>,
    pub problems: Vec<Problem>,
    pub preamble: String,
    pub sections: Vec<Section>,
    pub criteria: Vec<RenderedCriterion>,
    pub invariants: Option<Vec<RenderedInvariant>>,
    pub audit: Option<Vec<String>>,
    pub tests_without_ids: Vec<String>,
}

/// §4.2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checksum {
    pub recorded: Option<String>,
    pub current: String,
}

/// §4.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub line: Option<usize>,
    pub message: String,
}

/// §4.4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub heading: String,
    pub text: String,
    pub after: String,
}

/// §5.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedCriterion {
    pub id: String,
    pub text: String,
    pub invariants: Vec<String>,
    pub cases: Vec<RenderedCase>,
    pub transitions: Vec<RenderedTransition>,
    pub diagrams: Vec<RenderedDiagram>,
    pub tests: Vec<String>,
    pub result: Option<&'static str>,
}

/// §5.2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedCase {
    pub id: String,
    pub line: usize,
    pub inputs: Vec<RenderedCell>,
    pub results: Vec<RenderedCell>,
    pub inv: Option<Vec<String>>,
    pub tests: Vec<String>,
    pub result: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedCell {
    pub column: String,
    pub value: String,
}

/// §5.2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedTransition {
    pub id: String,
    pub line: usize,
    pub from: String,
    pub to: String,
    pub text: String,
    pub tests: Vec<String>,
    pub result: Option<&'static str>,
}

/// §5.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedDiagram {
    pub line: usize,
    pub source: String,
}

/// §6.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedInvariant {
    pub id: String,
    pub text: String,
    pub named: bool,
    pub cited_by: Vec<String>,
}

impl Render {
    /// The document as the contract writes it: two spaces, LF, one trailing newline.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("plain data always serializes");
        text.push('\n');
        text
    }
}

/// Why there is no render (§2): the Plan cannot be read, its header cannot be read, or the
/// reports given cannot be read or checked.
#[derive(Debug)]
pub enum RenderError {
    /// What `plan validate` found, when the header cannot be read as a Plan header.
    Unreadable(Validation),
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    /// `--results` with no `acceptance:` section (acceptance-lock.md D-41).
    NoSection,
    Find(crate::acceptance::lock::find::FindError),
    Reports(results::ReportError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(report) => write!(
                f,
                "{}: the header cannot be read as a Plan header ({} problem(s), listed \
                 above), so there is nothing to render",
                report.spec.display(),
                report.problems.len()
            ),
            Self::Io { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::NoSection => write!(f, "{}", results::NO_SECTION),
            Self::Find(err) => err.fmt(f),
            Self::Reports(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for RenderError {}

/// The render of the Plan at `spec`, with results when `reports` is given.
pub fn render(
    root: &ProjectRoot,
    spec: &Path,
    config: &Config,
    reports: Option<&Reports>,
) -> Result<Render, RenderError> {
    let mode = Mode::of(config);
    let validation = validate::file(root, spec, mode);
    let text = std::fs::read_to_string(spec).map_err(|source| RenderError::Io {
        path: spec.to_owned(),
        source,
    })?;
    // What can be read of it, problems or not (D-4): only the header must be readable.
    let Some(plan) = Plan::read_anyway(&text, mode) else {
        return Err(RenderError::Unreadable(validation));
    };

    let acceptance = config.acceptance.as_ref();
    if reports.is_some() && acceptance.is_none() {
        return Err(RenderError::NoSection);
    }
    let ticket = plan.header().ticket.clone();
    let locked = match acceptance {
        Some(acceptance) => {
            results::locked(root, &acceptance.dir, Some(&ticket)).map_err(RenderError::Find)?
        }
        None => Vec::new(),
    };
    let outcome = match (reports, acceptance) {
        (Some(reports), Some(acceptance)) => {
            let cases = results::read_reports(root, reports).map_err(RenderError::Reports)?;
            Some(results::check(&acceptance.dir, &locked, &cases))
        }
        _ => None,
    };
    let invariants = invariants::load(root).map_or(Invariants::None, |invariants| invariants);

    Ok(build(
        &plan,
        &plan_audit::shown(root, spec),
        &validation,
        &locked,
        outcome.as_ref(),
        &invariants,
        &plan_audit::gate_lines(root, &plan, mode),
    ))
}

/// The document from what the other commands computed. Pure: everything comes in.
pub fn build(
    plan: &Plan,
    path: &str,
    validation: &Validation,
    locked: &[LockedFile],
    outcome: Option<&results::Results>,
    invariants: &Invariants,
    audit: &str,
) -> Render {
    let header = plan.header();
    let current = approval::current_digest(plan);
    let state = match approval::classify(header, &current) {
        Prior::Draft => "draft",
        Prior::Current { .. } => "approved",
        Prior::Changed { .. } => "changed after approval",
        Prior::Unrecorded { .. } => "approved without its values",
    };
    let present = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());

    let (preamble, parts) = plan.body_parts();
    let criteria = plan.criteria();
    let finest: Vec<String> = ids::finest(&criteria)
        .into_iter()
        .map(|plan_id| plan_id.id)
        .collect();
    let of = |id: &str| -> (Vec<String>, Option<&'static str>) {
        let tests = files_naming(locked, id);
        let result = (finest.iter().any(|finest| finest == id))
            .then(|| outcome.map(|outcome| result(outcome.status(id))))
            .flatten();
        (tests, result)
    };

    Render {
        render: VERSION,
        ticket: header.ticket.clone(),
        path: path.to_owned(),
        state,
        checksum: Checksum {
            recorded: present(&header.approved_checksum),
            current,
        },
        approved_by: present(&header.approved_by),
        approved_at: present(&header.approved_at),
        acceptance: header.acceptance.map(|value| value.as_str()),
        problems: validation
            .problems
            .iter()
            .map(|problem| Problem {
                line: problem.line,
                message: problem.message.clone(),
            })
            .collect(),
        // All the text the checksum covers (§4.4): what comes before the first section,
        // and each section with what follows it.
        preamble: preamble.to_owned(),
        sections: parts
            .into_iter()
            .map(|part| Section {
                heading: part.heading.to_owned(),
                text: part.text.to_owned(),
                after: part.after.to_owned(),
            })
            .collect(),
        criteria: criteria
            .iter()
            .map(|criterion| rendered(criterion, &of))
            .collect(),
        invariants: rendered_invariants(invariants, plan),
        audit: audit_lines(audit),
        tests_without_ids: locked
            .iter()
            .filter(|file| file.criteria.is_none())
            .map(|file| file.path.clone())
            .collect(),
    }
}

/// The paths of the locked files whose list names `id`, sorted (§5.3). A line written before
/// 1.7.0 names `AC<n>` only, and is found here for the criterion, never for its cases.
fn files_naming(locked: &[LockedFile], id: &str) -> Vec<String> {
    let mut files: Vec<String> = locked
        .iter()
        .filter(|file| {
            file.criteria
                .as_ref()
                .is_some_and(|ids| ids.iter().any(|one| one == id))
        })
        .map(|file| file.path.clone())
        .collect();
    files.sort();
    files
}

fn result(status: RunStatus) -> &'static str {
    match status {
        RunStatus::Passed => "passed",
        RunStatus::NotPassed => "not passed",
        RunStatus::NotRun => "not run",
    }
}

fn rendered(
    criterion: &Criterion,
    of: &impl Fn(&str) -> (Vec<String>, Option<&'static str>),
) -> RenderedCriterion {
    let (tests, result) = of(&criterion.id);
    RenderedCriterion {
        id: criterion.id.clone(),
        text: criterion.text.clone(),
        invariants: criterion
            .invariants
            .iter()
            .map(|n| invariants::id(*n))
            .collect(),
        cases: criterion
            .cases
            .iter()
            .map(|case| rendered_case(&criterion.id, case, of))
            .collect(),
        transitions: criterion
            .transitions
            .iter()
            .map(|transition| {
                let id = format!("{}.{}", criterion.id, transition.id);
                let (tests, result) = of(&id);
                RenderedTransition {
                    id,
                    line: transition.line,
                    from: transition.from.clone(),
                    to: transition.to.clone(),
                    text: transition.text.clone(),
                    tests,
                    result,
                }
            })
            .collect(),
        diagrams: criterion
            .diagrams
            .iter()
            .map(|diagram| RenderedDiagram {
                line: diagram.line,
                source: diagram.source.clone(),
            })
            .collect(),
        tests,
        result,
    }
}

fn rendered_case(
    criterion: &str,
    case: &Case,
    of: &impl Fn(&str) -> (Vec<String>, Option<&'static str>),
) -> RenderedCase {
    let id = format!("{criterion}.{}", case.id);
    let (tests, result) = of(&id);
    let cells = |cells: &[Cell]| -> Vec<RenderedCell> {
        cells
            .iter()
            .map(|cell| RenderedCell {
                column: cell.column.clone(),
                value: cell.value.clone(),
            })
            .collect()
    };
    RenderedCase {
        id,
        line: case.line,
        inputs: cells(&case.inputs),
        results: cells(&case.results),
        inv: case
            .inv_column
            .then(|| case.invariants.iter().map(|n| invariants::id(*n)).collect()),
        tests,
        result,
    }
}

/// §6.1: the gate's coverage, or null when the file gives no ids.
fn rendered_invariants(invariants: &Invariants, plan: &Plan) -> Option<Vec<RenderedInvariant>> {
    let Invariants::Ids(list) = invariants else {
        return None;
    };
    let refs = plan.invariant_refs();
    Some(
        coverage(list, &refs)
            .into_iter()
            .map(|covered| RenderedInvariant {
                id: covered.invariant.id(),
                text: covered.invariant.text.clone(),
                named: covered.named,
                cited_by: covered.by.iter().map(|id| (*id).to_owned()).collect(),
            })
            .collect(),
    )
}

/// §6.2: the lines `plan approve` prints, or null when the audit was not run.
fn audit_lines(audit: &str) -> Option<Vec<String>> {
    let lines: Vec<String> = audit.lines().map(str::to_owned).collect();
    (lines.first().map(String::as_str) != Some(NOT_RUN)).then_some(lines)
}

/// The first line `plan_audit::gate_lines` gives when there is no audit.
const NOT_RUN: &str = "plan audit: not run";
