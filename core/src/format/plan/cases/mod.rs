//! A criterion's case tables and diagrams (contract §6.7).
//!
//! Which lines belong to a table or a diagram is decided by [`Blocks::take`],
//! which reading the criteria and checking them both call first, so the two
//! cannot disagree about it. What they hold is read by [`read`], which reports
//! each rule a line breaks: the check of a draft and the read of an approved Plan
//! (D-28) are one pass. The read keeps a criterion's cases and transitions only
//! when that pass found nothing, all or nothing per criterion.
//!
//! Structure only, never meaning (D-24): whether the rows hold every
//! combination, or the arrows every status, is the developer's judgement at the
//! gate. Of a mermaid block, only the type line and the transition lines are
//! read; mermaid itself is neither interpreted nor validated (D-26).

use crate::diagnostics::Diagnostics;

use super::criteria::{Numbered, check_sequence, citation};
use super::sections::fence_marker;

#[cfg(test)]
mod tests;

/// One row of a case table: `R1` and its cells, by column (§6.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// `R<n>`, without the criterion: `AC2.R1` is `AC2`'s case `R1`.
    pub id: String,
    pub inputs: Vec<Cell>,
    /// The columns whose header starts with `→ `, named without it (D-25).
    pub results: Vec<Cell>,
    /// The invariants its `inv` cell cites, by number, in the order written (D-29).
    /// Empty when the table has no `inv` column, or the cell is empty.
    pub invariants: Vec<u64>,
    /// 1-based line of the row in the file.
    pub line: usize,
    /// 1-based line of its table's header in the file: which table of the
    /// criterion it belongs to.
    pub table: usize,
    /// Whether its table has an `inv` column (D-29), so that an empty cell there can
    /// be told from no column at all.
    pub inv_column: bool,
}

/// A cell of a case row, with the name of its column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub column: String,
    /// Without the whitespace around it, and with `\|` read as `|`. May be empty.
    pub value: String,
}

/// A labelled transition of a diagram: `pending --> cancelled: T1 cancel` (§6.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    /// `T<n>`, without the criterion: `AC3.T1` is `AC3`'s transition `T1`.
    pub id: String,
    pub from: String,
    pub to: String,
    /// The label after the id.
    pub text: String,
    /// The states as the diagram writes them: in a flowchart, a node with its
    /// shape (`P[Pending]`); otherwise the same as `from` and `to`. What the gate
    /// shows (§5.3 step 4).
    pub from_as_written: String,
    pub to_as_written: String,
    /// 1-based line of the transition in the file.
    pub line: usize,
}

/// A criterion's mermaid block as written: what a viewer renders (`plan-render.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagram {
    /// 1-based line of its opening fence in the file.
    pub line: usize,
    /// The lines between its fences, without the indentation of the opening fence,
    /// joined by `\n`. Never read for meaning (D-26).
    pub source: String,
}

/// What a run of lines under a criterion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Table,
    Diagram,
}

/// A case table or a mermaid block, as its lines were taken from the section.
#[derive(Debug)]
pub(super) struct Block {
    pub(super) kind: Kind,
    /// The line of a table's first row, or of a diagram's opening fence.
    pub(super) line: usize,
    /// The item it belongs to, by its place among the items of the section;
    /// `None` when it is not indented under one.
    pub(super) owner: Option<usize>,
    /// The whitespace before its first line, which `plan approve` keeps (§5.3).
    pub(super) indent: String,
    /// A table's rows, or the lines between a diagram's fences, each with its line.
    rows: Vec<(usize, String)>,
    /// A diagram's lines between its fences, without the fence's indentation, as
    /// written; empty for a table.
    source: Vec<String>,
    /// Whether a diagram's closing fence was found. A table is always closed.
    closed: bool,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Prose,
    Table,
    /// Inside a mermaid block opened by `count` of `marker`.
    Diagram(char, usize),
    /// Another fenced block: its lines are read as they were before 1.11.0, and a
    /// `|` in it does not start a table.
    Fence(char, usize),
}

/// The fence that closes one opened by `count` of `marker`: as many or more of
/// the same character, and nothing after them (CommonMark).
fn closes(trimmed: &str, marker: char, count: usize) -> bool {
    fence_marker(trimmed)
        .is_some_and(|(found, length, bare)| found == marker && length >= count && bare)
}

/// The tables and diagrams of a section, collected line by line.
#[derive(Debug)]
pub(super) struct Blocks {
    state: State,
    blocks: Vec<Block>,
}

impl Blocks {
    pub(super) fn new() -> Self {
        Self {
            state: State::Prose,
            blocks: Vec::new(),
        }
    }

    /// Whether `visible`, at `line`, belongs to a table or a diagram, its fences
    /// included. Such a line is kept here and is not the caller's to read. `owner`
    /// is the item a block starting at this line would belong to: the item above
    /// it, when the line is indented under one.
    pub(super) fn take(&mut self, visible: &str, line: usize, owner: Option<usize>) -> bool {
        let trimmed = visible.trim();
        match self.state {
            State::Diagram(marker, count) => {
                if let Some(block) = self.blocks.last_mut() {
                    if closes(trimmed, marker, count) {
                        block.closed = true;
                        self.state = State::Prose;
                    } else {
                        block.rows.push((line, trimmed.to_owned()));
                        let unindented = visible.strip_prefix(block.indent.as_str());
                        block
                            .source
                            .push(unindented.unwrap_or(visible.trim_start()).to_owned());
                    }
                }
                return true;
            }
            State::Fence(marker, count) => {
                if closes(trimmed, marker, count) {
                    self.state = State::Prose;
                }
                return false;
            }
            State::Table if trimmed.starts_with('|') => {
                if let Some(block) = self.blocks.last_mut() {
                    block.rows.push((line, trimmed.to_owned()));
                }
                return true;
            }
            State::Table | State::Prose => self.state = State::Prose,
        }
        if let Some((marker, count, _)) = fence_marker(trimmed) {
            // The markers are ASCII, so `count` is a byte offset.
            if trimmed[count..].trim() == "mermaid" {
                self.state = State::Diagram(marker, count);
                self.blocks.push(Block {
                    kind: Kind::Diagram,
                    line,
                    owner,
                    indent: indent(visible),
                    rows: Vec::new(),
                    source: Vec::new(),
                    closed: false,
                });
                return true;
            }
            self.state = State::Fence(marker, count);
            return false;
        }
        if !trimmed.starts_with('|') {
            return false;
        }
        self.state = State::Table;
        self.blocks.push(Block {
            kind: Kind::Table,
            line,
            owner,
            indent: indent(visible),
            rows: vec![(line, trimmed.to_owned())],
            source: Vec::new(),
            closed: true,
        });
        true
    }

    /// How many tables and diagrams have started so far.
    pub(super) fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Every table and diagram, in file order.
    pub(super) fn finish(self) -> Vec<Block> {
        self.blocks
    }
}

fn indent(visible: &str) -> String {
    visible[..visible.len() - visible.trim_start().len()].to_owned()
}

/// The diagrams among `blocks`, in file order, as written.
pub(super) fn diagrams(blocks: &[&Block]) -> Vec<Diagram> {
    blocks
        .iter()
        .filter(|block| block.kind == Kind::Diagram)
        .map(|block| Diagram {
            line: block.line,
            source: block.source.join("\n"),
        })
        .collect()
}

/// The problem of a table or a diagram that belongs to no criterion.
pub(super) fn orphan(block: &Block) -> &'static str {
    match block.kind {
        Kind::Table => {
            "a case table belongs to a criterion: indent every row by two spaces under the \
             criterion's item, after its line (plan-header.md §6.7)"
        }
        Kind::Diagram => {
            "a diagram belongs to a criterion: indent its fences by two spaces under the \
             criterion's item, after its line (plan-header.md §6.7)"
        }
    }
}

/// What the tables and diagrams of one criterion hold, in file order.
#[derive(Debug, Default)]
pub(super) struct Examples {
    pub(super) cases: Vec<Case>,
    pub(super) transitions: Vec<Transition>,
    /// The lines of the diagrams that are transitions, by the line they were
    /// taken at.
    transition_lines: Vec<usize>,
}

/// A diagram's lines that are not transitions and not empty, as written, in
/// order: its type, notes, unlabelled edges, declarations. The gate shows them, so
/// that nothing under the checksum is hidden from it (§5.3 step 4).
pub(super) fn other_lines(block: &Block, read: &Examples) -> Vec<String> {
    block
        .rows
        .iter()
        .filter(|(line, text)| !text.is_empty() && !read.transition_lines.contains(line))
        .map(|(_, text)| text.clone())
        .collect()
}

/// The cases and transitions of one criterion, from its blocks in file order.
/// `number` is the criterion's, when its id is valid; references in messages then
/// name it. Every rule a block breaks goes to `found`, and a row or a transition
/// that breaks one is left out.
pub(super) fn read(blocks: &[&Block], number: Option<u64>, found: &mut Diagnostics) -> Examples {
    let scope = number.map_or_else(String::new, |number| format!("AC{number}."));
    let mut case_ids = Ids::default();
    let mut transition_ids = Ids::default();
    let mut read = Examples::default();
    for block in blocks {
        match block.kind {
            Kind::Table => read_table(block, &mut read.cases, &mut case_ids, found),
            Kind::Diagram => {
                read_diagram(block, &mut read, &mut transition_ids, found);
            }
        }
    }
    case_ids.check(&scope, "R", "case", found);
    transition_ids.check(&scope, "T", "transition", found);
    read
}

/// The ids of one kind in a criterion, with their lines, for [`check_sequence`].
#[derive(Default)]
struct Ids {
    seen: Vec<(u64, usize)>,
    /// Rows that should have held an id and do not.
    without_valid_id: u64,
}

impl Ids {
    fn check(&self, scope: &str, letter: &str, thing: &str, found: &mut Diagnostics) {
        check_sequence(
            &self.seen,
            self.without_valid_id,
            &Numbered {
                scope,
                letter,
                thing,
                section: "§6.7",
            },
            found,
        );
    }
}

/// A column of a case table after `case`.
enum Column<'a> {
    Input(&'a str),
    Result(&'a str),
    /// `inv`: the invariants the row is the case protecting (D-29). Neither an
    /// input nor a result.
    Invariants,
}

/// The header of the invariant column, exactly.
const INV: &str = "inv";

/// Why a header names no column.
enum NotAColumn {
    /// Empty, or `→` with nothing after it.
    NoName,
    /// `→` and a name with no space between: meant as a result, and not marked as
    /// one (D-25).
    NoSpace,
    /// `INV`, `Inv`: meant as the invariant column, and not written as it (D-29).
    InvCase,
}

/// What a header names a column: the invariant column when it is exactly `inv`
/// (D-29), a result when it starts with `→` and a space (D-25), an input when it
/// does not start with `→`. `inv` in another case is none of them.
fn column(header: &str) -> Result<Column<'_>, NotAColumn> {
    match header.strip_prefix('→') {
        _ if header.is_empty() || header == "→" => Err(NotAColumn::NoName),
        _ if header == INV => Ok(Column::Invariants),
        _ if header.to_lowercase() == INV => Err(NotAColumn::InvCase),
        Some(rest) if !rest.starts_with(' ') => Err(NotAColumn::NoSpace),
        Some(rest) => Ok(Column::Result(rest.trim())),
        None => Ok(Column::Input(header)),
    }
}

const TABLE_FORM: &str = "`| case | <input> | → <result> |`";

fn read_table(block: &Block, read: &mut Vec<Case>, ids: &mut Ids, found: &mut Diagnostics) {
    let rows: Vec<(usize, Vec<String>)> = block
        .rows
        .iter()
        .map(|(line, text)| (*line, cells(text)))
        .collect();
    let (header_line, header) = &rows[0];
    let header_line = *header_line;

    if header.first().map(String::as_str) != Some("case") {
        found.at(
            header_line,
            format!(
                "a case table starts with the column `case`, and this one starts with `{}`; \
                 write its header as {TABLE_FORM} (plan-header.md §6.7)",
                header.first().map_or("", String::as_str)
            ),
        );
        // Without the column, its first cells are not ids: reporting each would
        // only repeat this.
        ids.without_valid_id += rows.len().saturating_sub(2) as u64;
        return;
    }

    let mut columns = Vec::new();
    let mut named = true;
    // Each column's name as compared, by its 1-based place, `case` first: a case
    // cannot have two values for `provider`, and no reader could say which one a
    // facts table, a test or the review means (D-25).
    let mut names: Vec<(usize, String)> = vec![(1, "case".to_owned())];
    for (index, name) in header.iter().enumerate().skip(1) {
        match column(name) {
            Ok(column) => {
                let compared = match column {
                    Column::Input(name) | Column::Result(name) => name.trim().to_lowercase(),
                    // Two `inv` columns have a problem of their own, below; a key no
                    // header can be keeps them apart here.
                    Column::Invariants => format!("\0{index}"),
                };
                if let Some((first, _)) = names.iter().find(|(_, seen)| *seen == compared) {
                    named = false;
                    found.at(
                        header_line,
                        format!(
                            "columns {first} and {} of this case table are both named \
                             `{compared}`, compared without `→ `, trimmed and \
                             case-insensitively; give each column its own name \
                             (plan-header.md §6.7)",
                            index + 1
                        ),
                    );
                }
                names.push((index + 1, compared));
                columns.push(column);
            }
            Err(NotAColumn::NoName) => {
                named = false;
                found.at(
                    header_line,
                    format!(
                        "column {} of this case table has no name; name every column, a result \
                         as `→ <name>` (plan-header.md §6.7)",
                        index + 1
                    ),
                );
            }
            Err(NotAColumn::NoSpace) => {
                named = false;
                found.at(
                    header_line,
                    format!(
                        "`{name}` starts with `→` and is not a result column: a result's header \
                         is `→`, a space and its name, as in `→ {}` (plan-header.md §6.7)",
                        name.trim_start_matches('→')
                    ),
                );
            }
            Err(NotAColumn::InvCase) => {
                named = false;
                found.at(
                    header_line,
                    format!(
                        "`{name}` is not a column header: the column that cites invariants is \
                         headed `inv`, in lower case (plan-header.md §6.7)"
                    ),
                );
            }
        }
    }
    let count = |wanted: fn(&Column) -> bool| columns.iter().filter(|c| wanted(c)).count();
    let inputs = count(|column| matches!(column, Column::Input(_)));
    let results = count(|column| matches!(column, Column::Result(_)));
    let invariant_columns = count(|column| matches!(column, Column::Invariants));
    if invariant_columns > 1 {
        found.at(
            header_line,
            format!(
                "this case table has {invariant_columns} `inv` columns; cite every invariant \
                 a row protects in one `inv` cell, as in `INV-1, INV-3` (plan-header.md §6.7)"
            ),
        );
    }
    if named && inputs == 0 {
        found.at(
            header_line,
            format!(
                "this case table has no input column; after `case`, name at least one input, \
                 as in {TABLE_FORM} (plan-header.md §6.7)"
            ),
        );
    }
    if named && results == 0 {
        found.at(
            header_line,
            format!(
                "this case table has no result column; a result's header starts with `→` and \
                 a space, as in {TABLE_FORM} (plan-header.md §6.7)"
            ),
        );
    }
    let well_formed = named && inputs > 0 && results > 0 && invariant_columns <= 1;

    let mut body = &rows[1..];
    match body.first() {
        Some((line, cells)) if cells.iter().all(|cell| is_delimiter(cell)) => {
            if cells.len() != header.len() {
                found.at(
                    *line,
                    format!(
                        "this delimiter row has {} cells and the header {}; write one `---` \
                         per column (plan-header.md §6.7)",
                        cells.len(),
                        header.len()
                    ),
                );
            }
            body = &body[1..];
        }
        Some((line, _)) => found.at(
            *line,
            "the second row of a case table is its delimiter row, one `---` per column, as \
             in `|------|-----|------|` (plan-header.md §6.7)",
        ),
        None => found.at(
            header_line,
            "this case table has a header and nothing else; add its delimiter row, \
             `|------|-----|------|`, and a row per case (plan-header.md §6.7)",
        ),
    }
    if body.is_empty() && rows.len() > 1 {
        found.at(
            header_line,
            "this case table has no case; add a row per case, starting with its id, as in \
             `| R1 | … |` (plan-header.md §6.7)",
        );
    }

    for (line, cells) in body {
        let id = cells.first().map_or("", String::as_str);
        let number = id_number(id, 'R');
        match number {
            Some(number) => ids.seen.push((number, *line)),
            None => {
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "`{id}` is not a case id; a row starts with `R` and a positive integer \
                         with no leading zero, as in `| R1 | … |`, numbered from `R1` within \
                         the criterion (plan-header.md §6.7)"
                    ),
                );
            }
        }
        if cells.len() != header.len() {
            found.at(
                *line,
                format!(
                    "this row has {} cells and the table's header {}; write one cell per \
                     column, an empty one as `| |`, and a `|` inside a cell as `\\|` \
                     (plan-header.md §6.7)",
                    cells.len(),
                    header.len()
                ),
            );
            continue;
        }
        let mut case = Case {
            id: id.to_owned(),
            inputs: Vec::new(),
            results: Vec::new(),
            invariants: Vec::new(),
            line: *line,
            table: header_line,
            inv_column: invariant_columns == 1,
        };
        let mut cited = true;
        for (column, value) in columns.iter().zip(&cells[1..]) {
            let (list, name) = match column {
                Column::Input(name) => (&mut case.inputs, name),
                Column::Result(name) => (&mut case.results, name),
                Column::Invariants => {
                    match invariant_cell(value) {
                        Some(numbers) => case.invariants = numbers,
                        None => {
                            cited = false;
                            found.at(
                                *line,
                                format!(
                                    "`{value}` in the `inv` column is not a list of invariant \
                                     ids; write the ids the row protects as `INV-<n>`, a \
                                     positive integer with no leading zero, separated by `, `, \
                                     as in `INV-1, INV-3`, or leave the cell empty \
                                     (plan-header.md §6.7)"
                                ),
                            );
                        }
                    }
                    continue;
                }
            };
            list.push(Cell {
                column: (*name).to_owned(),
                value: value.clone(),
            });
        }
        if let (Some(_), true, true) = (number, well_formed, cited) {
            read.push(case);
        }
    }
}

/// The invariants an `inv` cell cites: none when it is empty, or ids in the form a
/// criterion cites them (§6.4). `None` for anything else.
fn invariant_cell(cell: &str) -> Option<Vec<u64>> {
    if cell.is_empty() {
        return Some(Vec::new());
    }
    citation(cell)
}

/// A row's cells, each without the whitespace around it: what lies between its
/// `|`s, the leading one required and a trailing one optional, with `\|` read as
/// a `|` in a cell (§6.7). The facts tables of `BUSINESS_CONTEXT.md` are read the
/// same way (business-context.md §6.1).
pub fn cells(row: &str) -> Vec<String> {
    let inner = row.strip_prefix('|').unwrap_or(row);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    if !cell.trim().is_empty() {
        cells.push(cell);
    }
    cells.iter().map(|cell| cell.trim().to_owned()).collect()
}

/// The two forms of transition line the core reads (D-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// `stateDiagram-v2`: `<state> --> <state>: <label>`.
    State,
    /// `flowchart` or `graph`: `<node> -->|<label>| <node>`.
    Flow,
}

impl Form {
    fn example(self) -> &'static str {
        match self {
            Self::State => "`pending --> cancelled: T1 cancel, unpaid`",
            Self::Flow => "`pending -->|T1 cancel, unpaid| cancelled`",
        }
    }

    /// The transition line, for a message about a line that is not one.
    fn syntax(self) -> &'static str {
        match self {
            Self::State => {
                "`<state> --> <state>: T<n> …`, each state an id of letters, digits and `_`, \
                 or `[*]`"
            }
            Self::Flow => {
                "`<node> -->|T<n> …| <node>`, one edge per line with nothing after the target \
                 node"
            }
        }
    }
}

/// The form of a diagram whose type line is `line`, or `None` for another type.
fn diagram_type(line: &str) -> Option<Form> {
    let mut words = line.split_whitespace();
    let form = match words.next()? {
        "stateDiagram-v2" => return words.next().is_none().then_some(Form::State),
        "flowchart" | "graph" => Form::Flow,
        _ => return None,
    };
    match (words.next(), words.next()) {
        (None, _) => Some(form),
        (Some("TB" | "TD" | "BT" | "RL" | "LR"), None) => Some(form),
        _ => None,
    }
}

/// A state or a node: letters, digits and `_`; in a state diagram, also `[*]`.
/// In a flowchart, a node may carry a shape after its id: `A[text]`, `A(text)`,
/// `A{text}`, `A([text])` or `A((text))`. Longer openings first, so that `((` is
/// not read as `(`.
const SHAPES: [(&str, &str); 5] = [
    ("((", "))"),
    ("([", "])"),
    ("[", "]"),
    ("(", ")"),
    ("{", "}"),
];

fn is_shape(shape: &str) -> bool {
    SHAPES.iter().any(|(open, close)| {
        shape
            .strip_prefix(open)
            .and_then(|rest| rest.strip_suffix(close))
            .is_some_and(|text| {
                !text.trim().is_empty() && !text.contains(['[', ']', '(', ')', '{', '}'])
            })
    })
}

/// The id of a state or a node: letters, digits and `_`. In a state diagram, also
/// `[*]`; in a flowchart, the id before a node's shape. `None` for anything else.
fn state(token: &str, form: Form) -> Option<&str> {
    if form == Form::State && token == "[*]" {
        return Some(token);
    }
    let end = token
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(token.len());
    let (id, shape) = token.split_at(end);
    let shaped = shape.is_empty() || (form == Form::Flow && is_shape(shape));
    (!id.is_empty() && shaped).then_some(id)
}

/// What a line of a diagram is (§6.7).
enum Line<'a> {
    /// A transition line of the diagram's form, with its label: the ids, and the
    /// states as written.
    Transition {
        from: &'a str,
        to: &'a str,
        from_as_written: &'a str,
        to_as_written: &'a str,
        label: &'a str,
    },
    /// `<state> --> <state>` in a state diagram, with no label.
    Unlabelled { from: &'a str, to: &'a str },
    /// Anything else.
    Other,
}

fn diagram_line(line: &str, form: Form) -> Line<'_> {
    let Some((from, rest)) = line.split_once("-->") else {
        return Line::Other;
    };
    let read = match form {
        Form::State => rest.split_once(':'),
        Form::Flow => rest
            .trim_start()
            .strip_prefix('|')
            .and_then(|rest| rest.split_once('|'))
            .map(|(label, to)| (to, label)),
    };
    let Some((to, label)) = read else {
        return match (form, state(from.trim(), form), state(rest.trim(), form)) {
            (Form::State, Some(from), Some(to)) => Line::Unlabelled { from, to },
            _ => Line::Other,
        };
    };
    let (from_as_written, to_as_written) = (from.trim(), to.trim());
    match (state(from_as_written, form), state(to_as_written, form)) {
        (Some(from), Some(to)) => Line::Transition {
            from,
            to,
            from_as_written,
            to_as_written,
            label: label.trim(),
        },
        _ => Line::Other,
    }
}

/// Whether a line carries a label that starts with `T` and a digit: meant as a
/// transition, whatever its form, so it is never ignored. In a state diagram, a label
/// is what follows `:` after a `-->`; in a flowchart, an edge label between `|`s or
/// after `--`, `==` or `-.`.
fn labelled_with_an_id(line: &str, form: Form) -> bool {
    let starts_with_id = |text: &str| {
        text.trim_start()
            .strip_prefix('T')
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
    };
    match form {
        Form::State => line
            .split_once("-->")
            .and_then(|(_, rest)| rest.split_once(':'))
            .is_some_and(|(_, label)| starts_with_id(label)),
        Form::Flow => {
            line.split('|').skip(1).step_by(2).any(starts_with_id)
                || ["--", "==", "-."]
                    .iter()
                    .any(|link| line.split(link).skip(1).any(starts_with_id))
        }
    }
}

/// What a transition's label says of its id.
enum Label<'a> {
    /// `T<n> <text>`.
    Valid { number: u64, text: &'a str },
    /// An id and nothing after it.
    NoText(u64),
    /// Meant as an id, and not one: `T01`, `t1`, `T1x`.
    Malformed(&'a str),
    /// No id at all.
    None,
}

fn label(label: &str) -> Label<'_> {
    let token = label.split_whitespace().next().unwrap_or("");
    let Some(number) = id_number(token, 'T') else {
        let meant = token
            .strip_prefix(['T', 't'])
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        return if meant {
            Label::Malformed(token)
        } else {
            Label::None
        };
    };
    let text = label[token.len()..].trim();
    if text.chars().any(char::is_alphanumeric) {
        Label::Valid { number, text }
    } else {
        Label::NoText(number)
    }
}

fn read_diagram(block: &Block, read: &mut Examples, ids: &mut Ids, found: &mut Diagnostics) {
    if !block.closed {
        found.at(
            block.line,
            "this mermaid block is never closed; end it with a fence like the one that opens \
             it (plan-header.md §6.7)",
        );
    }
    let mut lines = block
        .rows
        .iter()
        .filter(|(_, text)| !text.is_empty() && !text.starts_with("%%"));
    const TYPES: &str = "`stateDiagram-v2`, or `flowchart` or `graph` with an optional \
                         direction (`TB`, `TD`, `BT`, `RL`, `LR`)";
    let Some((type_line, first)) = lines.next() else {
        found.at(
            block.line,
            format!(
                "this mermaid block has no diagram type; its first line is {TYPES} \
                 (plan-header.md §6.7)"
            ),
        );
        return;
    };
    let Some(form) = diagram_type(first) else {
        found.at(
            *type_line,
            format!(
                "a diagram in acceptance criteria is {TYPES}, and this one is `{first}` \
                 (plan-header.md §6.7)"
            ),
        );
        return;
    };

    let mut transitions = 0;
    for (line, text) in lines {
        let (from, to, as_written, written) = match diagram_line(text, form) {
            Line::Transition {
                from,
                to,
                from_as_written,
                to_as_written,
                label,
            } => (from, to, (from_as_written, to_as_written), label),
            // No transition is lost silently: a label meant as one, on an edge the
            // core does not read, would identify nothing (D-26).
            Line::Other if labelled_with_an_id(text, form) => {
                transitions += 1;
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "this edge is labelled with a transition id, and is not a transition \
                         line: write it as {}, as in {} (plan-header.md §6.7)",
                        form.syntax(),
                        form.example()
                    ),
                );
                continue;
            }
            // Only the start and the end may go unlabelled: every other transition is
            // one a test must be able to name.
            Line::Unlabelled { from, to } if from == "[*]" || to == "[*]" => continue,
            Line::Unlabelled { from, to } => {
                transitions += 1;
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "`{from} --> {to}` has no label; every transition is labelled with its \
                         id so that a test can name it, as in {}, and only one from or to \
                         `[*]` may go without (plan-header.md §6.7)",
                        form.example()
                    ),
                );
                continue;
            }
            Line::Other => continue,
        };
        transitions += 1;
        match label(written) {
            Label::Valid { number, text } => {
                ids.seen.push((number, *line));
                read.transition_lines.push(*line);
                read.transitions.push(Transition {
                    id: format!("T{number}"),
                    from: from.to_owned(),
                    to: to.to_owned(),
                    text: text.to_owned(),
                    from_as_written: as_written.0.to_owned(),
                    to_as_written: as_written.1.to_owned(),
                    line: *line,
                });
            }
            Label::NoText(number) => {
                ids.seen.push((number, *line));
                found.at(
                    *line,
                    format!(
                        "`T{number}` says nothing after its id; say what happens, as in {} \
                         (plan-header.md §6.7)",
                        form.example()
                    ),
                );
            }
            Label::Malformed(token) => {
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "`{token}` is not a transition id; it is `T` and a positive integer \
                         with no leading zero, then a space and what happens, as in {} \
                         (plan-header.md §6.7)",
                        form.example()
                    ),
                );
            }
            Label::None => {
                ids.without_valid_id += 1;
                found.at(
                    *line,
                    format!(
                        "this transition's label has no id; start it with `T<n>`, numbered \
                         from `T1` within the criterion, as in {} (plan-header.md §6.7)",
                        form.example()
                    ),
                );
            }
        }
    }
    if transitions == 0 {
        found.at(
            block.line,
            format!(
                "this diagram has no labelled transition; label each transition the criterion \
                 covers, refused ones included, as in {} (plan-header.md §6.7)",
                form.example()
            ),
        );
    }
}

/// `---`, `:--`, `--:` or `:-:`: one or more `-`, a `:` allowed at either end.
pub fn is_delimiter(cell: &str) -> bool {
    let inner = cell.strip_prefix(':').unwrap_or(cell);
    let inner = inner.strip_suffix(':').unwrap_or(inner);
    !inner.is_empty() && inner.bytes().all(|b| b == b'-')
}

/// The number of an id `<letter><n>`: a positive integer with no leading zero,
/// and nothing else.
fn id_number(token: &str, letter: char) -> Option<u64> {
    let digits = token.strip_prefix(letter)?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}
