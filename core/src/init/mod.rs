//! `invar init` (M1-15): scaffolding a project.
//!
//! **The directory `init` runs in is the project root** — the directory that
//! will hold `invar.yaml`, which is how every other command finds it. In a
//! repository with one project that is the repository root; in a monorepo it is
//! the project's own directory. The caller checks that it is inside a git
//! work tree; this module only ever works relative to the directory it is
//! given.
//!
//! What it makes:
//!
//! - `invar.yaml`, with the optional keys shown commented out, and the
//!   `acceptance` section as the developer chose: active with the test command
//!   given, or commented out with `--no-acceptance`. Neither, and `init` refuses
//!   before writing anything (invar-yaml.md D-27). Never runs the command;
//! - `.invar/plans/` and `.invar/decisions/`;
//! - `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md`: the marker and the section
//!   headings, **never content** (§5, §5a). The headings are language-neutral:
//!   whether a team splits them into backend and frontend parts is its decision,
//!   not the tool's. Written empty on purpose — an empty marked file behaves
//!   exactly like an absent one (§5), so scaffolding them switches nothing on
//!   that the team did not ask for;
//! - `.gitattributes`: Plan line endings pinned (§4d);
//! - `.gitignore`: `.invar/out/`, where `invar done` renders the PR description;
//! - `.claude/settings.json`: a deny rule for reading `.invar/decisions/**`
//!   (§13a). The planner receives the log through `invar context show`, not by
//!   reading files, so nothing the planner needs is lost by denying the Read
//!   tool.
//!
//! # Three promises
//!
//! **Merging, never clobbering.** `.gitattributes`, `.gitignore` and
//! `.claude/settings.json` usually exist already in a real project. They are
//! added to, and everything in them stays where it was ([`lines`],
//! [`settings`]). Files that are the team's from the first moment —
//! `invar.yaml` and the two context files — are never touched once they exist.
//!
//! **Idempotent.** A second run changes nothing, and says so per file.
//!
//! **Planned before it is written.** Every existing file is read, and every
//! change computed, before the first byte is written. A `settings.json` that
//! cannot be merged into stops `init` with nothing created, rather than leaving
//! a half-scaffolded project behind a refusal. What can still go wrong
//! mid-write — a full disk — is safe to leave: running `init` again finishes
//! what was left undone.

mod lines;
mod settings;

use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::context::{self, MARKER};
use crate::format::config;
use crate::fs::ProjectRoot;
use settings::SettingsError;

#[cfg(test)]
mod tests;

/// The rule written to `.claude/settings.json` (§13a).
///
/// `/` anchors a Read rule at the project root. Verified against Claude Code
/// 2.1.300 (`plugin/NOTES.md` §12, §17): it denies `Read`, `Grep`, `Glob` and
/// `cat`/`head` through `Bash`, in the main session and in sub-agents, and keeps
/// holding after a `cd` into a subdirectory. It does **not** stop an interpreter
/// or `grep -r` through `Bash`, and it exists only when Claude Code is *started*
/// at the project root: started in a subdirectory, this settings file is not
/// loaded. A speed bump for the log, not a wall (NOTES D-17.3).
pub const DENY_RULE: &str = "Read(/.invar/decisions/**)";

const PLANS_DIR: &str = ".invar/plans";
const DECISIONS_DIR: &str = ".invar/decisions";
const GITATTRIBUTES: &str = ".gitattributes";
const GITIGNORE: &str = ".gitignore";
const SETTINGS: &str = ".claude/settings.json";

/// The start of `invar.yaml` as `init` writes it: the optional keys shown commented
/// out. The `acceptance` section follows, as the developer chose ([`invar_yaml`]). The
/// core reads this file and never writes it back, so it is the team's from the first run.
pub const INVAR_YAML_HEAD: &str = "\
# invar.yaml — written by `invar init`, and yours from here on: invar reads it and never
# writes it back. Every key is described in contracts/formats/invar-yaml.md in the invar
# repository.

# Uncomment to change a default.
#
# review:
#   offer: false            # default true: offer /invar:review before `invar done`
#
# git:
#   base_branch: develop    # default: the branch origin/HEAD points to, else main
#
# context:
#   binding_limit: 9000     # characters, at most 10000: what a SessionStart hook may deliver
";

/// The `acceptance` section with `--no-acceptance`: commented out, one edit away.
pub const ACCEPTANCE_OFF: &str = "
\
# Acceptance tests written by the test-writer before the coder starts, and locked so the
# coder cannot change them. Off: `invar init` was given --no-acceptance. To turn them on,
# uncomment the section and set `run` to your test command (docs/INSTALL.md, \"Acceptance
# tests\"); every ticket then needs them unless approved with --no-acceptance.
#
# acceptance:
#   required: true          # default true: the default for `plan approve`
#   dir: tests/Acceptance
#   run: [\"vendor/bin/pest\", \"--colors=never\", \"--log-junit\", \"{report}\", \"{files}\"]
#   fakes_allowed: [http, mail, queue, notification]   # default []: passed to the test-writer as it is
";

/// The comment above an active `acceptance` section.
const ACCEPTANCE_ON_COMMENT: &str = "
\
# Acceptance tests written by the test-writer before the coder starts, and locked so the
# coder cannot change them. Every ticket needs them unless approved with --no-acceptance.
# `required: false` makes skipping them the default; that, or removing the section, weakens
# what invar checks (docs/INSTALL.md, \"Acceptance tests\").
";

/// The `fakes_allowed` line under an active section: an example, never a value
/// `init` sets (§3.6).
const FAKES_ALLOWED_EXAMPLE: &str = "  # fakes_allowed: [http, mail, queue, notification]   \
                                     # default []: passed to the test-writer as it is\n";

/// `acceptance.dir` when `--acceptance-dir` is not given.
pub const DEFAULT_ACCEPTANCE_DIR: &str = "tests/Acceptance";

/// The example command in messages. The placeholders are quoted: unquoted, fish
/// expands `{report}` to `report`, and PowerShell reads it as a script block.
pub const RUN_EXAMPLE: &str = "vendor/bin/pest --colors=never --log-junit '{report}' '{files}'";

// --- the developer's answer ---------------------------------------------------------

/// What the command line said about acceptance tests, as given. Read only when
/// `init` creates `invar.yaml`: an existing one is never rewritten, so then the
/// flags are reported as ignored and not checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcceptanceFlags {
    /// `--acceptance-run`.
    pub run: bool,
    /// `--acceptance-dir`.
    pub dir: Option<String>,
    /// `--no-acceptance`.
    pub off: bool,
    /// The command after `--`: the program, then each argument.
    pub command: Vec<String>,
}

/// The developer's answer, once the flags agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acceptance {
    /// Write the section active, `required: true`.
    On { dir: String, run: Vec<String> },
    /// Write it commented out.
    Off,
}

impl AcceptanceFlags {
    /// The flags given, by name, for a message.
    pub fn given(&self) -> Vec<&'static str> {
        let mut given = Vec::new();
        if self.run {
            given.push("--acceptance-run");
        }
        if self.dir.is_some() {
            given.push("--acceptance-dir");
        }
        if self.off {
            given.push("--no-acceptance");
        }
        if !self.command.is_empty() {
            given.push("the command after `--`");
        }
        given
    }

    /// The answer the flags give, or why they give none.
    pub fn answer(&self) -> Result<Acceptance, InitError> {
        let conflict = |reason: &str| {
            Err(InitError::AcceptanceFlags {
                reason: reason.to_owned(),
            })
        };
        match (self.run, self.off) {
            (false, false) if self.dir.is_none() && self.command.is_empty() => {
                Err(InitError::NoAcceptanceChoice)
            }
            (true, true) => {
                conflict("--acceptance-run and --no-acceptance contradict each other: give one")
            }
            (false, true) if self.dir.is_some() || !self.command.is_empty() => conflict(
                "--no-acceptance takes no directory and no command: give either \
                 --no-acceptance alone, or --acceptance-run with them",
            ),
            (false, true) => Ok(Acceptance::Off),
            (false, false) => conflict(
                "a directory or a command is given without --acceptance-run: write \
                 `invar init --acceptance-run [--acceptance-dir <dir>] -- <program> <arg>...`",
            ),
            (true, false) if self.command.is_empty() => conflict(&format!(
                "--acceptance-run needs the test command after `--`, program first, such as \
                 `invar init --acceptance-run -- {RUN_EXAMPLE}`"
            )),
            (true, false) => Ok(Acceptance::On {
                dir: self
                    .dir
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ACCEPTANCE_DIR.to_owned()),
                run: self.command.clone(),
            }),
        }
    }
}

/// `invar.yaml` for `answer`, checked by the reader every command uses (§3.6)
/// before a byte is written: what `init` writes always reads back as given.
pub fn invar_yaml(answer: &Acceptance) -> Result<String, InitError> {
    let (dir, run) = match answer {
        Acceptance::Off => return Ok(format!("{INVAR_YAML_HEAD}{ACCEPTANCE_OFF}")),
        Acceptance::On { dir, run } => (dir, run),
    };
    // A JSON string is a YAML double-quoted scalar: any value, written safely.
    let quoted = |value: &str| serde_json::Value::from(value).to_string();
    let list = run
        .iter()
        .map(|element| quoted(element))
        .collect::<Vec<_>>()
        .join(", ");
    let text = format!(
        "{INVAR_YAML_HEAD}{ACCEPTANCE_ON_COMMENT}acceptance:\n  required: true\n  \
         dir: {}\n  run: [{list}]\n{FAKES_ALLOWED_EXAMPLE}",
        quoted(dir)
    );

    let refuse = |reason: String| {
        let missing = [config::REPORT_PLACEHOLDER, config::FILES_PLACEHOLDER]
            .iter()
            .any(|placeholder| !run.iter().any(|element| element == placeholder));
        InitError::AcceptanceValues { reason, missing }
    };
    let loaded = config::parse(&text, Path::new("invar.yaml")).map_err(|err| match err {
        config::ConfigError::Invalid { reason, .. } => refuse(reason),
        other => refuse(other.to_string()),
    })?;
    match loaded.config.acceptance {
        Some(read) if read.dir == *dir && read.run == *run && read.required => Ok(text),
        _ => Err(refuse(
            "the section does not read back as given; this is a bug in invar".to_owned(),
        )),
    }
}

/// `AI_CONTEXT.md`: this project's own conventions (§5a). The marker and the
/// headings, nothing under them.
pub fn ai_context() -> String {
    format!(
        "{MARKER}\n# AI_CONTEXT.md\n\n## Layers and boundaries\n\n## Naming\n\n\
         ## Module boundaries\n\n## Tests\n"
    )
}

/// `BUSINESS_CONTEXT.md`: business rules the application must obey (§5). The
/// marker and its headings, nothing under them: `Terms`, the business's own
/// words that the invariants use (#142), then the two headings of §5. Under
/// `Invariants`, one comment showing the form of an id (`business-context.md` §4):
/// a comment is not content, so the file stays empty until the team writes one.
pub fn business_context() -> String {
    format!(
        "{MARKER}\n# BUSINESS_CONTEXT.md\n\n## Terms\n\n\
         ## Invariants (always true, no exceptions)\n\n\
         {INVARIANT_FORM}\n\n\
         ## Regional / parameterized facts\n\n\
         {FACTS_FORM}\n"
    )
}

/// The comment under `## Invariants`: the form, and no rule.
pub const INVARIANT_FORM: &str = "<!-- - INV-1: ... -->";

/// The comment under `## Regional / parameterized facts`: the form of a facts table
/// (business-context.md §6), and no fact.
pub const FACTS_FORM: &str = "<!--\n\
                              | country | provider | cutoff |\n\
                              |---------|----------|--------|\n\
                              | ...     | ...      | ...    |\n\
                              -->";

// --- the report -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Created,
    /// Existed, and something was added to it.
    Updated,
    Unchanged,
}

/// What happened to one file or directory.
#[derive(Debug)]
pub struct Item {
    /// Relative to the project root; directories end in `/`.
    pub path: String,
    pub change: Change,
    /// What was added, for an update.
    pub note: Option<String>,
}

#[derive(Debug)]
pub struct Report {
    pub items: Vec<Item>,
    /// The flags given and not used, because `invar.yaml` exists and is never
    /// rewritten. Empty when it was created.
    pub ignored: Vec<&'static str>,
    /// Things worth a person's attention that `init` does not change on its
    /// own: a context file the marker is missing from, a `.gitignore` that
    /// hides `.invar/`.
    pub warnings: Vec<String>,
}

impl Report {
    /// Did this run change anything?
    pub fn changed(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.change != Change::Unchanged)
    }
}

// --- doing it ---------------------------------------------------------------------------

/// Scaffold the project in `dir`, with `flags` deciding the `acceptance` section
/// of a new `invar.yaml`.
pub fn apply(dir: &Path, flags: &AcceptanceFlags) -> Result<Report, InitError> {
    // 1. Read what is there, and work out every change — refusing, with
    //    nothing written, if any of them cannot be made.
    let gitattributes = Existing::read(dir, GITATTRIBUTES)?;
    let gitignore = Existing::read(dir, GITIGNORE)?;
    let settings_file = Existing::read(dir, SETTINGS)?;

    let new_gitattributes = lines::pin_plan_line_endings(gitattributes.text.as_deref());
    let new_gitignore = lines::ignore_out_dir(gitignore.text.as_deref());
    let new_settings =
        settings::add_deny_rule(settings_file.text.as_deref(), DENY_RULE).map_err(|error| {
            InitError::Settings {
                path: SETTINGS,
                error,
            }
        })?;

    let plans = Planned::dir(dir, PLANS_DIR)?;
    let decisions = Planned::dir(dir, DECISIONS_DIR)?;
    let invar_yaml = Planned::file(dir, "invar.yaml")?;
    let ai = Planned::file(dir, "AI_CONTEXT.md")?;
    let business = Planned::file(dir, "BUSINESS_CONTEXT.md")?;

    // The developer's answer is needed only for a new `invar.yaml`; an existing one
    // is the team's, so the flags are ignored, not checked.
    let (yaml, ignored) = if invar_yaml.exists {
        (String::new(), flags.given())
    } else {
        (self::invar_yaml(&flags.answer()?)?, Vec::new())
    };

    // 2. Write.
    let mut items = vec![
        plans.make_dir()?,
        decisions.make_dir()?,
        invar_yaml.make_file(&yaml)?,
        ai.make_file(&ai_context())?,
        business.make_file(&business_context())?,
    ];
    items.push(merged(
        &gitattributes,
        new_gitattributes,
        &format!("added `{}`", lines::GITATTRIBUTES_ENTRY),
    )?);
    items.push(merged(
        &gitignore,
        new_gitignore,
        &format!("added `{}`", lines::GITIGNORE_ENTRY),
    )?);
    items.push(merged(
        &settings_file,
        new_settings,
        &format!("added the deny rule `{DENY_RULE}`"),
    )?);

    Ok(Report {
        items,
        ignored,
        warnings: warnings(dir, gitignore.text.as_deref()),
    })
}

/// What `init` notices and does not fix.
fn warnings(dir: &Path, gitignore: Option<&str>) -> Vec<String> {
    let mut warnings = Vec::new();

    if gitignore.is_some_and(lines::hides_invar_dir) {
        warnings.push(
            ".gitignore ignores the whole of `.invar/`, which would keep the Plans and the \
             decision log out of git. Plans live in git so that a reviewer reads them (§12): \
             ignore `.invar/out/` only"
                .to_owned(),
        );
    }

    // A context file the team already had, without the marker, is not loaded.
    // Say so now, not when an agent turns out never to have seen it.
    match ProjectRoot::discover_from(dir)
        .map_err(|err| err.to_string())
        .and_then(|root| context::load_binding(&root).map_err(|err| err.to_string()))
    {
        Ok(binding) => {
            for name in binding.unrecognized() {
                warnings.push(format!(
                    "{name} already exists without the marker, so `invar context show` does not \
                     load it. Add `{MARKER}` as its first line to have it delivered; `init` does \
                     not edit it"
                ));
            }
        }
        Err(problem) => warnings.push(format!("could not check the context files: {problem}")),
    }
    warnings
}

/// A file that is merged into, as it was found.
struct Existing {
    display: &'static str,
    path: PathBuf,
    /// `None` when there is no such file.
    text: Option<String>,
}

impl Existing {
    fn read(dir: &Path, display: &'static str) -> Result<Self, InitError> {
        let path = dir.join(display);
        let text = match fs::read(&path) {
            Ok(bytes) => {
                Some(String::from_utf8(bytes).map_err(|_| InitError::NotUtf8 { path: display })?)
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            Err(_) if path.is_dir() => {
                return Err(InitError::NotAFile {
                    path: display.to_owned(),
                });
            }
            Err(source) => return Err(InitError::Io { path, source }),
        };
        Ok(Self {
            display,
            path,
            text,
        })
    }
}

/// Write `new` to the file `existing` describes: create it, replace it, or —
/// when there is nothing to add — leave it alone.
fn merged(existing: &Existing, new: Option<String>, added: &str) -> Result<Item, InitError> {
    let item = |change, note| Item {
        path: existing.display.to_owned(),
        change,
        note,
    };
    let Some(text) = new else {
        return Ok(item(Change::Unchanged, None));
    };
    let io_error = |source| InitError::Io {
        path: existing.path.clone(),
        source,
    };
    if existing.text.is_none() {
        create_new(&existing.path, &text).map_err(io_error)?;
        Ok(item(Change::Created, None))
    } else {
        replace_file(&existing.path, &text).map_err(io_error)?;
        Ok(item(Change::Updated, Some(added.to_owned())))
    }
}

/// Something `init` scaffolds and then leaves to the team.
struct Planned {
    display: String,
    path: PathBuf,
    exists: bool,
}

impl Planned {
    fn dir(dir: &Path, display: &str) -> Result<Self, InitError> {
        let planned = Self::look(dir, display)?;
        if planned.exists && !planned.path.is_dir() {
            return Err(InitError::NotADirectory {
                path: display.to_owned(),
            });
        }
        Ok(planned)
    }

    fn file(dir: &Path, display: &str) -> Result<Self, InitError> {
        let planned = Self::look(dir, display)?;
        if planned.exists && planned.path.is_dir() {
            return Err(InitError::NotAFile {
                path: display.to_owned(),
            });
        }
        Ok(planned)
    }

    fn look(dir: &Path, display: &str) -> Result<Self, InitError> {
        let path = dir.join(display);
        let exists = match path.symlink_metadata() {
            Ok(_) => true,
            Err(err) if err.kind() == io::ErrorKind::NotFound => false,
            Err(source) => return Err(InitError::Io { path, source }),
        };
        Ok(Self {
            display: display.to_owned(),
            path,
            exists,
        })
    }

    /// The directory, made if it was not there.
    fn make_dir(&self) -> Result<Item, InitError> {
        let change = if self.exists {
            Change::Unchanged
        } else {
            fs::create_dir_all(&self.path).map_err(|source| InitError::Io {
                path: self.path.clone(),
                source,
            })?;
            Change::Created
        };
        Ok(Item {
            path: format!("{}/", self.display),
            change,
            note: None,
        })
    }

    /// The file with `text`, if it was not there. One that exists is the
    /// team's: left alone, whatever it holds.
    fn make_file(&self, text: &str) -> Result<Item, InitError> {
        let change = if self.exists {
            Change::Unchanged
        } else {
            create_new(&self.path, text).map_err(|source| InitError::Io {
                path: self.path.clone(),
                source,
            })?;
            Change::Created
        };
        Ok(Item {
            path: self.display.clone(),
            change,
            note: None,
        })
    }
}

/// A new file, never over an existing one: `create_new` refuses if anything is
/// there, whatever happened since it was looked at.
fn create_new(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(text.as_bytes())
}

/// Replace the contents of a file that exists, all at once: written beside it
/// and renamed over it, so an interruption leaves the old file or the new one,
/// never half of either.
///
/// A settings file is often a symlink into a dotfiles repository, so what is
/// replaced is what the link points at, not the link; and the file keeps its
/// permissions.
fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let target = path.canonicalize()?;
    let permissions = fs::metadata(&target)?.permissions();
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::other("the path has no file name"))?
        .to_string_lossy()
        .into_owned();
    let temp = target.with_file_name(format!(".{name}.invar-tmp"));

    // A leftover of an earlier interrupted run is ours to remove.
    let _ = fs::remove_file(&temp);
    let written = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::set_permissions(&temp, permissions)?;
        fs::rename(&temp, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

// --- errors --------------------------------------------------------------------------------

/// Why `init` stopped. Every variant but [`InitError::Io`] is a refusal made
/// **before anything was written**.
#[derive(Debug)]
pub enum InitError {
    /// A file `init` merges into is not UTF-8.
    NotUtf8 {
        path: &'static str,
    },
    /// A path that should be a file is a directory.
    NotAFile {
        path: String,
    },
    /// A path that should be a directory is not one.
    NotADirectory {
        path: String,
    },
    /// `.claude/settings.json` cannot be merged into.
    Settings {
        path: &'static str,
        error: SettingsError,
    },
    /// A new `invar.yaml`, and neither `--acceptance-run` nor `--no-acceptance`.
    NoAcceptanceChoice,
    /// The acceptance flags do not go together.
    AcceptanceFlags {
        reason: String,
    },
    /// The command or directory breaks §3.6. `missing`: a placeholder is not an
    /// element of the command, which a shell may have done.
    AcceptanceValues {
        reason: String,
        missing: bool,
    },
    Io {
        path: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const NOTHING: &str = "Nothing was changed.";
        match self {
            Self::NotUtf8 { path } => write!(
                f,
                "{path} is not valid UTF-8, so `init` cannot add to it safely. {NOTHING}"
            ),
            Self::NotAFile { path } => {
                write!(
                    f,
                    "{path} is a directory, where `init` needs a file. {NOTHING}"
                )
            }
            Self::NotADirectory { path } => {
                write!(f, "{path} exists and is not a directory. {NOTHING}")
            }
            Self::Settings { path, error } => write!(f, "{path} {error}. {NOTHING}"),
            Self::NoAcceptanceChoice => write!(
                f,
                "`invar init` needs the developer's choice before it creates invar.yaml: does \
                 this project use locked acceptance tests? Run it again with one of:\n\
                 \n  invar init --acceptance-run -- {RUN_EXAMPLE}\n      \
                 on: the command that runs the acceptance tests, program first, with \
                 '{{report}}' where the runner writes a JUnit report and '{{files}}' where the \
                 test files go. Tests go in {DEFAULT_ACCEPTANCE_DIR} unless \
                 --acceptance-dir <dir> is given before `--`.\n\
                 \n  invar init --no-acceptance\n      \
                 off: the section is written commented out, to turn on later \
                 (docs/INSTALL.md, \"Acceptance tests\").\n\
                 \n{NOTHING}"
            ),
            Self::AcceptanceFlags { reason } => write!(f, "{reason}. {NOTHING}"),
            Self::AcceptanceValues { reason, missing } => {
                write!(
                    f,
                    "the acceptance test command cannot be used: {reason} (invar-yaml.md §3.6)."
                )?;
                if *missing {
                    write!(
                        f,
                        " Quote the placeholders, as in `{RUN_EXAMPLE}`: unquoted, a shell \
                         such as fish or PowerShell changes {{report}} and {{files}} before \
                         invar sees them."
                    )?;
                }
                write!(f, " {NOTHING}")
            }
            Self::Io { path, source } => write!(
                f,
                "cannot read or write {}: {source}. `init` is safe to run again: it finishes \
                 what was left undone and leaves the rest as it is",
                path.display()
            ),
        }
    }
}

// No `source()`: every variant's message already carries its cause, and
// `main` prints the whole chain, so exposing it would print it twice.
impl std::error::Error for InitError {}
