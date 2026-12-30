//! The commit a closing command makes of what it deleted: whether to make one, under
//! which message, and what the commit made turned out to hold.
//!
//! Nothing here deletes or commits. [`resolve`] is the order of `invar-yaml.md` §3.5,
//! and [`inspect`] only reads.

use std::path::Path;

use crate::git::{self, GitError};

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

/// What the commit just made holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// Its abbreviated name.
    pub short: String,
    /// What it holds besides deletions under the directory it was made for, relative
    /// to the top of the repository. A hook put them there.
    pub others: Vec<String>,
}

/// Read the commit at `HEAD`, made to delete `path` (relative to `dir`).
pub fn inspect(dir: &Path, path: &Path) -> Result<Contents, GitError> {
    let own = git::prefix(dir)? + &slashed(path);
    let under = format!("{own}/");
    let others = git::changes_in(dir, "HEAD")?
        .into_iter()
        .filter(|(status, file)| *status != 'D' || !(file.starts_with(&under) || *file == own))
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
