//! The subset of JUnit XML the core reads.
//!
//! Implements `contracts/formats/test-results.md` v1.5.0. The contract is the
//! authority; section numbers below (`§3`, `D-5`) point into it.
//!
//! Bytes and the project root come in, and a list of test cases comes out. No
//! file is read and no lock line is looked at: the ticket of a test case is in the
//! lock line of its file, and the caller reads that (§5). Nothing here refuses a
//! test for what it found, either: which outcomes and criteria are acceptable is
//! the caller's decision (AT-8).

use std::fmt;
use std::path::Path;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

#[cfg(test)]
mod tests;

/// How much of a failure's message is kept, in characters (§2.2).
const MESSAGE_LIMIT: usize = 2000;

/// What a test case's direct children say (§2.1). In order of precedence: the
/// greatest one present decides (D-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    Passed,
    Skipped,
    /// An assertion failed.
    Failure,
    /// An exception: a missing class, a missing route (D-2).
    Error,
}

/// The id a test case's name claims (§4): a criterion `AC2`, or from 1.3.0 a case
/// `AC2.R3` or a transition `AC4.T1` (§4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Criterion {
    None,
    One(String),
    /// In the order first found.
    Several(Vec<String>),
}

/// One `<testcase>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    pub name: String,
    /// Relative to the project root, with `/` separators (§3).
    pub file: String,
    pub outcome: Outcome,
    pub criterion: Criterion,
    /// The `type` of the child that decided the outcome (§2.2).
    pub failure_type: Option<String>,
    /// What that child says, trimmed and bounded (§2.2).
    pub message: Option<String>,
}

/// One `<testcase>` read by §2.4, for a test plan's results: `file` is optional, and a
/// test is its `classname` and its `name` (D-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitledCase {
    pub name: String,
    /// Relative to the project root (§3), when the report has it.
    pub file: Option<String>,
    pub classname: Option<String>,
    /// The `hostname` of the nearest enclosing `<testsuite>` that has one: Playwright's
    /// project. For display only.
    pub project: Option<String>,
    pub outcome: Outcome,
    pub failure_type: Option<String>,
    /// The `message` attribute when not blank, else the text (§2.4).
    pub message: Option<String>,
}

/// Why a report cannot be read (§6). **Missing** is not here: this takes bytes, so
/// a report that was never written is for the caller to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JunitError {
    Empty,
    NotXml { reason: String },
    WrongRoot { found: String },
    NoName { line: usize },
    NoFile { name: String, line: usize },
    OutsideRoot { name: String, file: String },
}

impl fmt::Display for JunitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(
                f,
                "the report is empty, so the run wrote no results; runners leave an empty \
                 report when a test file cannot load, so look at the command's own output"
            ),
            Self::NotXml { reason } => write!(f, "the report is not well-formed XML: {reason}"),
            Self::WrongRoot { found } => write!(
                f,
                "the report's root element is `<{found}>`, and a JUnit report has \
                 `<testsuites>` or `<testsuite>`"
            ),
            Self::NoName { line } => write!(f, "line {line}: a `<testcase>` has no `name`"),
            Self::NoFile { name, line } => write!(
                f,
                "line {line}: test case `{name}` has no `file`, so there is no lock line to take \
                 its ticket from; configure the runner to write it"
            ),
            Self::OutsideRoot { name, file } => write!(
                f,
                "test case `{name}` is in `{file}`, which is not a file inside the project root; \
                 a runner in a container or behind a symlink sees another path"
            ),
        }
    }
}

impl std::error::Error for JunitError {}

/// An open element, and what it means for what is inside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Suite,
    /// The last of the cases found so far.
    Case,
    /// The child that decided the last case's outcome: its text is the message.
    Message,
    /// Not read, and neither is anything inside it (§2).
    Ignored,
}

/// Read the test cases of a report, in document order. The first problem in the
/// document is the one reported (§6).
pub fn read(bytes: &[u8], root: &Path) -> Result<Vec<TestCase>, JunitError> {
    read_mapped(bytes, root, None)
}

/// [`read`], for a report written where the project is at `report_root`, such as
/// `/var/www/html` in a container: an absolute `file` under it is mapped to the root
/// before §3 step 4 applies (§3.1). The text is compared, so `report_root` need not
/// exist here.
pub fn read_mapped(
    bytes: &[u8],
    root: &Path,
    report_root: Option<&Path>,
) -> Result<Vec<TestCase>, JunitError> {
    Ok(parse(bytes, root, report_root, false)?
        .0
        .into_iter()
        .map(|case| TestCase {
            criterion: criterion(&case.name),
            // `parse` refuses a test case without one when `file` is required.
            file: case.file.unwrap_or_default(),
            name: case.name,
            outcome: case.outcome,
            failure_type: case.failure_type,
            message: case.message,
        })
        .collect())
}

/// When a report was made (§2.5, *new in 1.5.0*): the earliest `timestamp` of its
/// suites, in UTC, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportTime {
    /// Seconds since the epoch, a fraction of a second cut off.
    At(i64),
    /// No `<testsuites>` or `<testsuite>` has a `timestamp`.
    Absent,
    /// A `timestamp` with no zone: the first such, as written.
    NoZone(String),
    /// A `timestamp` that is not a date and a time §2.5 reads: the first such.
    Malformed(String),
}

impl ReportTime {
    /// The time of a report whose suites have the `timestamp` values `stamps`, in
    /// document order (§2.5): one that cannot be read decides, else the earliest.
    pub fn of(stamps: &[String]) -> Self {
        let mut earliest: Option<i64> = None;
        for stamp in stamps {
            match crate::calendar::parse_timestamp(stamp) {
                Ok(at) => earliest = Some(earliest.map_or(at, |known| known.min(at))),
                Err(crate::calendar::TimestampProblem::NoZone) => {
                    return Self::NoZone(stamp.clone());
                }
                Err(crate::calendar::TimestampProblem::Malformed) => {
                    return Self::Malformed(stamp.clone());
                }
            }
        }
        earliest.map_or(Self::Absent, Self::At)
    }
}

/// A report read by §2.4: its test cases, and when it was made (§2.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Titled {
    pub cases: Vec<TitledCase>,
    pub time: ReportTime,
}

/// Read a report by §2.4: `file` optional, `classname` and the project read, and a
/// failure's `message` attribute before its text, and the time of §2.5. Every other
/// rule is [`read_mapped`]'s.
pub fn read_titled(
    bytes: &[u8],
    root: &Path,
    report_root: Option<&Path>,
) -> Result<Titled, JunitError> {
    let (cases, stamps) = parse(bytes, root, report_root, true)?;
    Ok(Titled {
        cases,
        time: ReportTime::of(&stamps),
    })
}

/// The test cases of a report, and the non-blank `timestamp` of each of its suites in
/// document order (§2.5). `titled` is a reading by §2.4.
fn parse(
    bytes: &[u8],
    root: &Path,
    report_root: Option<&Path>,
    titled: bool,
) -> Result<(Vec<TitledCase>, Vec<String>), JunitError> {
    let text = std::str::from_utf8(bytes).map_err(|err| JunitError::NotXml {
        reason: format!(
            "not valid UTF-8 (first invalid byte at offset {})",
            err.valid_up_to()
        ),
    })?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    if text.trim().is_empty() {
        return Err(JunitError::Empty);
    }

    let root = root.to_string_lossy().replace('\\', "/");
    let report_root = report_root.map(|path| path.to_string_lossy().replace('\\', "/"));
    let roots = Roots {
        root: resolve(&root),
        report_root: report_root.as_deref().and_then(resolve),
    };
    let line_of = |position: u64| {
        1 + text.as_bytes()[..position as usize]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count()
    };
    let not_xml = |position: u64, what: String| JunitError::NotXml {
        reason: format!("line {}: {what}", line_of(position)),
    };

    let mut reader = Reader::from_str(text);
    let mut cases: Vec<TitledCase> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    // The `hostname` of each open suite, innermost last (§2.4).
    let mut hosts: Vec<Option<String>> = Vec::new();
    // Of every suite, in document order (§2.5).
    let mut stamps: Vec<String> = Vec::new();
    let mut root_seen = false;
    // Of the `Open::Message` that is open.
    let mut text = String::new();
    loop {
        // Text never sits between this position and a tag's own `<`: it is an event
        // of its own, so this is where the next tag starts.
        let start = reader.buffer_position();
        let event = reader
            .read_event()
            .map_err(|err| not_xml(reader.error_position(), err.to_string()))?;
        let (element, closes_at_once) = match event {
            Event::Start(element) => (element, false),
            Event::Empty(element) => (element, true),
            Event::End(_) => {
                match open.pop() {
                    Some(Open::Message) => {
                        let said = text.trim();
                        if let (false, Some(case)) = (said.is_empty(), cases.last_mut())
                            && !(titled && case.message.is_some())
                        {
                            case.message = Some(said.to_owned());
                        }
                        text.clear();
                    }
                    Some(Open::Suite) => {
                        hosts.pop();
                    }
                    _ => {}
                }
                continue;
            }
            Event::Eof => {
                if !open.is_empty() {
                    return Err(not_xml(
                        start,
                        "the report ends with an element open".into(),
                    ));
                }
                if !root_seen {
                    return Err(not_xml(start, "there is no element in the report".into()));
                }
                return Ok((cases, stamps));
            }
            // A DOCTYPE is skipped and nothing in it is resolved (§6).
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_) => continue,
            Event::Text(ref content) if open.is_empty() => {
                if content.bytes().all(|byte| byte.is_ascii_whitespace()) {
                    continue;
                }
                return Err(not_xml(start, "text outside the root element".into()));
            }
            Event::CData(_) | Event::GeneralRef(_) if open.is_empty() => {
                return Err(not_xml(start, "text outside the root element".into()));
            }
            // No other element's text is ever read (§2.1).
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)
                if open.last() != Some(&Open::Message) =>
            {
                continue;
            }
            Event::Text(content) => {
                append(&mut text, &content.xml_content(XmlVersion::Implicit1_0));
                continue;
            }
            Event::CData(content) => {
                append(&mut text, &content.xml_content(XmlVersion::Implicit1_0));
                continue;
            }
            Event::GeneralRef(reference) => {
                append(&mut text, &reference_text(&reference));
                continue;
            }
        };

        let attributes = attributes_of(&element).map_err(|reason| not_xml(start, reason))?;
        let name = element.name();
        let tag: &str = name.as_ref();
        let frame = match open.last() {
            None if root_seen => {
                return Err(not_xml(start, "a second root element".into()));
            }
            None => {
                root_seen = true;
                if tag != "testsuites" && tag != "testsuite" {
                    return Err(JunitError::WrongRoot {
                        found: tag.to_owned(),
                    });
                }
                Open::Suite
            }
            Some(Open::Suite) => match tag {
                "testsuites" | "testsuite" => Open::Suite,
                "testcase" => {
                    let project = hosts.iter().rev().find_map(Clone::clone);
                    cases.push(test_case(
                        &attributes,
                        &roots,
                        line_of(start),
                        titled,
                        project,
                    )?);
                    Open::Case
                }
                _ => Open::Ignored,
            },
            Some(Open::Case) => {
                let outcome = match tag {
                    "failure" => Some(Outcome::Failure),
                    "error" => Some(Outcome::Error),
                    "skipped" => Some(Outcome::Skipped),
                    _ => None,
                };
                match (outcome, cases.last_mut()) {
                    (Some(outcome), Some(case)) if outcome > case.outcome => {
                        case.outcome = outcome;
                        let attribute = |key: &str| {
                            attributes
                                .iter()
                                .find(|(name, value)| name == key && !value.trim().is_empty())
                                .map(|(_, value)| value.as_str())
                        };
                        case.failure_type = attribute("type").map(str::to_owned);
                        case.message = attribute("message").map(|said| {
                            let mut bounded = String::new();
                            append(&mut bounded, said.trim());
                            bounded
                        });
                        Open::Message
                    }
                    _ => Open::Ignored,
                }
            }
            Some(Open::Message | Open::Ignored) => Open::Ignored,
        };
        if frame == Open::Suite
            && let Some((_, stamp)) = attributes
                .iter()
                .find(|(key, value)| key == "timestamp" && !value.trim().is_empty())
        {
            stamps.push(stamp.trim().to_owned());
        }
        if !closes_at_once {
            if frame == Open::Suite {
                hosts.push(
                    attributes
                        .iter()
                        .find(|(key, value)| key == "hostname" && !value.trim().is_empty())
                        .map(|(_, value)| value.clone()),
                );
            }
            open.push(frame);
        }
    }
}

/// Every attribute of `element`, decoded. Done for all elements, read or not: this
/// is where a malformed attribute or an unknown entity shows (§6).
fn attributes_of(element: &BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    element
        .attributes()
        .map(|attribute| {
            let attribute = attribute.map_err(|err| err.to_string())?;
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|err| err.to_string())?;
            let key: &str = attribute.key.as_ref();
            Ok((key.to_owned(), value.into_owned()))
        })
        .collect()
}

/// A `<testcase>` from its attributes, with the outcome its children have yet to set.
/// `file` is required unless `titled` (§2.4).
fn test_case(
    attributes: &[(String, String)],
    roots: &Roots<'_>,
    line: usize,
    titled: bool,
    project: Option<String>,
) -> Result<TitledCase, JunitError> {
    let value = |key: &str| {
        attributes
            .iter()
            .find(|(name, value)| name == key && !value.is_empty())
            .map(|(_, value)| value.as_str())
    };
    let name = value("name").ok_or(JunitError::NoName { line })?;
    let no_file = || JunitError::NoFile {
        name: name.to_owned(),
        line,
    };
    let file = match value("file") {
        None if titled => None,
        None => return Err(no_file()),
        Some(raw) => {
            let file = without_suffix(raw, name);
            if file.is_empty() {
                if titled {
                    None
                } else {
                    return Err(no_file());
                }
            } else {
                Some(
                    normalise(file, roots).ok_or_else(|| JunitError::OutsideRoot {
                        name: name.to_owned(),
                        file: raw.to_owned(),
                    })?,
                )
            }
        }
    };
    Ok(TitledCase {
        name: name.to_owned(),
        file,
        classname: titled
            .then(|| value("classname").map(str::to_owned))
            .flatten(),
        project: if titled { project } else { None },
        outcome: Outcome::Passed,
        failure_type: None,
        message: None,
    })
}

/// `more` added to `text`, up to [`MESSAGE_LIMIT`] characters in all.
fn append(text: &mut String, more: &str) {
    let room = MESSAGE_LIMIT.saturating_sub(text.chars().count());
    text.extend(more.chars().take(room));
}

/// What a reference in a message stands for. Never an error, because a message is
/// only ever shown, and never looked up in a DTD: anything else stays as written (§6).
fn reference_text(reference: &BytesRef<'_>) -> String {
    let name = reference.xml_content(XmlVersion::Implicit1_0);
    match reference.resolve_char_ref() {
        Ok(Some(character)) => character.to_string(),
        _ => match resolve_predefined_entity(&name) {
            Some(resolved) => resolved.to_owned(),
            None => format!("&{name};"),
        },
    }
}

/// `file` without `::<name>` at its end, and otherwise as it is (§3 step 1, D-6).
fn without_suffix<'a>(file: &'a str, name: &str) -> &'a str {
    file.strip_suffix(name)
        .and_then(|rest| rest.strip_suffix("::"))
        .unwrap_or(file)
}

/// The segments of the project root, and of the root the runner saw, if it was another.
struct Roots<'a> {
    root: Option<Vec<&'a str>>,
    report_root: Option<Vec<&'a str>>,
}

/// `file` relative to the root, or `None` if it is not inside it (§3 steps 2 to 4).
fn normalise(file: &str, roots: &Roots<'_>) -> Option<String> {
    let file = file.replace('\\', "/");
    let segments = resolve(&file)?;
    let under = |root: &Option<Vec<&str>>| -> Option<usize> {
        let root = root.as_ref()?;
        segments.starts_with(root).then_some(root.len())
    };
    let relative = if is_absolute(&file) {
        // A path under the runner's root is under the project's (§3.1).
        let prefix = under(&roots.report_root).or_else(|| under(&roots.root))?;
        &segments[prefix..]
    } else {
        segments.as_slice()
    };
    if relative.is_empty() {
        return None;
    }
    Some(relative.join("/"))
}

/// Starts with `/`, or with a drive such as `C:/`.
fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
        || matches!(path.as_bytes(), [letter, b':', b'/', ..] if letter.is_ascii_alphabetic())
}

/// The segments of a `/`-separated path, by its text alone. `None` if a `..` climbs
/// above where the path starts.
fn resolve(path: &str) -> Option<Vec<&str>> {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            _ => segments.push(segment),
        }
    }
    Some(segments)
}

/// The id tokens of a test's name (§4.2).
fn criterion(name: &str) -> Criterion {
    let mut found = ids(name);
    match found.len() {
        0 => Criterion::None,
        1 => Criterion::One(found.remove(0)),
        _ => Criterion::Several(found),
    }
}

/// Every distinct id the token rule (§4, §4.1) finds in `text`, written `AC<n>`,
/// `AC<n>.R<m>` or `AC<n>.T<m>`, in the order first found. The longest token wins
/// (D-12): `test_ac2_r3` gives `AC2.R3` alone.
pub fn ids(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if let Some((id, _)) = token_at(&chars, start)
            && !found.contains(&id)
        {
            found.push(id);
        }
    }
    found
}

/// Every distinct test case id of a test plan in `name`, `T<n>` as its number, in the
/// order first found (§4.3). The characters of a criterion, case or transition token
/// hold none (D-12): `AC2.T3` names no test case. Neither do those of `ticket` where
/// it is a token (§4.4): the ticket `T2-5` names no `T2`.
pub fn test_case_ids(name: &str, ticket: &str) -> Vec<u64> {
    let chars: Vec<char> = name.chars().collect();
    let ticket: Vec<char> = ticket.chars().collect();
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if let Some((_, end)) = token_at(&chars, start) {
            start = end;
            continue;
        }
        let end = start + ticket.len();
        if !ticket.is_empty()
            && chars[start..].starts_with(&ticket)
            && boundary(start.checked_sub(1).and_then(|before| chars.get(before)))
            && boundary(chars.get(end))
        {
            start = end;
            continue;
        }
        if chars[start] == 'T'
            && boundary(start.checked_sub(1).and_then(|before| chars.get(before)))
            && let Some((digits, rest)) = number(&chars[start + 1..])
            && boundary(rest.first())
            && let Ok(id) = digits.parse::<u64>()
        {
            if !found.contains(&id) {
                found.push(id);
            }
            start += 1 + digits.len();
            continue;
        }
        start += 1;
    }
    found
}

/// Whether `name` names `ticket`, exactly and case-sensitively, as a whole token (§4.4).
pub fn names_ticket(name: &str, ticket: &str) -> bool {
    if ticket.is_empty() {
        return false;
    }
    name.match_indices(ticket).any(|(at, _)| {
        boundary(name[..at].chars().next_back().as_ref())
            && boundary(name[at + ticket.len()..].chars().next().as_ref())
    })
}

/// What the last bracket of `name` holds: from its last `[` to the first `]` after it
/// (§4.4). `None` when there is no such bracket.
pub fn last_bracket(name: &str) -> Option<&str> {
    let open = name.rfind('[')?;
    let inside = &name[open + 1..];
    inside.find(']').map(|close| &inside[..close])
}

/// Whether a character, or the start or end of the text, separates tokens (§4): not a
/// letter or a digit.
fn boundary(c: Option<&char>) -> bool {
    c.is_none_or(|c| !c.is_alphanumeric())
}

/// Every distinct criterion the token rule finds in `text`, written `AC<n>`, in the
/// order first found: [`ids`] with a case or a transition read as its criterion. The
/// rule is the same for a test's name and for any other text, such as a whole test
/// file, and gives what it gave before 1.3.0.
pub fn criterion_ids(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for id in ids(text) {
        let criterion = criterion_of(&id).to_owned();
        if !found.contains(&criterion) {
            found.push(criterion);
        }
    }
    found
}

/// The criterion of an id: `AC2` for `AC2.R3`, and for `AC2` itself.
pub fn criterion_of(id: &str) -> &str {
    id.split_once('.').map_or(id, |(criterion, _)| criterion)
}

/// The id of the token starting at `start`, if there is one, and where it ends: a case
/// or a transition when one starts there (§4.1), else a criterion (§4).
fn token_at(chars: &[char], start: usize) -> Option<(String, usize)> {
    if !boundary(start.checked_sub(1).and_then(|before| chars.get(before))) {
        return None;
    }
    let rest = chars.get(start..)?;
    let [a, c, rest @ ..] = rest else {
        return None;
    };
    if !a.eq_ignore_ascii_case(&'a') || !c.eq_ignore_ascii_case(&'c') {
        return None;
    }
    let rest = match rest {
        ['_' | '-', rest @ ..] => rest,
        _ => rest,
    };
    let (criterion, rest) = number(rest)?;
    if let ['.' | '_' | '-', kind @ ('r' | 'R' | 't' | 'T'), after @ ..] = rest
        && let Some((case, after)) = number(after)
        && boundary(after.first())
    {
        let kind = kind.to_ascii_uppercase();
        return Some((
            format!("AC{criterion}.{kind}{case}"),
            chars.len() - after.len(),
        ));
    }
    boundary(rest.first()).then(|| (format!("AC{criterion}"), chars.len() - rest.len()))
}

/// The digits `chars` starts with, when they are a number with no leading zero, and
/// what follows them.
fn number(chars: &[char]) -> Option<(String, &[char])> {
    let length = chars.iter().take_while(|c| c.is_ascii_digit()).count();
    let (digits, rest) = chars.split_at(length);
    matches!(digits.first(), Some('1'..='9')).then(|| (digits.iter().collect(), rest))
}
