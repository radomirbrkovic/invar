//! The commit a closing command makes of what it deleted: whether to make one, under
//! which message, what stands in its way, and what the commit made turned out to hold.
//! Shared by the two commands that close something: `invar done` and `invar test-plan
//! done`. Each says a refusal in its own words.
//!
//! Nothing here deletes or commits. [`resolve`] is the order of `invar-yaml.md` §3.5;
//! [`prepare`] and [`inspect`] only read.

use std::path::Path;

use crate::git::{self, GitError, Operation, WorkTree};

/// What the command line says about the commit. The three exclude each other, which
/// clap checks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Flags<'a> {
    /// `--commit <MESSAGE>`.
    pub message: Option<&'a str>,
    /// `-c`: commit under the configured message.
    pub configured: bool,
    /// `--no-commit`.
    pub no_commit: bool,
}

/// What asked for the commit. It decides what happens outside a git repository: a
/// commit someone asked for is refused, the slash command's default only warns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedBy {
    /// `--commit <MESSAGE>`.
    Message,
    /// `-c`.
    Configured,
    /// `done.commit: true` in `invar.yaml`.
    Setting,
    /// Nobody: the default of the slash command (`invar-yaml.md` D-34).
    SlashCommand,
}

/// A commit to make: its message, and what asked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub message: String,
    pub by: AskedBy,
}

/// The commit to make, or `None` to only stage the deletion (`invar-yaml.md` §3.5):
/// the command line, then `setting` (`done.commit`, `None` when absent), then the
/// default, which is to commit through the slash command and to stage otherwise.
/// `configured` is the message for every commit but `--commit <MESSAGE>`'s.
pub fn resolve(
    flags: Flags<'_>,
    setting: Option<bool>,
    slash_command: bool,
    configured: &str,
) -> Option<Request> {
    let (message, by) = if let Some(message) = flags.message {
        (message, AskedBy::Message)
    } else if flags.configured {
        (configured, AskedBy::Configured)
    } else if flags.no_commit {
        return None;
    } else {
        match setting {
            Some(true) => (configured, AskedBy::Setting),
            Some(false) => return None,
            None if slash_command => (configured, AskedBy::SlashCommand),
            None => return None,
        }
    };
    Some(Request {
        message: message.to_owned(),
        by,
    })
}

/// What will be committed, known before anything is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepared {
    /// The slash command's default, outside a git repository: nobody asked for the
    /// commit, so its absence is a warning.
    NoRepository,
    /// The last commit holds none of the paths.
    NothingToCommit,
    /// A commit, under this message; `detached` when `HEAD` is on no branch.
    Under { message: String, detached: bool },
}

/// Why the commit cannot be made. Nothing was changed.
#[derive(Debug)]
pub enum Obstacle {
    EmptyMessage,
    /// A commit was asked for, outside a git work tree; what git said.
    OutsideRepository {
        by: AskedBy,
        said: String,
    },
    InProgress(Operation),
    /// The slash command's default, on a detached `HEAD`.
    OnNoBranch,
    /// git could not be asked.
    Git(GitError),
}

impl From<GitError> for Obstacle {
    fn from(source: GitError) -> Self {
        Self::Git(source)
    }
}

/// Whether `request` can be carried out for the deletion of `paths` (relative to
/// `dir`), with nothing changed yet.
pub fn prepare(dir: &Path, paths: &[&Path], request: &Request) -> Result<Prepared, Obstacle> {
    let message = request.message.trim();
    if message.is_empty() {
        return Err(Obstacle::EmptyMessage);
    }
    if let WorkTree::Outside(said) = git::work_tree(dir)? {
        if request.by == AskedBy::SlashCommand {
            return Ok(Prepared::NoRepository);
        }
        return Err(Obstacle::OutsideRepository {
            by: request.by,
            said,
        });
    }
    if let Some(operation) = git::operation_in_progress(dir)? {
        return Err(Obstacle::InProgress(operation));
    }
    let mut held = false;
    for path in paths {
        held = held || git::head_holds(dir, path)?;
    }
    if !held {
        return Ok(Prepared::NothingToCommit);
    }
    // CI checkouts are detached, so a commit someone asked for is made there.
    let detached = git::current_branch(dir)?.is_none();
    if detached && request.by == AskedBy::SlashCommand {
        return Err(Obstacle::OnNoBranch);
    }
    Ok(Prepared::Under {
        message: message.to_owned(),
        detached,
    })
}

/// What a commit was made to delete, relative to the directory git is run in.
#[derive(Debug, Clone, Copy)]
pub enum Own<'a> {
    /// A directory, with everything in it.
    Directory(&'a Path),
    /// These files, and nothing beside them.
    Files(&'a [&'a Path]),
}

/// What the commit just made holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// Its abbreviated name.
    pub short: String,
    /// What it holds besides the deletions it was made for, relative to the top of the
    /// repository. A hook put them there.
    pub others: Vec<String>,
}

/// Read the commit at `HEAD`, made to delete `own`.
pub fn inspect(dir: &Path, own: Own<'_>) -> Result<Contents, GitError> {
    let prefix = git::prefix(dir)?;
    let from_top = |path: &Path| format!("{prefix}{}", slashed(path));
    let (files, under) = match own {
        Own::Directory(path) => (vec![from_top(path)], Some(from_top(path) + "/")),
        Own::Files(paths) => (paths.iter().map(|path| from_top(path)).collect(), None),
    };
    let is_own = |file: &String| {
        files.contains(file)
            || under
                .as_ref()
                .is_some_and(|under| file.starts_with(under.as_str()))
    };
    let others = git::changes_in(dir, "HEAD")?
        .into_iter()
        .filter(|(status, file)| *status != 'D' || !is_own(file))
        .map(|(_, file)| file)
        .collect();
    Ok(Contents {
        short: git::short_name(dir, "HEAD")?,
        others,
    })
}

/// `path` as git writes it, with `/` between its parts.
fn slashed(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIGURED: &str = "Remove plan SHOP-214";
    const NO_FLAG: Flags<'_> = Flags {
        message: None,
        configured: false,
        no_commit: false,
    };
    const SETTINGS: [Option<bool>; 3] = [None, Some(true), Some(false)];

    fn decided(flags: Flags<'_>, setting: Option<bool>, slash: bool) -> Option<(String, AskedBy)> {
        resolve(flags, setting, slash, CONFIGURED).map(|request| (request.message, request.by))
    }

    fn configured(by: AskedBy) -> Option<(String, AskedBy)> {
        Some((CONFIGURED.to_owned(), by))
    }

    /// What `flags` gives, when it is the same whatever the setting and the caller.
    fn always(flags: Flags<'_>) -> Option<(String, AskedBy)> {
        let first = decided(flags, None, true);
        for setting in SETTINGS {
            for slash in [true, false] {
                assert_eq!(decided(flags, setting, slash), first, "{setting:?} {slash}");
            }
        }
        first
    }

    #[test]
    fn row_1_a_message_commits_under_it() {
        let flags = Flags {
            message: Some("chore: close"),
            ..NO_FLAG
        };
        assert_eq!(
            always(flags),
            Some(("chore: close".to_owned(), AskedBy::Message))
        );
    }

    #[test]
    fn row_2_c_commits_under_the_configured_message() {
        let flags = Flags {
            configured: true,
            ..NO_FLAG
        };
        assert_eq!(always(flags), configured(AskedBy::Configured));
    }

    #[test]
    fn row_3_no_commit_only_stages() {
        let flags = Flags {
            no_commit: true,
            ..NO_FLAG
        };
        assert_eq!(always(flags), None);
    }

    #[test]
    fn row_4_the_setting_decides_without_a_flag() {
        for slash in [true, false] {
            assert_eq!(
                decided(NO_FLAG, Some(true), slash),
                configured(AskedBy::Setting)
            );
            assert_eq!(decided(NO_FLAG, Some(false), slash), None);
        }
    }

    #[test]
    fn row_5_the_slash_command_commits_when_nothing_says_otherwise() {
        assert_eq!(
            decided(NO_FLAG, None, true),
            configured(AskedBy::SlashCommand)
        );
    }

    #[test]
    fn row_6_a_terminal_or_ci_only_stages_when_nothing_says_otherwise() {
        assert_eq!(decided(NO_FLAG, None, false), None);
    }
}
