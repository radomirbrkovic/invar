//! The test plan: `.invar/tests/<TICKET>/test-plan.md` in a test repository.
//!
//! Implements `contracts/formats/test-plan.md` v1.6.0; section numbers and decision ids
//! below (`§6.4`, `D-7`) point into it. This module reads one file, checks every rule
//! that can be checked from the file alone (§4 to §7), and writes the approval back
//! byte for byte. What a test plan is checked against, its source Plan and the lists of
//! `invar.yaml` (§8, §13), is `crate::test_plan`'s.
//!
//! The header is read as the Plan's is (`format::header`): every line kept verbatim, so
//! an approval changes five values and nothing else (§5.3).

pub mod exclusion;
mod questions;
mod source;
mod table;

#[cfg(test)]
mod tests;

use std::io;
use std::path::Path;

pub use questions::{Question, answers as open_question_answers};
pub use source::{
    CHECKSUM as SOURCE_CHECKSUM, COMMIT as SOURCE_COMMIT, KEYS as SOURCE_KEYS, PR as SOURCE_PR,
    REPOSITORY as SOURCE_REPOSITORY, Source, parse_ref, value_problem,
};
pub use table::{Part, PlanRef, Row, RowId, list_of, parse_covers};

use crate::diagnostics::Diagnostics;
use crate::digest;
use crate::format::header::{self as document, Dialect, HeaderLine, Line};
use crate::format::values::is_ticket;

/// Where test plans live, relative to the project root of the test repository.
pub const TESTS_DIR: &str = ".invar/tests";
/// The test plan, in `.invar/tests/<TICKET>/` (§2).
pub const FILE: &str = "test-plan.md";
/// The source Plan, byte for byte, beside it (§13.1).
pub const SOURCE_FILE: &str = "source.md";
/// Where it was read, beside it (§13.2).
pub const SOURCE_REF_FILE: &str = "source.ref";
/// What changed in the Plan at its last refresh, beside the test plan (§16, *from 1.3.0*).
pub const CHANGES_FILE: &str = "changes.txt";

/// The required heading, the body's first line, and the two optional ones, in order
/// (§6.1).
pub const TEST_CASES: &str = "Test cases";
/// The section of the questions the tester answers before approving (§6.7).
pub const OPEN_QUESTIONS: &str = "Open questions";
pub const HEADINGS: [&str; 3] = [TEST_CASES, "Notes for the writer", "Open questions"];

const TICKET: &str = "Ticket";
const STATUS: &str = "Status";
pub const APPROVED_BY: &str = "Approved-by";
pub const APPROVED_AT: &str = "Approved-at";
/// The moment of the approval, in UTC: optional (§5, *new in 1.4.0*).
pub const APPROVED_TIME: &str = "Approved-time";
pub const APPROVED_CHECKSUM: &str = "Approved-checksum";
/// How many open questions the approval accepted without an answer: optional (§5,
/// *new in 1.5.0*).
pub const ACCEPTED_OPEN_QUESTIONS: &str = "Accepted-open-questions";

/// The approval keys every test plan has, and an approved one has values for (§5,
/// §5.1). `Approved-time` is not one: absent, it means a test plan approved before
/// 1.4.0, which is still approved.
pub const APPROVAL_KEYS: [&str; 3] = [APPROVED_BY, APPROVED_AT, APPROVED_CHECKSUM];

/// Every key only `invar test-plan approve` fills (§5, §14): the three of
/// [`APPROVAL_KEYS`], and the optional `Approved-time` and `Accepted-open-questions`.
/// What the guard denies an agent.
pub const WRITTEN_BY_APPROVE: [&str; 5] = [
    APPROVED_BY,
    APPROVED_AT,
    APPROVED_TIME,
    ACCEPTED_OPEN_QUESTIONS,
    APPROVED_CHECKSUM,
];

const DIALECT: Dialect = Dialect {
    document: "a test plan",
    header: "the test plan's header",
    rule: "test-plan.md §4.2",
};

/// `Status` (§5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Approved,
}

/// The header's known fields. An empty approval value is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub ticket: String,
    pub source: Source,
    pub status: Status,
    pub approved_by: Option<String>,
    pub approved_at: Option<String>,
    /// `Approved-time`; `None` when absent or empty.
    pub approved_time: Option<String>,
    /// `Accepted-open-questions`; `None` when absent or empty.
    pub accepted_open_questions: Option<u32>,
    pub approved_checksum: Option<String>,
}

/// A test plan that breaks no rule of §4 to §7.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPlan {
    header: Header,
    bom: bool,
    opening: Line,
    header_lines: Vec<HeaderLine>,
    closing: Line,
    rest: String,
    body_start: usize,
    /// The 1-based line of each `Source-` key, in the order of [`SOURCE_KEYS`].
    source_lines: [usize; 4],
    /// The `## Test cases` table as written, without the blank lines around it.
    table: String,
    rows: Vec<Row>,
    questions: Vec<Question>,
}

/// What [`TestPlan::check`] found: every problem, and what could be read despite them.
#[derive(Debug)]
pub struct Checked {
    pub problems: Diagnostics,
    /// `Ticket` and its line, when it has the shape of a ticket id.
    pub ticket: Option<(String, usize)>,
    /// `Status`, when it is `draft` or `approved`.
    pub status: Option<Status>,
    /// The approval keys that have a value, with it, well formed or not: what the guard
    /// compares before and after an edit (§14).
    pub approval_values: Vec<(&'static str, String)>,
    /// The four `Source-` values, when each is present and well formed, whatever else the
    /// file holds: what `invar test-plan source` compares a pair with (§13.3).
    pub source: Option<Source>,
    /// The test plan, when there is no problem.
    pub plan: Option<TestPlan>,
    /// The body as written (§4.3), when the delimiters can be read, problems or not.
    pub body: Option<String>,
}

impl TestPlan {
    /// Read a test plan, checking every rule of §4 to §7.
    pub fn parse(text: &str) -> Result<Self, Diagnostics> {
        let checked = Self::check(text);
        match checked.plan {
            Some(plan) => Ok(plan),
            None => Err(checked.problems),
        }
    }

    /// Check a test plan without needing it to be valid.
    pub fn check(text: &str) -> Checked {
        analyze(text)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The questions of `## Open questions`, answered or not (§6.7).
    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The `## Test cases` table as written.
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The 1-based line of the `Source-` key `key` in the header.
    pub fn source_line(&self, key: &str) -> usize {
        SOURCE_KEYS
            .iter()
            .position(|known| *known == key)
            .map_or(1, |index| self.source_lines[index])
    }

    /// The body: from `## Test cases` to the end of the file (§4.3).
    pub fn body(&self) -> &str {
        &self.rest[self.body_start..]
    }

    /// The approval digest of the test plan as it is (§5.2, D-1): the four `Source-`
    /// lines in their fixed order, then the canonical body.
    pub fn approval_digest(&self) -> String {
        digest::digest(&format!(
            "{}{}",
            self.header.source.lines(),
            digest::canonicalize(self.body())
        ))
    }

    /// Mark the test plan approved (§5.3): `Status`, the three approval values and
    /// `Approved-time`, and nothing else. An absent `Approved-time` key is added right
    /// after `Approved-at`.
    pub fn approve(
        &mut self,
        by: &str,
        at: &str,
        time: &str,
        accepted: Option<u32>,
        checksum: &str,
    ) -> Result<(), String> {
        document::check_approver(by, at)?;
        if crate::calendar::parse_utc_time(time).is_none() {
            return Err(format!(
                "the approval time must be `YYYY-MM-DDThh:mm:ssZ`, in UTC: {time:?}"
            ));
        }
        if !document::is_digest(checksum) {
            return Err(format!(
                "the checksum must be `sha256:` and 64 lowercase hex digits: {checksum:?}"
            ));
        }
        for (key, value) in [
            (STATUS, "approved"),
            (APPROVED_BY, by),
            (APPROVED_AT, at),
            (APPROVED_CHECKSUM, checksum),
        ] {
            if let Some(line) = self
                .header_lines
                .iter_mut()
                .find(|line| line.key() == Some(key))
            {
                line.set_value(value);
            }
        }
        self.set_or_add_after(APPROVED_TIME, APPROVED_AT, time);
        // Written only when the approval accepted a question; an earlier approval's
        // count is emptied otherwise (§5.3, *from 1.5.0*).
        let accepted = accepted.filter(|count| *count > 0);
        match accepted {
            Some(count) => {
                self.set_or_add_after(ACCEPTED_OPEN_QUESTIONS, APPROVED_TIME, &count.to_string())
            }
            None => self.set_if_present(ACCEPTED_OPEN_QUESTIONS, ""),
        }
        self.header.accepted_open_questions = accepted;
        self.header.status = Status::Approved;
        self.header.approved_by = Some(by.to_owned());
        self.header.approved_at = Some(at.to_owned());
        self.header.approved_time = Some(time.to_owned());
        self.header.approved_checksum = Some(checksum.to_owned());
        Ok(())
    }

    /// Return the test plan to `draft` after its Plan was refreshed (§13.3): `Status`
    /// and the approval values emptied, `Approved-time` and `Accepted-open-questions` too
    /// when they are there, their keys
    /// kept. No key is added. The `Source-` lines and the body are untouched (D-18).
    pub fn reset_to_draft(&mut self) {
        for (key, value) in [
            (STATUS, "draft"),
            (APPROVED_BY, ""),
            (APPROVED_AT, ""),
            (APPROVED_TIME, ""),
            (ACCEPTED_OPEN_QUESTIONS, ""),
            (APPROVED_CHECKSUM, ""),
        ] {
            if let Some(line) = self
                .header_lines
                .iter_mut()
                .find(|line| line.key() == Some(key))
            {
                line.set_value(value);
            }
        }
        self.header.status = Status::Draft;
        self.header.approved_by = None;
        self.header.approved_at = None;
        self.header.approved_time = None;
        self.header.accepted_open_questions = None;
        self.header.approved_checksum = None;
    }

    /// Set `key` when the header has it; an absent key stays absent.
    fn set_if_present(&mut self, key: &str, value: &str) {
        if let Some(line) = self
            .header_lines
            .iter_mut()
            .find(|line| line.key() == Some(key))
        {
            line.set_value(value);
        }
    }

    /// Set `key`, or add it right after `after` when the header has no such key.
    fn set_or_add_after(&mut self, key: &str, after: &str, value: &str) {
        let index_of = |wanted| {
            self.header_lines
                .iter()
                .position(|line| line.key() == Some(wanted))
        };
        if let Some(index) = index_of(key) {
            self.header_lines[index].set_value(value);
        } else if let Some(index) = index_of(after) {
            let line = self.header_lines[index].field_after(key, value);
            self.header_lines.insert(index + 1, line);
        }
    }

    /// The file, byte for byte as read but for the values an approval wrote.
    pub fn to_text(&self) -> String {
        let mut out = String::with_capacity(self.rest.len() + 512);
        if self.bom {
            out.push('\u{FEFF}');
        }
        self.opening.write_to(&mut out);
        for line in &self.header_lines {
            line.write_to(&mut out);
        }
        self.closing.write_to(&mut out);
        out.push_str(&self.rest);
        out
    }

    /// Replace the file at `path` atomically.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        document::write_atomically(path, &self.to_text())
    }
}

fn analyze(text: &str) -> Checked {
    let mut found = Diagnostics::new();
    let Some(split) = document::split(text, DIALECT, &mut found) else {
        return Checked {
            problems: found,
            ticket: None,
            status: None,
            approval_values: Vec::new(),
            source: None,
            plan: None,
            body: None,
        };
    };
    let lines = document::parse_lines(&split.header, 2, DIALECT, &mut found);
    let header = read_header(&lines, &mut found);

    let (body_start, table, rows, questions) =
        read_body(&split.rest, split.rest_first_line, &mut found);
    let body = split.rest.get(body_start..).map(str::to_owned);

    let plan = match (&header.header, found.is_empty()) {
        (Some(fields), true) => Some(TestPlan {
            header: fields.clone(),
            bom: split.bom,
            opening: split.opening,
            header_lines: lines,
            closing: split.closing,
            rest: split.rest,
            body_start,
            source_lines: header.source_lines,
            table,
            rows,
            questions,
        }),
        _ => None,
    };
    Checked {
        problems: found,
        ticket: header.ticket,
        status: header.status,
        approval_values: header.approval_values,
        source: header.source,
        plan,
        body,
    }
}

// --- the header (§5) -------------------------------------------------------------

struct ReadHeader {
    header: Option<Header>,
    ticket: Option<(String, usize)>,
    status: Option<Status>,
    approval_values: Vec<(&'static str, String)>,
    source: Option<Source>,
    source_lines: [usize; 4],
}

fn read_header(lines: &[HeaderLine], found: &mut Diagnostics) -> ReadHeader {
    let before = found.len();
    let fields = document::fields(lines, 2, found);
    let value_of = |key: &str| {
        fields
            .iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, v, l)| (*v, *l))
    };

    // Present, with a value (§5, D-2).
    let with_value = [
        TICKET,
        SOURCE_KEYS[0],
        SOURCE_KEYS[1],
        SOURCE_KEYS[2],
        SOURCE_KEYS[3],
        STATUS,
    ];
    for key in with_value.iter().chain(APPROVAL_KEYS.iter()) {
        match value_of(key) {
            None => {
                let mut message = format!("the header has no `{key}` key; add it");
                if APPROVAL_KEYS.contains(key) {
                    message.push_str(&format!(
                        " with an empty value (`{key}:`): `invar test-plan approve` fills it in"
                    ));
                }
                if let Some((other, _, line)) = fields
                    .iter()
                    .find(|(k, _, _)| k.eq_ignore_ascii_case(key) && k != key)
                {
                    message.push_str(&format!(
                        ". Line {line} has `{other}`: keys are case-sensitive"
                    ));
                }
                found.general(message);
            }
            Some(("", line)) if with_value.contains(key) => found.at(
                line,
                format!(
                    "`{key}` has no value; a test plan says which Plan it was written from, \
                     in a draft too (test-plan.md §5, D-2)"
                ),
            ),
            Some(_) => {}
        }
    }

    let ticket = value_of(TICKET).filter(|(value, _)| !value.is_empty());
    if let Some((value, line)) = ticket
        && !is_ticket(value)
    {
        found.at(
            line,
            format!(
                "`Ticket` must look like `SHOP-214` (capital letters, a dash, digits); found \
                 `{value}`"
            ),
        );
    }
    for key in SOURCE_KEYS {
        if let Some((value, line)) = value_of(key)
            && !value.is_empty()
            && let Some(problem) = value_problem(key, value)
        {
            found.at(line, problem);
        }
    }
    let status = value_of(STATUS).and_then(|(value, line)| match value {
        "draft" => Some(Status::Draft),
        "approved" => Some(Status::Approved),
        "" => None,
        other => {
            found.at(
                line,
                format!("`Status` must be `draft` or `approved`, exactly; found `{other}`"),
            );
            None
        }
    });
    if let Some((value, line)) = value_of(APPROVED_AT)
        && !value.is_empty()
        && !document::is_date(value)
    {
        found.at(
            line,
            format!("`Approved-at` must be a date written `YYYY-MM-DD`; found `{value}`"),
        );
    }
    if let Some((value, line)) = value_of(APPROVED_TIME)
        && !value.is_empty()
        && crate::calendar::parse_utc_time(value).is_none()
    {
        found.at(
            line,
            format!(
                "`Approved-time` must be a time in UTC written `YYYY-MM-DDThh:mm:ssZ`; found \
                 `{value}`"
            ),
        );
    }
    if let Some((value, line)) = value_of(ACCEPTED_OPEN_QUESTIONS)
        && !value.is_empty()
        && count(value).is_none()
    {
        found.at(
            line,
            format!(
                "`Accepted-open-questions` must be a positive number with no leading zero; \
                 found `{value}`"
            ),
        );
    }
    if let Some((value, line)) = value_of(APPROVED_CHECKSUM)
        && !value.is_empty()
        && !document::is_digest(value)
    {
        found.at(
            line,
            format!(
                "`Approved-checksum` must be `sha256:` followed by 64 lowercase hex digits; \
                 found `{value}`"
            ),
        );
    }

    let filled = |key: &str| {
        value_of(key)
            .map(|(value, _)| value)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let source_lines = SOURCE_KEYS.map(|key| value_of(key).map_or(1, |(_, line)| line));
    let source = SOURCE_KEYS
        .iter()
        .all(|key| filled(key).is_some_and(|value| value_problem(key, &value).is_none()))
        .then(|| Source {
            repository: filled(SOURCE_KEYS[0]).unwrap_or_default(),
            pr: filled(SOURCE_KEYS[1]).unwrap_or_default(),
            commit: filled(SOURCE_KEYS[2]).unwrap_or_default(),
            checksum: filled(SOURCE_KEYS[3]).unwrap_or_default(),
        });
    let header = (found.len() == before).then(|| Header {
        ticket: filled(TICKET).unwrap_or_default(),
        source: Source {
            repository: filled(SOURCE_KEYS[0]).unwrap_or_default(),
            pr: filled(SOURCE_KEYS[1]).unwrap_or_default(),
            commit: filled(SOURCE_KEYS[2]).unwrap_or_default(),
            checksum: filled(SOURCE_KEYS[3]).unwrap_or_default(),
        },
        status: status.unwrap_or(Status::Draft),
        approved_by: filled(APPROVED_BY),
        approved_at: filled(APPROVED_AT),
        approved_time: filled(APPROVED_TIME),
        accepted_open_questions: filled(ACCEPTED_OPEN_QUESTIONS).and_then(|value| count(&value)),
        approved_checksum: filled(APPROVED_CHECKSUM),
    });
    ReadHeader {
        header,
        ticket: ticket
            .filter(|(value, _)| is_ticket(value))
            .map(|(value, line)| (value.to_owned(), line)),
        status,
        approval_values: WRITTEN_BY_APPROVE
            .into_iter()
            .filter_map(|key| filled(key).map(|value| (key, value)))
            .collect(),
        source,
        source_lines,
    }
}

/// A positive number with no leading zero: an `Accepted-open-questions` value.
fn count(value: &str) -> Option<u32> {
    (value.bytes().all(|b| b.is_ascii_digit()) && !value.starts_with('0'))
        .then(|| value.parse().ok())
        .flatten()
        .filter(|count| *count > 0)
}

// --- the body (§6) ------------------------------------------------------------------

/// A level-2 heading's text, after `## `: a line, trailing whitespace trimmed, that is
/// exactly `##` or starts with `## ` (§6.1). Inside a fence too.
fn heading(line: &str) -> Option<&str> {
    let line = line.trim_end();
    if line == "##" {
        Some("")
    } else {
        line.strip_prefix("## ").map(str::trim)
    }
}

/// Read the body: its offset in `rest`, the table as written, and its rows.
/// A level-2 section of the body: the line of its heading, the heading, and its lines.
type Section<'a> = (usize, &'a str, Vec<(usize, &'a str)>);

fn read_body(
    rest: &str,
    first_line: usize,
    found: &mut Diagnostics,
) -> (usize, String, Vec<Row>, Vec<Question>) {
    let Some((body_start, first_index, first)) = document::first_non_blank(rest) else {
        found.general(
            "the body is empty: it starts with `## Test cases` and the table of test cases \
             under it (test-plan.md §6)",
        );
        return (rest.len(), String::new(), Vec::new(), Vec::new());
    };
    let body_first_line = first_line + first_index;
    if heading(first) != Some(TEST_CASES) {
        found.at(
            body_first_line,
            "the body starts with `## Test cases`, right after the header, and the table \
             under it (test-plan.md §6.1)",
        );
    }

    // The sections, each a heading and its lines; text before the first heading is
    // reported above.
    let mut sections: Vec<Section<'_>> = Vec::new();
    for (index, (line, _)) in document::split_lines(&rest[body_start..])
        .into_iter()
        .enumerate()
    {
        let number = body_first_line + index;
        if let Some(name) = heading(line) {
            sections.push((number, name, Vec::new()));
        } else if let Some(section) = sections.last_mut() {
            section.2.push((number, line));
        }
    }

    let mut next = 0;
    let mut table = String::new();
    let mut rows = Vec::new();
    let mut questions = Vec::new();
    for (line, name, content) in &sections {
        match HEADINGS.iter().position(|known| known == name) {
            None => {
                let hint = match HEADINGS
                    .iter()
                    .find(|known| known.eq_ignore_ascii_case(name))
                {
                    Some(known) => format!("write it exactly `## {known}`"),
                    None => format!(
                        "the body holds only {} (test-plan.md §6.1, D-4)",
                        HEADINGS.map(|known| format!("`## {known}`")).join(", ")
                    ),
                };
                found.at(
                    *line,
                    format!("`## {name}` is not a heading of a test plan; {hint}"),
                );
            }
            Some(index) if index < next => found.at(
                *line,
                format!(
                    "`## {name}` comes again, or out of order: the headings are {}, each at \
                     most once and in this order (test-plan.md §6.1)",
                    HEADINGS.map(|known| format!("`## {known}`")).join(", ")
                ),
            ),
            Some(index) => {
                next = index + 1;
                if index == 0 {
                    (table, rows) = read_test_cases(*line, content, found);
                } else if *name == OPEN_QUESTIONS {
                    questions = questions::read(content);
                }
            }
        }
    }
    if !sections.iter().any(|(_, name, _)| *name == TEST_CASES) && heading(first).is_some() {
        found.general("the body has no `## Test cases` section (test-plan.md §6.1)");
    }
    (body_start, table, rows, questions)
}

/// `## Test cases`: one table, blank lines around it, and nothing else (§6.2).
fn read_test_cases(
    heading_line: usize,
    content: &[(usize, &str)],
    found: &mut Diagnostics,
) -> (String, Vec<Row>) {
    let start = content.iter().position(|(_, text)| !text.trim().is_empty());
    let Some(start) = start.filter(|&at| content[at].1.starts_with('|')) else {
        if let Some(at) = start {
            report_stray(content[at], true, found);
        }
        found.at(
            heading_line,
            "`## Test cases` holds no table: add one, `| id | covers | type | area | level | \
             test | run |`, right under the heading (test-plan.md §6.2)",
        );
        for &(line, text) in content
            .iter()
            .skip(start.map_or(content.len(), |at| at + 1))
        {
            if !text.trim().is_empty() {
                report_stray((line, text), false, found);
            }
        }
        return (String::new(), Vec::new());
    };
    let end = content[start..]
        .iter()
        .position(|(_, text)| !text.starts_with('|'))
        .map_or(content.len(), |offset| start + offset);
    for &(line, text) in &content[end..] {
        if !text.trim().is_empty() {
            report_stray((line, text), false, found);
        }
    }
    let lines = &content[start..end];
    let table = lines
        .iter()
        .map(|(_, text)| format!("{text}\n"))
        .collect::<String>();
    (table, table::read(lines, found))
}

/// A line of `## Test cases` that is not the table (§6.2).
fn report_stray((line, text): (usize, &str), before_table: bool, found: &mut Diagnostics) {
    let message = if text.trim_start().starts_with('|') && !text.starts_with('|') {
        "a table line is indented: the table starts in the first column".to_owned()
    } else if text.starts_with('|') {
        "a second table: `## Test cases` holds one table, and nothing else".to_owned()
    } else if before_table {
        "text between `## Test cases` and its table: the table comes right under the heading; \
         notes go under `## Notes for the writer`"
            .to_owned()
    } else {
        "text after the table: `## Test cases` holds one table and nothing else; notes go \
         under `## Notes for the writer`"
            .to_owned()
    };
    found.at(line, format!("{message} (test-plan.md §6.2)"));
}
