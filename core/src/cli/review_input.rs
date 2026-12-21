//! `invar review-input <TICKET | PATH>` (M1-20).
//!
//! Prints what the reviewer agent reads: the approved Plan's Intent, Scope,
//! Acceptance criteria, Acceptance tests to change when it declares any, the
//! ticket's locked acceptance tests per criterion, and Implementation context,
//! the binding context, the branch's diff against
//! the base branch, and the test files it changed (#185). stdout carries only that; what a
//! person needs to know and the reviewer does not goes to stderr.
//!
//! Advisory, like the review itself (L-7): no hook runs it, and `done` does not
//! depend on it.

use std::path::Path;

use anyhow::{Context as _, Result, bail};

use crate::context;
use crate::format::config;
use crate::format::plan::Plan;
use crate::fs::ProjectRoot;
use crate::git;
use crate::pr_body::acceptance;
use crate::review_input;

use super::plan::{require_approved, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// A ticket id (`PROJ-412`), or the path of a Plan: its `spec.md` or its
    /// directory.
    pub target: String,
    /// Review against this commit or branch: the diff starts where the branch left it,
    /// and `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md` and `invar.yaml` are read as they are
    /// there, not from the working tree. For a pull request, its base (#234). Without
    /// it, `git.base_branch`, else `origin/HEAD`, else `main`, and the files on disk.
    #[arg(long)]
    pub base: Option<String>,
}

/// What a review is judged by, read either from disk or from the base commit.
struct Rules {
    config: config::Config,
    binding: context::Binding,
    invariants: context::invariants::Invariants,
    base: String,
    notes: Vec<String>,
}

/// The rules on disk, and the base branch as configured: a review of the branch here.
fn rules_on_disk(root: &ProjectRoot) -> Result<Rules> {
    let config = super::config(root)?;
    let binding = context::load_binding(root)?;
    let invariants = context::invariants::load(root)?;
    let base = git::base_branch(root.path(), config.git.base_branch.as_deref())?;
    Ok(Rules {
        config,
        binding,
        invariants,
        base,
        notes: Vec::new(),
    })
}

/// The files a review is judged by, read at `rev` (#234): a pull request does not
/// choose the rules it is judged by. Each one the head changes gets a note.
fn rules_at(root: &ProjectRoot, rev: &str) -> Result<Rules> {
    let Some(commit) = git::review::commit_of(root.path(), rev)? else {
        return Err(git::GitError::BaseNotFound {
            base: rev.to_owned(),
        }
        .into());
    };
    let at = |name: &str, rev: &str| -> Result<Option<String>> {
        git::file_at(root.path(), rev, name)?
            .map(|bytes| {
                String::from_utf8(bytes)
                    .map_err(|_| anyhow::anyhow!("{name} at {rev} is not UTF-8 text"))
            })
            .transpose()
    };
    let Some(yaml) = at(config::FILE_NAME, &commit)? else {
        bail!(
            "the base {rev} ({commit}) has no {}: the rules a review is judged by are read \
             from the base",
            config::FILE_NAME
        );
    };
    let loaded = config::parse(&yaml, Path::new(&format!("{} at {rev}", config::FILE_NAME)))?;
    for warning in &loaded.warnings {
        eprintln!("warning: {}: {warning}", loaded.path.display());
    }

    let mut texts = Vec::new();
    for name in context::binding_names() {
        texts.push((name, at(name, &commit)?));
    }
    let binding = context::binding_from_texts(|name| {
        texts
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, text)| text.clone())
    });
    let business = texts
        .iter()
        .find(|(n, _)| *n == context::invariants::FILE)
        .and_then(|(_, text)| text.as_deref());
    let invariants = business.map_or(context::invariants::Invariants::None, |text| {
        context::invariants::parse(text)
    });

    let mut notes = Vec::new();
    let short = &commit[..commit.len().min(12)];
    for name in context::binding_names()
        .into_iter()
        .chain([config::FILE_NAME])
    {
        if at(name, &commit)? != at(name, "HEAD")? {
            notes.push(format!(
                "the branch changes {name}; this review input holds it as it is at the base, \
                 {short}, which is what the branch is judged by"
            ));
        }
    }
    Ok(Rules {
        config: loaded.config,
        binding,
        invariants,
        base: commit,
        notes,
    })
}

pub fn run(args: Args) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let (root, spec) = target::resolve(&args.target, &cwd).context(
        "`invar done` removes the Plan in the same pull request, so a review belongs before it",
    )?;
    let Rules {
        config,
        binding,
        invariants,
        base,
        notes,
    } = match &args.base {
        None => rules_on_disk(&root)?,
        Some(rev) => rules_at(&root, rev)?,
    };

    // Reviewing against a draft, or against text changed after it was
    // approved, proves nothing: the question is the one `plan check` asks.
    require_approved::require(&root, &spec, &cwd).context(
        "a review checks the branch against an approved specification, and this Plan is not one",
    )?;
    let plan = Plan::read(&spec)?;

    let plan_dir = spec.parent().unwrap_or(&spec);
    let (tests, warnings) = acceptance::gather(&root, &config, &plan, plan_dir)?;
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }

    for name in binding.unrecognized() {
        eprintln!(
            "warning: {name} exists but is not recognized, so it is not in the review input: \
             its first non-blank line must be `{}`",
            context::MARKER
        );
    }

    if let context::invariants::Invariants::Invalid(problems) = &invariants {
        eprintln!(
            "warning: the invariant ids of BUSINESS_CONTEXT.md have {} problem(s), so the \
             review input does not mark which ones the Plan names; `invar plan validate` \
             lists them",
            problems.len()
        );
    }

    let pending = git::uncommitted(root.path())?
        .into_iter()
        .filter(|path| !path.components().any(|part| part.as_os_str() == ".invar"))
        .count();
    if pending > 0 {
        eprintln!(
            "warning: {pending} uncommitted {} not in the review input, which covers what is \
             committed on this branch; commit first to have {} reviewed",
            if pending == 1 {
                "change is"
            } else {
                "changes are"
            },
            if pending == 1 { "it" } else { "them" },
        );
    }

    let diff = review_input::collect(&root, &base, review_input::DIFF_BUDGET)?;
    let test_changes = review_input::collect_tests(
        &root,
        &base,
        &config.review.test_paths,
        config
            .acceptance
            .as_ref()
            .map(|acceptance| acceptance.dir.as_str()),
        &plan.header().ticket,
        review_input::DIFF_BUDGET,
    )?;
    print!(
        "{}",
        review_input::render(
            &plan,
            &binding,
            &invariants,
            &base,
            &diff,
            &tests,
            &test_changes,
            &review_input::Reviewed {
                commit: git::review::commit_of(root.path(), "HEAD")?
                    .context("this repository has no commit yet")?,
                notes,
            },
        )
    );
    Ok(())
}
