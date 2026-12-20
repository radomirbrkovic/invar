//! The Plan header: `Key: value` lines between the two `---` delimiters
//! (contract §4.2, §5).
//!
//! Line-oriented on purpose, not YAML. Unknown keys and comments must survive
//! a write in their original positions (D-2), which a serde round trip cannot
//! do. Every line is therefore kept verbatim; a known key's value is the only
//! part a command ever changes, and only that part is rewritten.

use crate::diagnostics::Diagnostics;
use crate::format::header::{self as lines, Dialect, HeaderLine, Line};
use crate::format::values::{is_module, is_ticket};

pub(super) use crate::format::header::{is_date, is_digest};

/// How the shared header rules name the Plan's header in their messages.
pub(super) const DIALECT: Dialect = Dialect {
    document: "a Plan",
    header: "the Plan header",
    rule: "plan-header.md §4.2",
};

pub(super) const TICKET: &str = "Ticket";
pub(super) const MODULE: &str = "Module";
pub(super) const STATUS: &str = "Status";
pub(super) const APPROVED_BY: &str = "Approved-by";
pub(super) const APPROVED_AT: &str = "Approved-at";
pub(super) const APPROVED_CHECKSUM: &str = "Approved-checksum";
pub(super) const LOCKFILE_CHECKSUM: &str = "Lockfile-checksum";
pub(super) const ACCEPTANCE: &str = "Acceptance";
pub(super) const APPROVAL_ID: &str = "Approval-id";

/// The keys only `plan approve` fills (§5, "Command only").
/// `reset_to_draft` empties the same ones.
pub const APPROVAL_KEYS: [&str; 6] = [
    APPROVED_BY,
    APPROVED_AT,
    APPROVED_CHECKSUM,
    LOCKFILE_CHECKSUM,
    ACCEPTANCE,
    APPROVAL_ID,
];

/// Keys that must be present, even with an empty value (§5, D-3).
const REQUIRED_KEYS: [&str; 6] = [
    TICKET,
    MODULE,
    STATUS,
    APPROVED_BY,
    APPROVED_AT,
    APPROVED_CHECKSUM,
];

/// Every key the contract defines. Anything else is an unknown key:
/// permitted, preserved, and otherwise ignored (D-2).
const KNOWN_KEYS: [&str; 9] = [
    TICKET,
    MODULE,
    STATUS,
    APPROVED_BY,
    APPROVED_AT,
    APPROVED_CHECKSUM,
    LOCKFILE_CHECKSUM,
    ACCEPTANCE,
    APPROVAL_ID,
];

// --- the typed view ---------------------------------------------------------

/// `Status` (§5): exactly `draft` or `approved`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Approved,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Approved => "approved",
        }
    }
}

/// `Acceptance` (§5): exactly `required` or `skipped`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acceptance {
    Required,
    Skipped,
}

impl Acceptance {
    pub const ALL: [Acceptance; 2] = [Self::Required, Self::Skipped];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Skipped => "skipped",
        }
    }

    /// Exactly `required` or `skipped`.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.as_str() == value)
    }
}

/// The header's known fields. An empty value is `None`: the key is present —
/// the parser requires that — but nothing has been written into it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub ticket: String,
    pub module: String,
    pub status: Status,
    pub approved_by: Option<String>,
    /// `YYYY-MM-DD` (D-6).
    pub approved_at: Option<String>,
    /// `sha256:` + 64 lowercase hex, over the body and `Acceptance` (§5.3).
    pub approved_checksum: Option<String>,
    /// Absent and empty both mean no observation (§5.2, D-7).
    pub lockfile_checksum: Option<String>,
    /// Absent and empty both mean not decided yet (§5).
    pub acceptance: Option<Acceptance>,
    /// 32 lowercase hex digits, written with a signed approval only; absent and
    /// empty both mean an unsigned one (§5).
    pub approval_id: Option<String>,
}

impl Header {
    /// What the approval recorded. No value means the Plan was approved before
    /// the field existed, when no test-writer did either (§5.1).
    pub fn recorded_acceptance(&self) -> Acceptance {
        self.acceptance.unwrap_or(Acceptance::Skipped)
    }

    /// What the Plan says about acceptance tests to a decision entry
    /// (decision-entry.md §4.2): the recorded value of an approval, and nothing
    /// for a draft, which has decided nothing yet.
    pub fn decided_acceptance(&self) -> Option<Acceptance> {
        (self.status == Status::Approved).then(|| self.recorded_acceptance())
    }
}

// --- the whole header ---------------------------------------------------------

/// What [`parse`] makes of the header lines.
pub(super) struct Parsed {
    /// Every line, always.
    pub(super) lines: Vec<HeaderLine>,
    /// The typed header, only when every rule of §5 holds.
    pub(super) header: Option<Header>,
    /// `Ticket` and its line, whenever the value has the shape of a ticket id
    /// — even when other fields are wrong — so `plan validate` can compare it
    /// with the directory name in the same run (M1-8).
    pub(super) ticket: Option<(String, usize)>,
    /// `Status`, whenever it is `draft` or `approved`, likewise.
    pub(super) status: Option<Status>,
    /// `Module`, whenever it has the shape of a module name, likewise — what
    /// `decision record` files an entry under (M1-11).
    pub(super) module: Option<String>,
    /// The keys only `plan approve` fills, with their values, whenever a value
    /// is there, well formed or not — so `plan guard` can tell a draft that
    /// an edit fills one of them (#153).
    pub(super) approval_values: Vec<(&'static str, String)>,
}

/// Parse the lines between the delimiters. `first_line` is the 1-based number
/// of the first of them.
pub(super) fn parse(header_lines: &[Line], first_line: usize, found: &mut Diagnostics) -> Parsed {
    let before = found.len();
    let parsed: Vec<HeaderLine> = lines::parse_lines(header_lines, first_line, DIALECT, found);

    // Values of the known keys, by key, with their line numbers.
    let values = lines::fields(&parsed, first_line, found);
    let value_of = |key: &str| {
        values
            .iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, v, l)| (*v, *l))
    };

    for required in REQUIRED_KEYS {
        if value_of(required).is_none() {
            let mut message = format!("the header has no `{required}` key; add it");
            if !matches!(required, TICKET | MODULE | STATUS) {
                message.push_str(&format!(
                    " with an empty value (`{required}:`) — `invar plan approve` fills it in"
                ));
            }
            // A case slip is the likeliest cause: point at it.
            if let Some((other, _, line)) = values
                .iter()
                .find(|(k, _, _)| k.eq_ignore_ascii_case(required) && !KNOWN_KEYS.contains(k))
            {
                message.push_str(&format!(
                    ". Line {line} has `{other}`: keys are case-sensitive"
                ));
            }
            found.general(message);
        }
    }

    let ticket = value_of(TICKET);
    if let Some((value, line)) = ticket
        && !is_ticket(value)
    {
        found.at(
            line,
            format!("`Ticket` must look like `PROJ-412` (capital letters, a dash, digits); found `{value}`"),
        );
    }
    let module = value_of(MODULE);
    if let Some((value, line)) = module
        && !is_module(value)
    {
        found.at(
            line,
            format!(
                "`Module` must be a module name such as `Orders` or `orders` (letters, \
                 digits, `_`, starting with a letter), or `global`; found `{value}`"
            ),
        );
    }
    let status = value_of(STATUS).and_then(|(value, line)| match value {
        "draft" => Some(Status::Draft),
        "approved" => Some(Status::Approved),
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
        && !is_date(value)
    {
        found.at(
            line,
            format!("`Approved-at` must be a date written `YYYY-MM-DD`; found `{value}`"),
        );
    }
    for key in [APPROVED_CHECKSUM, LOCKFILE_CHECKSUM] {
        if let Some((value, line)) = value_of(key)
            && !value.is_empty()
            && !is_digest(value)
        {
            found.at(
                line,
                format!(
                    "`{key}` must be `sha256:` followed by 64 lowercase hex digits; found `{value}`"
                ),
            );
        }
    }

    if let Some((value, line)) = value_of(APPROVAL_ID)
        && !value.is_empty()
        && !is_approval_id(value)
    {
        found.at(
            line,
            format!(
                "`Approval-id` must be 32 lowercase hex digits, or empty; found `{value}`. \
                 `plan approve` writes it, so leave it out of a draft"
            ),
        );
    }

    let acceptance = value_of(ACCEPTANCE).and_then(|(value, line)| match value {
        "" => None,
        "required" => Some(Acceptance::Required),
        "skipped" => Some(Acceptance::Skipped),
        other => {
            found.at(
                line,
                format!(
                    "`Acceptance` must be `required` or `skipped`, exactly, or empty; found \
                     `{other}`. `plan approve` writes it, so leave it out of a draft"
                ),
            );
            None
        }
    });

    let header = if found.len() == before {
        let filled = |key: &str| {
            value_of(key)
                .map(|(value, _)| value)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Some(Header {
            ticket: ticket.map(|(v, _)| v.to_owned()).unwrap_or_default(),
            module: module.map(|(v, _)| v.to_owned()).unwrap_or_default(),
            status: status.unwrap_or(Status::Draft),
            approved_by: filled(APPROVED_BY),
            approved_at: filled(APPROVED_AT),
            approved_checksum: filled(APPROVED_CHECKSUM),
            lockfile_checksum: filled(LOCKFILE_CHECKSUM),
            acceptance,
            approval_id: filled(APPROVAL_ID),
        })
    } else {
        None
    };
    let ticket = ticket
        .filter(|(value, _)| is_ticket(value))
        .map(|(value, line)| (value.to_owned(), line));
    let module = module
        .map(|(value, _)| value)
        .filter(|value| is_module(value))
        .map(str::to_owned);
    let approval_values = APPROVAL_KEYS
        .into_iter()
        .filter_map(|key| {
            value_of(key)
                .filter(|(value, _)| !value.is_empty())
                .map(|(value, _)| (key, value.to_owned()))
        })
        .collect();
    Parsed {
        lines: parsed,
        header,
        ticket,
        status,
        module,
        approval_values,
    }
}

// --- value formats (§5) --------------------------------------------------------

/// 32 lowercase hex digits: 128 bits (§5).
pub(super) fn is_approval_id(value: &str) -> bool {
    lines::is_lower_hex(value, 32)
}
