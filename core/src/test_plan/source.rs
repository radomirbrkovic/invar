//! `invar test-plan source`: store the approved Plan a test plan is written from (§13.3).

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostics;
use crate::format::header::temporary_path;
use crate::format::plan::Plan;
use crate::format::test_plan::{
    SOURCE_COMMIT, SOURCE_PR, SOURCE_REPOSITORY, Source, Status, TestPlan, parse_ref, value_problem,
};
use crate::gate::approval::{self, Prior};

use super::{Paths, ReadError, read_text};

/// Where the Plan was read: `--repository`, `--pr` and `--commit`.
#[derive(Debug, Clone)]
pub struct Origin {
    pub repository: String,
    pub pr: String,
    pub commit: String,
}

/// What `store` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// No pair was stored; now one is.
    Stored { checksum: String },
    /// The pair was already this one, byte for byte.
    Unchanged { checksum: String },
    /// Another pair was stored, under no test plan or a draft one.
    Replaced { old: String, new: String },
    /// Under an approved test plan, the pair it names was missing, damaged or partly
    /// there, and is stored again.
    Restored { checksum: String },
}

/// Check the Plan at `plan_path` and `origin`, then store them as the pair of `paths`.
pub fn store(paths: &Paths, plan_path: &Path, origin: &Origin) -> Result<Outcome, SourceError> {
    let bad: Vec<String> = [
        (SOURCE_REPOSITORY, "--repository", &origin.repository),
        (SOURCE_PR, "--pr", &origin.pr),
        (SOURCE_COMMIT, "--commit", &origin.commit),
    ]
    .into_iter()
    .filter_map(|(key, flag, value)| {
        value_problem(key, value).map(|problem| format!("`{flag}`: {problem}"))
    })
    .collect();
    if !bad.is_empty() {
        return Err(SourceError::BadValues(bad));
    }

    let text = read_text(plan_path).map_err(SourceError::PlanUnreadable)?;
    let plan = Plan::parse(&text).map_err(|problems| SourceError::NotAPlan {
        path: plan_path.to_owned(),
        problems,
    })?;
    if plan.header().ticket != paths.ticket {
        return Err(SourceError::OtherTicket {
            path: plan_path.to_owned(),
            found: plan.header().ticket.clone(),
            wanted: paths.ticket.clone(),
        });
    }
    let checksum = match approval::classify(plan.header(), &approval::current_digest(&plan)) {
        Prior::Current { .. } => plan.header().approved_checksum.clone().unwrap_or_default(),
        prior => {
            return Err(SourceError::NotApproved {
                path: plan_path.to_owned(),
                prior,
            });
        }
    };
    let source = Source {
        repository: origin.repository.clone(),
        pr: origin.pr.clone(),
        commit: origin.commit.clone(),
        checksum: checksum.clone(),
    };
    let new_ref = source.lines();

    let old_md = read_bytes(&paths.source)?;
    let old_ref = read_bytes(&paths.source_ref)?;
    if old_md.as_deref() == Some(text.as_bytes()) && old_ref.as_deref() == Some(new_ref.as_bytes())
    {
        return Ok(Outcome::Unchanged { checksum });
    }
    let old = stored_checksum(old_md.as_deref(), old_ref.as_deref());
    // Under an approved test plan, only the pair it names: restoring it is not replacing
    // it (§13.3 step 3, D-10).
    let mut restoring = false;
    if let Some(found) = test_plan_state(paths)?
        && found.status != Some(Status::Draft)
    {
        if found.source.as_ref() != Some(&source) {
            return Err(SourceError::UnderApproved {
                path: paths.test_plan.clone(),
                old,
                named: found.source.map(Box::new),
                new: Box::new(source),
                unreadable: found.status.is_none(),
            });
        }
        restoring = true;
    }

    write_pair(
        paths,
        text.as_bytes(),
        new_ref.as_bytes(),
        old_md.as_deref(),
    )
    .map_err(|source| SourceError::Write {
        dir: paths.dir.clone(),
        source,
    })?;
    Ok(match (old_md, old_ref) {
        _ if restoring => Outcome::Restored { checksum },
        (None, None) => Outcome::Stored { checksum },
        _ => Outcome::Replaced {
            old: old.unwrap_or_else(|| "none".to_owned()),
            new: checksum,
        },
    })
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, SourceError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(SourceError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

/// The checksum of the stored Plan: its `Approved-checksum`, or else `source.ref`'s.
fn stored_checksum(md: Option<&[u8]>, reference: Option<&[u8]>) -> Option<String> {
    fn text(bytes: Option<&[u8]>) -> Option<&str> {
        bytes.and_then(|bytes| std::str::from_utf8(bytes).ok())
    }
    text(md)
        .and_then(|text| Plan::parse(text).ok())
        .and_then(|plan| plan.header().approved_checksum.clone())
        .or_else(|| {
            text(reference)
                .and_then(|text| parse_ref(text).ok())
                .map(|source| source.checksum)
        })
}

/// What the test plan beside the pair says about it.
struct State {
    /// `None` when it cannot be read.
    status: Option<Status>,
    /// Its four `Source-` values, when each can be read.
    source: Option<Source>,
}

/// `None` when there is no test plan.
fn test_plan_state(paths: &Paths) -> Result<Option<State>, SourceError> {
    match read_text(&paths.test_plan) {
        Ok(text) => {
            let checked = TestPlan::check(&text);
            Ok(Some(State {
                status: checked.status,
                source: checked.source,
            }))
        }
        Err(ReadError::Missing { .. }) => Ok(None),
        Err(ReadError::NotUtf8 { .. }) => Ok(Some(State {
            status: None,
            source: None,
        })),
        Err(ReadError::Unreadable { path, source }) => Err(SourceError::Read { path, source }),
    }
}

/// Both files to temporary files, then in place, `source.md` first; if `source.ref`
/// cannot be, `source.md` is put back as it was (§13.3 step 4).
fn write_pair(paths: &Paths, md: &[u8], reference: &[u8], old_md: Option<&[u8]>) -> io::Result<()> {
    fs::create_dir_all(&paths.dir)?;
    let (md_tmp, ref_tmp) = (
        temporary_path(&paths.source),
        temporary_path(&paths.source_ref),
    );
    let staged = write_file(&md_tmp, md).and_then(|()| write_file(&ref_tmp, reference));
    if let Err(err) = staged {
        let _ = fs::remove_file(&md_tmp);
        let _ = fs::remove_file(&ref_tmp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&md_tmp, &paths.source) {
        let _ = fs::remove_file(&md_tmp);
        let _ = fs::remove_file(&ref_tmp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&ref_tmp, &paths.source_ref) {
        let _ = fs::remove_file(&ref_tmp);
        let _ = match old_md {
            Some(old) => write_file(&md_tmp, old).and_then(|()| fs::rename(&md_tmp, &paths.source)),
            None => fs::remove_file(&paths.source),
        };
        return Err(err);
    }
    Ok(())
}

fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[derive(Debug)]
pub enum SourceError {
    BadValues(Vec<String>),
    PlanUnreadable(ReadError),
    NotAPlan {
        path: PathBuf,
        problems: Diagnostics,
    },
    OtherTicket {
        path: PathBuf,
        found: String,
        wanted: String,
    },
    NotApproved {
        path: PathBuf,
        prior: Prior,
    },
    UnderApproved {
        path: PathBuf,
        /// The checksum of the Plan stored now, if one is.
        old: Option<String>,
        /// The pair the test plan names, when its `Source-` values can be read.
        named: Option<Box<Source>>,
        new: Box<Source>,
        unreadable: bool,
    },
    Read {
        path: PathBuf,
        source: io::Error,
    },
    Write {
        dir: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadValues(problems) => write!(f, "{}", problems.join("; ")),
            Self::PlanUnreadable(err) => write!(f, "{err}"),
            Self::NotAPlan { path, problems } => {
                let count = problems.len();
                let noun = if count == 1 { "problem" } else { "problems" };
                write!(
                    f,
                    "{} is not a valid Plan ({count} {noun}, listed above): a test plan is \
                     written from the approved Plan of the pull request (test-plan.md §13.1)",
                    path.display()
                )
            }
            Self::OtherTicket {
                path,
                found,
                wanted,
            } => write!(
                f,
                "{} is the Plan of {found}, not of {wanted}: store each ticket's own Plan \
                 (test-plan.md §13.1)",
                path.display()
            ),
            Self::NotApproved { path, prior } => {
                write!(f, "{}: ", path.display())?;
                match prior {
                    Prior::Draft => write!(
                        f,
                        "the Plan is a draft. A test plan is written from an approved Plan: \
                         fetch the Plan again once the developer has approved it \
                         (test-plan.md §13.1)"
                    ),
                    Prior::Unrecorded { missing } => write!(
                        f,
                        "the Plan says `Status: approved` without {}: no `invar plan approve` \
                         recorded this approval (test-plan.md §13.1)",
                        missing
                            .iter()
                            .map(|key| format!("`{key}`"))
                            .collect::<Vec<_>>()
                            .join(" and ")
                    ),
                    Prior::Changed { recorded, .. } => write!(
                        f,
                        "the Plan changed after it was approved (approved {recorded}): it is \
                         not what the developer approved, so it is not stored \
                         (test-plan.md §13.1)"
                    ),
                    Prior::Current { .. } => write!(f, "cannot be stored"),
                }
            }
            Self::UnderApproved {
                path,
                old,
                named,
                new,
                unreadable,
            } => {
                let pair = |source: &Source| {
                    format!(
                        "{} ({}#{} at {})",
                        source.checksum, source.repository, source.pr, source.commit
                    )
                };
                write!(
                    f,
                    "{}: {}, so only the pair it names is stored under it, to restore it. ",
                    path.display(),
                    if *unreadable {
                        "the test plan's `Status` cannot be read, so it is treated as approved"
                    } else {
                        "the test plan is approved"
                    }
                )?;
                match named {
                    Some(named) => write!(f, "It names {}", pair(named))?,
                    None => write!(f, "Its `Source-` values cannot be read")?,
                }
                if let Some(old) = old {
                    write!(f, ", the Plan stored now is {old},")?;
                }
                write!(
                    f,
                    " and this one is {}. The Plan under an approved test plan is not \
                     replaced: refreshing an approved test plan after its Plan changed is \
                     #241's (test-plan.md §13.3, D-10)",
                    pair(new)
                )
            }
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::Write { dir, source } => write!(
                f,
                "cannot store the Plan in {}: {source}; a pair left half written is refused by \
                 every command that reads it, so run this again",
                dir.display()
            ),
        }
    }
}

impl std::error::Error for SourceError {}
