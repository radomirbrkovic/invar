//! The source files beside a test plan: `source.md` and `source.ref` (§13).

use crate::diagnostics::Diagnostics;
use crate::format::plan::Plan;
use crate::format::test_plan::{Source, parse_ref};
use crate::gate::approval::{self, Prior};

use super::{Paths, Problems, ReadError, read_text};

/// A source pair that holds (§13.1, §13.2).
#[derive(Debug, Clone)]
pub struct Stored {
    pub plan: Plan,
    /// `source.ref`.
    pub source: Source,
}

/// Read and check the source pair of `paths`. Every problem found is in `problems`,
/// under the file it is in; `None` when the pair does not hold.
pub(super) fn load(paths: &Paths, problems: &mut Problems) -> Option<Stored> {
    let plan = load_plan(paths, problems);
    let source = load_ref(paths, problems);
    let (plan, source) = (plan?, source?);
    let recorded = plan.header().approved_checksum.clone().unwrap_or_default();
    if source.checksum != recorded {
        let mut found = Diagnostics::new();
        found.at(
            4,
            format!(
                "`Source-checksum` is `{}`, and source.md's `Approved-checksum` is \
                 `{recorded}`: the two files disagree. Store the Plan again with \
                 `invar test-plan source {}` (test-plan.md §13.2)",
                source.checksum, paths.ticket
            ),
        );
        problems.add(&paths.source_ref, found);
        return None;
    }
    Some(Stored { plan, source })
}

fn missing(paths: &Paths) -> String {
    format!(
        "the source Plan is not stored: run `invar test-plan source {} --plan <PATH> \
         --repository <owner/repo> --pr <N> --commit <SHA>` with the Plan of the pull request \
         (test-plan.md §13)",
        paths.ticket
    )
}

fn load_plan(paths: &Paths, problems: &mut Problems) -> Option<Plan> {
    let mut found = Diagnostics::new();
    let text = match read_text(&paths.source) {
        Ok(text) => text,
        Err(ReadError::Missing { .. }) => {
            found.general(missing(paths));
            problems.add(&paths.source, found);
            return None;
        }
        Err(err) => {
            found.general(err.to_string());
            problems.add(&paths.source, found);
            return None;
        }
    };
    let plan = match Plan::parse(&text) {
        Ok(plan) => plan,
        Err(form) => {
            found.extend(form);
            found.general(format!(
                "source.md is not a valid Plan; store the Plan again with \
                 `invar test-plan source {}` (test-plan.md §13.1)",
                paths.ticket
            ));
            problems.add(&paths.source, found);
            return None;
        }
    };
    if plan.header().ticket != paths.ticket {
        found.general(format!(
            "source.md is the Plan of {}, not of {}: store this ticket's Plan with \
             `invar test-plan source {}` (test-plan.md §13.1)",
            plan.header().ticket,
            paths.ticket,
            paths.ticket
        ));
    }
    match approval::classify(plan.header(), &approval::current_digest(&plan)) {
        Prior::Current { .. } => {}
        Prior::Draft => found.general(
            "source.md is a draft Plan: a test plan is written from an approved Plan \
             (test-plan.md §13.1)",
        ),
        Prior::Unrecorded { missing } => found.general(format!(
            "source.md says `Status: approved` without {}: no approval was recorded \
             (test-plan.md §13.1)",
            missing
                .iter()
                .map(|key| format!("`{key}`"))
                .collect::<Vec<_>>()
                .join(" and ")
        )),
        Prior::Changed { recorded, .. } => found.general(format!(
            "source.md changed after it was stored: its `Approved-checksum` is `{recorded}`, \
             and the Plan no longer matches it. Store the Plan of the pull request again \
             with `invar test-plan source {}` (test-plan.md §13.1)",
            paths.ticket
        )),
    }
    if !found.is_empty() {
        problems.add(&paths.source, found);
        return None;
    }
    Some(plan)
}

fn load_ref(paths: &Paths, problems: &mut Problems) -> Option<Source> {
    let mut found = Diagnostics::new();
    let text = match read_text(&paths.source_ref) {
        Ok(text) => text,
        Err(ReadError::Missing { .. }) => {
            found.general(missing(paths));
            problems.add(&paths.source_ref, found);
            return None;
        }
        Err(err) => {
            found.general(err.to_string());
            problems.add(&paths.source_ref, found);
            return None;
        }
    };
    match parse_ref(&text) {
        Ok(source) => Some(source),
        Err(form) => {
            problems.add(&paths.source_ref, form);
            None
        }
    }
}
