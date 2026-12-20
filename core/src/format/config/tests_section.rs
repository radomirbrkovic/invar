//! The `tests` section of `invar.yaml` (contract §3.11, D-28, D-30).
//!
//! The section is read leniently: whatever YAML it holds, the rest of the config still
//! loads. A section that breaks §3.11 is **unusable**, never invalid: its problems are kept
//! for the test-plan commands, which refuse on them, and every other command sees them as
//! warnings (D-30). Before 2.13.0 `tests` was an unknown key whose value was never
//! validated, so a file holding any `tests` value was valid, and stays valid.

use std::fmt;

use serde::Deserialize;
use serde::de::{self, MapAccess, SeqAccess, Visitor};

use super::{TestsConfig, dir_problem};

/// The `tests` section as read: absent, usable, or unusable with every problem in it.
pub type TestsSection = Option<Result<TestsConfig, Vec<String>>>;

/// Any YAML value, kept only as far as §3.11 needs to judge it. A number, a boolean or
/// another scalar where a string is expected is a problem of the section, not a failure
/// of the file.
#[derive(Debug, Default)]
pub(super) enum Loose {
    /// Null, or an empty value: the same as absent (§4, D-3).
    #[default]
    Null,
    Text(String),
    /// A scalar that is not a string, named for the message: `a number`, `a boolean`.
    Other(&'static str),
    List(Vec<Loose>),
    /// In document order. A key that is not a string is kept as `None`.
    Map(Vec<(Option<String>, Loose)>),
}

impl<'de> Deserialize<'de> for Loose {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(LooseVisitor)
    }
}

struct LooseVisitor;

impl<'de> Visitor<'de> for LooseVisitor {
    type Value = Loose;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any YAML value")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Loose, E> {
        Ok(Loose::Other("a boolean"))
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Loose, E> {
        Ok(Loose::Other("a number"))
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Loose, E> {
        Ok(Loose::Other("a number"))
    }

    fn visit_i128<E: de::Error>(self, _: i128) -> Result<Loose, E> {
        Ok(Loose::Other("a number"))
    }

    fn visit_u128<E: de::Error>(self, _: u128) -> Result<Loose, E> {
        Ok(Loose::Other("a number"))
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Loose, E> {
        Ok(Loose::Other("a number"))
    }

    fn visit_char<E: de::Error>(self, value: char) -> Result<Loose, E> {
        Ok(Loose::Text(value.to_string()))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Loose, E> {
        Ok(Loose::Text(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Loose, E> {
        Ok(Loose::Text(value))
    }

    fn visit_bytes<E: de::Error>(self, _: &[u8]) -> Result<Loose, E> {
        Ok(Loose::Other("binary data"))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Loose, E> {
        Ok(Loose::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Loose, E> {
        Ok(Loose::Null)
    }

    fn visit_some<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Loose, D::Error> {
        Loose::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Loose, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element()? {
            values.push(value);
        }
        Ok(Loose::List(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Loose, A::Error> {
        let mut entries = Vec::new();
        while let Some((key, value)) = map.next_entry::<Loose, Loose>()? {
            let key = match key {
                Loose::Text(key) => Some(key),
                _ => None,
            };
            entries.push((key, value));
        }
        Ok(Loose::Map(entries))
    }
}

/// The keys §3.11 defines, in the order the contract lists them.
const KEYS: [&str; 5] = ["dir", "types", "areas", "levels", "run"];

/// Read the section. `None`: absent, null, or a mapping in which every key is empty
/// (§3.11, D-3). Unknown keys inside it are added to `unknown` as `tests.<key>`, for the
/// warnings every other section gives (§6); they do not make the section unusable.
pub(super) fn read(raw: Option<Loose>, unknown: &mut Vec<String>) -> TestsSection {
    let entries = match raw? {
        Loose::Null => return None,
        Loose::Map(entries) => entries,
        Loose::Text(_) | Loose::Other(_) | Loose::List(_) => {
            return Some(Err(vec![
                "`tests` must be a mapping of `dir`, `types`, `areas`, `levels` and `run`"
                    .to_owned(),
            ]));
        }
    };

    let mut problems = Vec::new();
    let mut known: [Option<Loose>; 5] = Default::default();
    let mut anything = false;
    for (key, value) in entries {
        match key {
            None => {
                anything = true;
                problems.push("`tests` has a key that is not a string".to_owned());
            }
            Some(key) => match KEYS.iter().position(|known| *known == key) {
                Some(index) => {
                    if !matches!(value, Loose::Null) {
                        anything = true;
                        known[index] = Some(value);
                    }
                }
                None => {
                    anything = true;
                    unknown.push(format!("tests.{key}"));
                }
            },
        }
    }
    if !anything {
        return None;
    }

    let [dir, types, areas, levels, run] = known;
    let dir = text_dir(dir, &mut problems);
    let types = closed_list("tests.types", "[ui, api]", types, &mut problems);
    let areas = closed_list("tests.areas", "[orders, checkout]", areas, &mut problems);
    let levels = closed_list("tests.levels", "[smoke, regression]", levels, &mut problems);
    let run = closed_list("tests.run", "[ci, nightly]", run, &mut problems);

    if !problems.is_empty() {
        return Some(Err(problems));
    }
    Some(Ok(TestsConfig {
        dir: dir.unwrap_or_default(),
        types,
        areas,
        levels,
        run,
    }))
}

/// `tests.dir`, with the rules of `acceptance.dir` (§3.6).
fn text_dir(raw: Option<Loose>, problems: &mut Vec<String>) -> Option<String> {
    match raw {
        None => {
            problems.push(
                "`tests.dir` is required: the directory new tests go in, relative to the \
                 project root"
                    .to_owned(),
            );
            None
        }
        Some(Loose::Text(dir)) => {
            if let Some(reason) = dir_problem(&dir) {
                problems.push(format!(
                    "`tests.dir` must be a path relative to the project root, found {dir:?}: \
                     {reason}"
                ));
            }
            Some(dir)
        }
        Some(other) => {
            problems.push(format!(
                "`tests.dir` must be a path relative to the project root, found {}",
                kind(&other)
            ));
            None
        }
    }
}

/// One closed list (§3.11): required, a list and not a string, at least one value, each
/// of letters, digits, `.`, `_` and `-` starting with a letter or a digit, and no value
/// twice, compared exactly.
fn closed_list(
    key: &str,
    example: &str,
    raw: Option<Loose>,
    problems: &mut Vec<String>,
) -> Vec<String> {
    let items = match raw {
        None => {
            problems.push(format!(
                "`{key}` is required: the closed list of values a test plan may use, such as \
                 `{example}`"
            ));
            return Vec::new();
        }
        Some(Loose::Text(_)) => {
            problems.push(format!(
                "`{key}` must be a list of values, such as `{example}`; a single string is not \
                 one, and is never split"
            ));
            return Vec::new();
        }
        Some(Loose::List(items)) => items,
        Some(other) => {
            problems.push(format!(
                "`{key}` must be a list of values, such as `{example}`, found {}",
                kind(&other)
            ));
            return Vec::new();
        }
    };
    if items.is_empty() {
        problems.push(format!(
            "`{key}` must have at least one value, such as `{example}`"
        ));
    }
    let mut values: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        let Loose::Text(value) = item else {
            problems.push(format!(
                "`{key}` holds {}, where a value is a string",
                kind(&item)
            ));
            continue;
        };
        if !is_list_value(&value) {
            problems.push(format!(
                "`{key}` has {value:?}, which is not a value: a value starts with a letter or a \
                 digit and holds only letters, digits, `.`, `_` and `-`"
            ));
        } else if values.contains(&value) {
            problems.push(format!("`{key}` has {value:?} twice"));
        }
        values.push(value);
    }
    values
}

/// `^[A-Za-z0-9][A-Za-z0-9._-]*$` (§3.11).
fn is_list_value(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// What a value is, for a message.
fn kind(value: &Loose) -> &'static str {
    match value {
        Loose::Null => "nothing",
        Loose::Text(_) => "a string",
        Loose::Other(kind) => kind,
        Loose::List(_) => "a list",
        Loose::Map(_) => "a mapping",
    }
}
