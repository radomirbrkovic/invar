//! Tests for `context show` (M1-14): which files are loaded and which are not,
//! the limit on the binding output, and the order and budget of the decision
//! log.
//!
//! The command as a whole — what reaches stdout and stderr, and the exit code —
//! is tested in `tests/context_show.rs`.

use std::fs;

use tempfile::TempDir;

use super::{
    Binding, ContextError, Decisions, FileSize, FileState, Kind, Level, MARKER, MAX_CHARS,
    MAX_ENTRIES, Measured, State, classify, load_binding, load_decisions, planner_output,
    warning_line,
};
use crate::format::decision::{Entry, FileName, Type};
use crate::fs::ProjectRoot;

// --- fixtures ------------------------------------------------------------------

fn project() -> (TempDir, ProjectRoot) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("invar.yaml"), "").unwrap();
    let root = ProjectRoot::for_test(dir.path());
    (dir, root)
}

fn write(root: &ProjectRoot, name: &str, text: &str) {
    fs::write(root.path().join(name), text).unwrap();
}

/// `body` under the marker.
fn marked(body: &str) -> String {
    format!("{MARKER}\n{body}")
}

fn binding(root: &ProjectRoot) -> Binding {
    load_binding(root).unwrap()
}

/// A decision entry for `module`, written at 16:37:`second` UTC the way the
/// core writes one. Every entry in a test needs its own second. Returns the id.
fn add_entry(root: &ProjectRoot, module: &str, second: u32, body: &str) -> String {
    let id = format!("d-{:08x}", 0xabc0_0000 + second);
    let entry = Entry {
        id: id.clone(),
        date: format!("2026-10-06T18:37:{second:02}+02:00"),
        ticket: "SHOP-1".to_owned(),
        module: module.to_owned(),
        kind: Type::Note,
        acceptance: None,
        approval_id: None,
        approved_checksum: None,
        body: body.to_owned(),
    };
    let name = FileName {
        stamp: format!("2026-10-06-1637{second:02}"),
        module: module.to_owned(),
        slug: "shop-1".to_owned(),
    };
    fs::create_dir_all(root.decisions_dir()).unwrap();
    fs::write(root.decisions_dir().join(name.render(1)), entry.render()).unwrap();
    id
}

fn decisions(root: &ProjectRoot) -> Decisions {
    load_decisions(root).unwrap()
}

/// Where each needle first appears in `haystack`, which must be in order.
fn in_order(haystack: &str, needles: &[&str]) -> bool {
    let positions: Vec<usize> = needles
        .iter()
        .map(|needle| {
            haystack
                .find(needle)
                .unwrap_or_else(|| panic!("no {needle:?} in:\n{haystack}"))
        })
        .collect();
    positions.windows(2).all(|pair| pair[0] < pair[1])
}

// --- the marker --------------------------------------------------------------------

#[test]
fn a_marked_file_is_loaded_without_its_marker() {
    let (_dir, root) = project();
    write(
        &root,
        "AI_CONTEXT.md",
        &marked("# AI_CONTEXT.md\n\n## Layers\n\n- No SQLAlchemy in routers.\n"),
    );

    match &binding(&root).files[0].state {
        State::Loaded(text) => {
            assert!(text.starts_with("# AI_CONTEXT.md"), "{text}");
            assert!(text.ends_with("routers."), "{text:?}");
            assert!(!text.contains("invar-context"), "{text}");
        }
        other => panic!("expected Loaded, got {other:?}"),
    }
}

#[test]
fn the_marker_may_follow_a_bom_blank_lines_and_spaces_and_use_crlf() {
    for text in [
        "\u{FEFF}<!-- invar-context: v1 -->\nBody.\n",
        "<!-- invar-context: v1 -->\r\nBody.\r\n",
        "<!-- invar-context: v1 -->\rBody.\r",
        "\n\n  <!-- invar-context: v1 -->  \nBody.\n",
    ] {
        assert_eq!(
            classify(text),
            State::Loaded("Body.".to_owned()),
            "{text:?}"
        );
    }
}

#[test]
fn a_file_whose_first_non_blank_line_is_not_the_marker_is_unrecognized() {
    for text in [
        "Body.\n",
        // Further down is not the top: a document that only quotes the marker
        // must not be loaded as binding context.
        "# Title\n<!-- invar-context: v1 -->\nBody.\n",
        "```\n<!-- invar-context: v1 -->\n```\n",
        "> <!-- invar-context: v1 -->\nBody.\n",
        // Another version, a different spelling, something after it.
        "<!-- invar-context: v2 -->\nBody.\n",
        "<!--invar-context: v1-->\nBody.\n",
        "<!-- invar-context: v1 --> and more\nBody.\n",
        // Nothing at all.
        "",
        "   \n\n",
    ] {
        assert_eq!(classify(text), State::Unrecognized, "{text:?}");
    }
}

#[test]
fn only_blank_lines_headings_and_comments_after_the_marker_make_a_file_empty() {
    // What `init` writes (§5) is empty: switching nothing on that the team did
    // not ask for.
    for body in [
        "",
        "\n\n   \n",
        "# BUSINESS_CONTEXT.md\n\n## Invariants\n\n## Regional / parameterized facts\n",
        "# BUSINESS_CONTEXT.md\n\n## Terms\n\n## Invariants\n\n## Regional / parameterized facts\n",
        "<!-- TODO: fill in -->\n## Layers\n",
        "<!--\nmore than\none line\n-->\n# Heading\n",
        "#\n",
        "###### the sixth level\n",
        // Never closed: the rest is hidden, as it is when rendered.
        "<!-- never closed\nText that is hidden.\n",
    ] {
        assert_eq!(classify(&marked(body)), State::Empty, "{body:?}");
    }
}

#[test]
fn anything_else_after_the_marker_is_content() {
    for body in [
        "One sentence.\n",
        "## Invariants\n- Every query is scoped to the account.\n",
        "## Terms\n- Available balance: what a customer can spend now.\n",
        "| Country | Provider |\n|---|---|\n",
        "#hashtag\n",
        "####### seven hashes is not a heading\n",
        "<!-- a note -->\nreal text\n",
        "```\ncode\n```\n",
    ] {
        assert!(
            matches!(classify(&marked(body)), State::Loaded(_)),
            "{body:?}"
        );
    }
}

// --- what is printed -----------------------------------------------------------------

#[test]
fn both_files_are_printed_with_their_origin_in_a_fixed_order() {
    let (_dir, root) = project();
    write(
        &root,
        "BUSINESS_CONTEXT.md",
        &marked("Invariant: scope by account.\n"),
    );
    write(
        &root,
        "AI_CONTEXT.md",
        &marked("Convention: thin controllers.\n"),
    );

    let out = binding(&root).render();

    assert!(out.starts_with("=== invar: binding context ===\n"), "{out}");
    assert!(
        in_order(
            &out,
            &[
                "=== AI_CONTEXT.md — this project's own conventions; binding ===",
                "Convention: thin controllers.",
                "=== end of AI_CONTEXT.md ===",
                "=== BUSINESS_CONTEXT.md — business rules the application must obey; binding ===",
                "Invariant: scope by account.",
                "=== end of BUSINESS_CONTEXT.md ===",
            ]
        ),
        "{out}"
    );
    assert!(!out.contains("invar-context"), "the marker is not content");
    // The first line of hook output must not look like JSON.
    assert!(!out.starts_with('{'));
    assert_eq!(out, binding(&root).render(), "not deterministic");
}

#[test]
fn a_file_that_is_not_loaded_prints_nothing_of_itself() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", "Unmarked: SECRET-RULE.\n");
    write(
        &root,
        "BUSINESS_CONTEXT.md",
        &marked("Invariant: scope by account.\n"),
    );

    let found = binding(&root);
    let out = found.render();

    assert!(!out.contains("SECRET-RULE"), "{out}");
    assert!(!out.contains("AI_CONTEXT.md"), "{out}");
    assert!(out.contains("Invariant: scope by account."), "{out}");
    assert_eq!(found.unrecognized(), ["AI_CONTEXT.md"]);
}

#[test]
fn an_empty_marked_file_is_indistinguishable_from_an_absent_one() {
    let (_absent_dir, absent) = project();
    let (_empty_dir, empty) = project();
    write(
        &empty,
        "AI_CONTEXT.md",
        &marked("# AI_CONTEXT.md\n\n## Layers\n"),
    );
    write(
        &empty,
        "BUSINESS_CONTEXT.md",
        &marked("# BUSINESS_CONTEXT.md\n\n## Invariants\n\n## Regional / parameterized facts\n"),
    );
    for root in [&absent, &empty] {
        add_entry(root, "global", 10, "Same entry in both.");
    }

    let (a, e) = (binding(&absent), binding(&empty));

    assert_eq!(a.render(), "");
    assert_eq!(a.render(), e.render());
    assert_eq!(a.unrecognized(), e.unrecognized());
    assert!(a.unrecognized().is_empty(), "nothing to report for either");
    assert_eq!(
        a.render_as_within(Kind::Binding, 0).unwrap(),
        e.render_as_within(Kind::Binding, 0).unwrap()
    );
    assert_eq!(
        planner_output(&a, &decisions(&absent)),
        planner_output(&e, &decisions(&empty))
    );
}

#[test]
fn a_context_file_that_cannot_be_read_is_an_error_not_an_absence() {
    // "Cannot tell" must not be taken for "not there": that would drop the
    // invariants because of a permissions problem and say nothing.
    let (_dir, root) = project();
    fs::create_dir(root.path().join("AI_CONTEXT.md")).unwrap();

    let err = load_binding(&root).unwrap_err();

    assert!(matches!(err, ContextError::Read { .. }), "{err}");
    assert!(err.to_string().contains("AI_CONTEXT.md"), "{err}");
}

#[test]
fn a_context_file_that_is_not_utf8_is_an_error() {
    let (_dir, root) = project();
    fs::write(
        root.path().join("BUSINESS_CONTEXT.md"),
        b"\xFF\xFE not text",
    )
    .unwrap();

    let err = load_binding(&root).unwrap_err();

    assert!(
        matches!(err, ContextError::NotUtf8 { valid_up_to: 0, .. }),
        "{err}"
    );
    assert!(err.to_string().contains("UTF-8"), "{err}");
}

// --- the limit -----------------------------------------------------------------------

#[test]
fn the_limit_is_on_the_whole_output_exactly() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"a".repeat(300)));
    let found = binding(&root);
    let total = found.render().chars().count();

    assert_eq!(
        found.render_as_within(Kind::Binding, total).unwrap(),
        found.render()
    );
    match found.render_as_within(Kind::Binding, total - 1) {
        Err(ContextError::OverLimit(over)) => {
            assert_eq!((over.total, over.limit), (total, total - 1));
        }
        other => panic!("expected OverLimit, got {other:?}"),
    }
}

#[test]
fn an_output_over_the_limit_names_both_files_their_sizes_and_the_limit() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"a".repeat(37)));
    write(&root, "BUSINESS_CONTEXT.md", &marked(&"b".repeat(53)));

    let err = binding(&root)
        .render_as_within(Kind::Binding, 100)
        .unwrap_err();

    let ContextError::OverLimit(over) = &err else {
        panic!("expected OverLimit, got {err:?}");
    };
    assert_eq!(over.files.len(), 2);
    assert_eq!(
        (over.files[0].name, over.files[0].chars),
        ("AI_CONTEXT.md", 37)
    );
    assert_eq!(
        (over.files[1].name, over.files[1].chars),
        ("BUSINESS_CONTEXT.md", 53)
    );
    // What the labels and framing add is what is left of the total.
    assert_eq!(over.framing, over.total - 37 - 53);
    assert!(over.framing > 0);

    let message = err.to_string();
    assert!(
        message.contains(&format!(
            "binding context is {} characters, over the limit of 100",
            over.total
        )),
        "{message}"
    );
    assert!(
        message.contains("`context.binding_limit` in invar.yaml"),
        "{message}"
    );
    assert!(message.contains("AI_CONTEXT.md"), "{message}");
    assert!(message.contains("BUSINESS_CONTEXT.md"), "{message}");
    assert!(message.contains("labels and framing"), "{message}");
    assert!(message.contains("do not raise the limit"), "{message}");
}

#[test]
fn a_file_that_is_not_in_the_output_is_still_named_with_why() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"a".repeat(200)));
    // No BUSINESS_CONTEXT.md at all.

    let err = binding(&root)
        .render_as_within(Kind::Binding, 50)
        .unwrap_err();

    let ContextError::OverLimit(over) = &err else {
        panic!("expected OverLimit, got {err:?}");
    };
    assert_eq!(
        (over.files[1].name, over.files[1].chars),
        ("BUSINESS_CONTEXT.md", 0)
    );
    assert!(err.to_string().contains("BUSINESS_CONTEXT.md"));
    assert!(err.to_string().contains("(absent)"), "{err}");
}

#[test]
fn the_limit_counts_characters_not_bytes() {
    // The hook's cap is in characters. 4,000 of these are 8,000 bytes.
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"ć".repeat(4000)));
    let found = binding(&root);

    assert!(found.render().len() > 5000, "more than 5000 bytes");
    assert!(
        found.render().chars().count() <= 5000,
        "within 5000 characters"
    );
    assert!(found.render_as_within(Kind::Binding, 5000).is_ok());
}

#[test]
fn nothing_loaded_is_never_over_any_limit() {
    let (_dir, root) = project();
    assert_eq!(
        binding(&root).render_as_within(Kind::Binding, 0).unwrap(),
        ""
    );
}

// --- the decision log ---------------------------------------------------------------------

#[test]
fn every_entry_is_shown_whatever_its_module_newest_first() {
    let (_dir, root) = project();
    add_entry(&root, "orders", 10, "orders-old");
    add_entry(&root, "global", 20, "global-old");
    add_entry(&root, "billing", 30, "billing-entry");
    add_entry(&root, "payments", 40, "payments-entry");
    add_entry(&root, "global", 50, "global-new");

    let found = decisions(&root);
    let out = found.render();

    assert!(
        in_order(
            &out,
            &[
                "global-new",
                "payments-entry",
                "billing-entry",
                "global-old",
                "orders-old"
            ]
        ),
        "{out}"
    );
    assert_eq!(found.shown.len(), 5);
    assert_eq!(found.omitted, 0);
    assert!(!out.contains("--module"), "{out}");
    assert!(!out.contains("Other modules"), "{out}");
}

#[test]
fn an_entry_is_a_header_line_and_its_text() {
    let (_dir, root) = project();
    let id = add_entry(&root, "orders", 12, "Reservation is released on cancel.");

    let found = decisions(&root);

    assert_eq!(
        found.shown,
        [format!(
            "[2026-10-06T18:37:12+02:00] note · SHOP-1 · orders · {id}\n\
             Reservation is released on cancel.\n"
        )]
    );
}

#[test]
fn at_most_fifty_entries_are_shown_and_the_rest_are_counted() {
    let (_dir, root) = project();
    for second in 0..60 {
        add_entry(&root, "global", second, &format!("Entry {second}."));
    }

    let found = decisions(&root);
    let out = found.render();

    assert_eq!(found.shown.len(), MAX_ENTRIES);
    assert_eq!(found.omitted, 10);
    // The newest fifty: 59 down to 10.
    assert!(found.shown[0].contains("Entry 59."));
    assert!(found.shown[MAX_ENTRIES - 1].contains("Entry 10."));
    assert!(!out.contains("Entry 9."), "an older entry was shown");
    assert!(
        out.contains(
            "(10 older entries are not shown: the limit is 50 entries or about 4000 tokens.)"
        ),
        "{out}"
    );
}

#[test]
fn the_character_budget_stops_before_an_entry_that_would_not_fit() {
    let (_dir, root) = project();
    for second in 10..15 {
        add_entry(&root, "global", second, &"x".repeat(5000));
    }

    let found = decisions(&root);

    // 5,000 characters and a header each: three fit in 16,000, a fourth does
    // not — and an entry is never cut in the middle.
    assert_eq!(found.shown.len(), 3);
    assert_eq!(found.omitted, 2);
    let used: usize = found.shown.iter().map(|text| text.chars().count()).sum();
    assert!(used <= MAX_CHARS, "{used}");
    assert!(
        found
            .shown
            .iter()
            .all(|text| text.contains(&"x".repeat(5000)))
    );
    assert!(found.render().contains("(2 older entries are not shown"));
}

#[test]
fn an_entry_that_cannot_be_read_is_skipped_and_reported_and_the_rest_are_shown() {
    let (_dir, root) = project();
    add_entry(&root, "global", 10, "A good entry.");
    fs::write(
        root.decisions_dir()
            .join("2026-10-06-163799-global-broken.md"),
        "no front matter\n",
    )
    .unwrap();

    let found = decisions(&root);

    assert_eq!(found.shown.len(), 1);
    assert_eq!(found.total, 1, "the broken one is not an entry");
    assert_eq!(found.unreadable.len(), 1);
    assert!(
        found.unreadable[0]
            .0
            .ends_with("2026-10-06-163799-global-broken.md")
    );
}

#[test]
fn a_log_with_no_entries_renders_nothing() {
    let (_dir, root) = project();
    assert_eq!(decisions(&root).render(), "");

    fs::create_dir_all(root.decisions_dir()).unwrap();
    assert_eq!(decisions(&root).render(), "");
}

// --- both together ----------------------------------------------------------------------------

#[test]
fn the_planner_reads_the_binding_context_then_the_log() {
    let (_dir, root) = project();
    write(
        &root,
        "AI_CONTEXT.md",
        &marked("Convention: thin controllers.\n"),
    );
    add_entry(&root, "global", 10, "global-a");

    let found = binding(&root);
    let log = decisions(&root);
    let out = planner_output(&found, &log);

    assert_eq!(out, format!("{}\n{}", found.render(), log.render()));
    assert!(
        in_order(
            &out,
            &[
                "Convention: thin controllers.",
                "global-a",
                "=== end of decision log ==="
            ]
        ),
        "{out}"
    );
}

#[test]
fn the_planner_output_is_whichever_part_there_is() {
    let (_dir, root) = project();
    assert_eq!(planner_output(&binding(&root), &decisions(&root)), "");

    write(
        &root,
        "AI_CONTEXT.md",
        &marked("Convention: thin controllers.\n"),
    );
    let only_binding = planner_output(&binding(&root), &decisions(&root));
    assert_eq!(only_binding, binding(&root).render());

    let (_other_dir, other) = project();
    add_entry(&other, "global", 10, "global-a");
    let only_log = planner_output(&binding(&other), &decisions(&other));
    assert_eq!(only_log, decisions(&other).render());
}

// --- the conventions (M1-23) ------------------------------------------------------------------

#[test]
fn the_conventions_are_ai_context_alone_with_its_origin() {
    let (_dir, root) = project();
    write(
        &root,
        "AI_CONTEXT.md",
        &marked("Convention: thin controllers.\n"),
    );
    write(
        &root,
        "BUSINESS_CONTEXT.md",
        &marked("BUSINESS-ONLY-TEXT: scope by account.\n"),
    );
    add_entry(&root, "global", 10, "LOG-ONLY-TEXT");

    let out = binding(&root).render_as(Kind::Conventions);

    assert!(out.starts_with("=== invar: conventions ===\n"), "{out}");
    assert!(
        in_order(
            &out,
            &[
                "=== AI_CONTEXT.md — this project's own conventions; binding ===",
                "Convention: thin controllers.",
                "=== end of AI_CONTEXT.md ===",
            ]
        ),
        "{out}"
    );
    assert!(!out.contains("BUSINESS-ONLY-TEXT"), "{out}");
    assert!(!out.contains("BUSINESS_CONTEXT.md"), "{out}");
    assert!(!out.contains("LOG-ONLY-TEXT"), "{out}");
    assert!(!out.contains("invar-context"), "the marker is not content");
    assert!(out.ends_with("=== end of AI_CONTEXT.md ===\n"), "{out}");
}

#[test]
fn the_binding_output_is_unchanged_by_the_second_kind() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked("Convention.\n"));
    write(&root, "BUSINESS_CONTEXT.md", &marked("Invariant.\n"));
    let found = binding(&root);

    assert_eq!(found.render(), found.render_as(Kind::Binding));
    assert!(
        found
            .render()
            .starts_with("=== invar: binding context ===\n")
    );
}

#[test]
fn conventions_without_a_loaded_ai_context_print_nothing_whatever_the_business_file_holds() {
    let (_absent_dir, absent) = project();
    let (_empty_dir, empty) = project();
    let (_unmarked_dir, unmarked) = project();
    write(
        &empty,
        "AI_CONTEXT.md",
        &marked("# AI_CONTEXT.md\n\n## Layers\n"),
    );
    write(&unmarked, "AI_CONTEXT.md", "Unmarked convention.\n");
    for root in [&absent, &empty, &unmarked] {
        write(root, "BUSINESS_CONTEXT.md", &marked("Invariant.\n"));
    }

    for root in [&absent, &empty, &unmarked] {
        assert_eq!(binding(root).render_as(Kind::Conventions), "");
        assert_eq!(
            binding(root)
                .render_as_within(Kind::Conventions, 0)
                .unwrap(),
            ""
        );
    }
    // Absent and empty are indistinguishable; unmarked is reported.
    assert!(
        binding(&absent)
            .unrecognized_in(Kind::Conventions)
            .is_empty()
    );
    assert!(
        binding(&empty)
            .unrecognized_in(Kind::Conventions)
            .is_empty()
    );
    assert_eq!(
        binding(&unmarked).unrecognized_in(Kind::Conventions),
        ["AI_CONTEXT.md"]
    );
}

#[test]
fn an_unmarked_business_file_is_not_the_conventions_business() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked("Convention.\n"));
    write(&root, "BUSINESS_CONTEXT.md", "No marker.\n");
    let found = binding(&root);

    assert!(found.unrecognized_in(Kind::Conventions).is_empty());
    assert_eq!(
        found.unrecognized_in(Kind::Binding),
        ["BUSINESS_CONTEXT.md"]
    );
}

#[test]
fn the_conventions_limit_is_on_exactly_what_is_printed_and_names_only_ai_context() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"a".repeat(300)));
    // A large business file must not count against the coder's output.
    write(&root, "BUSINESS_CONTEXT.md", &marked(&"b".repeat(5_000)));
    let found = binding(&root);
    let total = found.render_as(Kind::Conventions).chars().count();

    assert!(found.render_as_within(Kind::Conventions, total).is_ok());
    let err = found
        .render_as_within(Kind::Conventions, total - 1)
        .unwrap_err();
    let ContextError::OverLimit(over) = &err else {
        panic!("expected OverLimit, got {err:?}");
    };
    assert_eq!((over.total, over.limit), (total, total - 1));
    assert_eq!(over.files.len(), 1);
    assert_eq!(
        (over.files[0].name, over.files[0].chars),
        ("AI_CONTEXT.md", 300)
    );
    let message = err.to_string();
    assert!(
        message.contains(&format!(
            "the conventions output is {total} characters, over the limit of {}",
            total - 1
        )),
        "{message}"
    );
    assert!(!message.contains("BUSINESS_CONTEXT.md"), "{message}");
}

// --- the measurement (#245) -----------------------------------------------------------

/// Each state a context file can be in, as a text to write, or `None` for absent.
const STATES: [(&str, Option<&str>); 4] = [
    ("absent", None),
    (
        "empty",
        Some("<!-- invar-context: v1 -->\n## Heading\n<!-- a comment -->\n"),
    ),
    ("unrecognized", Some("no marker here\n")),
    (
        "loaded",
        Some("<!-- invar-context: v1 -->\nThe team's rule, ćirilica: ж.\n"),
    ),
];

#[test]
fn the_measurement_is_exactly_what_show_prints_for_every_state_of_both_files() {
    for (ai_state, ai) in STATES {
        for (business_state, business) in STATES {
            let (_dir, root) = project();
            if let Some(text) = ai {
                write(&root, "AI_CONTEXT.md", text);
            }
            if let Some(text) = business {
                write(&root, "BUSINESS_CONTEXT.md", text);
            }
            let found = binding(&root);
            for kind in [Kind::Binding, Kind::Conventions] {
                let case =
                    format!("{kind:?}: AI_CONTEXT {ai_state}, BUSINESS_CONTEXT {business_state}");
                let measured = found.measure(kind);
                // What `context show` prints is what was measured, to the character.
                let shown = found.render_as_within(kind, 10_000).unwrap();
                assert_eq!(measured.text, shown, "{case}");
                assert_eq!(measured.total, shown.chars().count(), "{case}");
                let in_files: usize = measured.files.iter().map(|f| f.chars).sum();
                assert_eq!(in_files + measured.framing, measured.total, "{case}");
                let names: Vec<&str> = measured.files.iter().map(|f| f.name).collect();
                let expected: &[&str] = match kind {
                    Kind::Binding => &["AI_CONTEXT.md", "BUSINESS_CONTEXT.md"],
                    Kind::Conventions => &["AI_CONTEXT.md"],
                };
                assert_eq!(names, expected, "{case}");
                assert_eq!(measured.files[0].state.as_str(), ai_state, "{case}");
                if kind == Kind::Binding {
                    assert_eq!(measured.files[1].state.as_str(), business_state, "{case}");
                }
                for file in &measured.files {
                    if file.state != FileState::Loaded {
                        assert_eq!(file.chars, 0, "{case}: {}", file.name);
                    }
                }
            }
        }
    }
}

#[test]
fn a_loaded_file_counts_its_text_after_the_marker_in_characters() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"ć".repeat(40)));
    let measured = binding(&root).measure(Kind::Binding);
    assert_eq!(measured.files[0].chars, 40);
    assert_eq!(measured.files[0].state, FileState::Loaded);
}

#[test]
fn above_ninety_percent_and_above_the_limit_are_integer_boundaries() {
    for (total, level) in [
        (0, Level::Ok),
        (900, Level::Ok),
        (901, Level::Near),
        (1000, Level::Near),
        (1001, Level::Over),
    ] {
        assert_eq!(Level::of(total, 1000), level, "{total} of 1000");
    }
    // The default limit, 9000: 90% is 8100.
    for (total, level) in [
        (8100, Level::Ok),
        (8101, Level::Near),
        (9000, Level::Near),
        (9001, Level::Over),
    ] {
        assert_eq!(Level::of(total, 9000), level, "{total} of 9000");
    }
    // A limit whose 90% is not whole: 10 * 905 = 9050 > 9 * 1005 = 9045.
    assert_eq!(Level::of(904, 1005), Level::Ok);
    assert_eq!(Level::of(905, 1005), Level::Near);
}

fn measured(kind: Kind, total: usize) -> Measured {
    let ai = total / 2;
    let business = if kind == Kind::Binding { total / 4 } else { 0 };
    let mut files = vec![FileSize {
        name: "AI_CONTEXT.md",
        chars: ai,
        state: FileState::Loaded,
    }];
    if kind == Kind::Binding {
        files.push(FileSize {
            name: "BUSINESS_CONTEXT.md",
            chars: business,
            state: FileState::Loaded,
        });
    }
    Measured {
        kind,
        text: String::new(),
        total,
        framing: total - ai - business,
        files,
    }
}

#[test]
fn the_warning_line_names_what_is_near_and_the_conventions_over() {
    let line = |binding: usize, conventions: usize| {
        warning_line(
            &measured(Kind::Binding, binding),
            &measured(Kind::Conventions, conventions),
            1000,
        )
    };

    // Nothing at 90% or below.
    assert_eq!(line(900, 900), None);

    // The binding context above 90%: named, with its files and framing.
    let near = line(901, 100).unwrap();
    assert!(near.starts_with("invar: binding context is 901 of 1000 characters, above 90% of the limit (AI_CONTEXT.md 450, BUSINESS_CONTEXT.md 225, labels and framing 226)"), "{near}");
    assert!(!near.contains("conventions"), "{near}");
    assert!(near.contains("`invar context size`"), "{near}");
    assert!(!near.contains('\n'), "one line: {near}");
    assert!(
        line(1000, 100)
            .unwrap()
            .contains("binding context is 1000 of 1000")
    );

    // The binding context over the limit: `context show --binding` says so already.
    assert_eq!(line(1001, 100), None);

    // The conventions above 90%, and over: named either way; over says it is refused.
    let conventions = line(100, 901).unwrap();
    assert!(conventions.starts_with("invar: the conventions output is 901 of 1000 characters, above 90% of the limit (AI_CONTEXT.md 450, labels and framing 451)"), "{conventions}");
    assert!(!conventions.contains("binding context"), "{conventions}");
    let over = line(100, 1001).unwrap();
    assert!(over.contains("the conventions output is 1001 characters, over the limit of 1000, so it will be refused when an agent starts"), "{over}");

    // Both: the binding context near and the conventions over, in one line.
    let both = line(950, 1001).unwrap();
    assert!(both.contains("binding context is 950 of 1000"), "{both}");
    assert!(
        both.contains("; the conventions output is 1001 characters, over the limit"),
        "{both}"
    );
    assert!(!both.contains('\n'), "{both}");

    // The binding context over and the conventions over: only the conventions.
    let only = line(1100, 1001).unwrap();
    assert!(!only.contains("binding context"), "{only}");
    assert!(only.contains("the conventions output is 1001"), "{only}");
}

#[test]
fn a_file_not_loaded_is_left_out_of_the_warning_line() {
    let (_dir, root) = project();
    write(&root, "AI_CONTEXT.md", &marked(&"a".repeat(100)));
    let found = binding(&root);
    let binding = found.measure(Kind::Binding);
    let conventions = found.measure(Kind::Conventions);
    let line = warning_line(&binding, &conventions, binding.total).unwrap();
    assert!(line.contains("AI_CONTEXT.md 100"), "{line}");
    assert!(!line.contains("BUSINESS_CONTEXT.md"), "{line}");
}
