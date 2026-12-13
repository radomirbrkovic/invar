//! Tests for `init` (M1-15): what it creates, that it merges and never
//! clobbers, that a second run changes nothing, and that it refuses before it
//! writes.
//!
//! No git here — checking for a repository is the command's job, and
//! `tests/init.rs` does it against a real one. These run on plain temporary
//! directories, which is all `apply` needs.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    ACCEPTANCE_OFF, Acceptance, AcceptanceFlags, Change, DEFAULT_ACCEPTANCE_DIR, DENY_RULE,
    INVAR_YAML_HEAD, InitError, Report, ai_context, apply, business_context, invar_yaml,
};
use crate::context::{self, MARKER, State};
use crate::format::config;
use crate::fs::ProjectRoot;

// --- fixtures -------------------------------------------------------------------------

/// Every file and directory under `dir` with each file's bytes.
fn snapshot(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if entry.file_type().unwrap().is_dir() {
                into.insert(format!("{relative}/"), None);
                walk(&path, root, into);
            } else {
                into.insert(relative, Some(fs::read(&path).unwrap()));
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(dir, dir, &mut into);
    into
}

fn read(dir: &TempDir, relative: &str) -> String {
    fs::read_to_string(dir.path().join(relative)).unwrap()
}

fn write(dir: &TempDir, relative: &str, text: &str) {
    let path = dir.path().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// `--no-acceptance`.
fn off() -> AcceptanceFlags {
    AcceptanceFlags {
        off: true,
        ..AcceptanceFlags::default()
    }
}

/// `--acceptance-run -- <command>`.
fn on(command: &[&str]) -> AcceptanceFlags {
    AcceptanceFlags {
        run: true,
        command: command.iter().map(|&element| element.to_owned()).collect(),
        ..AcceptanceFlags::default()
    }
}

const PEST: [&str; 5] = [
    "vendor/bin/pest",
    "--colors=never",
    "--log-junit",
    "{report}",
    "{files}",
];

fn changes(report: &Report) -> Vec<(&str, Change)> {
    report
        .items
        .iter()
        .map(|item| (item.path.as_str(), item.change))
        .collect()
}

const EVERYTHING: [&str; 8] = [
    ".invar/plans/",
    ".invar/decisions/",
    "invar.yaml",
    "AI_CONTEXT.md",
    "BUSINESS_CONTEXT.md",
    ".gitattributes",
    ".gitignore",
    ".claude/settings.json",
];

/// A Laravel project's own files, as a team would have them.
const LARAVEL_GITIGNORE: &str =
    "/vendor\n/node_modules\n/public/build\n.env\n.phpunit.result.cache\n";
const LARAVEL_GITATTRIBUTES: &str =
    "* text=auto eol=lf\n\n*.blade.php diff=html\n*.php diff=php\n\n/.github export-ignore\n";
const TEAM_SETTINGS: &str = r#"{
  "model": "claude-opus",
  "env": {
    "APP_ENV": "local"
  },
  "permissions": {
    "allow": [
      "Bash(php artisan test:*)",
      "Bash(composer install)"
    ],
    "deny": [
      "Read(./.env)",
      "Read(./storage/**)"
    ],
    "ask": ["Bash(git push:*)"],
    "defaultMode": "acceptEdits"
  },
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Write|Edit",
        "hooks": [{ "type": "command", "command": "vendor/bin/pint --dirty" }]
      }
    ]
  }
}
"#;

// --- an empty project ------------------------------------------------------------------

#[test]
fn it_creates_everything_in_an_empty_directory() {
    let dir = tempfile::tempdir().unwrap();

    let report = apply(dir.path(), &off()).unwrap();

    assert_eq!(
        changes(&report),
        EVERYTHING.map(|path| (path, Change::Created)),
        "{report:#?}"
    );
    assert!(report.changed());
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(dir.path().join(".invar/plans").is_dir());
    assert!(dir.path().join(".invar/decisions").is_dir());
    for file in &EVERYTHING[2..] {
        assert!(dir.path().join(file).is_file(), "{file}");
    }
}

#[test]
fn invar_yaml_is_read_cleanly_and_sets_no_key() {
    let dir = tempfile::tempdir().unwrap();
    apply(dir.path(), &off()).unwrap();

    let text = read(&dir, "invar.yaml");
    assert_eq!(text, format!("{INVAR_YAML_HEAD}{ACCEPTANCE_OFF}"));
    // Every key is commented out: the file is the defaults, spelled out.
    assert!(
        text.lines()
            .all(|line| line.is_empty() || line.starts_with('#')),
        "a key is set:\n{text}"
    );

    // The reader the other commands use accepts it, with no warnings.
    let root = ProjectRoot::for_test(dir.path());
    let loaded = config::load(&root).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.config, config::Config::default());
    // With --no-acceptance the section stays commented out (D-27).
    assert_eq!(loaded.config.acceptance, None);
}

#[test]
fn the_commented_acceptance_section_is_valid_once_uncommented() {
    let (_, section) = ACCEPTANCE_OFF.split_once("# acceptance:").unwrap();
    let uncommented = format!("# acceptance:{section}")
        .lines()
        .map(|line| line.strip_prefix("# ").unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    let loaded = config::parse(&uncommented, Path::new("invar.yaml")).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let acceptance = loaded.config.acceptance.unwrap();
    assert!(acceptance.required);
    assert_eq!(acceptance.dir, "tests/Acceptance");
    assert_eq!(acceptance.fakes_allowed.len(), 4);
    // The runner's output is shown as it is when the tests did not run.
    assert!(acceptance.run.contains(&"--colors=never".to_owned()));
}

#[test]
fn the_context_files_hold_the_marker_and_headings_and_never_any_content() {
    let dir = tempfile::tempdir().unwrap();
    apply(dir.path(), &off()).unwrap();

    for (name, headings) in [
        (
            "AI_CONTEXT.md",
            [
                "Layers and boundaries",
                "Naming",
                "Module boundaries",
                "Tests",
            ]
            .as_slice(),
        ),
        (
            "BUSINESS_CONTEXT.md",
            [
                "Terms",
                "Invariants (always true, no exceptions)",
                "Regional / parameterized facts",
            ]
            .as_slice(),
        ),
    ] {
        let text = read(&dir, name);
        assert_eq!(text.lines().next(), Some(MARKER), "{name}");
        // Every line is the marker, blank, a heading, or one of the comments that
        // show the form of an invariant id and of a facts table: nothing a team did
        // not write itself.
        let forms = text.replace(super::FACTS_FORM, "");
        for line in forms.lines() {
            assert!(
                line.is_empty()
                    || line == MARKER
                    || line.starts_with('#')
                    || line == super::INVARIANT_FORM,
                "{name} holds content: {line:?}"
            );
        }
        for heading in headings {
            assert!(text.contains(&format!("## {heading}")), "{name}: {heading}");
        }
    }
    assert_eq!(read(&dir, "AI_CONTEXT.md"), ai_context());
    assert_eq!(read(&dir, "BUSINESS_CONTEXT.md"), business_context());
}

#[test]
fn the_scaffolded_context_files_behave_exactly_like_absent_ones() {
    // §5: an empty marked file switches nothing on. So `init` writes them
    // recognized, and empty.
    let dir = tempfile::tempdir().unwrap();
    apply(dir.path(), &off()).unwrap();
    let root = ProjectRoot::for_test(dir.path());

    let binding = context::load_binding(&root).unwrap();

    assert!(
        binding.files.iter().all(|file| file.state == State::Empty),
        "{binding:?}"
    );
    assert_eq!(binding.render(), "");
    assert!(binding.unrecognized().is_empty());
}

#[test]
fn the_ai_context_headings_say_nothing_about_a_language_or_a_split() {
    // Whether a team separates backend from frontend is its own decision.
    let text = ai_context().to_lowercase();

    for word in [
        "php", "laravel", "vue", "backend", "frontend", "python", "fastapi",
    ] {
        assert!(!text.contains(word), "AI_CONTEXT.md names {word}");
    }
}

#[test]
fn the_other_files_get_exactly_the_documented_entries() {
    let dir = tempfile::tempdir().unwrap();
    apply(dir.path(), &off()).unwrap();

    assert!(read(&dir, ".gitattributes").contains("\n.invar/plans/**/*.md text eol=lf\n"));
    assert!(read(&dir, ".gitignore").contains("\n.invar/out/\n"));
    assert_eq!(read(&dir, ".claude/settings.json"), {
        "{\n  \"permissions\": {\n    \"deny\": [\n      \"Read(/.invar/decisions/**)\"\n    ]\n  }\n}\n"
    });
}

// --- running it again -----------------------------------------------------------------------

#[test]
fn a_second_run_changes_nothing_and_says_so_for_every_file() {
    let dir = tempfile::tempdir().unwrap();
    apply(dir.path(), &off()).unwrap();
    let before = snapshot(dir.path());

    let second = apply(dir.path(), &off()).unwrap();

    assert_eq!(
        changes(&second),
        EVERYTHING.map(|path| (path, Change::Unchanged)),
        "{second:#?}"
    );
    assert!(!second.changed());
    assert_eq!(snapshot(dir.path()), before, "the tree changed");
}

#[test]
fn running_it_on_a_populated_project_twice_changes_nothing_the_second_time() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".gitignore", LARAVEL_GITIGNORE);
    write(&dir, ".gitattributes", LARAVEL_GITATTRIBUTES);
    write(&dir, ".claude/settings.json", TEAM_SETTINGS);
    apply(dir.path(), &off()).unwrap();
    let before = snapshot(dir.path());

    let second = apply(dir.path(), &off()).unwrap();

    assert!(!second.changed(), "{second:#?}");
    assert_eq!(snapshot(dir.path()), before);
}

// --- merging into what the team has ----------------------------------------------------------

#[test]
fn existing_gitignore_and_gitattributes_keep_every_line_and_get_ours_after_them() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".gitignore", LARAVEL_GITIGNORE);
    write(&dir, ".gitattributes", LARAVEL_GITATTRIBUTES);

    let report = apply(dir.path(), &off()).unwrap();

    let ignore = read(&dir, ".gitignore");
    assert!(ignore.starts_with(LARAVEL_GITIGNORE), "{ignore}");
    assert!(ignore.ends_with("\n.invar/out/\n"), "{ignore}");
    let attributes = read(&dir, ".gitattributes");
    assert!(
        attributes.starts_with(LARAVEL_GITATTRIBUTES),
        "{attributes}"
    );
    assert!(
        attributes.ends_with("\n.invar/plans/**/*.md text eol=lf\n"),
        "{attributes}"
    );

    let by_path: BTreeMap<_, _> = report
        .items
        .iter()
        .map(|item| (item.path.as_str(), item))
        .collect();
    for path in [".gitignore", ".gitattributes"] {
        assert_eq!(by_path[path].change, Change::Updated, "{path}");
        assert!(
            by_path[path]
                .note
                .as_deref()
                .is_some_and(|note| note.starts_with("added `"))
        );
    }
}

#[test]
fn an_existing_settings_file_keeps_its_permissions_and_everything_else() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".claude/settings.json", TEAM_SETTINGS);

    let report = apply(dir.path(), &off()).unwrap();

    let new = read(&dir, ".claude/settings.json");
    let mut expected: Value = serde_json::from_str(TEAM_SETTINGS).unwrap();
    expected["permissions"]["deny"]
        .as_array_mut()
        .unwrap()
        .push(json!(DENY_RULE));
    assert_eq!(
        serde_json::from_str::<Value>(&new).unwrap(),
        expected,
        "{new}"
    );

    // The team's own deny rules, allow rules and hooks are all still there, in
    // the order they were in, and the one new line is the rule.
    for kept in [
        "\"Read(./.env)\",",
        "\"Read(./storage/**)\",",
        "\"Bash(php artisan test:*)\",",
        "\"ask\": [\"Bash(git push:*)\"],",
        "\"defaultMode\": \"acceptEdits\"",
        "\"command\": \"vendor/bin/pint --dirty\"",
    ] {
        assert!(new.contains(kept), "lost {kept}:\n{new}");
    }
    assert_eq!(
        new,
        TEAM_SETTINGS.replace(
            "      \"Read(./storage/**)\"\n",
            "      \"Read(./storage/**)\",\n      \"Read(/.invar/decisions/**)\"\n"
        )
    );
    let settings = report
        .items
        .iter()
        .find(|item| item.path == ".claude/settings.json")
        .unwrap();
    assert_eq!(settings.change, Change::Updated);
    assert!(settings.note.as_deref().unwrap().contains(DENY_RULE));
}

#[test]
fn a_settings_file_without_a_permissions_section_gets_one_and_keeps_its_key_order() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir,
        ".claude/settings.json",
        "{\n  \"zebra\": 1,\n  \"apple\": 2,\n  \"mango\": 3\n}\n",
    );

    apply(dir.path(), &off()).unwrap();

    let new = read(&dir, ".claude/settings.json");
    // Not sorted: `zebra` is still first.
    assert!(
        new.find("zebra").unwrap() < new.find("apple").unwrap()
            && new.find("apple").unwrap() < new.find("mango").unwrap(),
        "{new}"
    );
    assert!(new.starts_with("{\n  \"zebra\": 1,\n  \"apple\": 2,\n  \"mango\": 3,\n"));
}

#[test]
fn files_that_are_the_teams_are_never_touched_once_they_exist() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, "invar.yaml", "# mine\nreview:\n  offer: true\n");
    write(
        &dir,
        "AI_CONTEXT.md",
        &format!("{MARKER}\n# Conventions\n\nControllers stay thin.\n"),
    );
    write(&dir, "BUSINESS_CONTEXT.md", &format!("{MARKER}\n"));
    let before = [
        read(&dir, "invar.yaml"),
        read(&dir, "AI_CONTEXT.md"),
        read(&dir, "BUSINESS_CONTEXT.md"),
    ];

    let report = apply(dir.path(), &off()).unwrap();

    assert_eq!(read(&dir, "invar.yaml"), before[0]);
    assert_eq!(read(&dir, "AI_CONTEXT.md"), before[1]);
    assert_eq!(read(&dir, "BUSINESS_CONTEXT.md"), before[2]);
    let by_path: BTreeMap<_, _> = changes(&report).into_iter().collect();
    for path in ["invar.yaml", "AI_CONTEXT.md", "BUSINESS_CONTEXT.md"] {
        assert_eq!(by_path[path], Change::Unchanged, "{path}");
    }
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn a_context_file_without_the_marker_is_left_alone_and_reported() {
    // A project that already has an AI_CONTEXT.md — written by hand, or by a
    // tool — would otherwise believe it is being delivered.
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir,
        "AI_CONTEXT.md",
        "# Conventions\n\nControllers stay thin.\n",
    );

    let report = apply(dir.path(), &off()).unwrap();

    assert_eq!(
        read(&dir, "AI_CONTEXT.md"),
        "# Conventions\n\nControllers stay thin.\n"
    );
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].contains("AI_CONTEXT.md already exists without the marker"));
    assert!(report.warnings[0].contains(MARKER));
}

#[test]
fn a_gitignore_that_hides_the_whole_invar_directory_is_reported_and_not_changed_further() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".gitignore", "/vendor\n.invar/\n");

    let report = apply(dir.path(), &off()).unwrap();

    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("ignores the whole of `.invar/`")),
        "{:?}",
        report.warnings
    );
    // It is still added to, in the usual way; the team decides what to do about
    // its own `.invar/` line.
    assert!(read(&dir, ".gitignore").starts_with("/vendor\n.invar/\n"));
}

// --- refusing before writing --------------------------------------------------------------------

#[test]
fn a_settings_file_that_cannot_be_merged_into_stops_everything_with_nothing_created() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir,
        ".claude/settings.json",
        "{ \"permissions\": { \"deny\": [ }",
    );
    let before = snapshot(dir.path());

    let err = apply(dir.path(), &off()).unwrap_err();

    assert!(matches!(err, InitError::Settings { .. }), "{err}");
    let message = err.to_string();
    assert!(
        message.contains(".claude/settings.json is not valid JSON"),
        "{message}"
    );
    assert!(message.contains("Nothing was changed."), "{message}");
    assert_eq!(
        snapshot(dir.path()),
        before,
        "something was written before refusing"
    );
}

#[test]
fn other_files_that_cannot_be_used_also_stop_everything_before_a_byte_is_written() {
    // A directory where a file belongs, a file where a directory belongs, text
    // that is not UTF-8.
    for (path, make_it_wrong) in [
        (".gitattributes", Wrong::Directory),
        ("invar.yaml", Wrong::Directory),
        (".invar", Wrong::File),
        (".gitignore", Wrong::NotUtf8),
    ] {
        let dir = tempfile::tempdir().unwrap();
        match make_it_wrong {
            Wrong::Directory => fs::create_dir_all(dir.path().join(path)).unwrap(),
            Wrong::File => fs::write(dir.path().join(path), "not a directory").unwrap(),
            Wrong::NotUtf8 => fs::write(dir.path().join(path), b"\xFF\xFE").unwrap(),
        }
        let before = snapshot(dir.path());

        let err = apply(dir.path(), &off());

        assert!(err.is_err(), "{path}");
        assert_eq!(
            snapshot(dir.path()),
            before,
            "{path}: something was written"
        );
    }
}

enum Wrong {
    Directory,
    File,
    NotUtf8,
}

// --- what is replaced, and how --------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_symlinked_settings_file_is_updated_through_the_link_and_the_link_stays() {
    // Dotfiles managers do this: `.claude/settings.json` is a link into a repo.
    let dir = tempfile::tempdir().unwrap();
    let dotfiles = dir.path().join("dotfiles");
    fs::create_dir_all(&dotfiles).unwrap();
    fs::write(dotfiles.join("settings.json"), TEAM_SETTINGS).unwrap();
    fs::create_dir_all(dir.path().join(".claude")).unwrap();
    std::os::unix::fs::symlink(
        dotfiles.join("settings.json"),
        dir.path().join(".claude/settings.json"),
    )
    .unwrap();

    apply(dir.path(), &off()).unwrap();

    let link = dir.path().join(".claude/settings.json");
    assert!(
        link.symlink_metadata().unwrap().file_type().is_symlink(),
        "the link was replaced"
    );
    assert!(
        fs::read_to_string(dotfiles.join("settings.json"))
            .unwrap()
            .contains(DENY_RULE)
    );
}

#[cfg(unix)]
#[test]
fn a_replaced_file_keeps_its_permissions_and_leaves_nothing_beside_it() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".claude/settings.json", TEAM_SETTINGS);
    let path = dir.path().join(".claude/settings.json");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

    apply(dir.path(), &off()).unwrap();

    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let beside: Vec<String> = fs::read_dir(dir.path().join(".claude"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        beside,
        ["settings.json"],
        "a temporary file was left behind"
    );
}

#[test]
fn a_leftover_temporary_file_from_an_interrupted_run_does_not_get_in_the_way() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".claude/settings.json", TEAM_SETTINGS);
    write(&dir, ".claude/.settings.json.invar-tmp", "half a file");

    apply(dir.path(), &off()).unwrap();

    assert!(read(&dir, ".claude/settings.json").contains(DENY_RULE));
    assert!(!dir.path().join(".claude/.settings.json.invar-tmp").exists());
}

// --- the report -------------------------------------------------------------------------------------

#[test]
fn the_report_lists_every_file_in_a_fixed_order() {
    let dir = tempfile::tempdir().unwrap();

    let report = apply(dir.path(), &off()).unwrap();

    let paths: Vec<&str> = report.items.iter().map(|item| item.path.as_str()).collect();
    assert_eq!(paths, EVERYTHING);
}

#[test]
fn only_updates_carry_a_note() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, ".gitignore", LARAVEL_GITIGNORE);

    let report = apply(dir.path(), &off()).unwrap();

    for item in &report.items {
        assert_eq!(
            item.note.is_some(),
            item.change == Change::Updated,
            "{}: {item:?}",
            item.path
        );
    }
}

// --- the acceptance section (invar-yaml.md D-27) ---------------------------------------------

#[test]
fn with_a_command_the_section_is_written_active_and_reads_back_as_given() {
    let dir = tempfile::tempdir().unwrap();

    let report = apply(dir.path(), &on(&PEST)).unwrap();

    assert!(report.ignored.is_empty());
    let loaded = config::load(&ProjectRoot::for_test(dir.path())).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let acceptance = loaded.config.acceptance.unwrap();
    assert!(acceptance.required);
    assert_eq!(acceptance.dir, DEFAULT_ACCEPTANCE_DIR);
    assert_eq!(acceptance.run, PEST);
    // An example, never a value init sets.
    assert!(acceptance.fakes_allowed.is_empty());
    let text = read(&dir, "invar.yaml");
    assert!(text.contains("\n  # fakes_allowed: ["), "{text}");
    assert!(text.contains("default []"), "{text}");
    // Everything but the section is as with --no-acceptance.
    assert!(text.starts_with(INVAR_YAML_HEAD));
}

#[test]
fn the_directory_given_is_written_and_any_value_survives_the_yaml() {
    // Quotes, a colon, a hash and a brace that is no placeholder: all YAML-sensitive.
    let run = [
        "./run tests.sh",
        "--filter=a: b # c",
        "{\"k\": 1}",
        "it's",
        "{report}",
        "{files}",
    ];
    let flags = AcceptanceFlags {
        dir: Some("spec/acceptance".to_owned()),
        ..on(&run)
    };
    let text = invar_yaml(&flags.answer().unwrap()).unwrap();

    let acceptance = config::parse(&text, Path::new("invar.yaml"))
        .unwrap()
        .config
        .acceptance
        .unwrap();
    assert_eq!(acceptance.dir, "spec/acceptance");
    assert_eq!(acceptance.run, run);
}

#[test]
fn with_no_acceptance_the_section_is_commented_out_and_says_how_to_turn_it_on() {
    let text = invar_yaml(&Acceptance::Off).unwrap();
    let loaded = config::parse(&text, Path::new("invar.yaml")).unwrap();
    assert_eq!(loaded.config.acceptance, None);
    assert!(
        text.contains("docs/INSTALL.md, \"Acceptance\n# tests\""),
        "{text}"
    );
}

#[test]
fn without_a_choice_a_new_project_is_refused_with_nothing_written() {
    let dir = tempfile::tempdir().unwrap();

    let err = apply(dir.path(), &AcceptanceFlags::default()).unwrap_err();

    assert!(matches!(err, InitError::NoAcceptanceChoice), "{err:?}");
    let message = err.to_string();
    assert!(
        message.contains(
            "invar init --acceptance-run -- vendor/bin/pest --colors=never --log-junit \
             '{report}' '{files}'"
        ),
        "{message}"
    );
    assert!(message.contains("invar init --no-acceptance"), "{message}");
    assert!(message.contains("Nothing was changed."), "{message}");
    assert!(snapshot(dir.path()).is_empty());
}

#[test]
fn flags_that_do_not_go_together_are_refused_with_nothing_written() {
    let both = AcceptanceFlags {
        off: true,
        ..on(&PEST)
    };
    let off_with_dir = AcceptanceFlags {
        dir: Some("tests/Acceptance".to_owned()),
        ..off()
    };
    let dir_alone = AcceptanceFlags {
        dir: Some("tests/Acceptance".to_owned()),
        ..AcceptanceFlags::default()
    };
    let command_alone = AcceptanceFlags {
        run: false,
        ..on(&PEST)
    };
    let run_without_command = on(&[]);

    for (flags, says) in [
        (both, "contradict each other"),
        (off_with_dir, "--no-acceptance takes no directory"),
        (dir_alone, "without --acceptance-run"),
        (command_alone, "without --acceptance-run"),
        (run_without_command, "needs the test command after `--`"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let err = apply(dir.path(), &flags).unwrap_err();
        assert!(
            matches!(err, InitError::AcceptanceFlags { .. }),
            "{flags:?}: {err:?}"
        );
        assert!(err.to_string().contains(says), "{flags:?}: {err}");
        assert!(snapshot(dir.path()).is_empty(), "{flags:?}");
    }
}

#[test]
fn values_that_break_the_contract_are_refused_by_its_rule_with_nothing_written() {
    let absolute = AcceptanceFlags {
        dir: Some("/srv/tests".to_owned()),
        ..on(&PEST)
    };
    let cases = [
        (
            on(&["vendor/bin/pest", "--log-junit", "report", "{files}"]),
            "must have `{report}` exactly once",
        ),
        (
            on(&["vendor/bin/pest", "--log-junit", "{report}"]),
            "must have `{files}` exactly once",
        ),
        (absolute, "must be a path relative to the project root"),
        (on(&["{report}", "{files}"]), "starts with the program"),
    ];
    for (flags, rule) in cases {
        let dir = tempfile::tempdir().unwrap();
        let err = apply(dir.path(), &flags).unwrap_err();
        assert!(
            matches!(err, InitError::AcceptanceValues { .. }),
            "{flags:?}: {err:?}"
        );
        let message = err.to_string();
        assert!(message.contains(rule), "{message}");
        assert!(message.contains("§3.6"), "{message}");
        assert!(snapshot(dir.path()).is_empty(), "{flags:?}");
    }
}

#[test]
fn a_missing_placeholder_says_to_quote_it_and_another_problem_does_not() {
    // fish turns an unquoted {report} into `report`.
    let fish = on(&["vendor/bin/pest", "--log-junit", "report", "files"]);
    let message = apply(tempfile::tempdir().unwrap().path(), &fish)
        .unwrap_err()
        .to_string();
    assert!(message.contains("Quote the placeholders"), "{message}");
    assert!(message.contains("'{report}' '{files}'"), "{message}");

    let absolute = AcceptanceFlags {
        dir: Some("/srv/tests".to_owned()),
        ..on(&PEST)
    };
    let message = apply(tempfile::tempdir().unwrap().path(), &absolute)
        .unwrap_err()
        .to_string();
    assert!(!message.contains("Quote"), "{message}");
}

#[test]
fn an_existing_invar_yaml_is_kept_whatever_the_flags_and_they_are_reported_ignored() {
    let both = AcceptanceFlags {
        off: true,
        dir: Some("/absolute".to_owned()),
        ..on(&["no placeholders"])
    };
    for (flags, ignored) in [
        (
            on(&PEST),
            vec!["--acceptance-run", "the command after `--`"],
        ),
        (off(), vec!["--no-acceptance"]),
        (
            both,
            vec![
                "--acceptance-run",
                "--acceptance-dir",
                "--no-acceptance",
                "the command after `--`",
            ],
        ),
        (AcceptanceFlags::default(), vec![]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        write(&dir, "invar.yaml", "review:\n  offer: false\n");

        let report = apply(dir.path(), &flags).unwrap();

        assert_eq!(read(&dir, "invar.yaml"), "review:\n  offer: false\n");
        assert!(changes(&report).contains(&("invar.yaml", Change::Unchanged)));
        assert_eq!(report.ignored, ignored, "{flags:?}");
    }
}
