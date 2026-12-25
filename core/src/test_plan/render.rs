//! `invar test-plan render --json` and `invar test-plan list --json`
//! (`contracts/formats/test-plan-render.md`; section numbers below point into it).
//!
//! **Computed once, elsewhere** (D-1): the state is `check`'s classification, the problems
//! and warnings are `validate`'s, a result is `results`' outcome of the row, and a title
//! is a row's by the rule `results` matches a name with. This module only puts them into
//! the shape of the contract.
//!
//! **Fixed bytes** (§7): typed structs in the contract's order, `serde_json`'s pretty
//! printer, one newline. No map, no time, no absolute path. An absent value is `null`.

use std::fmt;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::format::config::Config;
use crate::format::test_plan::{
    ACCEPTED_OPEN_QUESTIONS, APPROVED_AT, APPROVED_BY, APPROVED_CHECKSUM, APPROVED_TIME, FILE, Row,
    RowId, Source, Status, TESTS_DIR, TestPlan,
};
use crate::format::values::is_ticket;
use crate::fs::ProjectRoot;

use super::check::{State, check};
use super::found::{self, Found};
use super::results::{self, Approval, ReportError, Reports, Rows};
use super::validate::validate;
use super::{Paths, Problems, ReadError, read_text};

/// The version of the contract this module writes.
pub const VERSION: &str = "1.2.0";

/// The render of one test plan (§3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Render {
    pub render: &'static str,
    pub ticket: String,
    pub path: String,
    pub state: &'static str,
    pub status: Option<&'static str>,
    pub approved_by: Option<String>,
    pub approved_at: Option<String>,
    pub approved_time: Option<String>,
    pub accepted_open_questions: Option<u32>,
    pub checksum: Checksum,
    pub source: Sources,
    pub problems: Vec<Problem>,
    pub warnings: Vec<Problem>,
    pub body: Option<String>,
    pub tests_dir: Option<String>,
    pub rows: Vec<RenderedRow>,
    pub found_notes: Vec<String>,
    pub open_questions: Vec<RenderedQuestion>,
    pub results: Option<RenderedResults>,
}

/// A question of `## Open questions` (§4.6, *new in 1.2.0*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedQuestion {
    pub line: usize,
    pub text: String,
    pub answered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checksum {
    pub recorded: Option<String>,
    pub current: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sources {
    pub named: Option<SourceValues>,
    pub stored: Option<SourceValues>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceValues {
    pub repository: String,
    pub pr: String,
    pub commit: String,
    pub checksum: String,
}

impl From<&Source> for SourceValues {
    fn from(source: &Source) -> Self {
        Self {
            repository: source.repository.clone(),
            pr: source.pr.clone(),
            commit: source.commit.clone(),
            checksum: source.checksum.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: String,
    pub line: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedRow {
    pub id: String,
    pub line: usize,
    pub kind: &'static str,
    pub covers: Vec<String>,
    #[serde(rename = "type")]
    pub test_type: String,
    pub area: String,
    pub level: String,
    pub test: String,
    pub run: String,
    pub reason: Option<String>,
    pub extends: Option<Extends>,
    pub found: Vec<RenderedPlace>,
    pub result: Option<RenderedResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Extends {
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedPlace {
    pub path: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedResult {
    pub state: &'static str,
    pub line: String,
    pub tests: Vec<RenderedTest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedTest {
    pub name: String,
    #[serde(rename = "where")]
    pub place: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedResults {
    pub reports: usize,
    pub report_files: Vec<RenderedReport>,
    pub summary: Option<String>,
    pub passed: Option<usize>,
    pub total: Option<usize>,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
    pub withheld: Option<String>,
}

/// One report, dated (§6, *new in 1.1.0*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedReport {
    pub path: String,
    pub time: Option<String>,
    pub state: &'static str,
}

/// The list of a test repository's test plans (§8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct List {
    pub list: &'static str,
    pub tests_section: TestsSection,
    pub test_plans: Vec<Listed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestsSection {
    pub state: &'static str,
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub ticket: String,
    pub path: String,
    pub state: &'static str,
    pub problem_count: usize,
}

/// The document as the contract writes it: two spaces, LF, one trailing newline.
pub fn to_json(value: &impl Serialize) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("plain data always serializes");
    text.push('\n');
    text
}

/// Why there is no render (§2).
#[derive(Debug)]
pub enum RenderError {
    Missing { ticket: String },
    Read(ReadError),
    Reports(ReportError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { ticket } => write!(
                f,
                "there is no test plan for {ticket}: it is written at \
                 {TESTS_DIR}/{ticket}/{FILE} (test-plan.md §2); `invar test-plan list --json` \
                 lists the test plans there are"
            ),
            Self::Read(err) => err.fmt(f),
            Self::Reports(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for RenderError {}

/// The render of the test plan of `paths`, with results when `reports` is given.
pub fn render(
    root: &ProjectRoot,
    config: &Config,
    paths: &Paths,
    reports: Option<&Reports>,
) -> Result<Render, RenderError> {
    let text = match read_text(&paths.test_plan) {
        Ok(text) => text,
        Err(ReadError::Missing { .. }) => {
            return Err(RenderError::Missing {
                ticket: paths.ticket.clone(),
            });
        }
        Err(err) => return Err(RenderError::Read(err)),
    };
    let checked = TestPlan::check(&text);
    let validation = validate(root, config, paths);
    let checked_state = check(paths);
    let state = State::of(&checked_state);

    let value = |key: &str| {
        checked
            .approval_values
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, value)| value.clone())
    };
    let rows: &[Row] = validation.plan.as_ref().map_or(&[], |plan| plan.rows());
    let dir = match &config.tests {
        Some(Ok(tests)) => Some(tests.dir.as_str()),
        _ => None,
    };
    let found = found::search(root.path(), dir, &paths.ticket, rows);

    let outcome = match (reports, &checked_state) {
        (Some(reports), Ok(passed)) => {
            let read = results::read(root.path(), reports).map_err(RenderError::Reports)?;
            let approval = Approval {
                at: &passed.at,
                time: passed.plan.header().approved_time.as_deref(),
                source: &passed.source,
            };
            Some(results::outcome(&paths.ticket, rows, &read, approval))
        }
        _ => None,
    };
    let rendered_results = reports.map(|reports| match &outcome {
        Some(outcome) => RenderedResults {
            reports: reports.paths.len(),
            report_files: outcome
                .reports
                .iter()
                .map(|dated| RenderedReport {
                    path: dated.path.clone(),
                    time: dated.time.clone(),
                    state: dated.age.as_str(),
                })
                .collect(),
            summary: Some(outcome.summary.clone()),
            passed: Some(outcome.passed),
            total: Some(outcome.total),
            notes: outcome.notes.clone(),
            warnings: outcome.warnings.clone(),
            withheld: None,
        },
        None => RenderedResults {
            reports: reports.paths.len(),
            report_files: Vec::new(),
            summary: None,
            passed: None,
            total: None,
            notes: Vec::new(),
            warnings: Vec::new(),
            withheld: Some(format!(
                "the reports were not read: `invar test-plan results` reads them for an \
                 approved test plan only, and this one is {} (test-plan.md §15)",
                state.as_str()
            )),
        },
    });

    Ok(Render {
        render: VERSION,
        ticket: paths.ticket.clone(),
        path: relative(root, &paths.test_plan),
        state: state.as_str(),
        status: checked.status.map(|status| match status {
            Status::Draft => "draft",
            Status::Approved => "approved",
        }),
        approved_by: value(APPROVED_BY),
        approved_at: value(APPROVED_AT),
        approved_time: value(APPROVED_TIME),
        accepted_open_questions: value(ACCEPTED_OPEN_QUESTIONS).and_then(|v| v.parse().ok()),
        checksum: Checksum {
            recorded: value(APPROVED_CHECKSUM),
            current: validation.plan.as_ref().map(TestPlan::approval_digest),
        },
        source: Sources {
            named: checked.source.as_ref().map(SourceValues::from),
            stored: validation
                .stored
                .as_ref()
                .map(|stored| SourceValues::from(&stored.source)),
        },
        problems: problems(root, &validation.problems, None),
        warnings: problems(root, &validation.warnings, Some("warning: ")),
        body: checked.body,
        tests_dir: dir.map(str::to_owned),
        rows: rows
            .iter()
            .map(|row| rendered_row(root, row, &found, outcome.as_ref()))
            .collect(),
        found_notes: found.notes,
        open_questions: validation
            .plan
            .as_ref()
            .map(|plan| {
                plan.questions()
                    .iter()
                    .map(|question| RenderedQuestion {
                        line: question.line,
                        text: question.text.clone(),
                        answered: question.answered(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        results: rendered_results,
    })
}

fn rendered_row(
    root: &ProjectRoot,
    row: &Row,
    found: &Found,
    outcome: Option<&Rows>,
) -> RenderedRow {
    let (kind, reason) = match row.id {
        RowId::Test(_) => ("test case", None),
        RowId::Excluded => ("excluded", Some(row.test.clone())),
        RowId::Retired(_) => ("retired", Some(row.test.clone())),
    };
    let places = match row.id {
        RowId::Test(id) => found.of(id),
        _ => &[],
    };
    let result = match (row.id, outcome) {
        (RowId::Test(id), Some(outcome)) => {
            outcome
                .rows
                .iter()
                .find(|r| r.id == id)
                .map(|r| RenderedResult {
                    state: r.state.as_str(),
                    line: r.line.clone(),
                    tests: r
                        .tests
                        .iter()
                        .map(|test| RenderedTest {
                            name: test.name.clone(),
                            place: test.place.clone(),
                        })
                        .collect(),
                })
        }
        _ => None,
    };
    RenderedRow {
        id: row.id.to_string(),
        line: row.line,
        kind,
        covers: row.covers.iter().map(ToString::to_string).collect(),
        test_type: row.kind.clone(),
        area: row.area.clone(),
        level: row.level.clone(),
        test: row.test.clone(),
        run: row.run.clone(),
        reason,
        extends: row.extends().map(|path| Extends {
            path: path.to_owned(),
            exists: root.path().join(path).is_file(),
        }),
        found: places
            .iter()
            .map(|place| RenderedPlace {
                path: place.path.clone(),
                line: place.line,
            })
            .collect(),
        result,
    }
}

/// The test plans under `.invar/tests/`, and whether `invar.yaml` has a usable `tests`
/// section (§8). No search: a list is what a viewer runs on every change.
pub fn list(root: &ProjectRoot, config: &Config) -> List {
    let tests_section = match &config.tests {
        Some(Ok(_)) => TestsSection {
            state: "ok",
            problems: Vec::new(),
        },
        Some(Err(found)) => TestsSection {
            state: "unusable",
            problems: found.clone(),
        },
        None => TestsSection {
            state: "missing",
            problems: Vec::new(),
        },
    };
    let mut tickets: Vec<String> = fs::read_dir(root.path().join(TESTS_DIR))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| is_ticket(name))
                .collect()
        })
        .unwrap_or_default();
    tickets.sort();
    let test_plans = tickets
        .into_iter()
        .filter_map(|ticket| {
            let paths = Paths::of(root, &ticket).ok()?;
            if !paths.test_plan.is_file() {
                return None;
            }
            let validation = validate(root, config, &paths);
            Some(Listed {
                path: relative(root, &paths.test_plan),
                state: State::of(&check(&paths)).as_str(),
                problem_count: validation.problems.len(),
                ticket,
            })
        })
        .collect();
    List {
        list: VERSION,
        tests_section,
        test_plans,
    }
}

fn problems(root: &ProjectRoot, problems: &Problems, prefix: Option<&str>) -> Vec<Problem> {
    problems
        .iter()
        .map(|(path, diagnostic)| Problem {
            path: relative(root, path),
            line: diagnostic.line,
            message: match prefix {
                Some(prefix) => diagnostic
                    .message
                    .strip_prefix(prefix)
                    .unwrap_or(&diagnostic.message)
                    .to_owned(),
                None => diagnostic.message.clone(),
            },
        })
        .collect()
}

/// `path` relative to the project root, with `/`.
fn relative(root: &ProjectRoot, path: &Path) -> String {
    let rest = path.strip_prefix(root.path()).unwrap_or(path);
    rest.iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
