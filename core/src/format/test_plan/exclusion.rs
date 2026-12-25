//! The kind a `-` row's reason starts with (test-plan.md §6.5, *from 1.6.0*, D-30): one of a
//! closed list, a colon, whitespace, then why in words. The rules that need the stored Plan
//! or the test plan's status are `invar test-plan validate`'s; this reads a reason alone.

use crate::format::plan::says_something;

/// The kinds of exclusion, in the order the contract lists them and `approve` counts them.
pub const KINDS: [&str; 5] = [
    "locked-acceptance",
    "lower-level",
    "not-reachable",
    "no-environment",
    "accepted-risk",
];

/// The kind that claims the application's locked acceptance tests cover the ids.
pub const LOCKED_ACCEPTANCE: &str = "locked-acceptance";

/// The kind that accepts a risk: the tester's alone (§14, D-33).
pub(crate) const ACCEPTED_RISK: &str = "accepted-risk";

/// What is wrong with a reason's kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KindProblem {
    /// The reason does not start with `<word>:`.
    NoKind,
    /// It starts with `<word>:`, and the word is not one of [`KINDS`], as written.
    Unknown(String),
    /// A kind, and no content after it: nothing, or a placeholder.
    NoText(&'static str),
}

/// The kind of `reason`, the `test` cell of a row with id `-`, when it has one of the list
/// and says something after it.
pub fn kind_of(reason: &str) -> Result<&'static str, KindProblem> {
    let reason = reason.trim();
    let Some((word, rest)) = reason.split_once(':') else {
        return Err(KindProblem::NoKind);
    };
    // A kind is one word: `covered by the tests: …` has no kind, and `later:` has one that
    // is not on the list.
    if word.is_empty() || word.contains(char::is_whitespace) {
        return Err(KindProblem::NoKind);
    }
    let Some(kind) = KINDS.iter().find(|kind| **kind == word) else {
        return Err(KindProblem::Unknown(word.to_owned()));
    };
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) || !says_something(rest) {
        return Err(KindProblem::NoText(kind));
    }
    Ok(kind)
}

/// Every row with id `-` whose reason is of the kind `accepted-risk`, in `text`, a whole
/// test plan or a fragment of one, each as its cells trimmed and joined by `|`, so that
/// realigning a table changes nothing. Read line by line, without the rest of §6, so that
/// the guard can read a file or a fragment that breaks a rule (§14, D-33).
pub fn accepted_risks(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let inner = line.strip_prefix('|')?;
            let inner = inner.strip_suffix('|').unwrap_or(inner);
            let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
            let excluded = cells.first() == Some(&"-");
            let risk = cells.iter().skip(1).any(|cell| {
                cell.strip_prefix(ACCEPTED_RISK)
                    .is_some_and(|r| r.starts_with(':'))
            });
            (excluded && risk).then(|| cells.join("|"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_of_the_list_then_text_is_read() {
        assert_eq!(
            kind_of("lower-level: the request tests cover it"),
            Ok("lower-level")
        );
        assert_eq!(
            kind_of("  accepted-risk:  two internal users "),
            Ok("accepted-risk")
        );
        for kind in KINDS {
            assert_eq!(kind_of(&format!("{kind}: why")), Ok(kind));
        }
    }

    #[test]
    fn no_kind_an_unknown_one_and_no_text_are_told_apart() {
        assert_eq!(kind_of("later"), Err(KindProblem::NoKind));
        assert_eq!(
            kind_of("covered by the developer's locked acceptance tests: another team"),
            Err(KindProblem::NoKind)
        );
        assert_eq!(kind_of(": why"), Err(KindProblem::NoKind));
        assert_eq!(
            kind_of("later: soon"),
            Err(KindProblem::Unknown("later".into()))
        );
        assert_eq!(
            kind_of("Lower-level: the request tests"),
            Err(KindProblem::Unknown("Lower-level".into()))
        );
        assert_eq!(
            kind_of("lower-level:"),
            Err(KindProblem::NoText("lower-level"))
        );
        assert_eq!(
            kind_of("lower-level: -"),
            Err(KindProblem::NoText("lower-level"))
        );
        assert_eq!(
            kind_of("accepted-risk: tbd"),
            Err(KindProblem::NoText("accepted-risk"))
        );
        assert_eq!(
            kind_of("accepted-risk:two users"),
            Err(KindProblem::NoText("accepted-risk"))
        );
    }

    #[test]
    fn accepted_risk_rows_are_found_in_a_file_or_a_fragment_whatever_the_padding() {
        let text = "## Test cases\n\n| id | covers | type | area | level | test | run |\n\
                    |----|--------|------|------|-------|------|-----|\n\
                    | T1 | AC1    | ui   | orders | smoke | new | ci |\n\
                    | -  | AC2    |      |      |       | accepted-risk: two users |     |\n\
                    | -  | AC3    |      |      |       | lower-level: unit tests |     |\n\
                    | T2 | -      |      |      |       | removed: accepted-risk: no |     |\n";
        assert_eq!(
            accepted_risks(text),
            vec!["-|AC2||||accepted-risk: two users|"]
        );
        assert_eq!(
            accepted_risks("| - | AC2 | | | | accepted-risk: two users | |"),
            accepted_risks(text)
        );
        assert!(accepted_risks("| - | AC2 | | | | accepted-risks are fine | |").is_empty());
    }
}
