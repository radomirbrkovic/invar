//! `invar test-plan validate`: a test plan, its source pair and the `tests` lists,
//! every rule of §4 to §8 and §13 at once.

use crate::diagnostics::Diagnostics;
use crate::format::config::{Config, TESTS_SECTION_EXAMPLE};
use crate::format::plan::{Acceptance, Plan, says_something};
use crate::format::test_plan::exclusion::{KINDS, KindProblem, LOCKED_ACCEPTANCE, kind_of};
use crate::format::test_plan::{RowId, SOURCE_CHECKSUM, SOURCE_KEYS as KEYS, Status, TestPlan};
use crate::fs::ProjectRoot;

use super::{Paths, Problems, ReadError, Stored, coverage, read_text, stored};

/// What validating one ticket's test plan found.
#[derive(Debug)]
pub struct Report {
    pub problems: Problems,
    /// Warnings, which refuse nothing: a `test` path that names no file (§6.4), and an
    /// open question with no answer (§6.7).
    pub warnings: Problems,
    /// The test plan, when it could be read in full (§4 to §7).
    pub plan: Option<TestPlan>,
    /// The source pair, when it holds (§13).
    pub stored: Option<Stored>,
    /// The test plan's text as read.
    pub text: Option<String>,
}

impl Report {
    pub fn is_valid(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Validate the test plan of `paths` against its source pair and `config`'s `tests`
/// section.
pub fn validate(root: &ProjectRoot, config: &Config, paths: &Paths) -> Report {
    let mut problems = Problems::default();
    let mut warnings = Problems::default();

    let (plan, text) = read_plan(paths, &mut problems);
    let stored = stored::load(paths, &mut problems);

    let tests = match &config.tests {
        Some(Ok(tests)) => Some(tests),
        Some(Err(found)) => {
            let mut listed = Diagnostics::new();
            listed.general(section_needed("the `tests` section cannot be used"));
            for problem in found {
                listed.general(problem.clone());
            }
            problems.add(&root.config_file(), listed);
            None
        }
        None => {
            let mut listed = Diagnostics::new();
            listed.general(section_needed("there is no `tests` section"));
            problems.add(&root.config_file(), listed);
            None
        }
    };

    if let Some(plan) = &plan {
        let mut found = Diagnostics::new();
        if let Some(stored) = &stored {
            against_source(plan, stored, &mut found);
            coverage::against_plan(plan, &stored.plan.criteria(), &mut found);
        }
        // The kinds of the `-` rows (§6.5, *from 1.6.0*): refused in a draft; on a test plan
        // approved before 1.6.0, a warning, until it is approved again (D-31).
        let mut kinds = Diagnostics::new();
        exclusions(plan, stored.as_ref().map(|s| &s.plan), &mut kinds);
        let approved = plan.header().status == Status::Approved;
        if let Some(tests) = tests {
            coverage::against_lists(plan, tests, &mut found);
        }
        if !approved {
            found.extend(std::mem::take(&mut kinds));
        }
        problems.add(&paths.test_plan, found);

        let mut warned = Diagnostics::new();
        if approved {
            for problem in kinds.iter() {
                let message = format!(
                    "warning: {}. The test plan was approved before reasons had kinds \
                     (test-plan.md 1.6.0, D-31), so this refuses nothing now; approving it \
                     again will refuse it",
                    problem.message
                );
                match problem.line {
                    Some(line) => warned.at(line, message),
                    None => warned.general(message),
                }
            }
        }
        coverage::missing_tests(plan, root, &mut warned);
        unanswered(plan, &paths.ticket, &mut warned);
        warnings.add(&paths.test_plan, warned);
    }

    Report {
        problems,
        warnings,
        plan,
        stored,
        text,
    }
}

/// `what`, why the test-plan commands refuse, and the minimal section to copy
/// (invar-yaml.md §3.11).
fn section_needed(what: &str) -> String {
    format!(
        "{what}, and the test-plan commands need one: its directory and the closed lists a \
         test plan's values come from (invar-yaml.md §3.11). The minimal section, to adapt \
         to this repository:\n\n{TESTS_SECTION_EXAMPLE}\n"
    )
}

/// The test plan's `Source-` values against `source.ref`'s (§8, §5.4).
pub(super) fn against_source(plan: &TestPlan, stored: &Stored, found: &mut Diagnostics) {
    let header = &plan.header().source;
    for ((key, written), recorded) in KEYS.iter().zip(header.values()).zip(stored.source.values()) {
        if written != recorded {
            let changed = if *key == SOURCE_CHECKSUM {
                format!(
                    ". The stored Plan is another one: `invar test-plan diff {}` says what \
                     changed in it (test-plan.md §16)",
                    plan.header().ticket
                )
            } else {
                String::new()
            };
            found.at(
                plan.source_line(key),
                format!(
                    "`{key}` is `{written}`, and source.ref says `{recorded}`: the test plan \
                     names the Plan it was written from, so copy the value from source.ref \
                     (test-plan.md §8){changed}"
                ),
            );
        }
    }
}

/// The reason of each row with id `-` against §6.5's kinds, and `locked-acceptance` against
/// the stored Plan's `Acceptance`, when it is stored (*from 1.6.0*, D-30, D-32).
pub(super) fn exclusions(plan: &TestPlan, source: Option<&Plan>, found: &mut Diagnostics) {
    let listed = KINDS
        .iter()
        .map(|kind| format!("`{kind}`"))
        .collect::<Vec<_>>()
        .join(", ");
    for row in plan.rows().iter().filter(|row| row.id == RowId::Excluded) {
        // A reason that says nothing is §6.5's content rule, already reported.
        if !says_something(&row.test) {
            continue;
        }
        let problem = match kind_of(&row.test) {
            Ok(kind) if kind == LOCKED_ACCEPTANCE => source.and_then(locked_without_tests),
            Ok(_) => None,
            Err(KindProblem::NoKind) => Some(format!(
                "the reason of a row with id `-` starts with its kind, one of {listed}, then \
                 `: ` and why in words, such as `lower-level: the application's request tests \
                 cover it`; found `{}` (test-plan.md §6.5)",
                row.test
            )),
            Err(KindProblem::Unknown(word)) => Some(format!(
                "`{word}` is not a kind of exclusion: the reason starts with one of {listed}, \
                 written exactly, then `: ` and why in words (test-plan.md §6.5)"
            )),
            Err(KindProblem::NoText(kind)) => Some(format!(
                "`{kind}:` gives no reason after its kind: write why in words after `{kind}: `; \
                 a placeholder (`TBD`, `n/a`, `_none_`) is not a reason (test-plan.md §6.5)"
            )),
        };
        if let Some(problem) = problem {
            found.at(row.line, problem);
        }
    }
}

/// Why `locked-acceptance` is false against `source`: no locked acceptance tests were
/// written for a Plan approved without `Acceptance: required` (§6.5, D-32).
fn locked_without_tests(source: &Plan) -> Option<String> {
    let found = match source.header().acceptance {
        Some(Acceptance::Required) => return None,
        Some(Acceptance::Skipped) => "the stored Plan says `Acceptance: skipped`".to_owned(),
        None => "the stored Plan has no recorded acceptance decision (`Acceptance` is empty: \
                 approved before plan-header.md 1.7.0, read as `skipped`)"
            .to_owned(),
    };
    Some(format!(
        "`{LOCKED_ACCEPTANCE}` says the application's locked acceptance tests cover these ids, \
         and {found}: none were written. Choose the kind that is true, such as `lower-level` \
         when the application's own tests cover them (test-plan.md §6.5, D-32)"
    ))
}

/// Read the test plan of `paths`, checking §4 to §7 and its ticket against its directory.
pub(super) fn read_plan(
    paths: &Paths,
    problems: &mut Problems,
) -> (Option<TestPlan>, Option<String>) {
    let mut found = Diagnostics::new();
    let text = match read_text(&paths.test_plan) {
        Ok(text) => text,
        Err(ReadError::Missing { .. }) => {
            found.general(format!(
                "there is no test plan for {}: it is written at {}/{} (test-plan.md §2)",
                paths.ticket,
                crate::format::test_plan::TESTS_DIR,
                format_args!("{}/{}", paths.ticket, crate::format::test_plan::FILE),
            ));
            problems.add(&paths.test_plan, found);
            return (None, None);
        }
        Err(err) => {
            found.general(err.to_string());
            problems.add(&paths.test_plan, found);
            return (None, None);
        }
    };
    let checked = TestPlan::check(&text);
    found.extend(checked.problems);
    if let Some((ticket, line)) = &checked.ticket
        && *ticket != paths.ticket
    {
        found.at(
            *line,
            format!(
                "`Ticket` is `{ticket}`, and the test plan is in the directory of {}: they \
                 must agree (test-plan.md §4.2)",
                paths.ticket
            ),
        );
    }
    let plan = if found.is_empty() { checked.plan } else { None };
    problems.add(&paths.test_plan, found);
    (plan, Some(text))
}

/// A warning for each open question with no answer (§6.7, *from 1.5.0*): `approve` refuses
/// the test plan until each is answered or accepted, and the test-designer can still
/// finish its draft.
fn unanswered(plan: &TestPlan, ticket: &str, warnings: &mut Diagnostics) {
    let next = format!(
        "the tester answers it after `A:` before approving, or accepts it with `invar \
         test-plan approve {ticket} --accept-open-questions` (test-plan.md §6.7)"
    );
    for question in plan.questions().iter().filter(|q| !q.answered()) {
        let message = if question.prose {
            format!(
                "warning: this is not a list item, so it is read as an open question with no \
                 answer: {}; write each question as `- Q: … Assumed: …`, and {next}",
                question.text
            )
        } else {
            format!(
                "warning: open question with no answer: {}; {next}",
                question.text
            )
        };
        warnings.at(question.line, message);
    }
}
