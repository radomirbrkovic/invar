//! What a review changed in a Plan, shown at the gate (plan-header.md §5.3 step 4,
//! D-33; #186).
//!
//! A `revised` decision entry returns an approved Plan to draft after a PR review
//! (decision-entry.md §7). When the developer approves it again, they have read it
//! once already, and what they need first is what is different. The approved text
//! is gone from the work tree, but not from git: the entry names the
//! `approved-checksum` it cancelled (decision-entry.md D-18), and the newest commit
//! reachable from `HEAD` whose `spec.md` holds that checksum, and matches it, is the
//! approved Plan. Found by the same search every time, compared by id and heading.
//!
//! It refuses nothing: when the text cannot be found, the gate says so in one line
//! and goes on.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::digest;
use crate::format::decision::Type;
use crate::format::plan::{Criterion, Mode, Plan, Status};
use crate::fs::ProjectRoot;
use crate::git;

use super::approval::current_digest;
use super::approve::{case_text, transition_text};

#[cfg(test)]
mod tests;

/// What the gate shows about a revised Plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Revision {
    /// The approved Plan was found at `commit`, and differs from the Plan now by
    /// `changes`, which may be none.
    Found {
        entry: PathBuf,
        commit: String,
        changes: Vec<Change>,
    },
    /// It could not be found, and `why`.
    Unavailable { entry: PathBuf, why: String },
}

/// One difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    /// `AC2`, `AC2.R3`, `AC3.T1`, `RC1` or `## Scope`.
    pub what: String,
    /// The earlier text of a changed or removed criterion, case, transition or
    /// item; `None` for a section, and for what was added.
    pub was: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Changed,
    Removed,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Changed => "changed",
            Self::Removed => "removed",
        }
    }
}

/// What changed in `plan`, the Plan at `spec`, since the approval its ticket's
/// newest `revised` entry cancelled. `None` unless the Plan is a draft and that
/// entry is newer than any `failed` one for the ticket.
pub fn since_revised(root: &ProjectRoot, plan: &Plan, spec: &Path, mode: Mode) -> Option<Revision> {
    if plan.header().status != Status::Draft {
        return None;
    }
    let ticket = &plan.header().ticket;
    // Newest first (decision-entry.md §9); an entry that cannot be parsed is passed
    // over, as every reader of the log does.
    let listed = crate::decision::log(root).ok().flatten()?;
    let (path, entry) = listed.into_iter().find_map(|listed| {
        let entry = listed.entry.ok()?;
        (entry.ticket == *ticket && entry.kind.resets()).then_some((listed.path, entry))
    })?;
    if entry.kind != Type::Revised {
        return None;
    }
    let shown = root
        .relative_path(&path)
        .ok()
        .flatten()
        .unwrap_or_else(|| path.clone());
    let unavailable = |why: String| Revision::Unavailable {
        entry: shown.clone(),
        why,
    };

    let Some(checksum) = entry.approved_checksum else {
        return Some(unavailable(
            "the entry records no `approved-checksum`".to_owned(),
        ));
    };
    let Some(relative) = root.relative_path(spec).ok().flatten() else {
        return Some(unavailable(format!(
            "{} is not inside the project",
            spec.display()
        )));
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    let commits = match git::history_of(root.path(), &relative) {
        Ok(commits) => commits,
        Err(err) => return Some(unavailable(format!("git cannot list its history: {err}"))),
    };
    for commit in commits {
        let bytes = match git::file_at(root.path(), &commit, &relative) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue,
            Err(err) => return Some(unavailable(format!("git cannot read it: {err}"))),
        };
        let Some(approved) = Plan::read_anyway(&String::from_utf8_lossy(&bytes), mode) else {
            continue;
        };
        if approved.header().approved_checksum.as_deref() == Some(checksum.as_str())
            && current_digest(&approved) == checksum
        {
            return Some(Revision::Found {
                entry: shown,
                commit,
                changes: compare(&approved, plan),
            });
        }
    }
    Some(unavailable(format!(
        "no commit reachable from HEAD has {relative} approved with {checksum}"
    )))
}

/// The differences between the approved Plan and the Plan now, in the order of
/// plan-header.md §5.3 step 4: each criterion followed by its cases and transitions,
/// then the items of `## Changes from review`, then the other sections in the order
/// of the Plan now, and the removed ones after them.
pub fn compare(before: &Plan, after: &Plan) -> Vec<Change> {
    let mut changes = Vec::new();

    let (old, new) = (before.criteria(), after.criteria());
    for number in union(
        numbers(&old, |c| &c.id, "AC"),
        numbers(&new, |c| &c.id, "AC"),
    ) {
        let id = format!("AC{number}");
        let find = |criteria: &[Criterion]| criteria.iter().find(|c| c.id == id).cloned();
        let (was, now) = (find(&old), find(&new));
        diff(
            &mut changes,
            &id,
            was.as_ref().map(criterion_text),
            now.as_ref().map(criterion_text),
        );

        let cases = |c: &Option<Criterion>| -> Vec<(String, String)> {
            c.iter()
                .flat_map(|c| {
                    c.cases
                        .iter()
                        .map(|case| (case.id.clone(), case_text(case)))
                })
                .collect()
        };
        diff_all(&mut changes, &id, "R", &cases(&was), &cases(&now));
        let transitions = |c: &Option<Criterion>| -> Vec<(String, String)> {
            c.iter()
                .flat_map(|c| {
                    c.transitions
                        .iter()
                        .map(|t| (t.id.clone(), transition_text(t)))
                })
                .collect()
        };
        diff_all(
            &mut changes,
            &id,
            "T",
            &transitions(&was),
            &transitions(&now),
        );
    }

    let items = |plan: &Plan| -> Vec<(String, String)> {
        plan.review_changes()
            .into_iter()
            .map(|item| (item.id, format!("({}): {}", item.link, item.text)))
            .collect()
    };
    diff_all(&mut changes, "", "RC", &items(before), &items(after));

    let skipped = |heading: &str| {
        heading == "Acceptance criteria" || heading == crate::format::plan::CHANGES_FROM_REVIEW
    };
    let canonical = |text: &str| digest::canonicalize(text.trim());
    let old_sections = before.section_texts();
    let new_sections = after.section_texts();
    let text_of = |sections: &[(&str, &str)], heading: &str| {
        sections
            .iter()
            .find(|(h, _)| *h == heading)
            .map(|(_, text)| canonical(text))
    };
    let mut seen: Vec<&str> = Vec::new();
    for (heading, text) in &new_sections {
        if skipped(heading) || seen.contains(heading) {
            continue;
        }
        seen.push(heading);
        let what = format!("## {heading}");
        match text_of(&old_sections, heading) {
            None => changes.push(Change {
                kind: Kind::Added,
                what,
                was: None,
            }),
            Some(old) if old != canonical(text) => changes.push(Change {
                kind: Kind::Changed,
                what,
                was: None,
            }),
            Some(_) => {}
        }
    }
    for (heading, _) in &old_sections {
        if skipped(heading) || seen.contains(heading) {
            continue;
        }
        seen.push(heading);
        changes.push(Change {
            kind: Kind::Removed,
            what: format!("## {heading}"),
            was: None,
        });
    }
    changes
}

/// A criterion as compared: its citation, if any, then its text as one line.
fn criterion_text(criterion: &Criterion) -> String {
    if criterion.invariants.is_empty() {
        return criterion.text.clone();
    }
    let cited: Vec<String> = criterion
        .invariants
        .iter()
        .map(|n| format!("INV-{n}"))
        .collect();
    format!("({}) {}", cited.join(", "), criterion.text)
}

/// The numbers of ids written `<letter><n>`, in order of appearance.
fn numbers<T>(items: &[T], id: impl Fn(&T) -> &String, letter: &str) -> Vec<u64> {
    items
        .iter()
        .filter_map(|item| id(item).strip_prefix(letter)?.parse().ok())
        .collect()
}

/// Every number in either list, ascending, once.
fn union(mut a: Vec<u64>, b: Vec<u64>) -> Vec<u64> {
    a.extend(b);
    a.sort_unstable();
    a.dedup();
    a
}

/// One id in both versions.
fn diff(changes: &mut Vec<Change>, what: &str, was: Option<String>, now: Option<String>) {
    let kind = match (&was, &now) {
        (None, Some(_)) => Kind::Added,
        (Some(_), None) => Kind::Removed,
        (Some(was), Some(now)) if was != now => Kind::Changed,
        _ => return,
    };
    changes.push(Change {
        kind,
        what: what.to_owned(),
        was: if kind == Kind::Added { None } else { was },
    });
}

/// Every id `<letter><n>` in either list, by number, named `<scope>.<id>`, or
/// `<id>` with no scope. A repeated id, which `plan validate` refuses, is compared by
/// its first occurrence.
fn diff_all(
    changes: &mut Vec<Change>,
    scope: &str,
    letter: &str,
    was: &[(String, String)],
    now: &[(String, String)],
) {
    let numbers_of = |list: &[(String, String)]| numbers(list, |(id, _)| id, letter);
    for number in union(numbers_of(was), numbers_of(now)) {
        let id = format!("{letter}{number}");
        let find = |list: &[(String, String)]| {
            list.iter()
                .find(|(other, _)| *other == id)
                .map(|(_, text)| text.clone())
        };
        let what = if scope.is_empty() {
            id.clone()
        } else {
            format!("{scope}.{id}")
        };
        diff(changes, &what, find(was), find(now));
    }
}

/// The gate's lines (plan-header.md §5.3 step 4), ending in a blank line.
pub fn gate_text(revision: &Revision) -> String {
    let mut out = String::new();
    match revision {
        Revision::Unavailable { entry, why } => {
            let _ = writeln!(
                out,
                "What changed since the approval that {} cancelled cannot be shown: {why}",
                entry.display()
            );
        }
        Revision::Found {
            entry,
            commit,
            changes,
        } => {
            let short = commit.get(..12).unwrap_or(commit);
            let head = format!(
                "Changed since the approval that {} cancelled ({short})",
                entry.display()
            );
            if changes.is_empty() {
                // An empty revision is easy to approve by mistake, as when the gate runs
                // before the planner did: the line says what it means.
                let _ = writeln!(
                    out,
                    "{head}: nothing — this is the Plan the entry cancelled; the review's \
                     comments are not in it"
                );
            } else {
                let _ = writeln!(out, "{head}:");
                for change in changes {
                    let _ = writeln!(out, "  {:<7}  {}", change.kind.as_str(), change.what);
                    if let Some(was) = &change.was {
                        let _ = writeln!(out, "    was: {was}");
                    }
                }
            }
        }
    }
    out.push('\n');
    out
}
