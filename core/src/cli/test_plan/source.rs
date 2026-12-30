//! `invar test-plan source <TICKET> --plan <PATH> --repository <owner/repo> --pr <N>
//! --commit <SHA>` (test-plan.md §13.3).

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::format::config;
use crate::fs::ProjectRoot;
use crate::test_plan::found::naming_a_test_case;
use crate::test_plan::how_to_start;
use crate::test_plan::source::{Origin, Outcome, SourceError, store};

use super::{locate, target};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// The ticket the Plan is for.
    pub ticket: String,

    /// The Plan, as fetched from the pull request: stored byte for byte.
    #[arg(long, value_name = "PATH")]
    pub plan: PathBuf,

    /// The application repository, `owner/repo`.
    #[arg(long, value_name = "OWNER/REPO")]
    pub repository: String,

    /// The number of the pull request the Plan was read from.
    #[arg(long, value_name = "N")]
    pub pr: String,

    /// The commit the Plan was read at: 40 or 64 lowercase hex digits.
    #[arg(long, value_name = "SHA")]
    pub commit: String,

    /// Under an approved test plan, store a new Plan and return the test plan to draft,
    /// for the tester to approve again. Its `Source-` lines keep naming the Plan it was
    /// approved for, which `invar test-plan diff` compares with (test-plan.md §13.3).
    #[arg(long)]
    pub refresh: bool,
}

pub fn run(args: Args) -> Result<()> {
    let (root, cwd, paths) = locate(&args.ticket)?;
    let origin = Origin {
        repository: args.repository,
        pr: args.pr,
        commit: args.commit,
    };
    let stored = match store(&paths, &args.plan, &origin, args.refresh) {
        Ok(stored) => stored,
        Err(SourceError::NotAPlan { path, problems }) => {
            print!(
                "{}",
                problems.render(&PathBuf::from(target::shown(&path, &cwd)))
            );
            return Err(SourceError::NotAPlan { path, problems }.into());
        }
        Err(err) => return Err(err.into()),
    };
    let shown = target::shown(&paths.source, &cwd);
    match stored.outcome {
        Outcome::Stored { checksum } => println!("stored: {shown} ({checksum})"),
        Outcome::Unchanged { checksum } => {
            println!("unchanged: {shown} ({checksum}); nothing to do")
        }
        Outcome::Replaced { old, new } => println!("replaced: {shown} ({old} → {new})"),
        Outcome::Restored { checksum } => {
            println!("restored: {shown} ({checksum}), the Plan the approved test plan names")
        }
        Outcome::Refreshed { old, new } => println!(
            "refreshed: {shown} ({old} → {new}); {} is a draft again, for the tester to \
             approve",
            target::shown(&paths.test_plan, &cwd)
        ),
        Outcome::SamePlan { checksum, named } => {
            println!(
                "unchanged: {shown} ({checksum}) is the Plan the test plan names, read at {}; \
                 nothing to refresh",
                named.commit
            );
            return Ok(());
        }
    }
    println!(
        "  source.ref: {}#{} at {}",
        origin.repository, origin.pr, origin.commit
    );
    if let Some(previous) = stored.previous {
        println!(
            "previous: {}#{} at {} ({})",
            previous.repository, previous.pr, previous.commit, previous.checksum
        );
    }
    if paths.has_no_test_plan() {
        if args.refresh {
            println!(
                "no test plan: {ticket} has none, so there is nothing to refresh. It was closed \
                 with `/invar:test-done`, or never written; start one with {}, or, if you do \
                 not go on, remove the stored Plan with `/invar:test-done {ticket}`",
                how_to_start(&args.ticket),
                ticket = args.ticket
            );
        }
        earlier_tests(&root, &cwd, &args.ticket);
    }
    Ok(())
}

/// Before a new test plan, the tests that already have a test case id of the ticket: a
/// new `T1` would be taken for theirs (test-plan.md §13.3 step 5). Nothing when there
/// is none.
fn earlier_tests(root: &ProjectRoot, cwd: &Path, ticket: &str) {
    // The Plan is stored; what is wrong with invar.yaml is `validate`'s to refuse.
    let dir = match config::load(root).map(|loaded| loaded.config.tests) {
        Ok(Some(Ok(tests))) => tests.dir,
        _ => {
            eprintln!(
                "warning: the tests that already name {ticket} were not looked for: invar.yaml \
                 has no usable `tests` section"
            );
            return;
        }
    };
    let titles = naming_a_test_case(root.path(), &dir, ticket);
    if titles.is_empty() {
        return;
    }
    println!(
        "earlier tests: {} under {dir}, in files that name {ticket}, already {} a test case id, \
         from an earlier test plan. A new one starts at T1 again, so `invar test-plan results` \
         can take an old test for a new test case, and the e2e-writer can overwrite it:",
        if titles.len() == 1 {
            "1 test title".to_owned()
        } else {
            format!("{} test titles", titles.len())
        },
        if titles.len() == 1 { "has" } else { "have" },
    );
    for title in titles {
        println!(
            "  {}:{}  {}",
            target::shown(&root.path().join(&title.place.path), cwd),
            title.place.line,
            title.text
        );
    }
}
