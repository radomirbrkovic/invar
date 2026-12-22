//! End-to-end tests for `invar context size` (#245): the real binary and a real project.
//!
//! What it prints is checked against what `context show` prints for the same files,
//! character for character, so that the two can never disagree; the JSON against the
//! contract's example (`contracts/formats/context-size.md`); and the `--hook` line at
//! each boundary of the rule it follows. The rules themselves (the measurement, the
//! levels, the line) are tested in `context/tests.rs`.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::TempDir;

const MARKER: &str = "<!-- invar-context: v1 -->";

struct Project {
    dir: TempDir,
}

impl Project {
    fn new(config: &str) -> Self {
        let project = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::write(project.root().join("invar.yaml"), config).unwrap();
        project
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.root().join(name), text).unwrap();
    }

    /// A context file, marked, with `body` under the marker.
    fn context(&self, name: &str, body: &str) {
        self.write(name, &format!("{MARKER}\n{body}"));
    }

    fn invar(&self, args: &[&str]) -> assert_cmd::assert::Assert {
        Command::cargo_bin("invar")
            .unwrap()
            .args(args)
            .current_dir(self.root())
            .assert()
    }

    fn stdout(&self, args: &[&str]) -> String {
        String::from_utf8(self.invar(args).success().get_output().stdout.clone()).unwrap()
    }

    fn sizes(&self) -> serde_json::Value {
        serde_json::from_str(&self.stdout(&["context", "size", "--json"])).unwrap()
    }

    /// The `total` of one output in `context size --json`.
    fn total(&self, kind: &str) -> usize {
        let sizes = self.sizes();
        let output = sizes["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["kind"] == kind)
            .unwrap()
            .clone();
        usize::try_from(output["total"].as_u64().unwrap()).unwrap()
    }

    /// `AI_CONTEXT.md`, with a body long enough for the output `kind` to be exactly
    /// `total` characters.
    fn ai_context_to(&self, kind: &str, total: usize) {
        self.context("AI_CONTEXT.md", &"a".repeat(100));
        let framing = self.total(kind) - 100;
        self.context("AI_CONTEXT.md", &"a".repeat(total - framing));
        assert_eq!(self.total(kind), total);
    }

    fn hook(&self) -> String {
        self.stdout(&["context", "size", "--hook"])
    }
}

/// The context files in each of their four states, or `None` for absent.
const STATES: [Option<&str>; 4] = [
    None,
    Some("<!-- invar-context: v1 -->\n## Only a heading\n"),
    Some("no marker\n"),
    Some("<!-- invar-context: v1 -->\nA rule, ćirilica: ж.\n"),
];

#[test]
fn the_totals_are_the_characters_context_show_prints_for_every_state() {
    for ai in STATES {
        for business in STATES {
            let project = Project::new("");
            if let Some(text) = ai {
                project.write("AI_CONTEXT.md", text);
            }
            if let Some(text) = business {
                project.write("BUSINESS_CONTEXT.md", text);
            }
            for (kind, flag) in [("binding", "--binding"), ("conventions", "--conventions")] {
                let shown = project.stdout(&["context", "show", flag]);
                assert_eq!(
                    project.total(kind),
                    shown.chars().count(),
                    "{kind}: AI_CONTEXT {ai:?}, BUSINESS_CONTEXT {business:?}"
                );
            }
        }
    }
}

#[test]
fn the_json_is_the_contract_example() {
    let project = Project::new("context:\n  binding_limit: 1000\n");
    project.context("AI_CONTEXT.md", &"a".repeat(630));
    project.write("BUSINESS_CONTEXT.md", "no marker\n");
    let printed = project.stdout(&["context", "size", "--json"]);
    let snapshot =
        fs::read_to_string(manifest().join("tests/snapshots/context-size.json")).unwrap();
    assert_eq!(printed, snapshot);

    let contract = fs::read_to_string(
        manifest()
            .parent()
            .unwrap()
            .join("contracts/formats/context-size.md"),
    )
    .unwrap();
    let example = contract
        .split_once("## 6. Example")
        .unwrap()
        .1
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("```\n")
        .unwrap()
        .0;
    assert_eq!(example, snapshot);
}

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn over_the_limit_it_reports_and_exits_zero() {
    let project = Project::new("context:\n  binding_limit: 1000\n");
    project.ai_context_to("binding", 1001);
    // `show` refuses it ...
    project
        .invar(&["context", "show", "--binding"])
        .failure()
        .code(1);
    // ... and `size` says so, which is what it is for.
    let text = project.stdout(&["context", "size"]);
    assert!(
        text.starts_with(
            "binding context: 1001 of 1000 characters (`context.binding_limit`), over the limit"
        ),
        "{text}"
    );
    assert!(text.contains("  AI_CONTEXT.md        "), "{text}");
    assert!(
        text.contains("  BUSINESS_CONTEXT.md  0 characters (absent)"),
        "{text}"
    );
    assert!(text.contains("  labels and framing   "), "{text}");
    assert_eq!(project.sizes()["outputs"][0]["level"], "over");
}

#[test]
fn the_levels_follow_the_configured_limit_at_each_boundary() {
    let project = Project::new("context:\n  binding_limit: 1000\n");
    for (total, level) in [(900, "ok"), (901, "near"), (1000, "near"), (1001, "over")] {
        project.ai_context_to("binding", total);
        assert_eq!(project.sizes()["outputs"][0]["level"], level, "{total}");
    }
    // The default limit, 9000.
    let default = Project::new("");
    for (total, level) in [(8100, "ok"), (8101, "near")] {
        default.ai_context_to("binding", total);
        let sizes = default.sizes();
        assert_eq!(sizes["limit"], 9000);
        assert_eq!(sizes["outputs"][0]["level"], level, "{total}");
    }
}

#[test]
fn the_hook_says_nothing_at_ninety_percent_and_one_line_above_it() {
    let project = Project::new("context:\n  binding_limit: 1000\n");
    // A business file keeps the conventions well below the binding context.
    project.context("BUSINESS_CONTEXT.md", &"b".repeat(400));
    project.ai_context_to("binding", 900);
    assert_eq!(project.hook(), "");

    project.ai_context_to("binding", 901);
    let printed = project.hook();
    assert_eq!(printed.lines().count(), 1, "{printed}");
    let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
    // Only `systemMessage`: nothing for the model's context.
    assert_eq!(json.as_object().unwrap().len(), 1, "{json}");
    let line = json["systemMessage"].as_str().unwrap();
    assert!(
        line.starts_with("invar: binding context is 901 of 1000 characters, above 90% of the limit (AI_CONTEXT.md "),
        "{line}"
    );
    assert!(line.contains("BUSINESS_CONTEXT.md 400"), "{line}");
    assert!(!line.contains("conventions"), "{line}");

    project.ai_context_to("binding", 1000);
    assert!(project.hook().contains("binding context is 1000 of 1000"));

    // Over the limit, `context show --binding` already refuses it in the same start.
    project.ai_context_to("binding", 1001);
    assert_eq!(project.hook(), "");
}

#[test]
fn the_hook_names_the_conventions_near_and_over() {
    let project = Project::new("context:\n  binding_limit: 1000\n");
    // AI_CONTEXT.md alone: the binding context is the same file under a header a few
    // characters longer, so it is near first; only the conventions are checked here.
    project.ai_context_to("conventions", 900);
    let quiet = project.hook();
    assert!(!quiet.contains("conventions"), "{quiet}");

    project.ai_context_to("conventions", 901);
    let near = project.hook();
    assert!(
        near.contains("the conventions output is 901 of 1000 characters, above 90% of the limit"),
        "{near}"
    );

    project.ai_context_to("conventions", 1001);
    let over = project.hook();
    assert!(
        over.contains(
            "the conventions output is 1001 characters, over the limit of 1000, so it will be refused when an agent starts"
        ),
        "{over}"
    );
    // The binding context is over too, and left to `context show --binding`.
    assert!(!over.contains("binding context is"), "{over}");
    assert_eq!(over.lines().count(), 1, "{over}");
}

#[test]
fn the_hook_is_silent_on_an_error() {
    // Not an invar project.
    let outside = tempfile::tempdir().unwrap();
    let assert = Command::cargo_bin("invar")
        .unwrap()
        .args(["context", "size", "--hook"])
        .current_dir(outside.path())
        .assert()
        .success();
    assert!(assert.get_output().stdout.is_empty());

    // An invalid invar.yaml: `size` refuses, `size --hook` says nothing.
    let project = Project::new("context:\n  binding_limit: 20000\n");
    project.ai_context_to_unchecked();
    project.invar(&["context", "size"]).failure();
    assert_eq!(project.hook(), "");
}

impl Project {
    fn ai_context_to_unchecked(&self) {
        self.context("AI_CONTEXT.md", &"a".repeat(9_500));
    }
}

#[test]
fn json_and_hook_together_are_a_usage_error() {
    Project::new("")
        .invar(&["context", "size", "--json", "--hook"])
        .failure()
        .code(1);
}
