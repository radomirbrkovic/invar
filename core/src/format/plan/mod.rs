//! The Plan: `.invar/plans/<TICKET>-<slug>/spec.md` (§4a).
//!
//! Implements `contracts/formats/plan-header.md` v1.15.1; section numbers and
//! decision ids below (`§4.1`, `D-2`) point into it.
//!
//! **Reading** splits the file into four parts — opening delimiter, header,
//! closing delimiter, the rest — and checks every rule the contract puts on
//! them: the header's keys and values (§4.2, §5) and the required sections
//! (§6). Every problem is collected; one run reports them
//! all ([`Diagnostics`]).
//!
//! **Writing** reproduces the file byte for byte. Nothing is parsed into a
//! structure and serialized back: every line is kept as it was read, with its
//! own line ending, and a command that changes a field (`plan approve`,
//! `decision record --type failed`) rewrites only that field's value. Unknown
//! keys, comments, blank lines, CRLF, a BOM and the whole body survive
//! untouched (D-2). That is also why this is not a YAML parser: a serde round
//! trip drops comments and unknown keys.
//!
//! **The body** is everything from the first non-blank line after the closing
//! delimiter (§4.3, D-1). `Approved-checksum` covers it (§5.3), so its
//! boundary is the delicate part: blank lines added or removed between the
//! header and the body must not change it.

// The plan and decision commands (M1-8 to M1-11) use most of it. `sections`
// has no caller yet; `read` is called only by `fs::plans::open`, which has
// none either. `expect` rather than `allow`, so the compiler asks for this
// line to go once they are used.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "sections and read have no caller in the binary yet"
    )
)]

mod cases;
mod criteria;
mod header;
mod review;
mod sections;

#[cfg(test)]
mod tests;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use cases::{Case, Cell, Transition, cells as row_cells, is_delimiter};
pub use criteria::{Boundary, Criterion, InvariantRefs, Shown, TestAction, TestToChange};
pub use header::{APPROVAL_KEYS, Acceptance, Header, Status};
pub use review::{CHANGES_FROM_REVIEW, ReviewChange};
pub use sections::{ACCEPTANCE_TESTS_TO_CHANGE, Section};

use crate::diagnostics::Diagnostics;

use crate::format::header::{self as document, HeaderLine, Line};

pub(super) use crate::format::header::split_lines;

/// One section of [`Plan::body_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodySection<'a> {
    /// The heading after `## `, trailing whitespace trimmed.
    pub heading: &'a str,
    /// The text under it, as [`Plan::section_texts`] gives it.
    pub text: &'a str,
    /// What follows it up to the next section: empty, unless a level-1 heading ended
    /// it before the next `## `.
    pub after: &'a str,
}

/// A parsed Plan that satisfies the contract, ready to be read, changed in
/// its command-written fields, and written back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    header: Header,
    bom: bool,
    opening: Line,
    header_lines: Vec<HeaderLine>,
    closing: Line,
    /// Everything after the closing delimiter's line, verbatim.
    rest: String,
    /// Where the body starts within `rest` (D-1).
    body_start: usize,
    sections: Vec<Section>,
}

/// When criteria with no ids at all are valid (D-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unnumbered {
    /// The rule of the contract: when the Plan says it is approved.
    IfApproved,
    /// A new approval is about to be issued.
    Never,
    /// A Plan just returned to draft, whose body must not change.
    Always,
}

impl Plan {
    /// Parse a Plan's text, checking every rule of the contract.
    pub fn parse(text: &str) -> Result<Self, Diagnostics> {
        Self::parse_with(text, Unnumbered::IfApproved)
    }

    /// Parse a Plan that `reset_to_draft` just wrote. It may be an approval from
    /// before ids existed: its body stays as it was, so the draft it is now has
    /// no ids until a person revises it, and reading it back is no reason to
    /// call that a failure (D-16).
    pub fn parse_reset(text: &str) -> Result<Self, Diagnostics> {
        Self::parse_with(text, Unnumbered::Always)
    }

    fn parse_with(text: &str, unnumbered: Unnumbered) -> Result<Self, Diagnostics> {
        let analysis = analyze(text, unnumbered);
        match analysis.plan {
            Some(plan) if analysis.checked.problems.is_empty() => Ok(plan),
            _ => Err(analysis.checked.problems),
        }
    }

    /// The Plan as far as it can be read, problems or not: `None` only when its header
    /// is not complete. For the audit report, which compares a Plan an agent may have
    /// left invalid with its baseline, and reports the problems instead of refusing.
    pub fn read_anyway(text: &str) -> Option<Self> {
        analyze(text, Unnumbered::IfApproved).plan
    }

    /// Check a Plan's text without needing it to be valid: every problem, and
    /// what could be read of `Ticket` and `Status` despite them. This is
    /// `plan validate` (M1-8), which reports a header that disagrees with its
    /// directory in the same run as a missing section.
    pub fn check(text: &str) -> Checked {
        analyze(text, Unnumbered::IfApproved).checked
    }

    /// Every problem the text has as a draft, whatever its `Status` says: what
    /// a new approval requires of it (D-16).
    pub fn problems_as_draft(text: &str) -> Diagnostics {
        analyze(text, Unnumbered::Never).checked.problems
    }

    /// Read and parse a Plan file.
    pub fn read(path: &Path) -> Result<Self, PlanError> {
        let bytes = fs::read(path).map_err(|source| PlanError::Unreadable {
            path: path.to_owned(),
            source,
        })?;
        let text = std::str::from_utf8(&bytes).map_err(|err| {
            let mut found = Diagnostics::new();
            found.general(format!(
                "not valid UTF-8 (first invalid byte at offset {}); save the Plan as UTF-8",
                err.valid_up_to()
            ));
            PlanError::Invalid {
                path: path.to_owned(),
                problems: found,
            }
        })?;
        Self::parse(text).map_err(|problems| PlanError::Invalid {
            path: path.to_owned(),
            problems,
        })
    }

    /// The Plan as text, byte-identical to what was read except for fields a
    /// command has changed.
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

    /// Write the Plan to `path`, replacing the file atomically: the new
    /// content goes to a temporary file in the same directory, which is then
    /// renamed over the old one. A crash halfway leaves the old Plan intact,
    /// never half an approval.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        document::write_atomically(path, &self.to_text())
    }

    // --- reading -------------------------------------------------------------

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The body: what the approval digest is computed over (§5.3), after
    /// canonicalization (§4d). Starts at the first non-blank line after the
    /// closing delimiter (D-1).
    pub fn body(&self) -> &str {
        &self.rest[self.body_start..]
    }

    /// Every level-2 section, in file order — required and additional alike.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The header exactly as written: the opening `---`, every header line and the
    /// closing `---`, with a BOM when the file has one.
    pub fn header_text(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push('\u{FEFF}');
        }
        self.opening.write_to(&mut out);
        for line in &self.header_lines {
            line.write_to(&mut out);
        }
        self.closing.write_to(&mut out);
        out
    }

    /// Each section's heading and the text under it, in file order.
    pub fn section_texts(&self) -> Vec<(&str, &str)> {
        self.sections
            .iter()
            .map(|section| {
                (
                    section.heading.as_str(),
                    &self.rest[section.content.clone()],
                )
            })
            .collect()
    }

    /// The body in parts, in file order: what comes before the first section, then
    /// each section's heading, the text under it, and the text after it up to the next
    /// section, which a level-1 heading puts in no section. The text before, each
    /// `## <heading>` line and those two texts are the whole body: with the heading
    /// lines written `## <heading>\n`, the body after canonicalization (§4d), byte for
    /// byte (`plan-render.md` §4.4).
    pub fn body_parts(&self) -> (&str, Vec<BodySection<'_>>) {
        let end_of = |index: usize| {
            self.sections
                .get(index + 1)
                .map_or(self.rest.len(), |next| next.start)
        };
        let preamble_end = self
            .sections
            .first()
            .map_or(self.rest.len(), |first| first.start);
        let parts = self
            .sections
            .iter()
            .enumerate()
            .map(|(index, section)| {
                let content = section.content.clone();
                BodySection {
                    heading: &section.heading,
                    text: &self.rest[content.clone()],
                    after: &self.rest[content.end..end_of(index)],
                }
            })
            .collect();
        (&self.rest[self.body_start..preamble_end], parts)
    }

    /// The body without the text under each section: the headings, and whatever is
    /// in no section. Two Plans with the same value have the same sections in the
    /// same order, and differ at most in what the sections hold.
    pub fn outside_sections(&self) -> String {
        let mut out = String::new();
        let mut cursor = self.body_start;
        for section in &self.sections {
            let content = section.content.clone();
            if content.start > cursor {
                out.push_str(&self.rest[cursor..content.start]);
            }
            cursor = cursor.max(content.end);
        }
        if cursor < self.rest.len() {
            out.push_str(&self.rest[cursor..]);
        }
        out
    }

    /// The text under `## <heading>`, if the Plan has that section.
    pub fn section(&self, heading: &str) -> Option<&str> {
        self.sections
            .iter()
            .find(|section| section.heading == heading)
            .map(|section| &self.rest[section.content.clone()])
    }

    /// `## Acceptance criteria`, which `plan approve` prints before approving
    /// (M1-9).
    pub fn acceptance_criteria(&self) -> Option<&str> {
        self.section(sections::ACCEPTANCE_CRITERIA)
    }

    /// `## Acceptance criteria` as `plan approve` shows it: its case tables and
    /// diagrams by their cases and transitions, every other line as written
    /// (§5.3 step 4). Empty when the Plan has no such section.
    pub fn acceptance_criteria_shown(&self) -> Vec<Shown> {
        self.acceptance_criteria()
            .map_or_else(Vec::new, criteria::shown)
    }

    /// The criteria with their ids, in order, read by the rules `plan validate`
    /// checks them with (§6.4). Empty when they have no ids, which only an approval
    /// from before ids existed can be (D-16).
    pub fn criteria(&self) -> Vec<Criterion> {
        self.sections
            .iter()
            .find(|section| section.heading == sections::ACCEPTANCE_CRITERIA)
            .map_or_else(Vec::new, |section| {
                criteria::parse_criteria(&self.rest[section.content.clone()], section.line + 1)
            })
    }

    /// Where the Plan names and cites invariants by id (§6.3, §6.4), with the line
    /// of each in the file.
    pub fn invariant_refs(&self) -> InvariantRefs {
        let mut refs = InvariantRefs::default();
        for section in &self.sections {
            let content = &self.rest[section.content.clone()];
            match section.heading.as_str() {
                sections::ACCEPTANCE_CRITERIA => {
                    refs.cited = criteria::citations(content, section.line + 1);
                }
                sections::IMPLEMENTATION_CONTEXT => {
                    criteria::named_invariants(content, section.line + 1, &mut refs);
                }
                _ => {}
            }
        }
        refs
    }

    /// The boundaries `## Implementation context` names, `- Boundary: <text>`, in
    /// Plan order (§6.3, D-31). Empty when it names none.
    pub fn boundaries(&self) -> Vec<Boundary> {
        self.sections
            .iter()
            .find(|section| section.heading == sections::IMPLEMENTATION_CONTEXT)
            .map_or_else(Vec::new, |section| {
                criteria::boundaries(&self.rest[section.content.clone()], section.line + 1)
            })
    }

    /// `## Acceptance tests to change`, when this Plan declares any (§6.5):
    /// `None` when the section is absent or says `_none_` (D-17).
    /// What a reader shows only when there is something to show.
    pub fn acceptance_tests_to_change(&self) -> Option<&str> {
        let content = self.section(ACCEPTANCE_TESTS_TO_CHANGE)?;
        let mut in_comment = false;
        let says_none = content.lines().any(|line| {
            crate::format::values::without_comments(line, &mut in_comment).trim() == "_none_"
        });
        (!says_none).then_some(content)
    }

    /// `## Changes from review`, when this Plan has it (§6.9): `None` when the
    /// section is absent.
    pub fn changes_from_review(&self) -> Option<&str> {
        self.section(CHANGES_FROM_REVIEW)
    }

    /// The well-formed items of `## Changes from review`, in order (§6.9). Empty
    /// when the Plan has none.
    pub fn review_changes(&self) -> Vec<ReviewChange> {
        self.sections
            .iter()
            .find(|section| section.heading == CHANGES_FROM_REVIEW)
            .map_or_else(Vec::new, |section| {
                review::parse(&self.rest[section.content.clone()], section.line + 1)
            })
    }

    /// The items of `## Acceptance tests to change`, for the commands that hold a
    /// branch to them (`acceptance-lock.md` §10.2). Empty when it lists none.
    pub fn tests_to_change(&self) -> Vec<TestToChange> {
        self.acceptance_tests_to_change()
            .map_or_else(Vec::new, criteria::parse_tests_to_change)
    }

    // --- the command-written fields -----------------------------------------

    /// Mark the Plan approved (M1-9): `Status: approved`, the three approval
    /// fields, `Acceptance` and `Approval-id`. Only those six values change. An
    /// absent `Acceptance` key is added right after `Approved-checksum`, and an
    /// absent `Approval-id` key, for a signed approval, right after `Acceptance`
    /// (§5.3); an unsigned approval empties an `Approval-id` an earlier one left.
    /// Every other byte of the file stays as it was.
    pub fn approve(&mut self, approval: Approval) -> Result<(), String> {
        approval.check()?;
        self.set(header::STATUS, Status::Approved.as_str());
        self.set(header::APPROVED_BY, &approval.by);
        self.set(header::APPROVED_AT, &approval.at);
        self.set(header::APPROVED_CHECKSUM, &approval.checksum);
        self.set_or_add_after(
            header::ACCEPTANCE,
            header::APPROVED_CHECKSUM,
            approval.acceptance.as_str(),
        );
        match &approval.id {
            Some(id) => self.set_or_add_after(header::APPROVAL_ID, header::ACCEPTANCE, id),
            None => self.set(header::APPROVAL_ID, ""),
        }
        self.header.status = Status::Approved;
        self.header.approved_by = Some(approval.by);
        self.header.approved_at = Some(approval.at);
        self.header.approved_checksum = Some(approval.checksum);
        self.header.acceptance = Some(approval.acceptance);
        self.header.approval_id = approval.id;
        Ok(())
    }

    /// Return the Plan to `draft` and clear every approval value
    /// (`decision record --type failed`, M1-11). The keys stay, empty (D-3);
    /// the body is untouched.
    pub fn reset_to_draft(&mut self) {
        self.set(header::STATUS, Status::Draft.as_str());
        for key in header::APPROVAL_KEYS {
            self.set(key, "");
        }
        self.header.status = Status::Draft;
        self.header.approved_by = None;
        self.header.approved_at = None;
        self.header.approved_checksum = None;
        self.header.lockfile_checksum = None;
        self.header.acceptance = None;
        self.header.approval_id = None;
    }

    /// The optional keys a command adds, `Acceptance` and `Approval-id`: the
    /// planner writes neither, so an approval usually finds them absent (§5.3).
    /// An absent `key` goes right after `after`.
    fn set_or_add_after(&mut self, key: &str, after: &str, value: &str) {
        let index_of = |wanted| {
            self.header_lines
                .iter()
                .position(|line| line.key() == Some(wanted))
        };
        if index_of(key).is_some() {
            self.set(key, value);
        } else if let Some(index) = index_of(after) {
            let line = self.header_lines[index].field_after(key, value);
            self.header_lines.insert(index + 1, line);
        }
    }

    /// Change a field's value in place. Absent keys stay absent: the parser
    /// guarantees the required ones exist, and the optional ones are only
    /// cleared through here, never added.
    fn set(&mut self, key: &str, value: &str) {
        if let Some(line) = self
            .header_lines
            .iter_mut()
            .find(|line| line.key() == Some(key))
        {
            line.set_value(value);
        }
    }
}

/// A text that says something: content as the Plan's sections count it, a letter or
/// a digit once HTML comments, a list marker and a checkbox are removed (D-14), and
/// not a placeholder (`_none_`, `none`, `n/a`, `tbd`, `todo`, §6.4). What the reason of
/// a test plan's `-` row must be (`test-plan.md` §6.5).
pub fn says_something(text: &str) -> bool {
    let mut in_comment = false;
    let visible = crate::format::values::without_comments(text, &mut in_comment);
    let text = sections::strip_checkbox(sections::strip_list_marker(visible.trim()));
    text.chars().any(char::is_alphanumeric) && !sections::is_placeholder(text)
}

/// What [`Plan::check`] found.
#[derive(Debug)]
pub struct Checked {
    /// Every problem; empty for a valid Plan.
    pub problems: Diagnostics,
    /// The header's `Ticket` and its 1-based line, when the value has the
    /// shape of a ticket id — even if other fields are wrong.
    pub ticket: Option<(String, usize)>,
    /// The header's `Status`, when it is `draft` or `approved` — even if
    /// other fields are wrong.
    pub status: Option<Status>,
    /// The header's `Module`, when it has the shape of a module name — even
    /// if other fields are wrong.
    pub module: Option<String>,
    /// The keys only `plan approve` fills that have a value, with it — even
    /// if that value, or another field, is wrong.
    pub approval_values: Vec<(&'static str, String)>,
    /// Where the Plan names and cites invariants, when its header could be read:
    /// for `plan validate`, which holds them to `BUSINESS_CONTEXT.md`.
    pub invariant_refs: Option<InvariantRefs>,
    /// The criteria with their cases, when its header could be read: for `plan
    /// validate`, which holds the cases to the facts tables of `BUSINESS_CONTEXT.md`
    /// (§6.8).
    pub criteria: Option<Vec<Criterion>>,
}

struct Analysis {
    /// Built only when the header is complete; valid only when there are no
    /// problems.
    plan: Option<Plan>,
    checked: Checked,
}

/// Split the file into its four parts and check every rule (§4–§6).
fn analyze(text: &str, unnumbered: Unnumbered) -> Analysis {
    let mut found = Diagnostics::new();
    let stop = |found| Analysis {
        plan: None,
        checked: Checked {
            problems: found,
            ticket: None,
            status: None,
            module: None,
            approval_values: Vec::new(),
            invariant_refs: None,
            criteria: None,
        },
    };

    let Some(split) = document::split(text, header::DIALECT, &mut found) else {
        return stop(found);
    };
    let parsed = header::parse(&split.header, 2, &mut found);
    let rest = split.rest;
    let rest_first_line = split.rest_first_line;

    // §4.3, D-1: the body starts at the first non-blank line.
    let mut body_start = rest.len();
    if let Some((offset, index, line)) = document::first_non_blank(&rest) {
        body_start = offset;
        // The approval digest hashes this line and the body as one text,
        // so here it would stand in for the header's value (D-19). What
        // canonicalization strips does not count: a BOM in front of it, and
        // whitespace after it.
        let line = line.strip_prefix('\u{FEFF}').unwrap_or(line).trim_end();
        if matches!(line, "Acceptance: required" | "Acceptance: skipped") {
            found.at(
                rest_first_line + index,
                format!(
                    "the body cannot start with `{line}`: that line belongs in the \
                     header, where `plan approve` writes it (plan-header.md D-19). \
                     Remove it"
                ),
            );
        }
    }

    let unnumbered_allowed = match unnumbered {
        Unnumbered::IfApproved => parsed.status == Some(Status::Approved),
        Unnumbered::Never => false,
        Unnumbered::Always => true,
    };
    let sections = sections::scan(&rest, rest_first_line, unnumbered_allowed, &mut found);

    let plan = parsed.header.map(|header| Plan {
        header,
        bom: split.bom,
        opening: split.opening,
        header_lines: parsed.lines,
        closing: split.closing,
        rest,
        body_start,
        sections,
    });
    let invariant_refs = plan.as_ref().map(Plan::invariant_refs);
    let criteria = plan.as_ref().map(Plan::criteria);
    Analysis {
        plan,
        checked: Checked {
            invariant_refs,
            criteria,
            problems: found,
            ticket: parsed.ticket,
            status: parsed.status,
            module: parsed.module,
            approval_values: parsed.approval_values,
        },
    }
}

/// What `plan approve` records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    /// `git config user.name`.
    pub by: String,
    /// `YYYY-MM-DD`.
    pub at: String,
    /// The approval digest (§5.3, D-19).
    pub checksum: String,
    /// What the digest covers along with the body.
    pub acceptance: Acceptance,
    /// `Approval-id`, for a signed approval only (approval-signature.md §3).
    pub id: Option<String>,
}

impl Approval {
    /// Values a header line can hold and read back unchanged. `Plan::approve`
    /// asks it before it writes, and `plan approve` asks it first of all, before
    /// a person is shown anything to approve.
    pub fn check(&self) -> Result<(), String> {
        document::check_approver(&self.by, &self.at)?;
        if !header::is_digest(&self.checksum) {
            return Err(format!(
                "the checksum must be `sha256:` and 64 lowercase hex digits: {:?}",
                self.checksum
            ));
        }
        if let Some(id) = &self.id
            && !header::is_approval_id(id)
        {
            return Err(format!(
                "the approval id must be 32 lowercase hex digits: {id:?}"
            ));
        }
        Ok(())
    }
}

// --- errors -----------------------------------------------------------------

/// Why a Plan file could not be used.
#[derive(Debug)]
pub enum PlanError {
    Unreadable {
        path: PathBuf,
        source: io::Error,
    },
    /// Read, but not a valid Plan: every problem found, in one list.
    Invalid {
        path: PathBuf,
        problems: Diagnostics,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            Self::Invalid { path, problems } => {
                let count = problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "{} is not a valid Plan ({count} {noun}):\n{}",
                    path.display(),
                    problems.render(path).trim_end()
                )
            }
        }
    }
}

impl std::error::Error for PlanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { source, .. } => Some(source),
            Self::Invalid { problems, .. } => Some(problems),
        }
    }
}
