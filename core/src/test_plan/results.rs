//! `invar test-plan results`: whether each test case of an approved test plan passed,
//! in the team's own JUnit reports (`test-plan.md` §15).
//!
//! A report is read by `test-results.md` §2.4, without `file` required. A test is its
//! `classname` and its `name`, with every occurrence across the reports; it is the test
//! of a row when its name names the ticket, exactly one test case id, and the row's
//! covers in its last bracket (§4.3, §4.4). Nothing is chosen between two tests of one
//! row (D-16), and what no row counts is a note (D-17).
//!
//! A report made before the test plan's approval is stale: its test cases are not
//! matched, and it fails the results (§15 step 3, D-26, *from 1.4.0*).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::calendar::{parse_utc_time, utc_time};
use crate::format::junit::{
    self, JunitError, Outcome, ReportTime, TitledCase, last_bracket, names_ticket, test_case_ids,
};
use crate::format::test_plan::{PlanRef, Row, RowId, Source, parse_covers};

use super::check::Passed;

/// Under this gap between a stale report and the approval, the `stale report:` line
/// suggests the clocks (D-26): a CI clock a few minutes behind the tester's dates a run
/// made just after the approval before it.
const CLOCK_HINT_SECONDS: i64 = 600;

/// The reports to read, as the command line gave them.
#[derive(Debug, Clone, Default)]
pub struct Reports {
    pub paths: Vec<PathBuf>,
    /// The project root as the runner saw it (`test-results.md` §3.1).
    pub report_root: Option<PathBuf>,
}

/// Reports that could not be read, each with its reason (§15 step 2).
#[derive(Debug)]
pub struct ReportError {
    problems: Vec<(PathBuf, String)>,
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read the test results, and nothing was reported:")?;
        for (path, problem) in &self.problems {
            write!(f, "\n{}: {problem}", path.display())?;
        }
        Ok(())
    }
}

impl std::error::Error for ReportError {}

/// One report that was read: where it is, its test cases and when it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadReport {
    /// The report as shown: relative to the project root, with `/`, when it is under
    /// it; else as the command line gave it, made absolute.
    pub shown: String,
    pub cases: Vec<TitledCase>,
    pub time: ReportTime,
}

/// Every report, in the order given. Every report that cannot be read is named.
pub fn read(root: &Path, reports: &Reports) -> Result<Vec<ReadReport>, ReportError> {
    let mut read = Vec::new();
    let mut problems = Vec::new();
    for path in &reports.paths {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                problems.push((path.clone(), "there is no such file".to_owned()));
                continue;
            }
            Err(err) => {
                problems.push((path.clone(), err.to_string()));
                continue;
            }
        };
        match junit::read_titled(&bytes, root, reports.report_root.as_deref()) {
            Ok(titled) => read.push(ReadReport {
                shown: shown(root, path),
                cases: titled.cases,
                time: titled.time,
            }),
            Err(err @ JunitError::OutsideRoot { .. }) if reports.report_root.is_none() => {
                problems.push((
                    path.clone(),
                    format!(
                        "{err}. If the tests ran where the project is at another path, such \
                         as /project in a container, give that path with `--report-root`"
                    ),
                ));
            }
            Err(err) => problems.push((path.clone(), err.to_string())),
        }
    }
    if problems.is_empty() {
        Ok(read)
    } else {
        Err(ReportError { problems })
    }
}

/// `path` relative to `root`, with `/`, when it is under it; else as it is.
fn shown(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) => relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => path.display().to_string(),
    }
}

/// What a test plan's results are compared with (§15 step 5): its approval and the
/// Plan it names.
#[derive(Debug, Clone, Copy)]
pub struct Approval<'a> {
    /// `Approved-at`.
    pub at: &'a str,
    /// `Approved-time`, absent for a test plan approved before 1.4.0.
    pub time: Option<&'a str>,
    pub source: &'a Source,
}

/// How a report stands against the approval (§15 step 3, *from 1.4.0*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    /// Made strictly after the approval, in whole seconds.
    Fresh,
    /// Made at the approval's second or before it: its test cases are not matched.
    Stale,
    /// Its time or the approval's is not known: read as before 1.4.0, with a warning.
    Unknown,
}

impl Age {
    /// The words the render writes (`test-plan-render.md` §6).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Stale => "stale",
            Self::Unknown => "unknown",
        }
    }
}

/// One report, dated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dated {
    pub path: String,
    /// The report's time in UTC, `YYYY-MM-DDThh:mm:ssZ`, when it has one.
    pub time: Option<String>,
    pub age: Age,
}

/// What `results` prints, and whether every test case passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The summary, the test plan, a line per report, then a line per test case, for
    /// stdout.
    pub lines: Vec<String>,
    /// For stderr, each once, without the `warning: ` prefix.
    pub warnings: Vec<String>,
    /// For stderr, each once, without the `note: ` prefix.
    pub notes: Vec<String>,
    pub passed: bool,
}

/// One test: a `classname` and a `name`, with every occurrence of it (§2.4, D-15).
struct Test<'a> {
    name: &'a str,
    classname: Option<&'a str>,
    /// The first `file` an occurrence has.
    file: Option<&'a str>,
    runs: Vec<&'a TitledCase>,
}

impl Test<'_> {
    /// `<name> (<where>)`: the file when a report has it, else the classname.
    fn shown(&self) -> String {
        let place = self.file.or(self.classname).unwrap_or("no file");
        format!("{} ({place})", self.name)
    }
}

/// The state of one test case row (§15 step 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Passed,
    Failed,
    Skipped,
    NoTest,
    /// Its only tests are in stale reports (*from 1.4.0*).
    StaleReport,
    Several,
}

impl RowState {
    /// The words `results` prints, and the render writes (§15 step 5).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "not run (skipped)",
            Self::NoTest => "not run (no test)",
            Self::StaleReport => "not run (stale report)",
            Self::Several => "several",
        }
    }
}

/// A test the reports hold for a row: its name, and its `file`, else its `classname`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub place: Option<String>,
}

/// One test case row, read against the reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowOutcome {
    pub id: u64,
    pub state: RowState,
    /// The line `results` prints for the row.
    pub line: String,
    /// The tests counted for it, in the order the reports hold them; for
    /// `not run (stale report)`, the tests the stale reports hold for it.
    pub tests: Vec<Named>,
}

/// Every test case row of a test plan, read against the reports: what `results`
/// prints and the render writes, computed once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<RowOutcome>,
    /// Each once, without the `note: ` prefix.
    pub notes: Vec<String>,
    /// Each once, without the `warning: ` prefix: why an age cannot be checked.
    pub warnings: Vec<String>,
    pub passed: usize,
    pub total: usize,
    /// The summary line.
    pub summary: String,
    /// The line that names the test plan's approval and Plan, then one per report.
    pub preamble: Vec<String>,
    pub reports: Vec<Dated>,
    /// Every test case passed, and no report is stale.
    pub all_passed: bool,
}

/// The report of a test plan that passed `check`, read from `reports`: what `results`
/// prints, and what `done` asks with `--results`.
pub fn of(
    root: &Path,
    ticket: &str,
    passed: &Passed,
    reports: &Reports,
) -> Result<Report, ReportError> {
    let read = read(root, reports)?;
    let approval = Approval {
        at: &passed.at,
        time: passed.plan.header().approved_time.as_deref(),
        source: &passed.source,
    };
    Ok(report(ticket, passed.plan.rows(), &read, approval))
}

/// The report of `ticket`'s test case rows against `reports`.
pub fn report(ticket: &str, rows: &[Row], reports: &[ReadReport], approval: Approval) -> Report {
    let outcome = outcome(ticket, rows, reports, approval);
    let mut lines = vec![outcome.summary];
    lines.extend(outcome.preamble);
    lines.extend(outcome.rows.into_iter().map(|row| row.line));
    Report {
        lines,
        warnings: outcome.warnings,
        notes: outcome.notes,
        passed: outcome.all_passed,
    }
}

/// The age of each report against the approval, the line `results` prints for it, and
/// the warnings (§15 steps 3 and 5).
fn date(
    ticket: &str,
    reports: &[ReadReport],
    approval: Approval,
) -> (Vec<Dated>, Vec<String>, Vec<String>) {
    let approved = approval.time.and_then(parse_utc_time);
    let mut warnings = Vec::new();
    if approved.is_none() && !reports.is_empty() {
        warnings.push(format!(
            "the age of the reports cannot be checked: the test plan was approved before \
             invar recorded the time of an approval, and has no `Approved-time`, so a run \
             from before the approval counts as a current one. `invar test-plan approve \
             {ticket} --reapprove` records it"
        ));
    }
    let mut dated = Vec::new();
    let mut lines = Vec::new();
    for report in reports {
        let path = &report.shown;
        let (time, age, line) = match (&report.time, approved) {
            (ReportTime::At(made), Some(approved)) if *made > approved => (
                Some(*made),
                Age::Fresh,
                format!("report: {path}, made {}", utc_time(*made)),
            ),
            (ReportTime::At(made), Some(approved)) => {
                let hint = if approved - made < CLOCK_HINT_SECONDS {
                    ". If the tests ran after the approval, check both machines' clocks"
                } else {
                    ""
                };
                (
                    Some(*made),
                    Age::Stale,
                    format!(
                        "stale report: {path}, made {}, before the approval at {}; its tests \
                         are not counted: run them again{hint}",
                        utc_time(*made),
                        utc_time(approved)
                    ),
                )
            }
            (ReportTime::At(made), None) => (
                Some(*made),
                Age::Unknown,
                format!("report: {path}, made {}, its age unknown", utc_time(*made)),
            ),
            (unknown, _) => {
                let why = match unknown {
                    ReportTime::Absent => "its suites have no `timestamp`".to_owned(),
                    ReportTime::NoZone(value) => {
                        format!("its `timestamp` `{value}` has no time zone, and none is assumed")
                    }
                    ReportTime::Malformed(value) => {
                        format!("its `timestamp` `{value}` is not a date and a time")
                    }
                    ReportTime::At(_) => unreachable!("matched above"),
                };
                if approved.is_some() {
                    warnings.push(format!(
                        "the age of {path} cannot be checked: {why}, so a run from before the \
                         approval counts as a current one"
                    ));
                }
                (
                    None,
                    Age::Unknown,
                    format!("report: {path}, made at a time it does not say, its age unknown"),
                )
            }
        };
        dated.push(Dated {
            path: path.clone(),
            time: time.map(utc_time),
            age,
        });
        lines.push(line);
    }
    (dated, lines, warnings)
}

/// The tests of `cases`: a `classname` and a `name`, with every occurrence (§2.4, D-15).
fn tests_of<'a>(cases: impl Iterator<Item = &'a TitledCase>) -> Vec<Test<'a>> {
    let mut tests: Vec<Test<'_>> = Vec::new();
    for case in cases {
        let classname = case.classname.as_deref();
        match tests
            .iter_mut()
            .find(|test| test.name == case.name && test.classname == classname)
        {
            Some(test) => {
                test.file = test.file.or(case.file.as_deref());
                test.runs.push(case);
            }
            None => tests.push(Test {
                name: &case.name,
                classname,
                file: case.file.as_deref(),
                runs: vec![case],
            }),
        }
    }
    tests
}

/// The row each test of `tests` is the test of (§15 step 3); what no row counts is a
/// note.
fn claims_of<'t, 'a>(
    ticket: &str,
    rows: &[Row],
    tests: &'t [Test<'a>],
    notes: &mut Vec<String>,
) -> Vec<(u64, &'t Test<'a>)> {
    let mut claims = Vec::new();
    for test in tests {
        if !names_ticket(test.name, ticket) {
            continue;
        }
        let shown = test.shown();
        let ids = test_case_ids(test.name, ticket);
        let id = match ids.as_slice() {
            [] => {
                notes.push(format!(
                    "{shown} names {ticket} and no test case id; it is counted for none"
                ));
                continue;
            }
            [id] => *id,
            several => {
                let named: Vec<String> = several.iter().map(|id| format!("T{id}")).collect();
                notes.push(format!(
                    "{shown} names {ticket} and several test case ids, {}; it is counted for \
                     none",
                    named.join(" and ")
                ));
                continue;
            }
        };
        match claim(ticket, rows, id, test.name) {
            Ok(()) => claims.push((id, test)),
            Err(why) => notes.push(format!("{shown} {why}")),
        }
    }
    claims
}

/// Each test case row of `rows` against `reports` (§15 steps 3 to 5). A stale report's
/// test cases are not matched: a row whose only tests are in one is `not run (stale
/// report)`, and what they would say otherwise is not noted.
pub fn outcome(ticket: &str, rows: &[Row], reports: &[ReadReport], approval: Approval) -> Rows {
    let (dated, report_lines, mut warnings) = date(ticket, reports, approval);
    let counted = reports
        .iter()
        .zip(&dated)
        .filter(|(_, dated)| dated.age != Age::Stale)
        .flat_map(|(report, _)| &report.cases);
    let stale = reports
        .iter()
        .zip(&dated)
        .filter(|(_, dated)| dated.age == Age::Stale)
        .flat_map(|(report, _)| &report.cases);
    let tests = tests_of(counted);
    let stale_tests = tests_of(stale);
    let mut notes = Vec::new();
    let claims = claims_of(ticket, rows, &tests, &mut notes);
    let stale_claims = claims_of(ticket, rows, &stale_tests, &mut Vec::new());

    let mut out = Vec::new();
    let mut passed = 0;
    for row in rows {
        let RowId::Test(id) = row.id else {
            continue;
        };
        let mut found: Vec<&Test<'_>> = claims
            .iter()
            .filter(|(claimed, _)| *claimed == id)
            .map(|(_, test)| *test)
            .collect();
        let in_stale: Vec<&Test<'_>> = stale_claims
            .iter()
            .filter(|(claimed, _)| *claimed == id)
            .map(|(_, test)| *test)
            .collect();
        let (state, line) = match found.as_slice() {
            [] if !in_stale.is_empty() => {
                let line = format!(
                    "T{id} not run (stale report): {}, only in a stale report",
                    in_stale
                        .iter()
                        .map(|test| test.shown())
                        .collect::<Vec<_>>()
                        .join("; ")
                );
                found = in_stale;
                (RowState::StaleReport, line)
            }
            [] => (
                RowState::NoTest,
                format!(
                    "T{id} not run (no test): no test in the reports names {ticket} T{id} with \
                     the covers [{}]",
                    covers(&row.covers)
                ),
            ),
            [test] => state(id, test),
            several => (
                RowState::Several,
                format!(
                    "T{id} several: {} tests name {ticket} T{id} with its covers: {}",
                    several.len(),
                    several
                        .iter()
                        .map(|test| test.shown())
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            ),
        };
        if state == RowState::Passed {
            passed += 1;
        }
        out.push(RowOutcome {
            id,
            state,
            line,
            tests: found
                .iter()
                .map(|test| Named {
                    name: test.name.to_owned(),
                    place: test.file.or(test.classname).map(str::to_owned),
                })
                .collect(),
        });
    }
    let total = out.len();
    let count = reports.len();
    let noun = if count == 1 { "report" } else { "reports" };
    let stale = dated.iter().filter(|d| d.age == Age::Stale).count();
    let of_them = if stale == 0 {
        String::new()
    } else if count == 1 {
        ", and it is stale".to_owned()
    } else {
        format!(", {stale} of them stale")
    };
    let mut preamble = vec![approval_line(approval)];
    preamble.extend(report_lines);
    // A test plan with no test case says so, and never `passed` (§15 step 5, *from 1.6.0*):
    // `0 of 0 passed` read as a success.
    let summary = if total == 0 {
        warnings.push(
            "no test case to check: the test plan excludes every id of its Plan, so these \
             reports say nothing about the ticket"
                .to_owned(),
        );
        format!(
            "results: {ticket} — no test case to check: every id of the Plan is excluded, from \
             {count} {noun}{of_them}"
        )
    } else {
        format!(
            "results: {ticket} — {passed} of {total} test cases passed, from {count} \
             {noun}{of_them}"
        )
    };
    Rows {
        summary,
        rows: out,
        notes,
        warnings,
        all_passed: passed == total && stale == 0,
        passed,
        total,
        preamble,
        reports: dated,
    }
}

/// `test plan: approved <time>, for <repository>#<pr> at <commit>` (§15 step 5).
fn approval_line(approval: Approval) -> String {
    let when = match approval.time {
        Some(time) => format!("approved {time}"),
        None => format!("approved on {}, at a time not recorded", approval.at),
    };
    let source = approval.source;
    format!(
        "test plan: {when}, for {}#{} at {}",
        source.repository, source.pr, source.commit
    )
}

/// Whether a title that names `ticket` and the one test case id `id` is the test of the
/// row `T<id>` (§15 step 3): the row exists, is not retired, and the title's last bracket
/// holds its covers. Otherwise what to say of it, after the test's name.
pub fn claim(ticket: &str, rows: &[Row], id: u64, title: &str) -> Result<(), String> {
    if rows.iter().any(|row| row.id == RowId::Retired(id)) {
        return Err(format!(
            "names {ticket} T{id}, which the test plan has retired; it is counted for none"
        ));
    }
    let Some(row) = rows.iter().find(|row| row.id == RowId::Test(id)) else {
        return Err(format!(
            "names {ticket} T{id}, which is not a test case of the test plan; it is counted \
             for none"
        ));
    };
    match last_bracket(title).and_then(|inside| parse_covers(inside).ok()) {
        None => Err(format!(
            "names {ticket} T{id}, and its name has no last bracket of covers such as [{}]; it \
             is counted for none",
            covers(&row.covers)
        )),
        Some(found) if found != row.covers => Err(format!(
            "names {ticket} T{id} with the covers [{}], and T{id} covers [{}]; it is counted \
             for none",
            covers(&found),
            covers(&row.covers)
        )),
        Some(_) => Ok(()),
    }
}

/// The line of a row with one test, and whether it passed (§15 step 4, D-14, D-15).
fn state(id: u64, test: &Test<'_>) -> (RowState, String) {
    let shown = test.shown();
    let runs = test.runs.len();
    let failing: Vec<&TitledCase> = test
        .runs
        .iter()
        .copied()
        .filter(|run| matches!(run.outcome, Outcome::Failure | Outcome::Error))
        .collect();
    let skipped: Vec<&TitledCase> = test
        .runs
        .iter()
        .copied()
        .filter(|run| run.outcome == Outcome::Skipped)
        .collect();
    if !failing.is_empty() {
        let worst = if failing.iter().any(|run| run.outcome == Outcome::Error) {
            Outcome::Error
        } else {
            Outcome::Failure
        };
        let kind = if worst == Outcome::Error {
            "error"
        } else {
            "failure"
        };
        let message = failing
            .iter()
            .find(|run| run.outcome == worst)
            .and_then(|run| run.message.as_deref())
            .and_then(|message| message.lines().map(str::trim).find(|line| !line.is_empty()))
            .map(|line| format!(": {line}"))
            .unwrap_or_default();
        return (
            RowState::Failed,
            format!(
                "T{id} failed: {shown}, {kind} in {} of {runs} {}{}{message}",
                failing.len(),
                plural(runs),
                projects(&failing)
            ),
        );
    }
    if skipped.len() < runs {
        let skips = if skipped.is_empty() {
            String::new()
        } else {
            format!(
                ", skipped in {} of {runs} {}{}",
                skipped.len(),
                plural(runs),
                projects(&skipped)
            )
        };
        return (
            RowState::Passed,
            format!("T{id} passed: {shown}, {runs} {}{skips}", plural(runs)),
        );
    }
    (
        RowState::Skipped,
        format!(
            "T{id} not run (skipped): {shown}, skipped in {runs} of {runs} {}",
            plural(runs)
        ),
    )
}

fn plural(runs: usize) -> &'static str {
    if runs == 1 { "run" } else { "runs" }
}

/// ` (<project>, <project>)`, the distinct projects of `runs`, or nothing when no report
/// names one. For display only (`test-results.md` §2.4).
fn projects(runs: &[&TitledCase]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in runs.iter().filter_map(|run| run.project.as_deref()) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        String::new()
    } else {
        format!(" ({})", names.join(", "))
    }
}

fn covers(ids: &[PlanRef]) -> String {
    ids.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u64, covers: &str) -> Row {
        Row {
            line: 1,
            id: RowId::Test(id),
            covers: parse_covers(covers).unwrap(),
            kind: "api".into(),
            area: "orders".into(),
            level: "regression".into(),
            test: "new".into(),
            run: "ci".into(),
        }
    }

    fn excluded(covers: &str) -> Row {
        Row {
            id: RowId::Excluded,
            test: "covered elsewhere".into(),
            ..row(1, covers)
        }
    }

    fn case(name: &str, outcome: Outcome, project: Option<&str>) -> TitledCase {
        TitledCase {
            name: name.into(),
            file: None,
            classname: Some("orders/cancel.spec.ts".into()),
            project: project.map(Into::into),
            outcome,
            failure_type: None,
            message: None,
        }
    }

    const T1: &str = "SHOP-214 T1: cancels [AC1.R1, AC2.T1]";

    fn rows() -> Vec<Row> {
        vec![row(1, "AC1.R1, AC2.T1"), excluded("AC1.R3"), row(2, "AC3")]
    }

    const APPROVED: &str = "2026-12-25T10:30:12Z";

    fn seconds(time: &str) -> i64 {
        parse_utc_time(time).unwrap()
    }

    fn source() -> Source {
        Source {
            repository: "example/shop".into(),
            pr: "88".into(),
            commit: "9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b".into(),
            checksum: format!("sha256:{}", "c".repeat(64)),
        }
    }

    fn dated(shown: &str, cases: Vec<TitledCase>, time: ReportTime) -> ReadReport {
        ReadReport {
            shown: shown.into(),
            cases,
            time,
        }
    }

    /// A report made a minute after the approval.
    fn fresh(cases: &[TitledCase]) -> ReadReport {
        dated(
            "results/junit.xml",
            cases.to_vec(),
            ReportTime::At(seconds(APPROVED) + 60),
        )
    }

    fn against(ticket: &str, rows: &[Row], reports: &[ReadReport], time: Option<&str>) -> Report {
        let source = source();
        report(
            ticket,
            rows,
            reports,
            Approval {
                at: "2026-12-25",
                time,
                source: &source,
            },
        )
    }

    /// The report of one fresh report, without the lines that name the test plan and
    /// the report.
    fn of(ticket: &str, rows: &[Row], cases: &[TitledCase]) -> Report {
        let mut got = against(ticket, rows, &[fresh(cases)], Some(APPROVED));
        assert!(got.warnings.is_empty(), "{:?}", got.warnings);
        assert!(got.lines[1].starts_with("test plan: "), "{:?}", got.lines);
        assert!(got.lines[2].starts_with("report: "), "{:?}", got.lines);
        got.lines.drain(1..3);
        got
    }

    fn lines(cases: &[TitledCase]) -> Report {
        of("SHOP-214", &rows(), cases)
    }

    #[test]
    fn a_row_passes_when_one_run_passed_and_none_failed() {
        let got = lines(&[
            case(T1, Outcome::Passed, Some("desktop")),
            case(T1, Outcome::Skipped, Some("mobile")),
            case("SHOP-214 T2: shows [AC3]", Outcome::Passed, None),
        ]);
        assert_eq!(
            got.lines,
            [
                "results: SHOP-214 — 2 of 2 test cases passed, from 1 report",
                "T1 passed: SHOP-214 T1: cancels [AC1.R1, AC2.T1] (orders/cancel.spec.ts), 2 \
                 runs, skipped in 1 of 2 runs (mobile)",
                "T2 passed: SHOP-214 T2: shows [AC3] (orders/cancel.spec.ts), 1 run",
            ]
        );
        assert!(got.passed);
        assert!(got.notes.is_empty());
    }

    #[test]
    fn a_failure_or_an_error_in_any_run_fails_the_row_and_an_error_is_said_first() {
        let mut failed = case(T1, Outcome::Failure, Some("mobile"));
        failed.message = Some("\n  expected 403\nmore".into());
        let mut errored = case(T1, Outcome::Error, Some("tablet"));
        errored.message = Some("boom".into());
        let got = lines(&[case(T1, Outcome::Passed, Some("desktop")), failed, errored]);
        assert_eq!(
            got.lines[1],
            "T1 failed: SHOP-214 T1: cancels [AC1.R1, AC2.T1] (orders/cancel.spec.ts), error \
             in 2 of 3 runs (mobile, tablet): boom"
        );
        let mut failed = case(T1, Outcome::Failure, None);
        failed.message = Some("\n  expected 403\nmore".into());
        let got = lines(&[failed]);
        assert_eq!(
            got.lines[1],
            "T1 failed: SHOP-214 T1: cancels [AC1.R1, AC2.T1] (orders/cancel.spec.ts), failure \
             in 1 of 1 run: expected 403"
        );
        assert!(!got.passed);
    }

    #[test]
    fn every_run_skipped_and_no_test_are_not_run() {
        let got = lines(&[
            case(T1, Outcome::Skipped, None),
            case(T1, Outcome::Skipped, None),
        ]);
        assert_eq!(
            got.lines[1..],
            [
                "T1 not run (skipped): SHOP-214 T1: cancels [AC1.R1, AC2.T1] \
                 (orders/cancel.spec.ts), skipped in 2 of 2 runs",
                "T2 not run (no test): no test in the reports names SHOP-214 T2 with the covers \
                 [AC3]",
            ]
        );
        assert!(!got.passed);
    }

    #[test]
    fn two_tests_for_one_row_are_several_and_neither_is_chosen() {
        let mut elsewhere = case(T1, Outcome::Passed, None);
        elsewhere.classname = Some("orders/other.spec.ts".into());
        let got = lines(&[
            case(T1, Outcome::Passed, None),
            elsewhere,
            case(
                "orders › SHOP-214 T1: again [AC1.R1, AC2.T1]",
                Outcome::Passed,
                None,
            ),
        ]);
        assert_eq!(
            got.lines[1],
            "T1 several: 3 tests name SHOP-214 T1 with its covers: SHOP-214 T1: cancels [AC1.R1, \
             AC2.T1] (orders/cancel.spec.ts); SHOP-214 T1: cancels [AC1.R1, AC2.T1] \
             (orders/other.spec.ts); orders › SHOP-214 T1: again [AC1.R1, AC2.T1] \
             (orders/cancel.spec.ts)"
        );
        assert!(!got.passed);
    }

    #[test]
    fn a_test_is_its_classname_and_name_whatever_its_file() {
        let mut with_file = case(T1, Outcome::Passed, None);
        with_file.file = Some("tests/orders/cancel.spec.ts".into());
        let got = lines(&[case(T1, Outcome::Passed, None), with_file]);
        assert_eq!(
            got.lines[1],
            "T1 passed: SHOP-214 T1: cancels [AC1.R1, AC2.T1] (tests/orders/cancel.spec.ts), 2 \
             runs"
        );
    }

    #[test]
    fn what_no_row_counts_is_a_note_once_and_changes_nothing() {
        let names = [
            "SHOP-214 T9: not in the table [AC1]",
            "SHOP-214 T1 and T2 [AC3]",
            "SHOP-214: no id [AC3]",
            "SHOP-214 T2: other covers [AC3, AC1]",
            "SHOP-214 T2: no bracket",
            "SHOP-214 T2: a bad bracket [AC3,AC1]",
            "SHOP-214 T2: a bracket of the wrong ids [ac3]",
        ];
        let mut cases: Vec<TitledCase> = names
            .iter()
            .map(|name| case(name, Outcome::Failure, None))
            .collect();
        // Repeated: still one note.
        cases.push(case(names[0], Outcome::Failure, None));
        cases.push(case(T1, Outcome::Passed, None));
        cases.push(case("SHOP-214 T2: shows [AC3]", Outcome::Passed, None));
        let got = lines(&cases);
        assert!(got.passed, "{:?}", got.lines);
        assert_eq!(got.notes.len(), names.len(), "{:#?}", got.notes);
        assert!(got.notes[0].contains("names SHOP-214 T9, which is not a test case"));
        assert!(got.notes[1].contains("several test case ids, T1 and T2"));
        assert!(got.notes[2].contains("names SHOP-214 and no test case id"));
        assert!(
            got.notes[3].contains("with the covers [AC3, AC1], and T2 covers [AC3]"),
            "{}",
            got.notes[3]
        );
        for note in &got.notes[4..] {
            assert!(
                note.contains("has no last bracket of covers such as [AC3]"),
                "{note}"
            );
        }
    }

    #[test]
    fn the_covers_are_compared_in_order_from_the_last_bracket_only() {
        let got = lines(&[
            case(
                "AC1 cancel › SHOP-214 T1: cancels [AC1.R1, AC2.T1] @ci",
                Outcome::Passed,
                None,
            ),
            case("SHOP-214 T2: shows [AC3, AC3]", Outcome::Passed, None),
        ]);
        assert!(got.passed, "{:?} {:?}", got.lines, got.notes);
        let got = lines(&[case(
            "SHOP-214 T1: cancels [AC2.T1, AC1.R1]",
            Outcome::Passed,
            None,
        )]);
        assert!(got.lines[1].starts_with("T1 not run (no test)"));
        assert_eq!(got.notes.len(), 1);
    }

    #[test]
    fn a_ticket_that_looks_like_a_test_case_id_is_read_as_the_ticket() {
        let got = of(
            "T2-5",
            &rows(),
            &[
                case("T2-5 T1: cancels [AC1.R1, AC2.T1]", Outcome::Passed, None),
                case("T2-5 › T2: shows [AC3]", Outcome::Passed, None),
            ],
        );
        assert!(got.passed, "{:?} {:?}", got.lines, got.notes);
        assert!(got.notes.is_empty());
    }

    #[test]
    fn other_tickets_are_not_read_and_a_table_with_no_test_case_says_so_and_exits_0() {
        let got = lines(&[
            case(
                "SHOP-300 T1: cancels [AC1.R1, AC2.T1]",
                Outcome::Failure,
                None,
            ),
            case("T1: cancels [AC1.R1, AC2.T1]", Outcome::Failure, None),
            case(
                "SHOP-2140 T1: cancels [AC1.R1, AC2.T1]",
                Outcome::Failure,
                None,
            ),
        ]);
        assert!(got.notes.is_empty());
        assert!(got.lines[1].starts_with("T1 not run (no test)"));
        let got = against(
            "SHOP-214",
            &[excluded("AC1")],
            &[fresh(&[]), fresh(&[])],
            Some(APPROVED),
        );
        assert_eq!(
            got.lines[0],
            "results: SHOP-214 — no test case to check: every id of the Plan is excluded, from \
             2 reports"
        );
        assert!(!got.lines.iter().any(|line| line.contains("passed")));
        assert!(got.passed);
        assert_eq!(got.warnings.len(), 1, "{:?}", got.warnings);
        assert!(got.warnings[0].starts_with("no test case to check"));
        assert!(!got.warnings[0].contains("passed"));
    }

    // --- the age of a report (§15 step 3, *from 1.4.0*) -----------------------------

    const T2: &str = "SHOP-214 T2: shows [AC3]";

    fn all_passed() -> Vec<TitledCase> {
        vec![
            case(T1, Outcome::Passed, None),
            case(T2, Outcome::Passed, None),
        ]
    }

    #[test]
    fn a_fresh_report_is_named_with_its_time_and_reads_as_before() {
        let got = against("SHOP-214", &rows(), &[fresh(&all_passed())], Some(APPROVED));
        assert_eq!(
            got.lines[..3],
            [
                "results: SHOP-214 — 2 of 2 test cases passed, from 1 report",
                "test plan: approved 2026-12-25T10:30:12Z, for example/shop#88 at \
                 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b",
                "report: results/junit.xml, made 2026-12-25T10:31:12Z",
            ]
        );
        assert!(got.passed);
        assert!(got.warnings.is_empty());
    }

    #[test]
    fn a_report_from_before_the_approval_is_stale_and_counts_for_no_row() {
        let old = dated(
            "results/old.xml",
            all_passed(),
            ReportTime::At(seconds("2026-12-25T09:50:20Z")),
        );
        let got = against("SHOP-214", &rows(), &[old], Some(APPROVED));
        assert_eq!(
            got.lines,
            [
                "results: SHOP-214 — 0 of 2 test cases passed, from 1 report, and it is stale",
                "test plan: approved 2026-12-25T10:30:12Z, for example/shop#88 at \
                 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b",
                "stale report: results/old.xml, made 2026-12-25T09:50:20Z, before the approval \
                 at 2026-12-25T10:30:12Z; its tests are not counted: run them again",
                "T1 not run (stale report): SHOP-214 T1: cancels [AC1.R1, AC2.T1] \
                 (orders/cancel.spec.ts), only in a stale report",
                "T2 not run (stale report): SHOP-214 T2: shows [AC3] (orders/cancel.spec.ts), \
                 only in a stale report",
            ]
        );
        assert!(!got.passed);
        assert!(got.notes.is_empty() && got.warnings.is_empty());
    }

    #[test]
    fn the_same_second_as_the_approval_is_stale_and_the_next_is_fresh() {
        let at = |seconds: i64| {
            let report = dated("r.xml", all_passed(), ReportTime::At(seconds));
            against("SHOP-214", &rows(), &[report], Some(APPROVED))
        };
        let same = at(seconds(APPROVED));
        assert!(
            same.lines[2].starts_with("stale report: r.xml"),
            "{:?}",
            same.lines
        );
        assert!(!same.passed);
        let next = at(seconds(APPROVED) + 1);
        assert!(
            next.lines[2].starts_with("report: r.xml"),
            "{:?}",
            next.lines
        );
        assert!(next.passed);
    }

    #[test]
    fn a_stale_report_close_to_the_approval_suggests_the_clocks() {
        let hint = "If the tests ran after the approval, check both machines' clocks";
        let minutes_before = |minutes: i64| {
            let report = dated(
                "r.xml",
                all_passed(),
                ReportTime::At(seconds(APPROVED) - minutes * 60),
            );
            against("SHOP-214", &rows(), &[report], Some(APPROVED)).lines[2].clone()
        };
        let nine = minutes_before(9);
        assert!(nine.ends_with(&format!("run them again. {hint}")), "{nine}");
        let eleven = minutes_before(11);
        assert!(eleven.ends_with("run them again"), "{eleven}");
    }

    #[test]
    fn with_several_reports_a_stale_one_is_named_fails_the_results_and_passes_no_row() {
        // T1 passes only in the stale report, T2 in the fresh one.
        let old = dated(
            "results/old.xml",
            vec![case(T1, Outcome::Passed, None)],
            ReportTime::At(seconds("2026-12-24T16:00:00Z")),
        );
        let new = fresh(&[case(T2, Outcome::Passed, None)]);
        let got = against("SHOP-214", &rows(), &[old, new], Some(APPROVED));
        assert_eq!(
            got.lines[0],
            "results: SHOP-214 — 1 of 2 test cases passed, from 2 reports, 1 of them stale"
        );
        assert!(got.lines[2].starts_with("stale report: results/old.xml"));
        assert_eq!(
            got.lines[3],
            "report: results/junit.xml, made 2026-12-25T10:31:12Z"
        );
        assert!(
            got.lines[4].starts_with("T1 not run (stale report): "),
            "{}",
            got.lines[4]
        );
        assert!(got.lines[5].starts_with("T2 passed: "), "{}", got.lines[5]);
        assert!(!got.passed);

        // Every row passes in the fresh report: the stale one still fails the results.
        let old = dated(
            "results/old.xml",
            all_passed(),
            ReportTime::At(seconds("2026-12-24T16:00:00Z")),
        );
        let got = against(
            "SHOP-214",
            &rows(),
            &[old, fresh(&all_passed())],
            Some(APPROVED),
        );
        assert!(got.lines[0].starts_with("results: SHOP-214 — 2 of 2 test cases passed"));
        assert!(!got.passed);

        // A stale report holding a failure does not fail a row the fresh one passes.
        let old = dated(
            "results/old.xml",
            vec![case(T1, Outcome::Failure, None)],
            ReportTime::At(seconds("2026-12-24T16:00:00Z")),
        );
        let outcome = outcome(
            "SHOP-214",
            &rows(),
            &[old, fresh(&all_passed())],
            Approval {
                at: "2026-12-25",
                time: Some(APPROVED),
                source: &source(),
            },
        );
        assert_eq!(outcome.rows[0].state, RowState::Passed);
        assert_eq!(
            outcome.reports.iter().map(|r| r.age).collect::<Vec<_>>(),
            [Age::Stale, Age::Fresh]
        );
        assert!(!outcome.all_passed);
    }

    #[test]
    fn a_report_of_unknown_age_is_counted_as_before_with_a_warning() {
        for (time, why) in [
            (ReportTime::Absent, "its suites have no `timestamp`"),
            (
                ReportTime::NoZone("2026-12-25T09:00:00".into()),
                "its `timestamp` `2026-12-25T09:00:00` has no time zone, and none is assumed",
            ),
            (
                ReportTime::Malformed("soon".into()),
                "its `timestamp` `soon` is not a date and a time",
            ),
        ] {
            let report = dated("results/junit.xml", all_passed(), time);
            let got = against("SHOP-214", &rows(), &[report], Some(APPROVED));
            assert_eq!(
                got.lines[2],
                "report: results/junit.xml, made at a time it does not say, its age unknown"
            );
            assert_eq!(
                got.warnings,
                [format!(
                    "the age of results/junit.xml cannot be checked: {why}, so a run from \
                     before the approval counts as a current one"
                )]
            );
            assert!(got.passed, "{why}");
        }
    }

    #[test]
    fn a_test_plan_approved_before_approved_time_gives_one_warning_and_reads_as_before() {
        let old = dated(
            "results/old.xml",
            all_passed(),
            ReportTime::At(seconds("2026-12-01T08:00:00Z")),
        );
        let got = against("SHOP-214", &rows(), &[old, fresh(&all_passed())], None);
        assert_eq!(
            got.lines[1],
            "test plan: approved on 2026-12-25, at a time not recorded, for example/shop#88 at \
             9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b"
        );
        assert_eq!(
            got.lines[2],
            "report: results/old.xml, made 2026-12-01T08:00:00Z, its age unknown"
        );
        assert_eq!(got.warnings.len(), 1, "{:?}", got.warnings);
        assert!(got.warnings[0].contains("has no `Approved-time`"));
        assert!(got.warnings[0].contains("invar test-plan approve SHOP-214 --reapprove"));
        assert!(got.passed);
    }
}
