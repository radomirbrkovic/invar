//! The test plan of a ticket, in a test repository (`contracts/formats/test-plan.md`).
//!
//! The format is `format::test_plan`'s; this module holds a test plan to what lies
//! around it: the source Plan stored beside it (§13), the lists of `invar.yaml` (§8,
//! `invar-yaml.md` §3.11), its approval (§5.2 to §5.4). As everywhere in Invar, an agent
//! writes the test plan and these checks decide. Nothing here reaches the network or
//! the application repository: the skill fetches the Plan, and `source` stores it.

pub mod approve;
pub mod check;
pub mod coverage;
pub mod diff;
pub mod done;
pub mod found;
pub mod render;
pub mod results;
pub mod source;
mod stored;
pub mod validate;

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostics;
use crate::format::test_plan::{
    CHANGES_FILE, FILE, SOURCE_FILE, SOURCE_REF_FILE, Status, TESTS_DIR,
};
use crate::format::values::is_ticket;
use crate::fs::ProjectRoot;

pub use stored::Stored;

/// The files of one ticket's test plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub ticket: String,
    pub dir: PathBuf,
    pub test_plan: PathBuf,
    pub source: PathBuf,
    pub source_ref: PathBuf,
    /// `changes.txt`, what `invar test-plan diff` wrote (§16).
    pub changes: PathBuf,
}

impl Paths {
    /// The files of `ticket`, which must have the form of a ticket id.
    pub fn of(root: &ProjectRoot, ticket: &str) -> Result<Self, BadTicket> {
        if !is_ticket(ticket) {
            return Err(BadTicket(ticket.to_owned()));
        }
        let dir = root.path().join(TESTS_DIR).join(ticket);
        Ok(Self {
            ticket: ticket.to_owned(),
            test_plan: dir.join(FILE),
            source: dir.join(SOURCE_FILE),
            source_ref: dir.join(SOURCE_REF_FILE),
            changes: dir.join(CHANGES_FILE),
            dir,
        })
    }
}

impl Paths {
    /// The files Invar writes in the ticket's directory, and the only ones `done`
    /// deletes (§17): the test plan first.
    pub fn own(&self) -> [&Path; 4] {
        [
            &self.test_plan,
            &self.source,
            &self.source_ref,
            &self.changes,
        ]
    }

    /// Of [`own`](Self::own), the files that are nothing without a test plan: the stored
    /// Plan, where it was read, and what changed in it.
    pub fn stored(&self) -> [&Path; 3] {
        [&self.source, &self.source_ref, &self.changes]
    }

    /// Whether there is no test plan, and a stored Plan was left: `source` stored one, and
    /// no test plan was written from it (§17.4).
    pub fn has_only_stored(&self) -> bool {
        self.has_no_test_plan()
            && self
                .stored()
                .iter()
                .any(|path| path.symlink_metadata().is_ok())
    }

    /// Whether there is no test plan: never written, or closed (§17).
    pub fn has_no_test_plan(&self) -> bool {
        self.test_plan
            .symlink_metadata()
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
    }
}

/// The command that starts a test plan for `ticket`.
pub fn how_to_start(ticket: &str) -> String {
    format!("`/invar:test-plan {ticket} <PR link>`")
}

/// The tickets that have a test plan under `.invar/tests/`, in order.
pub fn tickets(root: &ProjectRoot) -> Vec<String> {
    tickets_where(root, |paths| paths.test_plan.is_file())
}

/// The tickets under `.invar/tests/` with stored files and no test plan, in order.
pub fn tickets_with_only_stored(root: &ProjectRoot) -> Vec<String> {
    tickets_where(root, Paths::has_only_stored)
}

fn tickets_where(root: &ProjectRoot, which: impl Fn(&Paths) -> bool) -> Vec<String> {
    let mut tickets: Vec<String> = std::fs::read_dir(root.path().join(TESTS_DIR))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| Paths::of(root, name).is_ok_and(|paths| which(&paths)))
                .collect()
        })
        .unwrap_or_default();
    tickets.sort();
    tickets
}

/// A ticket argument that is not a ticket id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadTicket(pub String);

impl fmt::Display for BadTicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` is not a ticket id: a test plan is named by its ticket, such as `SHOP-214` \
             (capital letters, a dash, digits), and lives in `.invar/tests/<TICKET>/`",
            self.0
        )
    }
}

impl std::error::Error for BadTicket {}

/// Problems, by the file they are in: the test plan, `source.md`, `source.ref` or
/// `invar.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Problems {
    files: Vec<(PathBuf, Diagnostics)>,
}

impl Problems {
    pub fn add(&mut self, path: &Path, problems: Diagnostics) {
        if problems.is_empty() {
            return;
        }
        match self.files.iter_mut().find(|(known, _)| known == path) {
            Some((_, known)) => known.extend(problems),
            None => self.files.push((path.to_owned(), problems)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn len(&self) -> usize {
        self.files.iter().map(|(_, problems)| problems.len()).sum()
    }

    /// Every problem with the file it is in, file by file, each file's in reading order.
    pub fn iter(&self) -> impl Iterator<Item = (&Path, &crate::diagnostics::Diagnostic)> {
        self.files
            .iter()
            .flat_map(|(path, problems)| problems.iter().map(move |d| (path.as_path(), d)))
    }

    /// `path:line: problem`, one per line, file by file, each path as `shown` gives it.
    pub fn render(&self, shown: impl Fn(&Path) -> String) -> String {
        self.files
            .iter()
            .map(|(path, problems)| problems.render(Path::new(&shown(path))))
            .collect()
    }
}

/// What the approval keys of a test plan say, against its digest now (§5.1, §5.3),
/// as `gate::approval::classify` says it for a Plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prior {
    Draft,
    /// Approved, every value present, and the checksum matches.
    Current {
        by: String,
        at: String,
    },
    /// Approved, and the checksum no longer matches.
    Changed {
        by: String,
        at: String,
        recorded: String,
    },
    /// `Status: approved` with approval values missing.
    Unrecorded {
        missing: Vec<&'static str>,
    },
}

pub fn classify(header: &crate::format::test_plan::Header, current: &str) -> Prior {
    if header.status == Status::Draft {
        return Prior::Draft;
    }
    let (Some(by), Some(at), Some(recorded)) = (
        &header.approved_by,
        &header.approved_at,
        &header.approved_checksum,
    ) else {
        let missing = [
            ("Approved-by", &header.approved_by),
            ("Approved-at", &header.approved_at),
            ("Approved-checksum", &header.approved_checksum),
        ]
        .into_iter()
        .filter(|(_, value)| value.is_none())
        .map(|(key, _)| key)
        .collect();
        return Prior::Unrecorded { missing };
    };
    if recorded == current {
        Prior::Current {
            by: by.clone(),
            at: at.clone(),
        }
    } else {
        Prior::Changed {
            by: by.clone(),
            at: at.clone(),
            recorded: recorded.clone(),
        }
    }
}

/// `the test plan` read from `path`, or why it cannot be: missing, unreadable, or not
/// UTF-8. Problems of form are the caller's to find.
pub(crate) fn read_text(path: &Path) -> Result<String, ReadError> {
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|err| ReadError::NotUtf8 {
            path: path.to_owned(),
            offset: err.utf8_error().valid_up_to(),
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(ReadError::Missing {
            path: path.to_owned(),
        }),
        Err(source) => Err(ReadError::Unreadable {
            path: path.to_owned(),
            source,
        }),
    }
}

#[derive(Debug)]
pub enum ReadError {
    Missing {
        path: PathBuf,
    },
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    NotUtf8 {
        path: PathBuf,
        offset: usize,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { path } => write!(f, "{} does not exist", path.display()),
            Self::Unreadable { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            Self::NotUtf8 { path, offset } => write!(
                f,
                "{} is not valid UTF-8 (first invalid byte at offset {offset}); save it as UTF-8",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ReadError {}
