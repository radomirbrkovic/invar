//! The `## Test cases` table and its rows (`test-plan.md` §6.3 to §6.6).

use std::fmt;

use crate::diagnostics::Diagnostics;
use crate::format::plan::{is_delimiter, row_cells, says_something};

/// The header row, exactly, in this order (§6.3, D-3).
pub const COLUMNS: [&str; 7] = ["id", "covers", "type", "area", "level", "test", "run"];

/// What `test` holds for a test still to be written (§6.4).
pub const NEW: &str = "new";

/// A test case id, the `-` of a row that excludes ids, or the id of a retired row
/// (§6.4 to §6.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    /// `T<n>`.
    Test(u64),
    Excluded,
    /// `T<n>` with `covers` `-`: a test case no longer, its id kept (§6.6, *from 1.3.0*).
    Retired(u64),
}

impl fmt::Display for RowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Test(number) | Self::Retired(number) => write!(f, "T{number}"),
            Self::Excluded => f.write_str("-"),
        }
    }
}

/// A case or a transition of a criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Case(u64),
    Transition(u64),
}

/// An id of the source Plan: `AC1`, `AC1.R2`, `AC1.T1` (§6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanRef {
    pub criterion: u64,
    pub part: Option<Part>,
}

impl fmt::Display for PlanRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AC{}", self.criterion)?;
        match self.part {
            Some(Part::Case(number)) => write!(f, ".R{number}"),
            Some(Part::Transition(number)) => write!(f, ".T{number}"),
            None => Ok(()),
        }
    }
}

impl PlanRef {
    /// Whether a `-` row naming `self` excludes `other`: the same id, or `other` is a
    /// case or a transition of the criterion `self` names (§6.5).
    pub fn excludes(&self, other: &PlanRef) -> bool {
        self == other || (self.part.is_none() && self.criterion == other.criterion)
    }
}

/// One row of the table, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 1-based line in the file.
    pub line: usize,
    pub id: RowId,
    /// Each id once, in the order written.
    pub covers: Vec<PlanRef>,
    pub kind: String,
    pub area: String,
    pub level: String,
    /// `new`, a path, or, in a row with id `-` or a retired row, the reason.
    pub test: String,
    pub run: String,
}

impl Row {
    /// The path of the existing test a test case extends, if it names one.
    pub fn extends(&self) -> Option<&str> {
        match self.id {
            RowId::Test(_) if self.test != NEW => Some(&self.test),
            _ => None,
        }
    }
}

/// Read the table's lines, `(line number, text)`, checking §6.3 to §6.6. Rows that
/// break a rule are reported and left out.
pub(super) fn read(lines: &[(usize, &str)], found: &mut Diagnostics) -> Vec<Row> {
    let Some(&(header_line, header)) = lines.first() else {
        return Vec::new();
    };
    let columns = row_cells(header);
    if columns != COLUMNS {
        found.at(
            header_line,
            format!(
                "the table's header must be exactly `| {} |`, in this order, lower case \
                 (test-plan.md §6.3, D-3)",
                COLUMNS.join(" | ")
            ),
        );
        return Vec::new();
    }
    let Some(&(delimiter_line, delimiter)) = lines.get(1) else {
        found.at(
            header_line,
            "the header is not followed by a delimiter row such as \
             `|----|--------|------|------|-------|------|-----|`",
        );
        return Vec::new();
    };
    let delimiters = row_cells(delimiter);
    if delimiters.len() != COLUMNS.len() || !delimiters.iter().all(|cell| is_delimiter(cell)) {
        found.at(
            delimiter_line,
            "the second row must be the delimiter row: seven cells, each one or more `-`, \
             with an optional `:` at either end",
        );
        return Vec::new();
    }
    if lines.len() == 2 {
        found.at(
            delimiter_line,
            "the table has no row: add a test case, `| T1 | AC1 | … |`, or a row with id `-` \
             for ids this test plan does not cover",
        );
        return Vec::new();
    }

    let mut rows = Vec::new();
    for &(line, text) in &lines[2..] {
        let cells = row_cells(text);
        if cells.len() != COLUMNS.len() {
            found.at(
                line,
                format!(
                    "the row has {} cells; every row has seven, one per column (an empty cell \
                     is written `| |`)",
                    cells.len()
                ),
            );
            continue;
        }
        if let Some(row) = read_row(line, &cells, found) {
            rows.push(row);
        }
    }
    check_ids(&rows, found);
    check_exclusions(&rows, found);
    rows
}

fn read_row(line: usize, cells: &[String], found: &mut Diagnostics) -> Option<Row> {
    let id = match cells[0].as_str() {
        "-" => Some(RowId::Excluded),
        "—" | "–" | "--" => {
            found.at(
                line,
                format!(
                    "`{}` is not `-`: a row that excludes ids has the id `-`, one hyphen-minus \
                     (test-plan.md §6.5)",
                    cells[0]
                ),
            );
            None
        }
        "" => {
            found.at(
                line,
                "the id is empty: write the next test case id, `T<n>`, or `-` for ids this test \
                 plan does not cover",
            );
            None
        }
        token => match test_id(token) {
            Some(number) => Some(RowId::Test(number)),
            None => {
                found.at(
                    line,
                    format!(
                        "`{token}` is not a test case id: `T` and a positive integer with no \
                         leading zero, such as `T1`, or `-` (test-plan.md §6.4)"
                    ),
                );
                None
            }
        },
    };
    // A test case id whose `covers` is `-` is a retired row (§6.6).
    let id = match id {
        Some(RowId::Test(number)) if cells[1] == "-" => Some(RowId::Retired(number)),
        id => id,
    };
    let covers = if matches!(id, Some(RowId::Retired(_))) {
        Vec::new()
    } else {
        match parse_covers(&cells[1]) {
            Ok(covers) => covers,
            Err(problem) => {
                found.at(line, problem);
                Vec::new()
            }
        }
    };
    let [kind, area, level, test, run] = [
        cells[2].clone(),
        cells[3].clone(),
        cells[4].clone(),
        cells[5].clone(),
        cells[6].clone(),
    ];
    if let Some(RowId::Retired(number)) = id {
        let filled = filled(&[
            ("type", &kind),
            ("area", &area),
            ("level", &level),
            ("run", &run),
        ]);
        if !filled.is_empty() {
            found.at(
                line,
                format!(
                    "`T{number}` is retired, as its `covers` is `-`, and runs no test, so its {} \
                     must be empty (test-plan.md §6.6)",
                    filled
                ),
            );
        }
        if !says_something(&test) {
            found.at(
                line,
                format!(
                    "`T{number}` is retired, as its `covers` is `-`, and gives its reason in the \
                     `test` cell: why it is a test case no longer, such as `removed: AC1.R3 is \
                     no longer in the Plan`; a placeholder (`TBD`, `n/a`, `_none_`) is not a \
                     reason (test-plan.md §6.6)"
                ),
            );
        }
    } else if id != Some(RowId::Excluded) {
        for (column, value) in [
            ("type", &kind),
            ("area", &area),
            ("level", &level),
            ("run", &run),
        ] {
            if let Some(problem) = value_problem(column, value) {
                found.at(line, problem);
            }
        }
        if test.is_empty() {
            found.at(
                line,
                "`test` is empty: write `new` for a test still to be written, or the path \
                 of the existing test this test case extends",
            );
        } else if test != NEW
            && let Some(reason) = path_problem(&test)
        {
            found.at(
                line,
                format!(
                    "`test` is `new` or a path relative to the test repository's root, \
                     found `{test}`: {reason} (test-plan.md §6.4)"
                ),
            );
        }
    } else {
        let filled = filled(&[
            ("type", &kind),
            ("area", &area),
            ("level", &level),
            ("run", &run),
        ]);
        if !filled.is_empty() {
            found.at(
                line,
                format!(
                    "a row with id `-` runs no test, so its {filled} must be empty \
                     (test-plan.md §6.5)"
                ),
            );
        }
        if !says_something(&test) {
            found.at(
                line,
                "a row with id `-` gives its reason in the `test` cell: why these ids are \
                 not covered, such as `lower-level: the application's request tests cover \
                 it`; a placeholder (`TBD`, `n/a`, `_none_`) is not a reason (test-plan.md §6.5)",
            );
        }
    }
    // Kept with its problems, so that a `-` row still excludes what it names (§6.5).
    Some(Row {
        id: id?,
        line,
        covers,
        kind,
        area,
        level,
        test,
        run,
    })
}

/// The cells of `columns` that are not empty, named for a message: "`type`, `run`".
fn filled(columns: &[(&str, &String)]) -> String {
    columns
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(column, _)| format!("`{column}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Test case ids are unique, contiguous from `T1`, and in order, a retired row's id
/// counted as a test case's is (§6.4, §6.6).
fn check_ids(rows: &[Row], found: &mut Diagnostics) {
    let mut expected = 1;
    let mut seen: Vec<(u64, usize)> = Vec::new();
    for row in rows {
        let (RowId::Test(number) | RowId::Retired(number)) = row.id else {
            continue;
        };
        if let Some((_, first)) = seen.iter().find(|(seen, _)| *seen == number) {
            found.at(
                row.line,
                format!("`T{number}` appears twice (first on line {first}); give each test case its own id"),
            );
            continue;
        }
        if number != expected {
            found.at(
                row.line,
                format!(
                    "`T{number}` is out of sequence: test case ids run from `T1` in table \
                     order, with no gap, so this row is `T{expected}`; a test case that is one \
                     no longer stays in the table as a retired row, its `covers` `-`, so that \
                     no id moves (test-plan.md §6.4, §6.6)"
                ),
            );
        }
        seen.push((number, row.line));
        expected = expected.max(number) + 1;
    }
}

/// A test case row names no id a `-` row excludes (§6.5).
fn check_exclusions(rows: &[Row], found: &mut Diagnostics) {
    let excluded: Vec<(&PlanRef, usize)> = rows
        .iter()
        .filter(|row| row.id == RowId::Excluded)
        .flat_map(|row| row.covers.iter().map(move |id| (id, row.line)))
        .collect();
    for row in rows.iter().filter(|row| row.id != RowId::Excluded) {
        for id in &row.covers {
            if let Some((by, line)) = excluded.iter().find(|(by, _)| by.excludes(id)) {
                found.at(
                    row.line,
                    format!(
                        "`{}` covers `{id}`, which the `-` row on line {line} excludes with \
                         `{by}`: an id is covered or excluded, not both (test-plan.md §6.5)",
                        row.id
                    ),
                );
            }
        }
    }
}

/// `T<n>`: a positive integer with no leading zero.
fn test_id(token: &str) -> Option<u64> {
    number(token.strip_prefix('T')?)
}

fn number(digits: &str) -> Option<u64> {
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A `covers` cell: ids of the source Plan separated by a comma and one space, each
/// read once (§6.4).
pub fn parse_covers(cell: &str) -> Result<Vec<PlanRef>, String> {
    if cell.is_empty() {
        return Err(
            "`covers` is empty: name the ids of the Plan this row covers, or excludes, such \
             as `AC1, AC2.R3` (test-plan.md §6.4)"
                .to_owned(),
        );
    }
    let mut ids = Vec::new();
    for token in cell.split(", ") {
        let Some(id) = plan_ref(token) else {
            let message = if token.contains([',', ';', ' ', '\t']) || token.is_empty() {
                format!(
                    "`covers` is `{cell}`: separate ids with a comma and one space, such as \
                     `AC1.R1, AC2.T1` (test-plan.md §6.4)"
                )
            } else {
                format!(
                    "`{token}` in `covers` is not an id of the Plan: a criterion `AC1`, a case \
                     `AC1.R2` or a transition `AC1.T1` (test-plan.md §6.4)"
                )
            };
            return Err(message);
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn plan_ref(token: &str) -> Option<PlanRef> {
    let rest = token.strip_prefix("AC")?;
    let (criterion, part) = match rest.split_once('.') {
        None => (rest, None),
        Some((criterion, part)) => (criterion, Some(part)),
    };
    let criterion = number(criterion)?;
    let part = match part {
        None => None,
        Some(part) => Some(if let Some(digits) = part.strip_prefix('R') {
            Part::Case(number(digits)?)
        } else {
            Part::Transition(number(part.strip_prefix('T')?)?)
        }),
    };
    Some(PlanRef { criterion, part })
}

/// What is wrong with a `type`, `area`, `level` or `run` cell of a test case row (§6.4).
fn value_problem(column: &str, value: &str) -> Option<String> {
    if value.is_empty() {
        return Some(format!(
            "`{column}` is empty: a test case has one `{column}`, from `tests.{}` in invar.yaml",
            list_of(column)
        ));
    }
    value.contains(|c: char| c == ',' || c.is_whitespace()).then(|| {
        format!(
            "`{column}` holds one value, found `{value}`: no value of `tests.{}` has a comma or \
             whitespace, so two values are two test cases (test-plan.md §6.4)",
            list_of(column)
        )
    })
}

/// The list in `invar.yaml` a column's values come from (`invar-yaml.md` §3.11).
pub fn list_of(column: &str) -> &'static str {
    match column {
        "type" => "types",
        "area" => "areas",
        "level" => "levels",
        _ => "run",
    }
}

/// What is wrong with a `test` path, if anything (§6.4).
fn path_problem(path: &str) -> Option<&'static str> {
    let drive = matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if path.starts_with(['/', '\\']) || drive {
        Some("it is absolute")
    } else if path.contains('\\') {
        Some("separate its parts with `/`, not `\\`")
    } else if path.ends_with('/') {
        Some("remove the trailing `/`")
    } else if path.split('/').any(str::is_empty) {
        Some("it has an empty segment, `//`")
    } else if path
        .split('/')
        .any(|segment| segment == "." || segment == "..")
    {
        Some("it has a `.` or `..` segment")
    } else {
        None
    }
}
