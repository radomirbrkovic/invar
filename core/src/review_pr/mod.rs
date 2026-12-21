//! The review of a pull request (#234): which remote is the pull request's
//! repository, and the one review a reviewer's report is posted as.
//!
//! The report is the reviewer's fixed shape (`plugin/agents/reviewer.md`, "What you
//! return"): a first line `REVIEW <TICKET> at <commit> (Plan <checksum>)`, then
//! `## ` sections whose items start at the line's beginning and continue on indented
//! lines. Read here only to place each item: a finding whose first `file:line` is a
//! line the pull request's diff shows becomes an inline comment there; every other
//! finding goes into the review's body. Nothing of the report is judged here.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::git::review::FileLines;

#[cfg(test)]
mod tests;

/// The first line of every review posted, before anything of the report.
pub const PROVENANCE: &str = "**invar reviewer, advisory and automated: not a person's review \
                              or approval.**";

/// What every inline comment starts with.
pub const COMMENT_PREFIX: &str = "**invar reviewer**";

/// `owner/repo` of a remote URL: `https://host/owner/repo(.git)`,
/// `ssh://git@host[:port]/owner/repo(.git)` or `git@host:owner/repo(.git)`.
pub fn repository_of(url: &str) -> Option<(String, String)> {
    let url = url.trim().trim_end_matches('/');
    let path = if let Some((_, rest)) = url.split_once("://") {
        rest.split_once('/')?.1
    } else {
        // scp-like: `user@host:path`, never a Windows drive or a local path.
        let (host, path) = url.split_once(':')?;
        if host.contains('/') || host.len() < 2 {
            return None;
        }
        path
    };
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.rsplit('/');
    let repo = parts.next().filter(|part| !part.is_empty())?;
    let owner = parts.next().filter(|part| !part.is_empty())?;
    Some((owner.to_owned(), repo.to_owned()))
}

/// The names of the remotes whose URL is `owner/repo`, compared without case, as GitHub
/// compares them.
pub fn remotes_for(remotes: &[(String, String)], owner: &str, repo: &str) -> Vec<String> {
    let mut names: Vec<String> = remotes
        .iter()
        .filter(|(_, url)| {
            repository_of(url)
                .is_some_and(|(o, r)| o.eq_ignore_ascii_case(owner) && r.eq_ignore_ascii_case(repo))
        })
        .map(|(name, _)| name.clone())
        .collect();
    names.dedup();
    names
}

/// The first line of a report: `REVIEW <TICKET> at <commit> (Plan <checksum>)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub ticket: String,
    pub commit: String,
    pub checksum: String,
}

/// One item of a section: its first line and the indented lines after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub section: String,
    pub lines: Vec<String>,
}

/// A report, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub heading: Heading,
    pub items: Vec<Item>,
}

/// Why a report cannot be posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    /// The first line is not `REVIEW <TICKET> at <commit> (Plan <checksum>)`.
    Heading(String),
    /// No `## ` section: a refusal of the reviewer, or not a report.
    NoSections,
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Heading(line) => write!(
                f,
                "the report's first line is `{line}`, not `REVIEW <TICKET> at <commit> (Plan \
                 <checksum>)`: give the reviewer's report exactly as it returned it"
            ),
            Self::NoSections => f.write_str(
                "the report has no `## ` section: it is not a reviewer's report, or the \
                 reviewer refused, and there is nothing to post",
            ),
        }
    }
}

impl std::error::Error for ReportError {}

/// Read a reviewer's report.
pub fn parse(text: &str) -> Result<Report, ReportError> {
    let text = text.replace("\r\n", "\n");
    let mut lines = text.lines().skip_while(|line| line.trim().is_empty());
    let first = lines.next().unwrap_or("").trim_end();
    let heading = parse_heading(first).ok_or_else(|| ReportError::Heading(first.to_owned()))?;

    let mut items: Vec<Item> = Vec::new();
    let mut section: Option<String> = None;
    let mut sections = 0;
    for line in lines {
        let line = line.trim_end();
        if let Some(name) = line.strip_prefix("## ") {
            section = Some(name.trim().to_owned());
            sections += 1;
            continue;
        }
        let Some(name) = &section else {
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        match items.last_mut() {
            Some(item) if indented && item.section == *name => item.lines.push(line.to_owned()),
            _ => items.push(Item {
                section: name.clone(),
                lines: vec![line.to_owned()],
            }),
        }
    }
    if sections == 0 {
        return Err(ReportError::NoSections);
    }
    Ok(Report { heading, items })
}

fn parse_heading(line: &str) -> Option<Heading> {
    let rest = line.strip_prefix("REVIEW ")?;
    let (ticket, rest) = rest.split_once(" at ")?;
    let (commit, rest) = rest.split_once(" (Plan ")?;
    let checksum = rest.strip_suffix(')')?;
    let valid = !ticket.is_empty()
        && !ticket.contains(char::is_whitespace)
        && commit.len() == 40
        && commit.chars().all(|c| c.is_ascii_hexdigit())
        && checksum.starts_with("sha256:");
    valid.then(|| Heading {
        ticket: ticket.to_owned(),
        commit: commit.to_owned(),
        checksum: checksum.to_owned(),
    })
}

/// What an item is, for the review.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// `None found.`, `None: …`: nothing to post.
    Empty,
    /// A verdict that finds nothing: `met`, `asserts`, `strengthened`, `neutral`, an
    /// unlocked file that still asserts. Named by its id in one line of the body.
    Holds { what: &'static str, id: String },
    /// Everything else.
    Finding,
}

fn kind(item: &Item) -> Kind {
    let first = &item.lines[0];
    if first.starts_with("None found") || first.starts_with("None:") {
        return Kind::Empty;
    }
    if let Some((id, rest)) = first.split_once(": ")
        && !id.contains(' ')
    {
        let verdict = rest.split(" — ").next().unwrap_or(rest).trim();
        let what = match verdict {
            "met" => Some("Met"),
            "asserts" => Some("Locked tests that assert"),
            _ => None,
        };
        if let Some(what) = what {
            return Kind::Holds {
                what,
                id: id.to_owned(),
            };
        }
    }
    for verdict in ["strengthened", "neutral"] {
        if first.contains(&format!(" — {verdict} — ")) || first.ends_with(&format!(" — {verdict}"))
        {
            return Kind::Holds {
                what: if verdict == "strengthened" {
                    "Tests strengthened"
                } else {
                    "Tests neutral"
                },
                id: location(item).map_or_else(|| "a test".to_owned(), |l| l.shown()),
            };
        }
    }
    Kind::Finding
}

/// A `file:line` of the report: at the head, or at the base when marked `(base)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: String,
    pub line: u64,
    pub base: bool,
}

impl Location {
    fn shown(&self) -> String {
        format!(
            "{}:{}{}",
            self.path,
            self.line,
            if self.base { " (base)" } else { "" }
        )
    }
}

/// The first `file:line` of an item: a path with a `/` or a `.` in it, `:`, digits.
pub fn location(item: &Item) -> Option<Location> {
    for line in &item.lines {
        let bytes: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != ':' {
                i += 1;
                continue;
            }
            let digits: String = bytes[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let start = bytes[..i]
                .iter()
                .rposition(|c| !is_path_char(*c))
                .map_or(0, |p| p + 1);
            let path: String = bytes[start..i].iter().collect();
            let path = path.trim_start_matches('`').to_owned();
            if !digits.is_empty()
                && (path.contains('/') || path.contains('.'))
                && let Ok(number) = digits.parse::<u64>()
                && number > 0
            {
                let after: String = bytes[i + 1 + digits.len()..].iter().collect();
                let after = after.trim_start_matches(|c: char| c == '-' || c.is_ascii_digit());
                return Some(Location {
                    path: path.trim_start_matches("./").to_owned(),
                    line: number,
                    base: after.trim_start_matches('`').starts_with(" (base)"),
                });
            }
            i += 1;
        }
    }
    None
}

fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '@' | '+' | '~' | '`')
}

/// Where a location is in the diff: `RIGHT` at the head, `LEFT` at the base, or
/// nowhere a comment can be placed.
pub fn side_of(files: &[FileLines], at: &Location) -> Option<&'static str> {
    let within = |ranges: &[(u64, u64)]| ranges.iter().any(|(s, e)| *s <= at.line && at.line < *e);
    if at.base {
        files
            .iter()
            .any(|f| f.old_path.as_deref() == Some(&at.path) && within(&f.old))
            .then_some("LEFT")
    } else {
        files
            .iter()
            .any(|f| f.new_path.as_deref() == Some(&at.path) && within(&f.new))
            .then_some("RIGHT")
    }
}

/// The review to post: `event` always `COMMENT`, at `commit`, the provenance line
/// first in the body, and an inline comment for each finding on a line the diff shows.
pub fn payload(report: &Report, base: &str, files: &[FileLines]) -> Value {
    let heading = &report.heading;
    let mut holds: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut in_body: Vec<&Item> = Vec::new();
    let mut comments: Vec<Value> = Vec::new();

    for item in &report.items {
        match kind(item) {
            Kind::Empty => {}
            Kind::Holds { what, id } => match holds.iter_mut().find(|(w, _)| *w == what) {
                Some((_, ids)) => ids.push(id),
                None => holds.push((what, vec![id])),
            },
            Kind::Finding => {
                let placed =
                    location(item).and_then(|at| side_of(files, &at).map(|side| (at, side)));
                match placed {
                    Some((at, side)) => comments.push(json!({
                        "path": at.path,
                        "line": at.line,
                        "side": side,
                        "body": format!(
                            "{COMMENT_PREFIX} — {}\n\n{}",
                            item.section,
                            item.lines.join("\n")
                        ),
                    })),
                    None => in_body.push(item),
                }
            }
        }
    }

    let mut body = String::new();
    let _ = writeln!(
        body,
        "{PROVENANCE} Plan {} {}, commit {}, base {}; posted by the developer with \
         `/invar:review`.",
        heading.ticket, heading.checksum, heading.commit, base
    );
    let _ = writeln!(
        body,
        "\n{} finding(s) on lines of this diff are inline comments{}.",
        comments.len(),
        if in_body.is_empty() {
            String::new()
        } else {
            format!("; {} more are below", in_body.len())
        }
    );
    for (what, ids) in &holds {
        let _ = writeln!(body, "\n{what}: {}", ids.join(", "));
    }
    let mut section: Option<&str> = None;
    for item in in_body {
        if section != Some(item.section.as_str()) {
            let _ = writeln!(body, "\n### {}\n", item.section);
            section = Some(&item.section);
        }
        let _ = writeln!(body, "{}", item.lines.join("\n"));
    }

    json!({
        "commit_id": heading.commit,
        "event": "COMMENT",
        "body": body.trim_end(),
        "comments": comments,
    })
}
