//! `invar test-plan validate`: a test plan, its source pair and the `tests` lists,
//! every rule of §4 to §8 and §13 at once.

use crate::diagnostics::Diagnostics;
use crate::format::config::Config;
use crate::format::test_plan::{SOURCE_KEYS as KEYS, TestPlan};
use crate::fs::ProjectRoot;

use super::{Paths, Problems, ReadError, Stored, coverage, read_text, stored};

/// What validating one ticket's test plan found.
#[derive(Debug)]
pub struct Report {
    pub problems: Problems,
    /// Warnings, which refuse nothing: a `test` path that names no file (§6.4).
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
            for problem in found {
                listed.general(format!(
                    "{problem}; the test-plan commands need a usable `tests` section \
                     (invar-yaml.md §3.11)"
                ));
            }
            problems.add(&root.config_file(), listed);
            None
        }
        None => {
            let mut listed = Diagnostics::new();
            listed.general(
                "there is no `tests` section: a test repository's invar.yaml lists its \
                 `dir`, `types`, `areas`, `levels` and `run` (invar-yaml.md §3.11)",
            );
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
        if let Some(tests) = tests {
            coverage::against_lists(plan, tests, &mut found);
        }
        problems.add(&paths.test_plan, found);

        let mut warned = Diagnostics::new();
        coverage::missing_tests(plan, root, &mut warned);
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

/// The test plan's `Source-` values against `source.ref`'s (§8, §5.4).
pub(super) fn against_source(plan: &TestPlan, stored: &Stored, found: &mut Diagnostics) {
    let header = &plan.header().source;
    for ((key, written), recorded) in KEYS.iter().zip(header.values()).zip(stored.source.values()) {
        if written != recorded {
            found.at(
                plan.source_line(key),
                format!(
                    "`{key}` is `{written}`, and source.ref says `{recorded}`: the test plan \
                     names the Plan it was written from, so copy the value from source.ref \
                     (test-plan.md §8)"
                ),
            );
        }
    }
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
