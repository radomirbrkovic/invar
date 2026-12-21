//! What `invar review-pr` asks of git (#234): the remotes, the fetched refs, a worktree
//! of a pull request's head that runs nothing of it, and the lines a pull request's
//! diff shows.
//!
//! Every command that writes files of the pull request into a worktree runs with
//! [`UNTRUSTED`] and `GIT_LFS_SKIP_SMUDGE=1`: no hook of this repository, and no LFS
//! filter, runs while the pull request's files are written. The filters git applies are
//! those of the developer's configuration, never of the pull request: `.gitattributes`
//! only names a filter, and a filter's command comes from the git configuration.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{GitError, failed, text};

/// The options every git command on a review worktree runs with. `core.hooksPath` to
/// `/dev/null` runs no hook (`post-checkout` among them); the three `filter.lfs` keys
/// make the LFS filter, when the developer has one configured, a filter that does
/// nothing and is not required, so a pointer file stays a pointer and nothing is fetched.
pub const UNTRUSTED: &[&str] = &[
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "filter.lfs.smudge=",
    "-c",
    "filter.lfs.process=",
    "-c",
    "filter.lfs.required=false",
];

/// Where the refs of a pull request are fetched to: `refs/invar/review/<N>/head` and
/// `…/base`.
pub fn review_ref(pr: u64, side: &str) -> String {
    format!("refs/invar/review/{pr}/{side}")
}

/// `git` with [`UNTRUSTED`] and `GIT_LFS_SKIP_SMUDGE=1`, in `dir`.
fn run_untrusted(dir: &Path, args: &[&str]) -> Result<std::process::Output, GitError> {
    if !dir.is_dir() {
        return Err(GitError::NotADirectory {
            dir: dir.to_owned(),
        });
    }
    Command::new("git")
        .args(UNTRUSTED)
        .args(args)
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .current_dir(dir)
        .output()
        .map_err(|source| match source.kind() {
            std::io::ErrorKind::NotFound => GitError::NotInstalled,
            _ => GitError::CannotRun { source },
        })
}

/// The commit `rev` names, or `None` when it names none.
pub fn commit_of(dir: &Path, rev: &str) -> Result<Option<String>, GitError> {
    let wanted = format!("{rev}^{{commit}}");
    let output = super::run(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &wanted,
        ],
    )?;
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(
        text("git rev-parse", &output.stdout)?.trim().to_owned(),
    ))
}

/// The repository's common git directory, absolute: the one every worktree shares.
pub fn common_dir(dir: &Path) -> Result<PathBuf, GitError> {
    const COMMAND: &str = "git rev-parse --git-common-dir";
    let output = super::run(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(PathBuf::from(text(COMMAND, &output.stdout)?.trim()))
}

/// Each remote and its fetch URL: `remote.<name>.url`.
pub fn remotes(dir: &Path) -> Result<Vec<(String, String)>, GitError> {
    const COMMAND: &str = "git config --get-regexp";
    let output = super::run(dir, &["config", "--get-regexp", r"^remote\..*\.url$"])?;
    // Exit 1: no remote at all.
    if !output.status.success() && output.status.code() != Some(1) {
        return Err(failed(COMMAND, &output));
    }
    Ok(text(COMMAND, &output.stdout)?
        .lines()
        .filter_map(|line| {
            let (key, url) = line.split_once(' ')?;
            let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
            Some((name.to_owned(), url.trim().to_owned()))
        })
        .collect())
}

/// A detached worktree at `path` holding `commit`, with every file but those under
/// `left_out` written. Nothing of the pull request runs: see [`UNTRUSTED`].
///
/// `--no-checkout` then `restore`, and not a sparse checkout: `git sparse-checkout`
/// in a worktree turns on `extensions.worktreeConfig` in the repository's own
/// configuration, for good.
pub fn add_worktree(dir: &Path, path: &Path, commit: &str, left_out: &str) -> Result<(), GitError> {
    const ADD: &str = "git worktree add";
    let target = path.to_string_lossy();
    let output = run_untrusted(
        dir,
        &[
            "worktree",
            "add",
            "--no-checkout",
            "--detach",
            "--quiet",
            &target,
            commit,
        ],
    )?;
    if !output.status.success() {
        return Err(failed(ADD, &output));
    }
    const RESTORE: &str = "git restore";
    let exclude = format!(":(exclude){left_out}");
    let output = run_untrusted(
        path,
        &[
            "restore",
            "--source",
            commit,
            "--staged",
            "--worktree",
            "--",
            ".",
            &exclude,
        ],
    )?;
    if !output.status.success() {
        return Err(failed(RESTORE, &output));
    }
    Ok(())
}

/// Remove the worktree at `path`, whatever is in it. `Ok(false)` when git does not
/// know it as a worktree.
pub fn remove_worktree(dir: &Path, path: &Path) -> Result<bool, GitError> {
    let target = path.to_string_lossy();
    let output = run_untrusted(dir, &["worktree", "remove", "--force", "--force", &target])?;
    Ok(output.status.success())
}

/// `git worktree prune`: forget worktrees whose directory is gone.
pub fn prune_worktrees(dir: &Path) -> Result<(), GitError> {
    const COMMAND: &str = "git worktree prune";
    let output = super::run(dir, &["worktree", "prune"])?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(())
}

/// The refs under `prefix` (`refs/invar/review/`).
pub fn refs_under(dir: &Path, prefix: &str) -> Result<Vec<String>, GitError> {
    const COMMAND: &str = "git for-each-ref";
    let output = super::run(dir, &["for-each-ref", "--format=%(refname)", prefix])?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(text(COMMAND, &output.stdout)?
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Delete `name`, if it is there.
pub fn delete_ref(dir: &Path, name: &str) -> Result<(), GitError> {
    const COMMAND: &str = "git update-ref -d";
    let output = super::run(dir, &["update-ref", "-d", name])?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(())
}

/// The merge base of `a` and `b`.
pub fn merge_base_of(dir: &Path, a: &str, b: &str) -> Result<String, GitError> {
    const COMMAND: &str = "git merge-base";
    let output = super::run(dir, &["merge-base", a, b])?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(text(COMMAND, &output.stdout)?.trim().to_owned())
}

/// The lines of a file a pull request's diff shows, each side as half-open ranges.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileLines {
    /// The path at the base; `None` for an added file.
    pub old_path: Option<String>,
    /// The path at the head; `None` for a deleted file.
    pub new_path: Option<String>,
    /// `[start, end)` of each hunk, at the base: its context and deleted lines.
    pub old: Vec<(u64, u64)>,
    /// `[start, end)` of each hunk, at the head: its context and added lines.
    pub new: Vec<(u64, u64)>,
}

/// The lines `git diff <fork> <head>` shows with three lines of context, as a pull
/// request's diff does, per file. Renames are found, as GitHub finds them. A path git
/// quotes is left out: a comment on it goes in the review's body.
pub fn diff_lines(dir: &Path, fork: &str, head: &str) -> Result<Vec<FileLines>, GitError> {
    const COMMAND: &str = "git diff";
    let output = super::run(
        dir,
        &[
            "-c",
            "core.quotepath=false",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-relative",
            "--find-renames",
            "--unified=3",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            fork,
            head,
        ],
    )?;
    if !output.status.success() {
        return Err(failed(COMMAND, &output));
    }
    Ok(parse_diff_lines(&String::from_utf8_lossy(&output.stdout)))
}

/// [`diff_lines`] from the patch's text.
pub fn parse_diff_lines(patch: &str) -> Vec<FileLines> {
    let mut files: Vec<FileLines> = Vec::new();
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            files.push(FileLines::default());
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if let Some(path) = line.strip_prefix("--- ") {
            file.old_path = path_of(path, "a/");
        } else if let Some(path) = line.strip_prefix("+++ ") {
            file.new_path = path_of(path, "b/");
        } else if let Some(path) = line.strip_prefix("rename from ") {
            file.old_path = unquoted(path);
        } else if let Some(path) = line.strip_prefix("rename to ") {
            file.new_path = unquoted(path);
        } else if let Some(hunk) = line.strip_prefix("@@ -") {
            let Some((ranges, _)) = hunk.split_once(" @@") else {
                continue;
            };
            let Some((old, new)) = ranges.split_once(" +") else {
                continue;
            };
            if let (Some(old), Some(new)) = (range(old), range(new)) {
                file.old.push(old);
                file.new.push(new);
            }
        }
    }
    files
}

fn path_of(text: &str, prefix: &str) -> Option<String> {
    if text == "/dev/null" {
        return None;
    }
    text.strip_prefix(prefix).and_then(unquoted)
}

/// A path as git prints it, unless git quoted it.
fn unquoted(text: &str) -> Option<String> {
    (!text.starts_with('"')).then(|| text.to_owned())
}

/// `<start>[,<count>]` as `[start, start + count)`; a count of 0 is an empty range.
fn range(text: &str) -> Option<(u64, u64)> {
    let (start, count) = match text.split_once(',') {
        Some((start, count)) => (start.parse().ok()?, count.parse::<u64>().ok()?),
        None => (text.parse().ok()?, 1),
    };
    Some((start, start + count))
}
