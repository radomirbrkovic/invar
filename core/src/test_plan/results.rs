//! `invar test-plan results`: whether each test case of an approved test plan passed,
//! in the team's own JUnit reports (`test-plan.md` §15).
//!
//! A report is read by `test-results.md` §2.4, without `file` required. A test is its
//! `classname` and its `name`, with every occurrence across the reports; it is the test
//! of a row when its name names the ticket, exactly one test case id, and the row's
//! covers in its last bracket (§4.3, §4.4). Nothing is chosen between two tests of one
//! row (D-16), and what no row counts is a note (D-17).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::format::junit::{
    self, JunitError, Outcome, TitledCase, last_bracket, names_ticket, test_case_ids,
};
use crate::format::test_plan::{PlanRef, Row, RowId, parse_covers};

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

/// Every test case of every report, in the order given. Every report that cannot be
/// read is named.
pub fn read(root: &Path, reports: &Reports) -> Result<Vec<TitledCase>, ReportError> {
    let mut cases = Vec::new();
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
            Ok(read) => cases.extend(read),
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
        Ok(cases)
    } else {
        Err(ReportError { problems })
    }
}

/// What `results` prints, and whether every test case passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The summary, then a line per test case, for stdout.
    pub lines: Vec<String>,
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
    /// The tests counted for it, in the order the reports hold them.
    pub tests: Vec<Named>,
}

/// Every test case row of a test plan, read against the reports: what `results`
/// prints and the render writes, computed once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<RowOutcome>,
    /// Each once, without the `note: ` prefix.
    pub notes: Vec<String>,
    pub passed: usize,
    pub total: usize,
    /// The summary line.
    pub summary: String,
}

/// The report of `ticket`'s test case rows against the test cases of `reports` reports.
pub fn report(ticket: &str, rows: &[Row], cases: &[TitledCase], reports: usize) -> Report {
    let outcome = outcome(ticket, rows, cases, reports);
    let mut lines = vec![outcome.summary];
    lines.extend(outcome.rows.into_iter().map(|row| row.line));
    Report {
        lines,
        notes: outcome.notes,
        passed: outcome.passed == outcome.total,
    }
}

/// Each test case row of `rows` against the test cases of `reports` reports (§15 steps
/// 3 and 4).
pub fn outcome(ticket: &str, rows: &[Row], cases: &[TitledCase], reports: usize) -> Rows {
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

    let mut notes = Vec::new();
    let mut claims: Vec<(u64, &Test<'_>)> = Vec::new();
    for test in &tests {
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

    let mut out = Vec::new();
    let mut passed = 0;
    for row in rows {
        let RowId::Test(id) = row.id else {
            continue;
        };
        let found: Vec<&Test<'_>> = claims
            .iter()
            .filter(|(claimed, _)| *claimed == id)
            .map(|(_, test)| *test)
            .collect();
        let (state, line) = match found.as_slice() {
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
    let noun = if reports == 1 { "report" } else { "reports" };
    Rows {
        summary: format!(
            "results: {ticket} — {passed} of {total} test cases passed, from {reports} {noun}"
        ),
        rows: out,
        notes,
        passed,
        total,
    }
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

    fn lines(cases: &[TitledCase]) -> Report {
        report("SHOP-214", &rows(), cases, 1)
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
        let got = report(
            "T2-5",
            &rows(),
            &[
                case("T2-5 T1: cancels [AC1.R1, AC2.T1]", Outcome::Passed, None),
                case("T2-5 › T2: shows [AC3]", Outcome::Passed, None),
            ],
            1,
        );
        assert!(got.passed, "{:?} {:?}", got.lines, got.notes);
        assert!(got.notes.is_empty());
    }

    #[test]
    fn other_tickets_are_not_read_and_an_empty_table_passes() {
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
        let got = report("SHOP-214", &[excluded("AC1")], &[], 2);
        assert_eq!(
            got.lines,
            ["results: SHOP-214 — 0 of 0 test cases passed, from 2 reports"]
        );
        assert!(got.passed);
    }
}
