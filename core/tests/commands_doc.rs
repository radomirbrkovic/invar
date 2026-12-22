//! `docs/COMMANDS.md`, the command reference, checked against the code (#204).
//!
//! The page is written by hand, and these tests fail when it and the code disagree,
//! in both directions: a command or flag the CLI or the plugin has and the page does
//! not, and one the page names that does not exist. The CLI is read through its own
//! `--help`, walked from `invar --help` down every level, so a command added under
//! any group is found. The slash commands are the directories of `plugin/skills/`.
//!
//! The page holds to a structure that keeps this simple:
//!
//! - **One entry per command**, under a `###` heading that holds nothing but its
//!   invocation as one code span: `` ### `invar plan approve` `` or
//!   `` ### `/invar:approve` ``. Every `###` heading is an entry. A group such as
//!   `invar plan` has none.
//! - **An entry** runs from its heading to the next `##` or `###` heading.
//! - **A flag is named** as a code span that starts with it: `` `--commit` `` or
//!   `` `--commit <MESSAGE>` ``. In a CLI command's entry, every such span is a flag
//!   of that command.
//! - **`developer-only`** appears in an entry exactly when the command is one: for a
//!   slash command, when its `SKILL.md` has `disable-model-invocation: true`; for a
//!   CLI command, when `invar plan guard` denies an agent's `Bash` call that runs it.
//! - **A slash command's `argument-hint`** appears in its entry after its name, as it
//!   is typed: `/invar:approve [ticket] …`.
//!
//! Any `` `invar …` `` or `` `/invar:…` `` span anywhere on the page must name a
//! command that exists, with flags it has, as `plugin_prompts.rs` checks for the
//! prompts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn page() -> String {
    let path = repo().join("docs/COMMANDS.md");
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
}

// --- the CLI, from its own help ------------------------------------------------------

fn help(path: &[String]) -> String {
    let assert = Command::cargo_bin("invar")
        .unwrap()
        .args(path)
        .arg("--help")
        .assert()
        .success();
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

/// The names under `Commands:`, without clap's own `help`.
fn subcommands(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| *line != "Commands:")
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_owned)
        .collect()
}

/// The long flags under `Options:`, without `--help` and `--version`. An option's
/// own line is indented by at most six spaces; its description, by more.
fn long_flags(help: &str) -> BTreeSet<String> {
    help.lines()
        .skip_while(|line| *line != "Options:")
        .skip(1)
        .filter(|line| {
            let indent = line.len() - line.trim_start().len();
            indent <= 6 && line.trim_start().starts_with('-')
        })
        .filter_map(|line| {
            line.split_whitespace()
                .map(|word| word.trim_end_matches(','))
                .find(|word| word.starts_with("--"))
        })
        .filter(|flag| !["--help", "--version"].contains(flag))
        .map(str::to_owned)
        .collect()
}

/// Every command of the CLI, as the words after `invar`, with its long flags. Groups
/// such as `["plan"]` are in `groups`, apart.
struct Tree {
    commands: BTreeMap<Vec<String>, BTreeSet<String>>,
    groups: BTreeSet<Vec<String>>,
}

impl Tree {
    fn walk() -> Self {
        let mut tree = Self {
            commands: BTreeMap::new(),
            groups: BTreeSet::new(),
        };
        tree.visit(Vec::new());
        tree
    }

    fn visit(&mut self, path: Vec<String>) {
        let help = help(&path);
        let children = subcommands(&help);
        if children.is_empty() {
            self.commands.insert(path, long_flags(&help));
            return;
        }
        if !path.is_empty() {
            self.groups.insert(path.clone());
        }
        for child in children {
            let mut next = path.clone();
            next.push(child);
            self.visit(next);
        }
    }

    fn leaves(&self) -> impl Iterator<Item = (&Vec<String>, &BTreeSet<String>)> {
        self.commands.iter()
    }
}

fn invocation(path: &[String]) -> String {
    format!("invar {}", path.join(" "))
}

// --- the slash commands --------------------------------------------------------------

/// Every skill: its directory name, `disable-model-invocation` and `argument-hint`.
fn skills() -> BTreeMap<String, (bool, Option<String>)> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(repo().join("plugin/skills")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let text =
            fs::read_to_string(repo().join("plugin/skills").join(&name).join("SKILL.md")).unwrap();
        let head = text
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .unwrap_or_else(|| panic!("skills/{name}: no frontmatter"))
            .0;
        let mut manual = false;
        let mut hint = None;
        for line in head.lines() {
            match line.split_once(": ") {
                Some(("disable-model-invocation", value)) => manual = value.trim() == "true",
                Some(("argument-hint", value)) => {
                    hint = Some(value.trim().trim_matches('"').to_owned());
                }
                _ => {}
            }
        }
        found.insert(name, (manual, hint));
    }
    found
}

// --- the page ------------------------------------------------------------------------

/// Every entry of the page, by its invocation, with its text.
fn entries() -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    let mut in_fence = false;
    for line in page().lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        let heading = !in_fence && (line.starts_with("## ") || line.starts_with("### "));
        if heading && let Some((key, text)) = current.take() {
            assert!(
                entries.insert(key.clone(), text).is_none(),
                "two entries for `{key}`"
            );
        }
        if !in_fence && let Some(title) = line.strip_prefix("### ") {
            let key = title
                .strip_prefix('`')
                .and_then(|rest| rest.strip_suffix('`'))
                .filter(|key| !key.contains('`'))
                .unwrap_or_else(|| {
                    panic!("`{line}`: a `###` heading holds one command as a code span")
                });
            current = Some((key.to_owned(), String::new()));
            continue;
        }
        if let Some((_, text)) = current.as_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    if let Some((key, text)) = current {
        assert!(
            entries.insert(key.clone(), text).is_none(),
            "two entries for `{key}`"
        );
    }
    entries
}

/// Every inline code span of `text`, outside fenced blocks.
fn code_spans(text: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut parts = line.split('`');
        parts.next();
        while let (Some(span), Some(_)) = (parts.next(), parts.next()) {
            spans.push(span.to_owned());
        }
        // A span left open at the end of the line was not one.
    }
    spans
}

/// A flag as a span writes it, without the brackets and punctuation around it:
/// `[--acceptance` → `--acceptance`, `--commit=x` → `--commit`. A bare `--` ends the
/// options and is not a flag.
fn flag(token: &str) -> Option<String> {
    let token = token.trim_matches(|c: char| "[]()|,.;\"".contains(c));
    (token.starts_with("--") && token != "--").then(|| token.split('=').next().unwrap().to_owned())
}

/// `invar plan approve [<TICKET>] [--reapprove]` → (`plan approve`, [`--reapprove`]).
/// What follows a bare `--` is another program's command line (`invar init
/// --acceptance-run -- vendor/bin/pest --log-junit …`), so its flags are not invar's.
fn command_and_flags(span: &str) -> (Vec<String>, Vec<String>) {
    let tokens: Vec<&str> = span.split_whitespace().skip(1).collect();
    let path = tokens
        .iter()
        .take_while(|token| {
            !token.is_empty()
                && token.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && !token.starts_with('-')
        })
        .map(|token| (*token).to_owned())
        .collect();
    let flags = tokens
        .iter()
        .take_while(|token| **token != "--")
        .filter_map(|token| flag(token))
        .collect();
    (path, flags)
}

/// The flags an entry names: every code span that starts with `--`.
fn flags_named(entry: &str) -> BTreeSet<String> {
    code_spans(entry)
        .iter()
        .filter_map(|span| span.split_whitespace().next().and_then(flag))
        .collect()
}

// --- the tests -----------------------------------------------------------------------

#[test]
fn every_cli_command_has_an_entry_that_names_every_long_flag() {
    let tree = Tree::walk();
    let entries = entries();
    // The walk itself has to be finding the nested commands.
    assert!(
        tree.commands.len() >= 25,
        "found only {:?}",
        tree.commands.keys()
    );
    assert!(
        tree.commands
            .contains_key(["plan", "audit", "begin"].map(String::from).as_slice())
    );

    for (path, flags) in tree.leaves() {
        let name = invocation(path);
        let entry = entries
            .get(&name)
            .unwrap_or_else(|| panic!("docs/COMMANDS.md has no entry for `{name}`"));
        let named = flags_named(entry);
        for flag in flags {
            assert!(
                named.contains(flag),
                "the entry for `{name}` does not name `{flag}` as a code span"
            );
        }
    }
}

#[test]
fn every_entry_is_a_command_that_exists_with_the_flags_it_names() {
    let tree = Tree::walk();
    let skills = skills();
    for (key, entry) in entries() {
        if let Some(name) = key.strip_prefix("/invar:") {
            assert!(
                skills.contains_key(name),
                "`{key}`: plugin/skills/{name} does not exist"
            );
            continue;
        }
        let path: Vec<String> = key
            .strip_prefix("invar ")
            .unwrap_or_else(|| panic!("`{key}` is neither `invar …` nor `/invar:…`"))
            .split(' ')
            .map(str::to_owned)
            .collect();
        let flags = tree
            .commands
            .get(&path)
            .unwrap_or_else(|| panic!("`{key}` is not a command of the CLI"));
        for flag in flags_named(&entry) {
            assert!(
                flags.contains(&flag),
                "the entry for `{key}` names `{flag}`, which it has not"
            );
        }
    }
}

#[test]
fn every_command_and_flag_the_page_names_exists() {
    let tree = Tree::walk();
    let skills = skills();
    let mut seen = 0;
    for span in code_spans(&page()) {
        if let Some(rest) = span.strip_prefix("/invar:") {
            let name = rest.split_whitespace().next().unwrap_or_default();
            assert!(
                skills.contains_key(name),
                "`{span}`: there is no /invar:{name}"
            );
            seen += 1;
            continue;
        }
        if !span.starts_with("invar ") {
            continue;
        }
        seen += 1;
        let (path, flags) = command_and_flags(&span);
        if let Some(known) = tree.commands.get(&path) {
            for flag in flags {
                assert!(
                    known.contains(&flag),
                    "`{span}`: `{}` has no {flag}",
                    invocation(&path)
                );
            }
        } else {
            assert!(
                tree.groups.contains(&path),
                "`{span}` names no command of the CLI"
            );
            assert!(flags.is_empty(), "`{span}`: a group takes no flags");
        }
    }
    assert!(seen >= 60, "found only {seen} spans");
}

#[test]
fn every_slash_command_has_an_entry_that_says_whether_it_is_developer_only() {
    let entries = entries();
    let skills = skills();
    assert!(skills.len() >= 11, "{skills:?}");
    for (name, (manual, hint)) in &skills {
        let key = format!("/invar:{name}");
        let entry = entries
            .get(&key)
            .unwrap_or_else(|| panic!("docs/COMMANDS.md has no entry for `{key}`"));
        assert_eq!(
            entry.contains("developer-only"),
            *manual,
            "the entry for `{key}` must say `developer-only` exactly when its SKILL.md has \
             `disable-model-invocation: true`"
        );
        if let Some(hint) = hint {
            let usage = format!("`{key} {hint}`");
            assert!(
                entry.contains(&usage),
                "the entry for `{key}` lacks {usage}"
            );
        }
    }
}

#[test]
fn a_cli_entry_says_developer_only_exactly_when_the_guard_denies_it_to_an_agent() {
    let tree = Tree::walk();
    let entries = entries();
    let dir = tempfile::tempdir().unwrap();
    let mut denied = 0;
    for (path, _) in tree.leaves() {
        let name = invocation(path);
        let payload = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": { "command": name },
        });
        let output = Command::cargo_bin("invar")
            .unwrap()
            .args(["plan", "guard"])
            .current_dir(dir.path())
            .write_stdin(payload.to_string())
            .output()
            .unwrap();
        let developers = match output.status.code() {
            Some(2) => true,
            Some(0) => false,
            other => panic!("`plan guard` on `{name}` exited {other:?}"),
        };
        denied += usize::from(developers);
        assert_eq!(
            entries[&name].contains("developer-only"),
            developers,
            "the entry for `{name}` must say `developer-only` exactly when `plan guard` \
             denies it to an agent ({})",
            if developers { "it does" } else { "it does not" }
        );
    }
    // The guard's list: plan approve, plan audit begin, decision approve and record,
    // done, acceptance unlock, cycle skip, config accept.
    assert!(denied >= 8, "the guard denied only {denied}");
}

// --- docs/WORKFLOW.md ----------------------------------------------------------------

fn workflow() -> String {
    let path = repo().join("docs/WORKFLOW.md");
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
}

/// The anchor a heading gets, on the documentation site and on GitHub: lower case,
/// spaces as `-`, and everything but letters, digits, `-` and `_` dropped, so
/// `` `/invar:approve` `` → `invarapprove` and `` `invar test-plan source` `` →
/// `invar-test-plan-source`.
fn anchor(heading: &str) -> String {
    heading
        .trim()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

/// The anchors of the headings of `text`, outside fenced blocks.
fn anchors(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        let title = line.trim_start_matches('#');
        if !in_fence && title.len() < line.len() && title.starts_with(' ') {
            found.insert(anchor(title));
        }
    }
    found
}

/// The commands `text` names: its `` `invar …` `` and `` `/invar:…` `` code spans,
/// and in its Mermaid diagrams each part of a label, between `"`, `<br/>`, `·` and the
/// brackets of a node, that starts with `invar ` or holds `/invar:`.
fn commands_named(text: &str) -> Vec<String> {
    let mut named: Vec<String> = code_spans(text)
        .into_iter()
        .filter(|span| span.starts_with("invar ") || span.starts_with("/invar:"))
        .collect();
    let mut in_mermaid = false;
    for line in text.lines() {
        let fence = line.trim_start();
        if fence.starts_with("```") {
            in_mermaid = fence == "```mermaid";
            continue;
        }
        if !in_mermaid {
            continue;
        }
        for part in line
            .replace("<br/>", "\"")
            .split(['"', '·', '[', ']', '{', '}', '(', ')'])
        {
            let part = part.trim();
            if let Some(at) = part.find("/invar:") {
                named.push(part[at..].to_owned());
            } else if part.starts_with("invar ") {
                named.push(part.to_owned());
            }
        }
    }
    named
}

#[test]
fn every_command_the_workflow_page_names_exists_with_its_flags() {
    let tree = Tree::walk();
    let skills = skills();
    let named = commands_named(&workflow());
    for span in &named {
        if let Some(rest) = span.strip_prefix("/invar:") {
            let name = rest.split_whitespace().next().unwrap_or_default();
            let (_, hint) = skills
                .get(name)
                .unwrap_or_else(|| panic!("docs/WORKFLOW.md: `{span}`: there is no /invar:{name}"));
            for flag in rest.split_whitespace().skip(1).filter_map(flag) {
                assert!(
                    hint.as_deref().is_some_and(|hint| hint.contains(&flag)),
                    "docs/WORKFLOW.md: `{span}`: /invar:{name} takes no {flag}"
                );
            }
            continue;
        }
        let (path, flags) = command_and_flags(span);
        if let Some(known) = tree.commands.get(&path) {
            for flag in flags {
                assert!(
                    known.contains(&flag),
                    "docs/WORKFLOW.md: `{span}`: `{}` has no {flag}",
                    invocation(&path)
                );
            }
        } else {
            assert!(
                tree.groups.contains(&path),
                "docs/WORKFLOW.md: `{span}` names no command of the CLI"
            );
            assert!(
                flags.is_empty(),
                "docs/WORKFLOW.md: `{span}`: a group takes no flags"
            );
        }
    }
    // The diagrams are read too: a label that stopped being found would pass silently.
    assert!(
        named.iter().any(|span| span == "invar test-plan diff"),
        "{named:?}"
    );
    assert!(named.len() >= 40, "found only {} commands", named.len());
}

#[test]
fn every_link_from_the_workflow_page_into_commands_md_resolves() {
    let known = anchors(&page());
    assert!(known.contains("invarapprove") && known.contains("invar-test-plan-source"));
    let text = workflow();
    let mut links = 0;
    for (at, _) in text.match_indices("](COMMANDS.md#") {
        let rest = &text[at + "](COMMANDS.md#".len()..];
        let target = &rest[..rest.find(')').expect("a link closes")];
        assert!(
            known.contains(target),
            "docs/WORKFLOW.md links to COMMANDS.md#{target}, which has no such heading"
        );
        links += 1;
    }
    assert!(links >= 20, "found only {links} links");
}
