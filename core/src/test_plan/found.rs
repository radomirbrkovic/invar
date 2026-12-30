//! Where each test case's test is written: a line of a file that carries its title
//! (`test-plan-render.md` §5.3).
//!
//! A text search, by the rules `results` matches a report's name with (`test-plan.md`
//! §15 step 3, `test-results.md` §4.3, §4.4): no test framework is parsed, so it works
//! for any language. A line is a **title** when it names the ticket, exactly one test
//! case id, and its last bracket holds valid covers; any other line is not read. A title
//! is a row's when `results` would count a test of that name for the row.

use std::fs;
use std::path::{Path, PathBuf};

use crate::format::junit::{last_bracket, names_ticket, test_case_ids};
use crate::format::test_plan::{Row, RowId, parse_covers};
use crate::format::values::is_ticket;

use super::results::claim;

/// Files larger than this are not read (§5.3): a test file is far smaller, and a render
/// runs on every change a viewer watches.
pub const MAX_BYTES: u64 = 1024 * 1024;

/// A line that carries a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Relative to the root, with `/`.
    pub path: String,
    /// 1-based.
    pub line: usize,
}

/// What the search found: the titles of each test case row, and what it says of the
/// titles no row counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub rows: Vec<(u64, Vec<Place>)>,
    pub notes: Vec<String>,
}

impl Found {
    /// The places of the row `T<id>`.
    pub fn of(&self, id: u64) -> &[Place] {
        self.rows
            .iter()
            .find(|(row, _)| *row == id)
            .map_or(&[], |(_, places)| places.as_slice())
    }
}

/// Search the files under `dir` (relative to `root`, when there is one) and every file a
/// row's `test` cell names, for the titles of `ticket`'s rows.
pub fn search(root: &Path, dir: Option<&str>, ticket: &str, rows: &[Row]) -> Found {
    let mut files: Vec<String> = Vec::new();
    if let Some(dir) = dir {
        walk(root, &root.join(dir), &mut files);
    }
    for row in rows {
        if let Some(path) = row.extends()
            && !files.iter().any(|known| known == path)
            && is_plain_file(&root.join(path))
        {
            files.push(path.to_owned());
        }
    }
    files.sort();
    files.dedup();

    let mut found = Found {
        rows: rows
            .iter()
            .filter_map(|row| match row.id {
                RowId::Test(id) => Some((id, Vec::new())),
                _ => None,
            })
            .collect(),
        notes: Vec::new(),
    };
    for file in &files {
        let Some(text) = read(&root.join(file)) else {
            continue;
        };
        if !text.contains(ticket) {
            continue;
        }
        for (index, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !names_ticket(line, ticket) {
                continue;
            }
            let [id] = test_case_ids(line, ticket)[..] else {
                continue;
            };
            if last_bracket(line)
                .and_then(|inside| parse_covers(inside).ok())
                .is_none()
            {
                continue;
            }
            let place = Place {
                path: file.clone(),
                line: index + 1,
            };
            match claim(ticket, rows, id, line) {
                Ok(()) => {
                    if let Some((_, places)) = found.rows.iter_mut().find(|(row, _)| *row == id) {
                        places.push(place);
                    }
                }
                Err(why) => found.notes.push(format!(
                    "{}:{}: the title there {why}",
                    place.path, place.line
                )),
            }
        }
    }
    found
}

/// The longest title [`naming_a_test_case`] gives, in characters: a line of a generated
/// file can be a whole file.
const SHOWN: usize = 200;

/// A line that has a test case id of a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub place: Place,
    /// The line from the ticket to its last bracket, or from the test case id to the covers
    /// when the ticket is not on the line.
    pub text: String,
}

/// Every line of the files under `dir` that has a `T<n>` of `ticket`, whatever test plan it
/// was written for (`test-plan.md` §13.3 step 5): the line names the ticket, or, in a file
/// that names it, the line has valid covers in a bracket, as in `describe('SHOP-214', …)`
/// with `test('T2: … [AC1.R2]', …)` inside.
///
/// It says too much rather than too little, unlike [`search`]: what it misses, nobody is
/// warned of, and a new test plan can overwrite it.
pub fn naming_a_test_case(root: &Path, dir: &str, ticket: &str) -> Vec<Title> {
    let mut titles = Vec::new();
    for (path, text) in naming(root, dir, ticket) {
        for (index, line) in text.lines().enumerate() {
            if test_case_ids(line, ticket).is_empty() {
                continue;
            }
            let text = if names_ticket(line, ticket) {
                title_in(line, ticket)
            } else if let Some(end) = end_of_covers(line)
                && !is_of_another_ticket(line, ticket)
            {
                shortened(line[start_of_id(line, ticket).min(end)..end].trim())
            } else {
                continue;
            };
            titles.push(Title {
                place: Place {
                    path: path.clone(),
                    line: index + 1,
                },
                text,
            });
        }
    }
    titles
}

/// The files under `dir`, relative to `root`, that name `ticket`.
pub fn files_naming(root: &Path, dir: &str, ticket: &str) -> Vec<String> {
    naming(root, dir, ticket).map(|(path, _)| path).collect()
}

fn naming<'a>(
    root: &'a Path,
    dir: &str,
    ticket: &'a str,
) -> impl Iterator<Item = (String, String)> + 'a {
    let mut files = Vec::new();
    walk(root, &root.join(dir), &mut files);
    files.into_iter().filter_map(move |path| {
        let text = read(&root.join(&path))?;
        names_ticket(&text, ticket).then_some((path, text))
    })
}

fn title_in(line: &str, ticket: &str) -> String {
    let start = line
        .match_indices(ticket)
        .map(|(at, _)| at)
        .find(|at| names_ticket(&line[*at..], ticket))
        .unwrap_or(0);
    let from = &line[start..];
    let end = from.rfind(']').map_or(from.len(), |at| at + 1);
    shortened(from[..end].trim())
}

/// Where the last bracket of valid covers on `line` ends. Not only the line's last bracket:
/// after a title, `{ tag: ['@ci'] }` has one too.
fn end_of_covers(line: &str) -> Option<usize> {
    line.match_indices('[')
        .filter_map(|(open, _)| {
            let close = open + line[open..].find(']')?;
            parse_covers(&line[open + 1..close]).ok()?;
            Some(close + 1)
        })
        .next_back()
}

/// Where the first test case id of `line` starts; 0 when it has none.
fn start_of_id(line: &str, ticket: &str) -> usize {
    line.match_indices('T')
        .map(|(at, _)| at)
        .find(|at| {
            let digits = line[at + 1..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            digits > 0 && !test_case_ids(&line[..at + 1 + digits], ticket).is_empty()
        })
        .unwrap_or(0)
}

/// Whether `line`, which does not name `ticket`, names another where a title has its
/// ticket: before the test case id. `UTF-8` and `SHA-256` have the form of a ticket id too,
/// so one of another project counts only directly before the id: `CART-7 T2: …`, and not
/// `UTF-8 names › T2: …`. One after the id is part of what the test shows.
fn is_of_another_ticket(line: &str, ticket: &str) -> bool {
    let project = |id: &str| id.split('-').next().map(str::to_owned);
    ticket_ids(line).into_iter().any(|(start, end)| {
        let rest = &line[end..];
        if !test_case_ids(&line[..start], ticket).is_empty()
            || test_case_ids(rest, ticket).is_empty()
        {
            return false;
        }
        let next = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
        project(&line[start..end]) == project(ticket)
            || end + rest.len() - next.len() == end + start_of_id(rest, ticket)
    })
}

/// Where each token of `line` with the form of a ticket id starts and ends.
fn ticket_ids(line: &str) -> Vec<(usize, usize)> {
    let mut words: Vec<(usize, usize)> = Vec::new();
    for (at, c) in line.char_indices().filter(|(_, c)| c.is_alphanumeric()) {
        match words.last_mut() {
            Some((_, end)) if *end == at => *end += c.len_utf8(),
            _ => words.push((at, at + c.len_utf8())),
        }
    }
    words
        .windows(2)
        .map(|pair| (pair[0].0, pair[1].1))
        .filter(|(start, end)| is_ticket(&line[*start..*end]))
        .collect()
}

fn shortened(title: &str) -> String {
    if title.chars().count() > SHOWN {
        title.chars().take(SHOWN).chain(['…']).collect()
    } else {
        title.to_owned()
    }
}

/// Every plain file under `dir`, relative to `root`, with `/`. Symbolic links are not
/// followed, and names starting with `.` are skipped.
fn walk(root: &Path, dir: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk(root, &path, files);
        } else if meta.is_file()
            && let Some(relative) = relative(root, &path)
        {
            files.push(relative);
        }
    }
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    let parts: Option<Vec<&str>> = rest.iter().map(|part| part.to_str()).collect();
    Some(parts?.join("/"))
}

fn is_plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

/// The file as UTF-8 text; nothing when it is larger than [`MAX_BYTES`], cannot be read,
/// or is not UTF-8.
fn read(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    String::from_utf8(fs::read(path).ok()?).ok()
}
