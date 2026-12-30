//! `invar.yaml` — the project config (§6).
//!
//! Implements `contracts/formats/invar-yaml.md` v2.15.0. The contract is the
//! authority; section numbers below (`§3.4`, `D-2`) point into it.
//!
//! The core reads `review.offer`, `review.test_paths`, `git.base_branch`,
//! `context.binding_limit`, `done.commit`, `done.commit_message`, `done.test_plan_commit_message`, `done.pr_body`, the `approval`
//! section, the `acceptance` section, `cycle.required_paths` and the `tests` section. Everything else in a config
//! is either a key of a later milestone or a retired one, ignored silently (contract §5),
//! or an unknown key, which produces a [`Warning`] and never a failure (§6) — a
//! config written by a newer `invar` must not break an older one.
//!
//! The file is read, never written back, which is why a YAML library is
//! acceptable here and not for the Plan header (D-1).

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::{self, IgnoredAny};

use crate::format::glob;
use crate::fs::ProjectRoot;

#[cfg(test)]
mod tests;
mod tests_section;
mod weaken;

pub use tests_section::TestsSection;
pub use weaken::{Weakening, weakenings};

use tests_section::Loose;

/// The config file's name. Its directory is the project root, which
/// [`crate::fs`] finds and builds every path from (M1-4).
pub const FILE_NAME: &str = "invar.yaml";

/// Default for `context.binding_limit` (§3.4).
pub const DEFAULT_BINDING_LIMIT: usize = 9_000;

/// Upper bound for `context.binding_limit`: Claude Code's hook output cap
/// (§3.4, D-5).
pub const MAX_BINDING_LIMIT: usize = 10_000;

/// Default for `done.commit_message` (§3.5). `{ticket}` is replaced by the
/// Plan's ticket id.
pub const DEFAULT_DONE_COMMIT_MESSAGE: &str = "Remove plan {ticket}";

/// Default for `done.test_plan_commit_message` (§3.5).
pub const DEFAULT_TEST_PLAN_COMMIT_MESSAGE: &str = "Remove test plan {ticket}";

/// Default for `approval.commit_message` (§3.7).
pub const DEFAULT_APPROVAL_COMMIT_MESSAGE: &str = "Approve plan {ticket}";

/// The placeholder `done.commit_message`, `done.test_plan_commit_message` and
/// `approval.commit_message` may contain (§3.5, §3.7).
pub const TICKET_PLACEHOLDER: &str = "{ticket}";

/// The placeholder in `acceptance.run` for the report's path (§3.6).
pub const REPORT_PLACEHOLDER: &str = "{report}";

/// The placeholder in `acceptance.run` for the test files (§3.6).
pub const FILES_PLACEHOLDER: &str = "{files}";

/// The smallest `acceptance` section, for a message that says what to add (§3.6).
pub const ACCEPTANCE_SECTION_EXAMPLE: &str = "acceptance:\n  \
     dir: tests/Acceptance\n  \
     run: [\"vendor/bin/pest\", \"--colors=never\", \"--log-junit\", \"{report}\", \"{files}\"]";

/// The minimal `tests` section, for a message that asks for one (§3.11): every key is
/// required, so this is also the smallest section a test repository can use.
pub const TESTS_SECTION_EXAMPLE: &str = "tests:\n  \
     dir: tests\n  \
     types: [ui, api]\n  \
     areas: [orders, checkout, account]\n  \
     levels: [smoke, regression]\n  \
     run: [ci, nightly]";

/// Top-level keys ignored silently, together with everything under them (§5):
/// those of later milestones, and `scenarios`, retired in 2.11.0, which every
/// config `invar init` wrote before then holds as `scenarios: false` (§5.1).
const IGNORED_TOP_LEVEL: &[&str] = &[
    "scenarios",
    "language",
    "framework",
    "infrastructure",
    "pipeline",
    "lint",
    "exclude",
];

/// Keys under `context` that belong to later milestones (§5).
const IGNORED_IN_CONTEXT: &[&str] = &["sync_on_plan", "business_context_ref"];

// --- the config -------------------------------------------------------------

/// The config as M1 reads it, with every default applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub review: Review,
    pub git: Git,
    pub context: Context,
    pub done: Done,
    /// The `acceptance` section (§3.6). `None`: absent, so no acceptance tests.
    pub acceptance: Option<AcceptanceConfig>,
    pub approval: Approval,
    pub cycle: Cycle,
    /// The `tests` section (§3.11). `None`: absent. `Some(Err(problems))`: present and
    /// unusable; every other command loads the config and warns (D-30), and the test-plan
    /// commands refuse with these problems. Either way they refuse.
    pub tests: TestsSection,
}

/// The `tests` section of a test repository (§3.11): where new tests go, and the
/// closed lists a test plan's values come from (`test-plan.md` §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestsConfig {
    /// `tests.dir`, relative to the project root. Whether it exists is not checked.
    pub dir: String,
    /// `tests.types`: non-empty, no value twice.
    pub types: Vec<String>,
    /// `tests.areas`.
    pub areas: Vec<String>,
    /// `tests.levels`.
    pub levels: Vec<String>,
    /// `tests.run`: where a test runs.
    pub run: Vec<String>,
}

/// The `cycle` section (§3.8): which changes must go through a cycle, for `invar cycle
/// check`. Absent, or an empty list, and nothing is required (D-14).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cycle {
    /// `cycle.required_paths`, as written, each a valid glob (`format::glob`).
    pub required_paths: Vec<String>,
}

/// The `review` section (§3.2, §3.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// `review.offer` — whether the protocol skill offers `/invar:review`.
    /// `true` unless the project says otherwise, since 2.0.0 (D-8).
    pub offer: bool,
    /// `review.test_paths`, as written, each a valid glob (`format::glob`): which changed
    /// files `review-input` shows as tests. Empty: none, since there is no default (§3.10).
    pub test_paths: Vec<String>,
}

impl Default for Review {
    fn default() -> Self {
        Self {
            offer: true,
            test_paths: Vec::new(),
        }
    }
}

/// The `git` section (§3.3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Git {
    /// `git.base_branch`. `None` means detect it: `origin/HEAD`, else `main`.
    pub base_branch: Option<String>,
}

/// The `context` section (§3.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// `context.binding_limit` — a character count, 1 to 10,000.
    pub binding_limit: usize,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            binding_limit: DEFAULT_BINDING_LIMIT,
        }
    }
}

/// The `done` section (§3.5): what `invar done` does with the deletion when
/// the command line does not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// `done.commit` — commit the deletion, alone, as `-c` would; `None` when the
    /// file does not say. An absent key is not `false`: `/invar:done` then commits,
    /// and `invar done` in a terminal or CI only stages (§3.5, D-34).
    pub commit: Option<bool>,
    /// `done.commit_message` — the message of that commit, with `{ticket}`
    /// replaced by the Plan's ticket id. One non-empty line.
    pub commit_message: String,
    /// `done.test_plan_commit_message` — the message of the commit `invar test-plan
    /// done` makes, by the same rules.
    pub test_plan_commit_message: String,
    /// `done.pr_body` — what `invar pr-body --as-configured` does (§3.12).
    pub pr_body: PrBody,
}

/// `done.pr_body` (§3.12): what the protocol skill does with the PR description before
/// `invar done`, through `invar pr-body --as-configured`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrBody {
    /// Write `.invar/out/<TICKET>-pr.md`: the behavior before the key existed.
    #[default]
    File,
    /// Print the description, and write nothing.
    Print,
    /// Render nothing, and say so.
    Off,
}

impl PrBody {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Print => "print",
            Self::Off => "off",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "file" => Some(Self::File),
            "print" => Some(Self::Print),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

impl Done {
    /// The commit message for the Plan of `ticket`.
    pub fn message_for(&self, ticket: &str) -> String {
        self.commit_message.replace(TICKET_PLACEHOLDER, ticket)
    }

    /// The commit message for the test plan of `ticket`.
    pub fn test_plan_message_for(&self, ticket: &str) -> String {
        self.test_plan_commit_message
            .replace(TICKET_PLACEHOLDER, ticket)
    }
}

impl Default for Done {
    fn default() -> Self {
        Self {
            commit: None,
            commit_message: DEFAULT_DONE_COMMIT_MESSAGE.to_owned(),
            test_plan_commit_message: DEFAULT_TEST_PLAN_COMMIT_MESSAGE.to_owned(),
            pr_body: PrBody::File,
        }
    }
}

/// The `approval` section (§3.7): what `plan approve` does besides writing the
/// header. Absent, it does nothing more (D-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    /// `approval.signed` — sign every approval (`approval-signature.md` §5).
    pub signed: bool,
    /// `approval.commit` — commit the approval, alone, as `--commit` would.
    pub commit: bool,
    /// `approval.commit_message` — the message of that commit, with `{ticket}`
    /// replaced by the Plan's ticket id. One non-empty line.
    pub commit_message: String,
}

impl Approval {
    /// The commit message for the Plan of `ticket`.
    pub fn message_for(&self, ticket: &str) -> String {
        self.commit_message.replace(TICKET_PLACEHOLDER, ticket)
    }
}

impl Default for Approval {
    fn default() -> Self {
        Self {
            signed: false,
            commit: false,
            commit_message: DEFAULT_APPROVAL_COMMIT_MESSAGE.to_owned(),
        }
    }
}

/// The `acceptance` section (§3.6): how this project runs its acceptance tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptanceConfig {
    /// `acceptance.required` — the default for `plan approve`. `true` unless the
    /// project says otherwise (D-10).
    pub required: bool,
    pub style: AcceptanceStyle,
    /// `acceptance.dir` — relative to the project root. Whether it exists is not
    /// checked here.
    pub dir: String,
    /// `acceptance.run` — element 0 is the program, the rest its arguments, with
    /// no shell (D-11). Holds each placeholder exactly once.
    pub run: Vec<String>,
    /// `acceptance.fakes_allowed` — not interpreted by the core.
    pub fakes_allowed: Vec<String>,
}

/// `acceptance.style` (§3.6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AcceptanceStyle {
    #[default]
    Integration,
}

impl AcceptanceStyle {
    /// As it is written in `invar.yaml`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Integration => "integration",
        }
    }
}

impl Default for Config {
    /// What an empty `invar.yaml` means (§2, example 10.2).
    fn default() -> Self {
        Self {
            review: Review::default(),
            git: Git::default(),
            context: Context::default(),
            done: Done::default(),
            acceptance: None,
            approval: Approval::default(),
            cycle: Cycle::default(),
            tests: None,
        }
    }
}

/// A config that was read successfully, with what the caller should show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The file it came from, for messages.
    pub path: PathBuf,
    pub config: Config,
    /// Unknown keys (§6). Callers print them to stderr as
    /// `warning: <path>: <warning>` and carry on.
    pub warnings: Vec<Warning>,
}

/// What a config that loads still has wrong: an unknown key, neither read by M1 nor a §6
/// key of a later milestone (§6); or a problem that makes the `tests` section unusable
/// (§3.11, D-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The full dotted path: `review.ofer`, `git.base_brnach`; `tests` for a problem of
    /// that section; `done.pr_body` for a value it does not know (§3.12, D-33).
    pub key: String,
    /// `None`: the key is unknown. `Some`: what is wrong with the section `key` names.
    pub problem: Option<String>,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(problem) = &self.problem
            && self.key != "tests"
        {
            return write!(f, "`{}` {problem}", self.key);
        }
        if let Some(problem) = &self.problem {
            return write!(
                f,
                "the `{}` section cannot be used: {problem}; the test-plan commands refuse \
                 until it is fixed (invar-yaml.md §3.11)",
                self.key
            );
        }
        write!(
            f,
            "unknown key `{}` is ignored — check it for a typo; a key added by \
             a newer version of invar is also reported this way",
            self.key
        )
    }
}

// --- errors -----------------------------------------------------------------

/// Why the config could not be used. Each failure of contract §7 is its own
/// variant, so a caller can tell them apart.
#[derive(Debug)]
pub enum ConfigError {
    /// No `invar.yaml` where one was expected.
    Missing { path: PathBuf },
    /// The file exists but cannot be read.
    Unreadable { path: PathBuf, source: io::Error },
    /// The file was read and is not a valid config.
    Invalid { path: PathBuf, reason: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { path } => write!(
                f,
                "{} does not exist; run `invar init` in the project root to create it",
                path.display()
            ),
            Self::Unreadable { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            Self::Invalid { path, reason } => write!(f, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { source, .. } => Some(source),
            _ => None,
        }
    }
}

// --- reading ----------------------------------------------------------------

/// Read `invar.yaml` from the project root.
///
/// The root was found *because* the file is there, so `Missing` means it was
/// removed in between — rare, but reported as what it is.
pub fn load(root: &ProjectRoot) -> Result<Loaded, ConfigError> {
    let path = root.config_file();
    let bytes = std::fs::read(&path).map_err(|source| match source.kind() {
        io::ErrorKind::NotFound => ConfigError::Missing { path: path.clone() },
        _ => ConfigError::Unreadable {
            path: path.clone(),
            source,
        },
    })?;
    parse_bytes(&bytes, &path)
}

/// Parse the bytes of a config file. `path` is used for messages only.
pub fn parse_bytes(bytes: &[u8], path: &Path) -> Result<Loaded, ConfigError> {
    let text = std::str::from_utf8(bytes).map_err(|err| ConfigError::Invalid {
        path: path.to_owned(),
        reason: format!(
            "not valid UTF-8 (first invalid byte at offset {})",
            err.valid_up_to()
        ),
    })?;
    parse(text, path)
}

/// Parse the text of a config file. `path` is used for messages only.
pub fn parse(text: &str, path: &Path) -> Result<Loaded, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        path: path.to_owned(),
        reason,
    };

    // The parser handles a leading BOM itself; stripping it here anyway keeps
    // §2 true no matter which parser sits underneath.
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);

    let options = serde_saphyr::options! {
        // `no`, `off`, `y`, `1` are errors, never booleans (§4, D-6).
        strict_booleans: true,
        // A plain value that YAML resolves to a number, bool or null is not a
        // string, whatever the target type (§4, D-7).
        no_schema: true,
        // The location goes into our own message; the multi-line source
        // excerpt would not survive the CLI's one-line error output.
        with_snippet: false,
    };

    // `None`: an empty document, or one holding only comments (§2).
    let raw: Option<RawConfig> = serde_saphyr::from_str_with_options(text, options)
        .map_err(|err| invalid(yaml_message(&err)))?;
    let raw = raw.unwrap_or_default();

    let mut warnings = Vec::new();
    let mut problems = Vec::new();

    unknown_keys(&raw.other, "", IGNORED_TOP_LEVEL, &mut warnings);

    let review = raw.review.unwrap_or_default();
    unknown_keys(&review.other, "review.", &[], &mut warnings);

    let git = raw.git.unwrap_or_default();
    unknown_keys(&git.other, "git.", &[], &mut warnings);
    if let Some(branch) = &git.base_branch
        && (branch.is_empty() || branch.chars().any(char::is_whitespace))
    {
        problems.push(format!(
            "`git.base_branch` must be a branch name without whitespace, found {branch:?}; \
             remove the key to detect the base branch automatically"
        ));
    }

    let context = raw.context.unwrap_or_default();
    unknown_keys(
        &context.other,
        "context.",
        IGNORED_IN_CONTEXT,
        &mut warnings,
    );
    let binding_limit = match context.binding_limit {
        None => DEFAULT_BINDING_LIMIT,
        Some(limit) => match usize::try_from(limit) {
            Ok(limit @ 1..=MAX_BINDING_LIMIT) => limit,
            _ => {
                problems.push(format!(
                    "`context.binding_limit` must be between 1 and {MAX_BINDING_LIMIT}, \
                     found {limit}: Claude Code moves hook output above \
                     {MAX_BINDING_LIMIT} characters to a file the agent is not asked \
                     to read, so binding context would silently stop arriving. Trim \
                     or split the context files instead of raising the limit"
                ));
                DEFAULT_BINDING_LIMIT
            }
        },
    };

    let done = raw.done.unwrap_or_default();
    unknown_keys(&done.other, "done.", &[], &mut warnings);
    let commit_message = one_line_message(
        "done.commit_message",
        done.commit_message,
        DEFAULT_DONE_COMMIT_MESSAGE,
        &mut problems,
    );
    let test_plan_commit_message = one_line_message(
        "done.test_plan_commit_message",
        done.test_plan_commit_message,
        DEFAULT_TEST_PLAN_COMMIT_MESSAGE,
        &mut problems,
    );
    // A value it does not know is a warning, and reads as the default (D-33): until
    // 2.14.0 the key was unknown, and a valid file may not become invalid.
    let pr_body = match &done.pr_body {
        None => PrBody::File,
        Some(RawScalar::Text(text)) if PrBody::parse(text).is_some() => {
            PrBody::parse(text).unwrap_or_default()
        }
        Some(other) => {
            warnings.push(Warning {
                key: "done.pr_body".to_owned(),
                problem: Some(format!(
                    "must be `file`, `print` or `off`, found {}; it is read as `file`, the \
                     default (invar-yaml.md §3.12)",
                    other.shown()
                )),
            });
            PrBody::File
        }
    };

    let approval = raw.approval.unwrap_or_default();
    unknown_keys(&approval.other, "approval.", &[], &mut warnings);
    let approval = Approval {
        signed: approval.signed.unwrap_or(false),
        commit: approval.commit.unwrap_or(false),
        commit_message: one_line_message(
            "approval.commit_message",
            approval.commit_message,
            DEFAULT_APPROVAL_COMMIT_MESSAGE,
            &mut problems,
        ),
    };

    let acceptance = raw
        .acceptance
        .filter(|section| !section.is_empty())
        .and_then(|section| {
            unknown_keys(&section.other, "acceptance.", &[], &mut warnings);
            acceptance_section(section, &mut problems)
        });

    let cycle = raw.cycle.unwrap_or_default();
    unknown_keys(&cycle.other, "cycle.", &[], &mut warnings);
    let required_paths = patterns(
        "cycle.required_paths",
        "[\"app/Models/**\", \"database/migrations/**\"]",
        cycle.required_paths,
        &mut problems,
    );
    let test_paths = patterns(
        "review.test_paths",
        "[\"tests/\"]",
        review.test_paths,
        &mut problems,
    );

    let mut unknown_in_tests = Vec::new();
    let tests = tests_section::read(raw.tests, &mut unknown_in_tests);
    warnings.extend(
        unknown_in_tests
            .into_iter()
            .map(|key| Warning { key, problem: None }),
    );
    if let Some(Err(section_problems)) = &tests {
        warnings.extend(section_problems.iter().map(|problem| Warning {
            key: "tests".to_owned(),
            problem: Some(problem.clone()),
        }));
    }

    // Every value problem in one message, so one edit fixes the file (§7).
    if !problems.is_empty() {
        return Err(invalid(problems.join("; ")));
    }

    Ok(Loaded {
        path: path.to_owned(),
        config: Config {
            review: Review {
                offer: review.offer.unwrap_or(Review::default().offer),
                test_paths,
            },
            git: Git {
                base_branch: git.base_branch,
            },
            context: Context { binding_limit },
            done: Done {
                commit: done.commit,
                commit_message,
                test_plan_commit_message,
                pr_body,
            },
            acceptance,
            approval,
            cycle: Cycle { required_paths },
            tests,
        },
        warnings,
    })
}

/// A `commit_message` key (§3.5, §3.7): one non-empty line once trimmed, or
/// `default` when absent. A bad value is added to `problems`.
/// A list of globs (§3.8, §3.10): absent is empty, a single string is refused by name, and
/// every pattern `format::glob` refuses is a problem.
fn patterns(
    key: &str,
    example: &str,
    raw: Option<RawPaths>,
    problems: &mut Vec<String>,
) -> Vec<String> {
    match raw {
        None => Vec::new(),
        Some(RawPaths::Text) => {
            problems.push(format!(
                "`{key}` must be a list of patterns, such as `{example}`; a single string is \
                 not one"
            ));
            Vec::new()
        }
        Some(RawPaths::List(paths)) => {
            for pattern in &paths {
                if let Some(problem) = glob::problem(pattern) {
                    problems.push(format!("`{key}`: {problem}"));
                }
            }
            paths
        }
    }
}

fn one_line_message(
    key: &str,
    value: Option<String>,
    default: &str,
    problems: &mut Vec<String>,
) -> String {
    let Some(message) = value else {
        return default.to_owned();
    };
    let trimmed = message.trim();
    if trimmed.is_empty() || trimmed.contains(['\n', '\r']) {
        problems.push(format!(
            "`{key}` must be one non-empty line, found {message:?}; \
             `{TICKET_PLACEHOLDER}` stands for the ticket id. Remove the key for \
             the default, {default:?}"
        ));
        default.to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// The `acceptance` section with its defaults applied, or `None` with every
/// problem in it added to `problems` (§3.6).
fn acceptance_section(
    section: RawAcceptance,
    problems: &mut Vec<String>,
) -> Option<AcceptanceConfig> {
    let before = problems.len();

    match section.style.as_deref() {
        None | Some("integration") => {}
        Some(other) => problems.push(format!(
            "`acceptance.style` must be `integration`, found {other:?}"
        )),
    }

    match &section.dir {
        None => problems.push(
            "`acceptance.dir` is required: the directory of the acceptance tests, relative \
             to the project root"
                .to_owned(),
        ),
        Some(dir) => {
            if let Some(reason) = dir_problem(dir) {
                problems.push(format!(
                    "`acceptance.dir` must be a path relative to the project root, found \
                     {dir:?}: {reason}"
                ));
            }
        }
    }

    match &section.run {
        None => problems.push(
            "`acceptance.run` is required: a list with the program first, such as \
             [\"vendor/bin/pest\", \"--colors=never\", \"--log-junit\", \"{report}\", \"{files}\"]"
                .to_owned(),
        ),
        Some(RawRun::Text) => problems.push(
            "`acceptance.run` is a list, not a string: write the program and each argument \
             as its own element, such as \
             [\"vendor/bin/pest\", \"--colors=never\", \"--log-junit\", \"{report}\", \"{files}\"] \
             (invar-yaml.md §3.6)"
                .to_owned(),
        ),
        Some(RawRun::List(run)) => run_problems(run, problems),
    }

    let fakes_allowed = section.fakes_allowed.unwrap_or_default();
    if fakes_allowed.iter().any(|fake| fake.trim().is_empty()) {
        problems.push("`acceptance.fakes_allowed` must hold non-empty strings".to_owned());
    }

    if problems.len() > before {
        return None;
    }
    Some(AcceptanceConfig {
        required: section.required.unwrap_or(true),
        style: AcceptanceStyle::Integration,
        dir: section.dir?,
        run: match section.run? {
            RawRun::List(run) => run,
            RawRun::Text => return None,
        },
        fakes_allowed,
    })
}

/// What is wrong with `dir`, if anything. A backslash counts as a separator, so the
/// rule does not depend on the platform the config is read on.
fn dir_problem(dir: &str) -> Option<&'static str> {
    let drive = matches!(dir.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if dir.trim().is_empty() {
        Some("it is empty")
    } else if dir.starts_with(['/', '\\']) || drive {
        Some("it is absolute")
    } else if dir.ends_with(['/', '\\']) {
        Some("remove the trailing separator")
    } else if dir.split(['/', '\\']).any(|segment| segment == "..") {
        Some("it has a `..` segment")
    } else {
        None
    }
}

/// Add what is wrong with `acceptance.run` to `problems` (§3.6, D-11).
fn run_problems(run: &[String], problems: &mut Vec<String>) {
    let Some(program) = run.first() else {
        problems.push("`acceptance.run` must have at least one element: the program".to_owned());
        return;
    };
    if program.trim().is_empty() || program == REPORT_PLACEHOLDER || program == FILES_PLACEHOLDER {
        problems.push(format!(
            "`acceptance.run` starts with the program to run, found {program:?}"
        ));
    }

    let mut unknown = Vec::new();
    for placeholder in run.iter().flat_map(|element| placeholders(element)) {
        if placeholder != REPORT_PLACEHOLDER
            && placeholder != FILES_PLACEHOLDER
            && !unknown.contains(&placeholder)
        {
            unknown.push(placeholder);
        }
    }
    for placeholder in unknown {
        problems.push(format!(
            "`acceptance.run` has the unknown placeholder `{placeholder}`; the placeholders \
             are `{REPORT_PLACEHOLDER}` and `{FILES_PLACEHOLDER}`"
        ));
    }

    for placeholder in [REPORT_PLACEHOLDER, FILES_PLACEHOLDER] {
        let whole = run.iter().filter(|element| *element == placeholder).count();
        let inside = run
            .iter()
            .any(|element| element != placeholder && element.contains(placeholder));
        if whole != 1 || inside {
            let found = if inside {
                "it is part of a longer element".to_owned()
            } else {
                format!("found it {whole} times")
            };
            problems.push(format!(
                "`acceptance.run` must have `{placeholder}` exactly once, as an element of \
                 its own; {found}"
            ));
        }
    }
}

/// Every placeholder in `element`: `{`, then letters, digits, `_` or `-`, then
/// `}`. Any other brace is a literal one (§3.6).
fn placeholders(element: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for (start, _) in element.match_indices('{') {
        let rest = &element[start + 1..];
        if let Some(end) = rest.find('}')
            && end > 0
            && rest[..end]
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        {
            found.push(&element[start..=start + 1 + end]);
        }
    }
    found
}

/// Record a warning for every key in `other` that is not a known key of a
/// later milestone. `prefix` turns `ofer` into `review.ofer`.
fn unknown_keys(
    other: &BTreeMap<String, IgnoredAny>,
    prefix: &str,
    ignored: &[&str],
    warnings: &mut Vec<Warning>,
) {
    for key in other.keys() {
        if !ignored.contains(&key.as_str()) {
            warnings.push(Warning {
                key: format!("{prefix}{key}"),
                problem: None,
            });
        }
    }
}

/// The parser's message, without the hints it addresses to programmers
/// rather than to whoever edits `invar.yaml`.
fn yaml_message(err: &serde_saphyr::Error) -> String {
    const PROGRAMMER_HINTS: &[&str] = &[
        ", set DuplicateKeyPolicy in Options if acceptable",
        "; use from_multiple or from_multiple_with_options",
    ];
    let mut message = err.to_string();
    for hint in PROGRAMMER_HINTS {
        message = message.replace(hint, "");
    }
    message
}

// --- the shape on disk ------------------------------------------------------
//
// Every field is optional: absent and empty (null) both mean "use the
// default" (§4, D-3). `other` collects every key the struct does not name, so
// it can be reported or ignored — serde would otherwise drop it silently, and
// a typo would go unnoticed (§6).

#[derive(Debug, Default, Deserialize)]
struct RawConfig {
    review: Option<RawReview>,
    git: Option<RawGit>,
    context: Option<RawContext>,
    done: Option<RawDone>,
    acceptance: Option<RawAcceptance>,
    approval: Option<RawApproval>,
    cycle: Option<RawCycle>,
    tests: Option<Loose>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct RawCycle {
    required_paths: Option<RawPaths>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

/// `cycle.required_paths` or `review.test_paths` as written. A string is recognised so that it is refused by
/// name, as `acceptance.run`'s is: one pattern written without brackets.
#[derive(Debug)]
enum RawPaths {
    Text,
    List(Vec<String>),
}

impl<'de> Deserialize<'de> for RawPaths {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match RawRun::deserialize(deserializer)? {
            RawRun::Text => Ok(Self::Text),
            RawRun::List(paths) => Ok(Self::List(paths)),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct RawAcceptance {
    required: Option<bool>,
    style: Option<String>,
    dir: Option<String>,
    run: Option<RawRun>,
    fakes_allowed: Option<Vec<String>>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

/// `acceptance.run` as written. A string is only recognised, so that it can be
/// refused by name; it is never split (D-11).
#[derive(Debug)]
enum RawRun {
    Text,
    List(Vec<String>),
}

impl<'de> Deserialize<'de> for RawRun {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Run;

        impl<'de> de::Visitor<'de> for Run {
            type Value = RawRun;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list of strings")
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<RawRun, E> {
                Ok(RawRun::Text)
            }

            // Element by element, so that each one keeps the parser's own error
            // and position.
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<RawRun, A::Error> {
                let mut run = Vec::new();
                while let Some(element) = seq.next_element()? {
                    run.push(element);
                }
                Ok(RawRun::List(run))
            }
        }

        deserializer.deserialize_any(Run)
    }
}

/// A scalar read whatever its type: `done.pr_body` takes a string, and a boolean or a number
/// there is a warning rather than a parse error (D-33).
#[derive(Debug)]
enum RawScalar {
    Text(String),
    /// Anything else, as YAML wrote it.
    Other(String),
}

impl RawScalar {
    /// The value in a warning: a string quoted, anything else as written.
    fn shown(&self) -> String {
        match self {
            Self::Text(text) => format!("{text:?}"),
            Self::Other(other) => other.clone(),
        }
    }
}

impl<'de> Deserialize<'de> for RawScalar {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Scalar;

        impl<'de> de::Visitor<'de> for Scalar {
            type Value = RawScalar;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<RawScalar, E> {
                Ok(RawScalar::Text(value.to_owned()))
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> Result<RawScalar, E> {
                Ok(RawScalar::Other(value.to_string()))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<RawScalar, E> {
                Ok(RawScalar::Other(value.to_string()))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<RawScalar, E> {
                Ok(RawScalar::Other(value.to_string()))
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<RawScalar, E> {
                Ok(RawScalar::Other(value.to_string()))
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<RawScalar, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(RawScalar::Other("a list".to_owned()))
            }

            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<RawScalar, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(RawScalar::Other("a mapping".to_owned()))
            }
        }

        deserializer.deserialize_any(Scalar)
    }
}

impl RawAcceptance {
    /// Nothing set: the same as an absent section (§3, D-3).
    fn is_empty(&self) -> bool {
        self.required.is_none()
            && self.style.is_none()
            && self.dir.is_none()
            && self.run.is_none()
            && self.fakes_allowed.is_none()
            && self.other.is_empty()
    }
}

#[derive(Debug, Default, Deserialize)]
struct RawDone {
    commit: Option<bool>,
    commit_message: Option<String>,
    test_plan_commit_message: Option<String>,
    pr_body: Option<RawScalar>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct RawApproval {
    signed: Option<bool>,
    commit: Option<bool>,
    commit_message: Option<String>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct RawReview {
    offer: Option<bool>,
    test_paths: Option<RawPaths>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct RawGit {
    base_branch: Option<String>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Default, Deserialize)]
struct RawContext {
    binding_limit: Option<i64>,
    #[serde(flatten)]
    other: BTreeMap<String, IgnoredAny>,
}
