//! `invar review-pr …`: what `/invar:review --pr` needs of the repository to review a
//! pull request at its head, without touching the developer's branch or working tree
//! (#234). No network: the skill reads GitHub with `gh api` and fetches with git; these
//! commands check what was fetched, make and remove the worktree, and build the review.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use clap::Subcommand;

use crate::format::plan::Plan;
use crate::fs::ProjectRoot;
use crate::fs::plans::SPEC_FILE;
use crate::gate::validate;
use crate::git::review as git;
use crate::review_pr;

use super::plan::target;

/// What a review worktree leaves out: the decision log of the pull request's head,
/// which the reviewer never reads.
const LEFT_OUT: &str = ".invar/decisions";

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print the name of the remote whose URL is `<OWNER>/<REPO>`.
    ///
    /// Read from the git configuration: https, ssh and `git@host:owner/repo` URLs, with or
    /// without `.git`, compared without case. Refuses when no remote, or more than one,
    /// is that repository.
    Remote(RemoteArgs),

    /// Make a worktree of a pull request's head, for the reviewer to read.
    ///
    /// Checks that `refs/invar/review/<N>/head` and `…/base`, fetched by the skill, are
    /// the commits GitHub named; one that moved is refused, saying which. Removes what an
    /// earlier review of the same pull request left, then makes a detached worktree under
    /// `<git dir>/invar/review/`, with no hook and no LFS filter run and without
    /// `.invar/decisions/`. The ticket is `--ticket`, or the one Plan in the worktree's
    /// `.invar/plans/`; with none or several, the worktree is removed and the command
    /// refuses. Prints `Worktree:`, `Ticket:`, `Head:` and `Base:` lines.
    Worktree(WorktreeArgs),

    /// Print the review to post for a reviewer's report, as JSON for `gh api … --input -`.
    ///
    /// `event` is always `COMMENT`, at the commit the report names, which must be
    /// `--commit`. The body starts with a line saying it is invar's advisory, automated
    /// reviewer, with the Plan's checksum, the commit and the base. Each finding whose
    /// first `file:line` is a line of the pull request's diff (from the merge base of
    /// `--base` and `--commit`, with three lines of context) is an inline comment there;
    /// every other finding is in the body, and verdicts that find nothing are named by id.
    /// The report is read from a file, never from stdin. A commit that is no longer in
    /// the repository is refused: review the pull request again.
    Payload(PayloadArgs),

    /// Remove a review worktree, and the refs its pull request was fetched to.
    ///
    /// Only a path under `<git dir>/invar/review/`; with `--keep-refs`, the refs stay
    /// for `payload` until the review is posted or declined. With `--pr <N>`, every
    /// review worktree of that pull request and its refs; with `--all`, every review
    /// worktree and every ref under `refs/invar/review/`. Then `git worktree prune`.
    Remove(RemoveArgs),
}

#[derive(Debug, clap::Args)]
pub struct RemoteArgs {
    /// The pull request's repository, `owner/repo`.
    pub repository: String,
}

#[derive(Debug, clap::Args)]
pub struct WorktreeArgs {
    /// The pull request's number.
    #[arg(long)]
    pub pr: u64,
    /// The head commit GitHub reports for the pull request (`head.sha`).
    #[arg(long)]
    pub head: String,
    /// The base commit GitHub reports for the pull request (`base.sha`).
    #[arg(long)]
    pub base: String,
    /// The ticket to review; without it, the one Plan in the worktree.
    #[arg(long)]
    pub ticket: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct PayloadArgs {
    /// The file holding the reviewer's report, exactly as it returned it. A file, never
    /// stdin: the report quotes the pull request's code, and a shell must never read it.
    #[arg(long)]
    pub report: PathBuf,
    /// The commit reviewed: the report's first line must name it.
    #[arg(long)]
    pub commit: String,
    /// The base commit of the pull request.
    #[arg(long)]
    pub base: String,
}

#[derive(Debug, clap::Args)]
pub struct RemoveArgs {
    /// The worktree's path, as `review-pr worktree` printed it.
    #[arg(
        required_unless_present_any = ["all", "pr"],
        conflicts_with_all = ["all", "pr"]
    )]
    pub path: Option<PathBuf>,
    /// Keep the refs the pull request was fetched to, for `payload` to read its diff
    /// until the review is posted or declined.
    #[arg(long, requires = "path")]
    pub keep_refs: bool,
    /// Every review worktree of pull request `<N>`, and its refs.
    #[arg(long, conflicts_with = "all")]
    pub pr: Option<u64>,
    /// Every review worktree, and every ref under `refs/invar/review/`.
    #[arg(long)]
    pub all: bool,
}

pub fn run(command: Command) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    match command {
        Command::Remote(args) => remote(&cwd, &args),
        Command::Worktree(args) => worktree(&cwd, &args),
        Command::Payload(args) => payload(&cwd, &args),
        Command::Remove(args) => remove(&cwd, &args),
    }
}

fn remote(cwd: &Path, args: &RemoteArgs) -> Result<()> {
    let Some((owner, repo)) = args
        .repository
        .split_once('/')
        .filter(|(o, r)| !o.is_empty() && !r.is_empty() && !r.contains('/'))
    else {
        bail!("`{}` is not `owner/repo`", args.repository);
    };
    let remotes = git::remotes(cwd)?;
    match review_pr::remotes_for(&remotes, owner, repo).as_slice() {
        [one] => {
            println!("{one}");
            Ok(())
        }
        [] => bail!(
            "no remote of this repository is {owner}/{repo}; its remotes are {}. Review the \
             pull request from a clone of {owner}/{repo}, or add it as a remote",
            if remotes.is_empty() {
                "none".to_owned()
            } else {
                remotes
                    .iter()
                    .map(|(name, url)| format!("{name} ({url})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ),
        several => bail!(
            "several remotes are {owner}/{repo}: {}; nothing was chosen",
            several.join(", ")
        ),
    }
}

fn is_commit(sha: &str) -> bool {
    sha.len() == 40
        && sha
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// `<git dir>/invar/review`.
fn reviews_dir(cwd: &Path) -> Result<PathBuf> {
    Ok(git::common_dir(cwd)?.join("invar").join("review"))
}

fn worktree(cwd: &Path, args: &WorktreeArgs) -> Result<()> {
    for (flag, sha) in [("--head", &args.head), ("--base", &args.base)] {
        if !is_commit(sha) {
            bail!("{flag} `{sha}` is not a full commit id: 40 lower-case hexadecimal digits");
        }
    }
    for (side, wanted, moved) in [
        ("head", &args.head, "the head moved"),
        ("base", &args.base, "the base moved"),
    ] {
        let name = git::review_ref(args.pr, side);
        match git::commit_of(cwd, &name)? {
            None => bail!(
                "{name} is not here: fetch the pull request first, with `git fetch --no-tags \
                 <remote> +refs/pull/{pr}/head:{head} +refs/heads/<base branch>:{base}`",
                pr = args.pr,
                head = git::review_ref(args.pr, "head"),
                base = git::review_ref(args.pr, "base"),
            ),
            Some(fetched) if fetched != *wanted => bail!(
                "{moved}: GitHub named {side} {wanted}, and {name} is {fetched}; the pull \
                 request changed between reading it and fetching it, so review it again"
            ),
            Some(_) => {}
        }
    }

    let dir = reviews_dir(cwd)?;
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    remove_leftovers(cwd, &dir, Some(args.pr))?;
    let path = dir.join(format!(
        "{}-{}-{}",
        args.pr,
        &args.head[..12],
        std::process::id()
    ));
    if let Err(err) = git::add_worktree(cwd, &path, &args.head, LEFT_OUT) {
        let _ = remove_one(cwd, &path);
        return Err(err).context("cannot make the review worktree");
    }

    // The project's root inside the worktree: where the developer's own is, relative to
    // the top of the repository.
    let root = match project_offset(cwd) {
        Some(offset) => path.join(offset),
        None => path.clone(),
    };
    let ticket = match ticket_in(&root, args.ticket.as_deref(), &args.head) {
        Ok(ticket) => ticket,
        Err(err) => {
            let _ = remove_one(cwd, &path);
            let _ = git::prune_worktrees(cwd);
            return Err(err.context("the review worktree was removed"));
        }
    };
    println!("Worktree: {}", root.display());
    println!("Ticket: {ticket}");
    println!("Head: {}", args.head);
    println!("Base: {}", args.base);
    Ok(())
}

/// Where the project root is relative to the top of the repository, when `cwd` is in a
/// project.
fn project_offset(cwd: &Path) -> Option<PathBuf> {
    let root = ProjectRoot::discover_from(cwd).ok()?;
    let output = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(cwd)
        .output()
        .ok()?;
    let top = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim())
        .canonicalize()
        .ok()?;
    root.path()
        .strip_prefix(&top)
        .ok()
        .filter(|offset| !offset.as_os_str().is_empty())
        .map(Path::to_owned)
}

/// The ticket reviewed: `given`, whose Plan the head must hold, or the one Plan there.
fn ticket_in(root: &Path, given: Option<&str>, head: &str) -> Result<String> {
    let after_done = "`invar done` removes the Plan in the same pull request, so a review of \
                      the pull request belongs before it";
    let project = ProjectRoot::discover_from(root)
        .with_context(|| format!("the pull request's head {head} is not an invar project"))?;
    let spec = match given {
        Some(ticket) => validate::spec_for(&project, ticket)
            .with_context(|| format!("no Plan of {ticket} at {head}; {after_done}"))?,
        None => {
            let name = target::only(
                &project,
                SPEC_FILE,
                &format!("there is no Plan in .invar/plans/ at {head}; {after_done}"),
                &format!(
                    "Plans are in .invar/plans/ at {head}; say which: /invar:review <ticket> \
                     --pr <link>"
                ),
            )?;
            validate::spec_for(&project, &name)?
        }
    };
    let plan = Plan::read(&spec)?;
    Ok(plan.header().ticket.clone())
}

/// Remove the review worktrees under `dir` of pull request `pr`, or all of them, and
/// what else is there: what an earlier run left behind.
fn remove_leftovers(cwd: &Path, dir: &Path, pr: Option<u64>) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if pr.is_none_or(|pr| name.starts_with(&format!("{pr}-"))) {
            remove_one(cwd, &entry.path())?;
        }
    }
    git::prune_worktrees(cwd)?;
    Ok(())
}

/// Remove one worktree, or whatever else stands at `path`.
fn remove_one(cwd: &Path, path: &Path) -> Result<()> {
    if path.is_dir() {
        if !git::remove_worktree(cwd, path)? && path.exists() {
            fs::remove_dir_all(path)
                .with_context(|| format!("cannot remove {}", path.display()))?;
        }
    } else if path.exists() {
        fs::remove_file(path).with_context(|| format!("cannot remove {}", path.display()))?;
    }
    Ok(())
}

fn remove(cwd: &Path, args: &RemoveArgs) -> Result<()> {
    let dir = reviews_dir(cwd)?;
    if args.all {
        remove_leftovers(cwd, &dir, None)?;
        for name in git::refs_under(cwd, "refs/invar/review/")? {
            git::delete_ref(cwd, &name)?;
        }
        println!("removed: every review worktree and ref");
        return Ok(());
    }
    if let Some(pr) = args.pr {
        remove_leftovers(cwd, &dir, Some(pr))?;
        for side in ["head", "base"] {
            git::delete_ref(cwd, &git::review_ref(pr, side))?;
        }
        println!("removed: the review worktrees and refs of pull request {pr}");
        return Ok(());
    }
    let Some(path) = &args.path else {
        bail!("name the worktree, or give --all");
    };
    let canonical_dir = dir.canonicalize().unwrap_or(dir.clone());
    let absolute = if path.is_absolute() {
        path.clone()
    } else {
        cwd.join(path)
    };
    let absolute = absolute.canonicalize().unwrap_or(absolute);
    // The worktree is the first directory under the reviews directory: the path printed
    // may be the project's root inside it.
    let Some(top) = absolute
        .strip_prefix(&canonical_dir)
        .ok()
        .and_then(|rest| rest.components().next())
        .map(|first| canonical_dir.join(first))
    else {
        bail!(
            "{} is not a review worktree: only a path under {} is removed",
            path.display(),
            dir.display()
        );
    };
    remove_one(cwd, &top)?;
    git::prune_worktrees(cwd)?;
    let name = top
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !args.keep_refs
        && let Some(pr) = name.split('-').next().and_then(|n| n.parse::<u64>().ok())
    {
        for side in ["head", "base"] {
            git::delete_ref(cwd, &git::review_ref(pr, side))?;
        }
    }
    println!(
        "removed: {}{}",
        top.display(),
        if args.keep_refs {
            "; the pull request's refs are kept"
        } else {
            ""
        }
    );
    Ok(())
}

fn payload(cwd: &Path, args: &PayloadArgs) -> Result<()> {
    for (flag, sha) in [("--commit", &args.commit), ("--base", &args.base)] {
        if !is_commit(sha) {
            bail!("{flag} `{sha}` is not a full commit id: 40 lower-case hexadecimal digits");
        }
    }
    let text = fs::read_to_string(&args.report)
        .with_context(|| format!("cannot read the report {}", args.report.display()))?;
    let report = review_pr::parse(&text)?;
    if report.heading.commit != args.commit {
        bail!(
            "the report is of commit {}, not {}: post a review only at the commit it reviewed",
            report.heading.commit,
            args.commit
        );
    }
    for sha in [&args.commit, &args.base] {
        if git::commit_of(cwd, sha)?.is_none() {
            bail!(
                "the pull request's commits are no longer here ({sha} is missing); run \
                 /invar:review again"
            );
        }
    }
    let fork = git::merge_base_of(cwd, &args.base, &args.commit)?;
    let files = git::diff_lines(cwd, &fork, &args.commit)?;
    let payload = review_pr::payload(&report, &args.base, &files);
    println!("{payload}");
    Ok(())
}
