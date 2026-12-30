//! Tests for `invar.yaml` (contract `contracts/formats/invar-yaml.md`).
//!
//! The first group runs the contract's own examples, read straight out of the
//! Markdown by their `<!-- example: … -->` markers, so the specification and
//! the implementation cannot drift apart unnoticed. The rest pin down each
//! rule of the contract on its own.

use std::fs;
use std::path::{Path, PathBuf};

use super::{
    AcceptanceConfig, AcceptanceStyle, Approval, Config, ConfigError, Context, Cycle,
    DEFAULT_APPROVAL_COMMIT_MESSAGE, DEFAULT_BINDING_LIMIT, DEFAULT_DONE_COMMIT_MESSAGE, Done,
    FILE_NAME, Git, Loaded, PrBody, Review, TestsConfig, Warning, load, parse, parse_bytes,
};
use crate::fs::ProjectRoot;

fn path() -> PathBuf {
    PathBuf::from("/project").join(FILE_NAME)
}

fn read(text: &str) -> Loaded {
    parse(text, &path()).unwrap_or_else(|err| panic!("expected a valid config: {err}"))
}

fn reject(text: &str) -> String {
    match parse(text, &path()) {
        Ok(loaded) => panic!("expected an invalid config, got {:?}", loaded.config),
        Err(err @ ConfigError::Invalid { .. }) => err.to_string(),
        Err(other) => panic!("expected ConfigError::Invalid, got {other:?}"),
    }
}

fn warned_keys(loaded: &Loaded) -> Vec<&str> {
    loaded.warnings.iter().map(|w| w.key.as_str()).collect()
}

// --- the contract's examples -----------------------------------------------

/// The fenced block that follows `<!-- example: <name> -->` in the contract.
fn contract_example(name: &str) -> String {
    let contract = Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/formats/invar-yaml.md");
    let text = fs::read_to_string(&contract)
        .unwrap_or_else(|err| panic!("reading {}: {err}", contract.display()));

    let marker = format!("<!-- example: {name} -->");
    let after_marker = text
        .split_once(&marker)
        .unwrap_or_else(|| panic!("the contract has no example `{name}`"))
        .1;
    let body = after_marker
        .split_once("```yaml\n")
        .unwrap_or_else(|| panic!("example `{name}` is not followed by a yaml block"))
        .1;
    body.split_once("\n```")
        .unwrap_or_else(|| panic!("example `{name}` has no closing fence"))
        .0
        .to_owned()
        + "\n"
}

#[test]
fn contract_10_1_a_project() {
    let loaded = read(&contract_example("valid-project"));
    assert_eq!(
        loaded.config,
        Config {
            review: Review::default(),
            git: Git {
                base_branch: Some("develop".to_owned())
            },
            context: Context {
                binding_limit: 8000
            },
            done: Done {
                commit: Some(true),
                commit_message: "chore: remove the Plan of {ticket}".to_owned(),
                test_plan_commit_message: "Remove test plan {ticket}".to_owned(),
                pr_body: PrBody::File,
            },
            acceptance: None,
            approval: Approval::default(),
            cycle: Cycle::default(),
            tests: None,
        }
    );
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_2_empty_file_means_every_default() {
    let loaded = read(&contract_example("valid-empty"));
    assert_eq!(loaded.config, Config::default());
    assert!(loaded.warnings.is_empty());
}

#[test]
fn contract_10_3_config_for_a_later_milestone_reads_cleanly() {
    let loaded = read(&contract_example("valid-later-milestone"));
    assert_eq!(loaded.config, Config::default());
    // §5 keys are ignored *silently*: a warning on every command, including
    // the SessionStart hook, would teach the team to ignore warnings (D-2).
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_4_typo_reads_with_warnings() {
    let loaded = read(&contract_example("valid-typo-warns"));
    assert_eq!(loaded.config, Config::default());
    assert_eq!(warned_keys(&loaded), ["revew", "review.ofer"]);
}

#[test]
fn contract_10_5_yaml11_boolean_is_invalid() {
    let message = reject(&contract_example("invalid-yaml11-boolean"));
    assert!(message.contains("invalid boolean"), "{message}");
    assert!(message.contains("line 1"), "{message}");
}

#[test]
fn contract_10_6_binding_limit_above_hook_cap_is_invalid() {
    let message = reject(&contract_example("invalid-binding-limit"));
    assert!(message.contains("`context.binding_limit`"), "{message}");
    assert!(message.contains("found 12000"), "{message}");
}

#[test]
fn contract_10_7_a_full_acceptance_section() {
    let loaded = read(&contract_example("valid-acceptance-full"));
    assert_eq!(
        loaded.config.acceptance,
        Some(AcceptanceConfig {
            required: true,
            style: AcceptanceStyle::Integration,
            dir: "tests/Acceptance".to_owned(),
            run: strings(&[
                "vendor/bin/pest",
                "--colors=never",
                "--log-junit",
                "{report}",
                "{files}"
            ]),
            fakes_allowed: strings(&["http", "mail", "queue", "notification"]),
        })
    );
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_8_a_minimal_acceptance_section_takes_the_defaults() {
    let loaded = read(&contract_example("valid-acceptance-minimal"));
    let section = loaded.config.acceptance.unwrap();
    // A team that configures acceptance tests gets them by default (D-10).
    assert!(section.required);
    assert_eq!(section.style, AcceptanceStyle::Integration);
    assert!(section.fakes_allowed.is_empty());
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_9_acceptance_without_run_is_invalid() {
    let message = reject(&contract_example("invalid-acceptance-no-run"));
    assert!(
        message.contains("`acceptance.run` is required"),
        "{message}"
    );
}

#[test]
fn contract_10_10_acceptance_without_report_is_invalid() {
    let message = reject(&contract_example("invalid-acceptance-no-report"));
    assert!(message.contains("`{report}` exactly once"), "{message}");
}

#[test]
fn contract_10_11_a_style_other_than_integration_is_invalid() {
    let message = reject(&contract_example("invalid-acceptance-style"));
    assert!(message.contains("\"gherkin\""), "{message}");
    assert!(message.contains("`integration`"), "{message}");
}

#[test]
fn contract_10_12_a_dotdot_in_dir_is_invalid() {
    let message = reject(&contract_example("invalid-acceptance-dir"));
    assert!(message.contains("`acceptance.dir`"), "{message}");
    assert!(message.contains("`..`"), "{message}");
}

// --- defaults ---------------------------------------------------------------

#[test]
fn defaults_are_the_documented_values() {
    // Pinned against contract §3, not against `Default`, so a change to the
    // defaults has to change this test and the contract together.
    let config = read("").config;
    // Offered by default since 2.0.0 (D-8): the review is the safety net for
    // an invariant the planner missed, now that the coder does not read them.
    assert!(config.review.offer);
    assert_eq!(config.git.base_branch, None);
    assert_eq!(config.context.binding_limit, 9000);
    assert_eq!(DEFAULT_BINDING_LIMIT, 9000);
    // Absent is not `false`: `/invar:done` tells the two apart (§3.5, D-34).
    assert_eq!(config.done.commit, None);
    assert_eq!(config.done.commit_message, "Remove plan {ticket}");
    assert_eq!(DEFAULT_DONE_COMMIT_MESSAGE, "Remove plan {ticket}");
    // No section, no acceptance tests (§3.6).
    assert_eq!(config.acceptance, None);
}

#[test]
fn comments_only_and_a_lone_document_marker_mean_every_default() {
    for text in [
        "# nothing here\n",
        "---\n",
        "\n\n",
        "---\n# still nothing\n",
    ] {
        assert_eq!(read(text).config, Config::default(), "{text:?}");
    }
}

#[test]
fn an_empty_value_means_absent() {
    // D-3: `key:` is YAML null, and null means "use the default".
    let loaded = read("done:\nreview:\ngit:\n  base_branch: ~\ncontext:\n");
    assert_eq!(loaded.config, Config::default());
    assert!(loaded.warnings.is_empty());
}

#[test]
fn each_key_is_read_on_its_own() {
    assert!(read("review:\n  offer: true\n").config.review.offer);
    // The one way to turn the offer off.
    assert!(!read("review:\n  offer: false\n").config.review.offer);
    assert_eq!(
        read("git:\n  base_branch: origin/main\n")
            .config
            .git
            .base_branch,
        Some("origin/main".to_owned())
    );
    assert_eq!(
        read("context:\n  binding_limit: 1\n")
            .config
            .context
            .binding_limit,
        1
    );
}

// --- done ---------------------------------------------------------------------

#[test]
fn done_commit_and_its_message_are_read() {
    let done = read("done:\n  commit: true\n").config.done;
    assert_eq!(done.commit, Some(true));
    let explicit = read("done:\n  commit: false\n").config.done;
    assert_eq!(explicit.commit, Some(false));
    assert_eq!(done.message_for("SHOP-214"), "Remove plan SHOP-214");

    let done =
        read("done:\n  commit: true\n  commit_message: \"chore({ticket}): remove the Plan\"\n")
            .config
            .done;
    assert_eq!(
        done.message_for("SHOP-214"),
        "chore(SHOP-214): remove the Plan"
    );

    // A message without the placeholder is taken as it is.
    let done = read("done:\n  commit_message: Close the cycle\n")
        .config
        .done;
    assert_eq!(done.commit, None);
    assert_eq!(done.message_for("SHOP-214"), "Close the cycle");
}

#[test]
fn the_test_plans_commit_message_follows_the_rules_of_the_plans() {
    let absent = read("done:\n  commit_message: Close the cycle\n")
        .config
        .done;
    assert_eq!(
        absent.test_plan_message_for("SHOP-214"),
        "Remove test plan SHOP-214"
    );
    let done = read("done:\n  test_plan_commit_message: \"  chore({ticket}): close  \"\n")
        .config
        .done;
    assert_eq!(
        done.test_plan_message_for("SHOP-214"),
        "chore(SHOP-214): close"
    );
    assert_eq!(done.message_for("SHOP-214"), "Remove plan SHOP-214");
    for value in ["\"\"", "\"   \"", "\"first\\nsecond\""] {
        let message = reject(&format!("done:\n  test_plan_commit_message: {value}\n"));
        assert!(
            message.contains("`done.test_plan_commit_message`")
                && message.contains("one non-empty line"),
            "{value}: {message}"
        );
    }
}

#[test]
fn an_empty_done_section_means_absent() {
    let loaded = read("done:\n");
    assert_eq!(loaded.config, Config::default());
    let loaded = read("done:\n  commit:\n  commit_message: ~\n");
    assert_eq!(loaded.config, Config::default());
}

#[test]
fn done_commit_is_a_strict_boolean() {
    for rejected in ["yes", "on", "1"] {
        let message = reject(&format!("done:\n  commit: {rejected}\n"));
        assert!(message.contains("invalid boolean"), "{rejected}: {message}");
    }
}

#[test]
fn done_commit_message_is_one_non_empty_line() {
    for value in [
        "\"\"",
        "\"   \"",
        "\"first\\nsecond\"",
        "|\n    first\n    second",
    ] {
        let message = reject(&format!("done:\n  commit_message: {value}\n"));
        assert!(
            message.contains("`done.commit_message`"),
            "{value}: {message}"
        );
        assert!(message.contains("one non-empty line"), "{value}: {message}");
    }
    // Surrounding whitespace is not part of the message.
    assert_eq!(
        read("done:\n  commit_message: \"  Remove {ticket}  \"\n")
            .config
            .done
            .commit_message,
        "Remove {ticket}"
    );
}

#[test]
fn an_unknown_key_under_done_warns() {
    let loaded = read("done:\n  comit: true\n");
    assert_eq!(loaded.config.done.commit, None);
    assert_eq!(warned_keys(&loaded), ["done.comit"]);
}

// --- approval -----------------------------------------------------------------

#[test]
fn the_approval_example_signs_and_commits_under_the_default_message() {
    let loaded = read(&contract_example("valid-approval"));
    assert!(loaded.warnings.is_empty());
    let approval = loaded.config.approval;
    assert!(approval.signed);
    assert!(approval.commit);
    assert_eq!(approval.message_for("SHOP-214"), "Approve plan SHOP-214");
}

#[test]
fn an_absent_or_empty_approval_section_signs_and_commits_nothing() {
    // D-13: absent means the behavior before the section existed.
    let approval = Config::default().approval;
    assert!(!approval.signed);
    assert!(!approval.commit);
    assert_eq!(approval.commit_message, DEFAULT_APPROVAL_COMMIT_MESSAGE);
    assert_eq!(DEFAULT_APPROVAL_COMMIT_MESSAGE, "Approve plan {ticket}");
    for text in ["approval:\n", "approval:\n  signed:\n  commit: ~\n"] {
        assert_eq!(read(text).config, Config::default(), "{text:?}");
    }
}

#[test]
fn each_approval_key_is_read_on_its_own() {
    let approval = read("approval:\n  signed: true\n").config.approval;
    assert!(approval.signed && !approval.commit);
    let approval = read("approval:\n  commit_message: \"chore: approve {ticket}\"\n")
        .config
        .approval;
    assert!(!approval.signed && !approval.commit);
    assert_eq!(approval.message_for("SHOP-214"), "chore: approve SHOP-214");
}

#[test]
fn approval_values_follow_the_done_rules() {
    let message = reject("approval:\n  signed: yes\n");
    assert!(message.contains("invalid boolean"), "{message}");
    let message = reject("approval:\n  commit_message: \"\"\n");
    assert!(message.contains("`approval.commit_message`"), "{message}");
    assert!(message.contains("one non-empty line"), "{message}");
    let loaded = read("approval:\n  sigend: true\n");
    assert!(!loaded.config.approval.signed);
    assert_eq!(warned_keys(&loaded), ["approval.sigend"]);
}

// --- acceptance ---------------------------------------------------------------

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// A section with `run` as given, and everything else valid.
fn with_run(run: &str) -> String {
    format!("acceptance:\n  dir: tests/Acceptance\n  run: {run}\n")
}

/// A section with `dir` as given, and everything else valid.
fn with_dir(dir: &str) -> String {
    format!("acceptance:\n  dir: {dir}\n  run: [pest, \"{{report}}\", \"{{files}}\"]\n")
}

#[test]
fn an_empty_acceptance_section_means_absent() {
    for text in [
        "acceptance:\n",
        "acceptance: ~\n",
        "acceptance: {}\n",
        "acceptance:\n  # nothing yet\n",
        "acceptance:\n  dir:\n  run: ~\n",
    ] {
        let loaded = read(text);
        assert_eq!(loaded.config, Config::default(), "{text:?}");
        assert!(loaded.warnings.is_empty(), "{text:?}");
    }
}

#[test]
fn an_acceptance_section_must_be_a_mapping() {
    for text in [
        "acceptance: tests\n",
        "acceptance: [a, b]\n",
        "acceptance: true\n",
    ] {
        let message = reject(text);
        assert!(message.contains("line 1"), "{text:?}: {message}");
    }
}

#[test]
fn acceptance_required_is_read_and_is_a_strict_boolean() {
    let section = |required: &str| {
        format!(
            "acceptance:\n  required: {required}\n  dir: t\n  \
             run: [pest, \"{{report}}\", \"{{files}}\"]\n"
        )
    };
    let acceptance = |text: &str| read(text).config.acceptance.unwrap();
    assert!(acceptance(&section("true")).required);
    assert!(!acceptance(&section("false")).required);
    // An empty value means absent, and absent is `true` here.
    assert!(acceptance(&section("~")).required);
    for rejected in ["yes", "no", "on", "off", "1"] {
        let message = reject(&section(rejected));
        assert!(message.contains("invalid boolean"), "{rejected}: {message}");
    }
}

#[test]
fn acceptance_style_lists_what_is_allowed() {
    let message = reject(
        "acceptance:\n  style: cucumber\n  dir: t\n  \
         run: [pest, \"{report}\", \"{files}\"]\n",
    );
    assert!(message.contains("\"cucumber\""), "{message}");
    assert!(message.contains("`integration`"), "{message}");
}

#[test]
fn acceptance_dir_is_required_and_relative() {
    let message = reject("acceptance:\n  run: [pest, \"{report}\", \"{files}\"]\n");
    assert!(
        message.contains("`acceptance.dir` is required"),
        "{message}"
    );

    for (dir, reason) in [
        ("\"\"", "empty"),
        ("/srv/tests", "absolute"),
        ("\"C:\\\\tests\"", "absolute"),
        ("\"\\\\tests\"", "absolute"),
        ("tests/", "trailing"),
        ("\"tests\\\\\"", "trailing"),
        ("..", "`..`"),
        ("../tests", "`..`"),
        ("tests/../../other", "`..`"),
        ("\"tests\\\\..\\\\other\"", "`..`"),
    ] {
        let message = reject(&with_dir(dir));
        assert!(message.contains("`acceptance.dir`"), "{dir}: {message}");
        assert!(message.contains(reason), "{dir}: {message}");
    }

    // `..` is a segment, not a substring, and whether the directory exists is
    // not this reader's question.
    for dir in ["tests/Acceptance", "a..b/c", "..tests", "does/not/exist"] {
        assert_eq!(read(&with_dir(dir)).config.acceptance.unwrap().dir, dir);
    }
}

#[test]
fn acceptance_run_is_a_list_of_strings() {
    for run in [
        "{a: b}",
        "7",
        "true",
        "[pest, 7, \"{report}\", \"{files}\"]",
    ] {
        let message = reject(&with_run(run));
        assert!(message.contains("line 3"), "{run}: {message}");
    }
    let message = reject(&with_run("[]"));
    assert!(message.contains("at least one element"), "{message}");
    let message = reject("acceptance:\n  dir: t\n");
    assert!(
        message.contains("`acceptance.run` is required"),
        "{message}"
    );
}

#[test]
fn a_string_run_is_refused_by_name_and_never_split() {
    // The core defines no splitting (D-11), even of a string that would work.
    for run in [
        "\"vendor/bin/pest --log-junit {report} {files}\"",
        "'pest {report} {files}'",
        "pest",
        "|\n    pest {report} {files}",
    ] {
        let message = reject(&with_run(run));
        assert!(
            message.contains(
                "`acceptance.run` is a list, not a string: write the program and each \
                 argument as its own element, such as \
                 [\"vendor/bin/pest\", \"--colors=never\", \"--log-junit\", \"{report}\", \"{files}\"] \
                 (invar-yaml.md §3.6)"
            ),
            "{run}: {message}"
        );
    }

    // It takes its place in the combined message of the section.
    let message = reject("acceptance:\n  style: gherkin\n  dir: ../t\n  run: pest\n");
    for expected in ["gherkin", "`acceptance.dir`", "is a list, not a string"] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
}

#[test]
fn acceptance_run_starts_with_a_program() {
    for run in [
        "[\"{report}\", \"{files}\"]",
        "[\"{files}\", \"{report}\"]",
        "[\"\", \"{report}\", \"{files}\"]",
    ] {
        let message = reject(&with_run(run));
        assert!(
            message.contains("starts with the program"),
            "{run}: {message}"
        );
    }
}

#[test]
fn each_acceptance_placeholder_is_one_whole_element() {
    for (run, placeholder, found) in [
        ("[pest, \"{files}\"]", "{report}", "found it 0 times"),
        ("[pest, \"{report}\"]", "{files}", "found it 0 times"),
        (
            "[pest, \"{report}\", \"{report}\", \"{files}\"]",
            "{report}",
            "found it 2 times",
        ),
        (
            "[pest, \"{report}\", \"{files}\", \"{files}\"]",
            "{files}",
            "found it 2 times",
        ),
        (
            "[pest, \"--log-junit={report}\", \"{files}\"]",
            "{report}",
            "part of a longer element",
        ),
        (
            "[\"pest --log-junit {report} {files}\"]",
            "{files}",
            "part of a longer element",
        ),
        (
            "[pest, \"{report}\", \"{report}.xml\", \"{files}\"]",
            "{report}",
            "part of a longer element",
        ),
    ] {
        let message = reject(&with_run(run));
        assert!(
            message.contains(&format!("`{placeholder}` exactly once")),
            "{run}: {message}"
        );
        assert!(message.contains(found), "{run}: {message}");
    }
}

#[test]
fn an_unknown_placeholder_in_run_is_caught_and_a_literal_brace_is_fine() {
    for (run, placeholder) in [
        (
            "[pest, \"{reports}\", \"{report}\", \"{files}\"]",
            "{reports}",
        ),
        (
            "[pest, \"{report}\", \"{files}\", \"--x={Files}\"]",
            "{Files}",
        ),
        ("[pest, \"{report}\", \"{files}\", \"${HOME}\"]", "{HOME}"),
    ] {
        let message = reject(&with_run(run));
        assert!(
            message.contains(&format!("unknown placeholder `{placeholder}`")),
            "{run}: {message}"
        );
    }

    let run =
        "[pest, \"{report}\", \"{files}\", \"{}\", \"{a,b}\", \"{\", \"}\", \"{\\\"k\\\": 1}\"]";
    let section = read(&with_run(run)).config.acceptance.unwrap();
    assert_eq!(section.run.len(), 8);
    assert_eq!(section.run[3], "{}");
    assert_eq!(section.run[7], "{\"k\": 1}");
}

#[test]
fn acceptance_fakes_allowed_is_free_form_and_non_empty() {
    let text = "acceptance:\n  dir: t\n  run: [pest, \"{report}\", \"{files}\"]\n  \
                fakes_allowed: [http, made-up]\n";
    assert_eq!(
        read(text).config.acceptance.unwrap().fakes_allowed,
        strings(&["http", "made-up"])
    );
    let empty = text.replace("made-up", "\"  \"");
    let message = reject(&empty);
    assert!(message.contains("`acceptance.fakes_allowed`"), "{message}");
    let not_a_list = text.replace("[http, made-up]", "http");
    assert!(reject(&not_a_list).contains("line 4"));
}

#[test]
fn an_unknown_key_under_acceptance_warns() {
    let loaded = read(&format!(
        "{}  timeout: 30\n",
        with_run("[pest, \"{report}\", \"{files}\"]")
    ));
    assert!(loaded.config.acceptance.is_some());
    assert_eq!(warned_keys(&loaded), ["acceptance.timeout"]);
}

#[test]
fn every_problem_in_the_acceptance_section_is_reported_in_one_message() {
    let message = reject(
        "git:\n  base_branch: \"\"\nacceptance:\n  style: gherkin\n  dir: ../t\n  \
         run: [pest, \"{reports}\"]\n  fakes_allowed: [\"\"]\n",
    );
    for expected in [
        "`git.base_branch`",
        "gherkin",
        "`acceptance.dir`",
        "unknown placeholder `{reports}`",
        "`{report}` exactly once",
        "`{files}` exactly once",
        "`acceptance.fakes_allowed`",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
}

// --- unknown and ignored keys ----------------------------------------------

#[test]
fn unknown_keys_warn_and_never_fail() {
    let loaded = read(
        "added_in_v9: {anything: [1, 2, 3]}\n\
         review:\n  offer: true\n  model: fast\n\
         git:\n  remote: upstream\n\
         context:\n  max_tokens: 4000\n",
    );
    assert!(loaded.config.review.offer);
    assert_eq!(
        warned_keys(&loaded),
        [
            "added_in_v9",
            "review.model",
            "git.remote",
            "context.max_tokens"
        ]
    );
}

#[test]
fn ignored_keys_are_silent_only_where_the_design_puts_them() {
    // `sync_on_plan` is a §6 key under `context`, not at the top level.
    let loaded = read("context:\n  sync_on_plan: true\nsync_on_plan: true\n");
    assert_eq!(warned_keys(&loaded), ["sync_on_plan"]);
}

#[test]
fn nothing_inside_an_ignored_subtree_is_validated_or_reported() {
    let loaded = read(
        "lint:\n  rules:\n    made-up-rule: {enabled: yes, severity: 7}\n\
         pipeline: not even a mapping\n\
         exclude: [\"a\", \"b\"]\n",
    );
    assert_eq!(loaded.config, Config::default());
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn a_block_scalar_that_looks_like_a_key_is_not_a_key() {
    // The case that rules out a hand-written flat reader (D-1).
    let loaded = read("notes: |\n  done:\n    commit: true\n");
    assert_eq!(loaded.config.done.commit, None);
    assert_eq!(warned_keys(&loaded), ["notes"]);
}

#[test]
fn warning_names_the_key_and_says_what_to_do() {
    let warning = Warning {
        key: "review.ofer".to_owned(),
        problem: None,
    };
    let message = warning.to_string();
    assert!(message.contains("`review.ofer`"), "{message}");
    assert!(message.contains("typo"), "{message}");
}

// --- value rules ------------------------------------------------------------

#[test]
fn booleans_are_true_or_false_only() {
    // D-6. YAML 1.2 spellings are accepted; YAML 1.1 ones are errors.
    for accepted in ["true", "false", "True", "FALSE"] {
        read(&format!("review:\n  offer: {accepted}\n"));
    }
    for rejected in ["yes", "no", "on", "off", "y", "n", "1", "0"] {
        let message = reject(&format!("review:\n  offer: {rejected}\n"));
        assert!(message.contains("invalid boolean"), "{rejected}: {message}");
    }
}

#[test]
fn a_branch_name_yaml_reads_as_another_type_must_be_quoted() {
    // D-7: unquoted, `1.10` is the number 1.1 to other YAML readers.
    for unquoted in ["1.10", "2026", "true", "0755"] {
        let message = reject(&format!("git:\n  base_branch: {unquoted}\n"));
        assert!(message.contains("must be quoted"), "{unquoted}: {message}");
    }
    assert_eq!(
        read("git:\n  base_branch: \"1.10\"\n")
            .config
            .git
            .base_branch,
        Some("1.10".to_owned())
    );
}

#[test]
fn a_branch_name_must_be_non_empty_without_whitespace() {
    for value in ["\"\"", "\" main\"", "\"release 2\""] {
        let message = reject(&format!("git:\n  base_branch: {value}\n"));
        assert!(message.contains("`git.base_branch`"), "{value}: {message}");
        assert!(message.contains("remove the key"), "{value}: {message}");
    }
}

#[test]
fn binding_limit_is_between_1_and_10000() {
    assert_eq!(
        read("context:\n  binding_limit: 10000\n")
            .config
            .context
            .binding_limit,
        10_000
    );
    for value in ["0", "10001", "-5"] {
        let message = reject(&format!("context:\n  binding_limit: {value}\n"));
        assert!(
            message.contains("between 1 and 10000"),
            "{value}: {message}"
        );
    }
    for value in ["9000.5", "lots"] {
        reject(&format!("context:\n  binding_limit: {value}\n"));
    }
}

#[test]
fn every_value_problem_is_reported_in_one_message() {
    let message = reject("git:\n  base_branch: \"\"\ncontext:\n  binding_limit: 0\n");
    assert!(message.contains("`git.base_branch`"), "{message}");
    assert!(message.contains("`context.binding_limit`"), "{message}");
}

// --- document shape ---------------------------------------------------------

#[test]
fn the_document_must_be_a_mapping() {
    reject("- scenarios\n- review\n");
    reject("just a sentence\n");
}

#[test]
fn a_section_must_be_a_mapping() {
    let message = reject("git: main\n");
    assert!(message.contains("line 1"), "{message}");
}

#[test]
fn a_duplicated_key_is_an_error_without_programmer_hints() {
    let message = reject("review:\n  offer: false\nreview:\n  offer: true\n");
    assert!(message.contains("duplicate mapping key"), "{message}");
    assert!(message.contains("line 3"), "{message}");
    assert!(!message.contains("DuplicateKeyPolicy"), "{message}");
}

#[test]
fn a_second_document_is_an_error_without_programmer_hints() {
    let message = reject("review:\n  offer: false\n---\nreview:\n  offer: true\n");
    assert!(message.contains("multiple YAML documents"), "{message}");
    assert!(!message.contains("from_multiple"), "{message}");
}

#[test]
fn a_syntax_error_names_the_file_and_the_position() {
    let message = reject("done: [false\n");
    assert!(message.starts_with("/project/invar.yaml: "), "{message}");
    assert!(message.contains("line 1"), "{message}");
}

// --- encoding ---------------------------------------------------------------

#[test]
fn bom_and_every_line_ending_are_accepted() {
    let expected = read("done:\n  commit: true\nreview:\n  offer: true\n").config;
    for text in [
        "\u{FEFF}done:\n  commit: true\nreview:\n  offer: true\n",
        "done:\r\n  commit: true\r\nreview:\r\n  offer: true\r\n",
        "done:\r  commit: true\rreview:\r  offer: true\r",
    ] {
        assert_eq!(read(text).config, expected, "{text:?}");
    }
}

#[test]
fn invalid_utf8_is_an_error_with_its_offset() {
    let err = parse_bytes(b"git:\n  base_branch: r\xE9lease\n", &path()).unwrap_err();
    assert!(matches!(err, ConfigError::Invalid { .. }), "{err:?}");
    assert!(err.to_string().contains("offset 21"), "{err}");
}

// --- reading from disk ------------------------------------------------------

#[test]
fn a_missing_file_is_its_own_error_naming_invar_init() {
    let root = tempfile::tempdir().unwrap();
    let err = load(&ProjectRoot::for_test(root.path())).unwrap_err();
    assert!(matches!(err, ConfigError::Missing { .. }), "{err:?}");
    let message = err.to_string();
    assert!(message.contains("invar init"), "{message}");
    assert!(message.contains(FILE_NAME), "{message}");
}

#[test]
fn an_unreadable_file_is_not_reported_as_missing() {
    // A directory where the file should be: present, but not readable as one.
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(FILE_NAME)).unwrap();
    let err = load(&ProjectRoot::for_test(root.path())).unwrap_err();
    assert!(matches!(err, ConfigError::Unreadable { .. }), "{err:?}");
    assert!(!err.to_string().contains("invar init"), "{err}");
}

#[test]
fn load_reads_the_file_in_the_project_root() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(FILE_NAME), "review:\n  offer: true\n").unwrap();
    let loaded = load(&ProjectRoot::for_test(root.path())).unwrap();
    assert!(loaded.config.review.offer);
    assert_eq!(
        loaded.path,
        root.path().canonicalize().unwrap().join(FILE_NAME)
    );
}

// --- `scenarios`, retired --------------------------------------------------

#[test]
fn the_retired_scenarios_key_is_ignored_silently_whatever_it_holds() {
    // Every config `invar init` wrote before 2.11.0 has `scenarios: false` (§5.1).
    for text in [
        "scenarios: false\n",
        "scenarios: true\n",
        "scenarios: {anything: [1, 2]}\n",
    ] {
        let loaded = read(text);
        assert_eq!(loaded.config, Config::default(), "{text}");
        assert!(loaded.warnings.is_empty(), "{text}: {:?}", loaded.warnings);
    }
}

#[test]
fn load_reports_a_missing_file_as_missing() {
    let root = tempfile::tempdir().unwrap();
    let err = load(&ProjectRoot::for_test(root.path())).unwrap_err();
    assert!(matches!(err, ConfigError::Missing { .. }), "{err:?}");
}

// --- the `cycle` section (§3.8) ------------------------------------------------

#[test]
fn contract_10_14_required_paths() {
    let loaded = read(&contract_example("valid-cycle"));
    assert_eq!(
        loaded.config.cycle.required_paths,
        vec![
            "app/Models/**",
            "app/Policies/**",
            "database/migrations/",
            "routes/*.php"
        ]
    );
    assert!(loaded.warnings.is_empty());
}

#[test]
fn contract_10_15_required_paths_with_dot_dot() {
    let message = reject(&contract_example("invalid-cycle-dot-dot"));
    assert!(message.contains("`cycle.required_paths`"), "{message}");
    assert!(message.contains("`..`"), "{message}");
}

#[test]
fn no_cycle_section_or_an_empty_list_requires_nothing() {
    for text in [
        "",
        "cycle:\n",
        "cycle:\n  required_paths:\n",
        "cycle:\n  required_paths: []\n",
    ] {
        assert_eq!(read(text).config.cycle, Cycle::default(), "{text:?}");
    }
}

#[test]
fn required_paths_must_be_a_list_of_relative_patterns() {
    let message = reject("cycle:\n  required_paths: app/Models/**\n");
    assert!(message.contains("must be a list of patterns"), "{message}");
    // Every bad pattern in one message.
    let message = reject("cycle:\n  required_paths: [\"\", \"/app\", \"../x\"]\n");
    for says in ["empty", "absolute", "`..`"] {
        assert!(message.contains(says), "{says}: {message}");
    }
    // A number is quoted to be a pattern, as every string is (D-7).
    let message = reject("cycle:\n  required_paths: [12]\n");
    assert!(message.contains("must be quoted"), "{message}");
}

#[test]
fn an_unknown_key_under_cycle_warns() {
    let loaded = read("cycle:\n  required_path: [\"app/**\"]\n");
    assert_eq!(warned_keys(&loaded), vec!["cycle.required_path"]);
    assert_eq!(loaded.config.cycle, Cycle::default());
}

// --- `review.test_paths` (§3.10) -------------------------------------------------

#[test]
fn contract_10_16_review_test_paths() {
    let loaded = read(&contract_example("valid-review-test-paths"));
    assert_eq!(
        loaded.config.review.test_paths,
        vec!["tests/", "src/**/*Test.php"]
    );
    assert!(loaded.config.review.offer);
    assert!(loaded.warnings.is_empty());
}

#[test]
fn contract_10_17_review_test_paths_as_a_string() {
    let message = reject(&contract_example("invalid-review-test-paths-string"));
    assert!(
        message.contains("`review.test_paths` must be a list of patterns"),
        "{message}"
    );
}

#[test]
fn absent_or_empty_test_paths_pick_out_no_file() {
    for text in [
        "",
        "review:\n",
        "review:\n  test_paths:\n",
        "review:\n  test_paths: []\n",
    ] {
        assert!(read(text).config.review.test_paths.is_empty(), "{text:?}");
    }
}

#[test]
fn test_paths_must_be_valid_patterns() {
    // Every bad pattern in one message, as for `cycle.required_paths`.
    let message = reject("review:\n  test_paths: [\"\", \"/tests\", \"../x\", \"tests\\\\a\"]\n");
    for says in ["empty", "absolute", "`..`", "`\\`"] {
        assert!(message.contains(says), "{says}: {message}");
    }
    assert!(message.contains("`review.test_paths`:"), "{message}");
    let message = reject("review:\n  test_paths: [12]\n");
    assert!(message.contains("must be quoted"), "{message}");
}

#[test]
fn an_unknown_key_under_review_still_warns_beside_test_paths() {
    let loaded = read("review:\n  test_path: [\"tests/\"]\n  test_paths: [\"tests/\"]\n");
    assert_eq!(warned_keys(&loaded), vec!["review.test_path"]);
    assert_eq!(loaded.config.review.test_paths, vec!["tests/"]);
}

// --- the `tests` section (§3.11) ---------------------------------------------

/// The problems of an unusable `tests` section, after checking that the config loaded and
/// that every other command is told each one as a warning (D-30).
fn unusable(text: &str) -> Vec<String> {
    let loaded = read(text);
    let Some(Err(problems)) = loaded.config.tests.clone() else {
        panic!(
            "expected an unusable tests section, got {:?}",
            loaded.config.tests
        );
    };
    assert!(!problems.is_empty());
    let warned: Vec<&String> = loaded
        .warnings
        .iter()
        .filter(|warning| warning.key == "tests")
        .map(|warning| warning.problem.as_ref().expect("a problem"))
        .collect();
    assert_eq!(warned, problems.iter().collect::<Vec<_>>());
    problems
}

fn has(problems: &[String], text: &str) -> bool {
    problems.iter().any(|problem| problem.contains(text))
}

#[test]
fn contract_10_18_a_tests_section() {
    let loaded = read(&contract_example("valid-tests"));
    assert_eq!(
        loaded.config.tests,
        Some(Ok(TestsConfig {
            dir: "tests".to_owned(),
            types: strings(&["ui", "api"]),
            areas: strings(&["orders", "checkout", "account"]),
            levels: strings(&["smoke", "regression"]),
            run: strings(&["ci", "nightly"]),
        }))
    );
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_19_tests_without_levels_is_unusable_not_invalid() {
    let problems = unusable(&contract_example("unusable-tests-no-levels"));
    assert!(has(&problems, "`tests.levels` is required"), "{problems:?}");
}

#[test]
fn contract_10_20_a_list_written_as_one_string() {
    let problems = unusable(&contract_example("unusable-tests-string"));
    assert!(
        has(&problems, "`tests.types` must be a list"),
        "{problems:?}"
    );
}

#[test]
fn contract_10_21_a_space_a_value_twice_an_empty_list_reported_together() {
    let problems = unusable(&contract_example("unusable-tests-values"));
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(
        has(&problems, "`tests.types` has \"ui\" twice"),
        "{problems:?}"
    );
    assert!(
        has(
            &problems,
            "`tests.areas` has \"order history\", which is not a value"
        ),
        "{problems:?}"
    );
    assert!(
        has(&problems, "`tests.levels` must have at least one value"),
        "{problems:?}"
    );
}

#[test]
fn an_unusable_tests_section_leaves_the_rest_of_the_config_read() {
    let loaded = read("review:\n  offer: false\ntests:\n  types: [ui]\n");
    assert!(!loaded.config.review.offer);
    assert!(matches!(loaded.config.tests, Some(Err(_))));
}

#[test]
fn the_warning_says_the_section_cannot_be_used_and_why() {
    let loaded = read("tests:\n  types: [ui]\n");
    let message = loaded.warnings[0].to_string();
    assert!(
        message.contains("the `tests` section cannot be used"),
        "{message}"
    );
    assert!(message.contains("`tests.dir` is required"), "{message}");
    assert!(message.contains("§3.11"), "{message}");
}

#[test]
fn no_tests_section_or_an_empty_one_is_absent() {
    for text in [
        "",
        "tests:\n",
        "tests: ~\n",
        "tests: {}\n",
        "tests:\n  dir:\n  types:\n",
    ] {
        let loaded = read(text);
        assert_eq!(loaded.config.tests, None, "{text:?}");
        assert!(
            loaded.warnings.is_empty(),
            "{text:?}: {:?}",
            loaded.warnings
        );
    }
}

#[test]
fn every_tests_key_is_required() {
    let problems = unusable("tests:\n  types: [ui]\n");
    for key in ["tests.dir", "tests.areas", "tests.levels", "tests.run"] {
        assert!(
            has(&problems, &format!("`{key}` is required")),
            "{problems:?}"
        );
    }
    assert!(!has(&problems, "`tests.types`"), "{problems:?}");
}

#[test]
fn any_yaml_under_tests_loads_the_config() {
    // Before 2.13.0 `tests` was an unknown key, valid whatever it held: it stays so (D-30).
    for (text, problem) in [
        ("tests: 5\n", "`tests` must be a mapping"),
        ("tests: [ui]\n", "`tests` must be a mapping"),
        ("tests: on\n", "`tests` must be a mapping"),
        (
            "tests:\n  dir: 5\n",
            "`tests.dir` must be a path relative to the project root, found a number",
        ),
        ("tests:\n  dir: [a]\n", "found a list"),
        (
            "tests:\n  types: [1, true]\n",
            "`tests.types` holds a number",
        ),
        (
            "tests:\n  types: [1, true]\n",
            "`tests.types` holds a boolean",
        ),
        ("tests:\n  types: {ui: 1}\n", "found a mapping"),
        ("tests:\n  types: [ui, ~]\n", "`tests.types` holds nothing"),
        ("tests:\n  5: x\n", "a key that is not a string"),
    ] {
        let problems = unusable(text);
        assert!(has(&problems, problem), "{text:?}: {problems:?}");
    }
}

#[test]
fn tests_dir_has_the_rules_of_acceptance_dir() {
    const LISTS: &str = "  types: [ui]\n  areas: [orders]\n  levels: [smoke]\n  run: [ci]\n";
    for (dir, reason) in [
        ("/srv/tests", "it is absolute"),
        ("C:\\\\tests", "it is absolute"),
        ("tests/", "remove the trailing separator"),
        ("../tests", "it has a `..` segment"),
    ] {
        let problems = unusable(&format!("tests:\n  dir: \"{dir}\"\n{LISTS}"));
        assert!(has(&problems, "`tests.dir`"), "{dir}: {problems:?}");
        assert!(has(&problems, reason), "{dir}: {problems:?}");
    }
}

#[test]
fn a_closed_list_value_is_letters_digits_dot_underscore_dash() {
    let section = |value: &str| {
        format!(
            "tests:\n  dir: tests\n  types: [\"{value}\"]\n  areas: [orders]\n  \
             levels: [smoke]\n  run: [ci]\n"
        )
    };
    for value in ["ui", "UI", "e2e", "web.v2", "slow_ui", "a-b", "9"] {
        let loaded = read(&section(value));
        assert_eq!(loaded.config.tests.unwrap().unwrap().types, [value]);
    }
    for value in [
        "", "-ui", ".ui", "_ui", "u i", "ui,api", "ui|api", "ui/api", "čvor",
    ] {
        let problems = unusable(&section(value));
        assert!(
            has(&problems, "which is not a value"),
            "{value:?}: {problems:?}"
        );
    }
}

#[test]
fn closed_lists_compare_exactly() {
    let loaded = read(
        "tests:\n  dir: tests\n  types: [ui, UI]\n  areas: [smoke]\n  levels: [smoke]\n  \
         run: [smoke]\n",
    );
    let tests = loaded.config.tests.unwrap().unwrap();
    assert_eq!(tests.types, ["ui", "UI"]);
    assert_eq!(tests.levels, tests.run);
}

#[test]
fn an_unknown_key_under_tests_warns_and_leaves_the_section_usable() {
    let loaded = read(
        "tests:\n  dir: tests\n  types: [ui]\n  areas: [orders]\n  levels: [smoke]\n  \
         run: [ci]\n  tags: [x]\n",
    );
    assert_eq!(warned_keys(&loaded), ["tests.tags"]);
    assert!(matches!(loaded.config.tests, Some(Ok(_))));
}

#[test]
fn a_yaml_error_inside_tests_still_fails_the_file() {
    // §2 applies to the whole document, as before 2.13.0: a duplicated key is an error.
    let message = reject("tests:\n  dir: a\n  dir: b\n");
    assert!(message.contains("duplicate"), "{message}");
}

// --- done.pr_body (§3.12, #246) -------------------------------------------------

#[test]
fn contract_10_22_pr_body_print() {
    let loaded = read(&contract_example("valid-pr-body-print"));
    assert_eq!(loaded.config.done.pr_body, PrBody::Print);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn contract_10_23_pr_body_off_unquoted_and_quoted() {
    for name in ["valid-pr-body-off", "valid-pr-body-off-quoted"] {
        let loaded = read(&contract_example(name));
        assert_eq!(loaded.config.done.pr_body, PrBody::Off, "{name}");
        assert!(loaded.warnings.is_empty(), "{name}: {:?}", loaded.warnings);
    }
}

#[test]
fn contract_10_24_and_10_25_an_unknown_value_warns_and_reads_as_file() {
    for (name, shown) in [
        ("warns-pr-body-value", "found \"Off\""),
        ("warns-pr-body-boolean", "found false"),
    ] {
        let loaded = read(&contract_example(name));
        assert_eq!(loaded.config.done.pr_body, PrBody::File, "{name}");
        assert_eq!(warned_keys(&loaded), ["done.pr_body"], "{name}");
        let warning = loaded.warnings[0].to_string();
        assert!(
            warning.starts_with("`done.pr_body` must be `file`, `print` or `off`, "),
            "{warning}"
        );
        assert!(warning.contains(shown), "{warning}");
        assert!(warning.contains("it is read as `file`"), "{warning}");
    }
}

#[test]
fn pr_body_absent_empty_or_null_is_file_and_every_value_is_read_exactly() {
    for text in [
        "",
        "done:\n  commit: true\n",
        "done:\n  pr_body:\n",
        "done:\n  pr_body: ~\n",
    ] {
        let loaded = read(text);
        assert_eq!(loaded.config.done.pr_body, PrBody::File, "{text:?}");
        assert!(
            loaded.warnings.is_empty(),
            "{text:?}: {:?}",
            loaded.warnings
        );
    }
    for (value, expected) in [
        ("file", PrBody::File),
        ("print", PrBody::Print),
        ("off", PrBody::Off),
        ("\"file\"", PrBody::File),
        ("'print'", PrBody::Print),
        ("\"off\"", PrBody::Off),
    ] {
        let loaded = read(&format!("done:\n  pr_body: {value}\n"));
        assert_eq!(loaded.config.done.pr_body, expected, "{value}");
        assert!(loaded.warnings.is_empty(), "{value}: {:?}", loaded.warnings);
    }
}

#[test]
fn any_other_pr_body_is_a_warning_and_never_an_invalid_file() {
    // Until 2.14.0 the key was unknown, so none of these made the file invalid (D-33).
    for value in [
        "Off", "FILE", "none", "no", "true", "false", "0", "[file]", "{a: b}", "\"\"",
    ] {
        let loaded = read(&format!("done:\n  pr_body: {value}\n"));
        assert_eq!(loaded.config.done.pr_body, PrBody::File, "{value}");
        assert_eq!(warned_keys(&loaded), ["done.pr_body"], "{value}");
    }
}
