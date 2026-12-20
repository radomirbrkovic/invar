//! Where a test plan's Plan was read: the four `Source-` values, in the test plan's
//! header and in `source.ref` beside it (`test-plan.md` §5, §13.2).

use crate::diagnostics::Diagnostics;
use crate::digest;
use crate::format::header::{is_digest, is_lower_hex};

pub const REPOSITORY: &str = "Source-repository";
pub const PR: &str = "Source-pr";
pub const COMMIT: &str = "Source-commit";
pub const CHECKSUM: &str = "Source-checksum";

/// The four keys, in the order the approval digest and `source.ref` write them (§5.2,
/// §13.2).
pub const KEYS: [&str; 4] = [REPOSITORY, PR, COMMIT, CHECKSUM];

/// The application repository, the pull request, its head commit, and the Plan's
/// `Approved-checksum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub repository: String,
    pub pr: String,
    pub commit: String,
    pub checksum: String,
}

impl Source {
    /// The values in the order of [`KEYS`].
    pub fn values(&self) -> [&str; 4] {
        [&self.repository, &self.pr, &self.commit, &self.checksum]
    }

    /// The four lines, each `<key>: <value>` and `\n`: what the approval digest starts
    /// with (§5.2), and the whole of `source.ref` (§13.2).
    pub fn lines(&self) -> String {
        KEYS.iter()
            .zip(self.values())
            .map(|(key, value)| format!("{key}: {value}\n"))
            .collect()
    }
}

/// What is wrong with `value` as the value of the `Source-` key `key`, if anything.
pub fn value_problem(key: &str, value: &str) -> Option<String> {
    let (valid, rule) = match key {
        REPOSITORY => (
            is_repository(value),
            "the application repository as `<owner>/<repo>`, such as `example/shop`",
        ),
        PR => (
            is_pr(value),
            "the pull request's number: a positive integer with no leading zero",
        ),
        COMMIT => (
            is_lower_hex(value, 40) || is_lower_hex(value, 64),
            "the pull request's head commit, in full: 40 or 64 lowercase hex digits",
        ),
        CHECKSUM => (
            is_digest(value),
            "the Plan's `Approved-checksum`: `sha256:` followed by 64 lowercase hex digits",
        ),
        _ => return None,
    };
    (!valid).then(|| format!("`{key}` must be {rule}; found `{value}`"))
}

/// `^[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9._-]+$`, the repository part not `.` or `..`.
pub fn is_repository(value: &str) -> bool {
    let Some((owner, repo)) = value.split_once('/') else {
        return false;
    };
    let mut owner_chars = owner.chars();
    owner_chars
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        && owner_chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
        && !repo.is_empty()
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && repo != "."
        && repo != ".."
}

/// A positive integer with no leading zero.
pub fn is_pr(value: &str) -> bool {
    !value.is_empty() && !value.starts_with('0') && value.bytes().all(|b| b.is_ascii_digit())
}

// --- source.ref ----------------------------------------------------------------

/// Read `source.ref` (§13.2): after canonicalization, exactly the four lines in order,
/// `<key>: <value>`, each value by its rule. Every problem is reported, each at its
/// line.
pub fn parse_ref(text: &str) -> Result<Source, Diagnostics> {
    let canonical = digest::canonicalize(text);
    let mut found = Diagnostics::new();
    let mut values: [Option<String>; 4] = Default::default();
    let lines: Vec<&str> = canonical.lines().collect();

    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        let Some(expected) = KEYS.get(index) else {
            found.at(
                number,
                "nothing may follow `Source-checksum`: source.ref is exactly four lines \
                 (test-plan.md §13.2)",
            );
            continue;
        };
        if line.trim().is_empty() {
            found.at(
                number,
                format!(
                    "a blank line where `{expected}` belongs: source.ref is four lines with \
                     nothing between them (test-plan.md §13.2)"
                ),
            );
            continue;
        }
        if line.starts_with('#') {
            found.at(
                number,
                format!(
                    "a comment where `{expected}` belongs: source.ref holds no comments \
                     (test-plan.md §13.2)"
                ),
            );
            continue;
        }
        let Some((key, value)) = line.split_once(": ") else {
            found.at(
                number,
                format!("`{line}` is not `{expected}: <value>`, with one space after the colon"),
            );
            continue;
        };
        if key != *expected {
            let message = match KEYS.iter().position(|known| *known == key) {
                Some(at) if values[at].is_some() => {
                    format!("`{key}` appears twice; source.ref holds each key once")
                }
                Some(_) => format!(
                    "`{key}` is out of order: line {number} is `{expected}`, and the four keys \
                     come in the order {} (test-plan.md §13.2)",
                    KEYS.map(|key| format!("`{key}`")).join(", ")
                ),
                None => format!(
                    "`{key}` is not a key of source.ref; line {number} is `{expected}` \
                     (test-plan.md §13.2)"
                ),
            };
            found.at(number, message);
            continue;
        }
        if let Some(problem) = value_problem(key, value) {
            found.at(number, problem);
            continue;
        }
        values[index] = Some(value.to_owned());
    }
    for (index, key) in KEYS.iter().enumerate() {
        if index >= lines.len() {
            found.general(format!(
                "source.ref has no `{key}` line; it is exactly the four lines {} \
                 (test-plan.md §13.2)",
                KEYS.map(|key| format!("`{key}`")).join(", ")
            ));
        }
    }
    let [Some(repository), Some(pr), Some(commit), Some(checksum)] = values else {
        return Err(found);
    };
    found.finish(Source {
        repository,
        pr,
        commit,
        checksum,
    })
}
