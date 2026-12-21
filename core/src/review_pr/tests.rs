use super::*;
use crate::git::review::parse_diff_lines;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const BASE: &str = "89abcdef0123456789abcdef0123456789abcdef";

fn heading() -> String {
    format!("REVIEW SHOP-214 at {HEAD} (Plan sha256:abc)")
}

// --- remotes ------------------------------------------------------------------------

#[test]
fn a_remote_url_in_every_form_names_its_repository() {
    for url in [
        "https://github.com/example/shop",
        "https://github.com/example/shop.git",
        "https://github.com/example/shop/",
        "https://user@github.com/example/shop.git",
        "ssh://git@github.com/example/shop.git",
        "ssh://git@github.com:22/example/shop.git",
        "git@github.com:example/shop.git",
        "git@ghe.example.org:example/shop",
    ] {
        assert_eq!(
            repository_of(url),
            Some(("example".to_owned(), "shop".to_owned())),
            "{url}"
        );
    }
    for url in ["/srv/git/shop", "C:/repos/shop", "shop", ""] {
        assert_eq!(repository_of(url), None, "{url}");
    }
}

#[test]
fn remotes_are_matched_without_case_and_each_named_once() {
    let remotes = vec![
        (
            "origin".to_owned(),
            "git@github.com:Example/Shop.git".to_owned(),
        ),
        (
            "fork".to_owned(),
            "https://github.com/someone/shop".to_owned(),
        ),
    ];
    assert_eq!(remotes_for(&remotes, "example", "shop"), ["origin"]);
    assert!(remotes_for(&remotes, "example", "other").is_empty());
}

// --- the report -----------------------------------------------------------------------

#[test]
fn a_report_is_read_into_items_of_sections() {
    let text = format!(
        "{}\r\n\r\n## Acceptance criteria\r\nAC1: met — x\r\n   Evidence: a/b.php:3 — y\r\nAC2: unclear — z\r\n   Why: w\r\n\r\n## Changes outside Scope\r\nNone found.\r\n",
        heading()
    );
    let report = parse(&text).unwrap();
    assert_eq!(report.heading.ticket, "SHOP-214");
    assert_eq!(report.heading.commit, HEAD);
    assert_eq!(report.heading.checksum, "sha256:abc");
    assert_eq!(report.items.len(), 3);
    assert_eq!(
        report.items[0].lines,
        ["AC1: met — x", "   Evidence: a/b.php:3 — y"]
    );
    assert_eq!(report.items[2].section, "Changes outside Scope");
}

#[test]
fn a_heading_that_is_not_the_reviewers_is_refused() {
    for first in [
        "REVIEW SHOP-214",
        "REVIEW SHOP-214 at abc (Plan sha256:abc)",
        &format!("REVIEW SHOP 214 at {HEAD} (Plan sha256:abc)"),
        &format!("REVIEW SHOP-214 at {HEAD} (Plan abc)"),
        "Here is the review:",
    ] {
        assert!(
            matches!(
                parse(&format!("{first}\n## A\nx\n")),
                Err(ReportError::Heading(_))
            ),
            "{first}"
        );
    }
    assert_eq!(
        parse(&format!("{}\nThe Plan is a draft.\n", heading())),
        Err(ReportError::NoSections)
    );
}

fn item(lines: &[&str]) -> Item {
    Item {
        section: "S".to_owned(),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
    }
}

#[test]
fn the_first_file_and_line_of_an_item_is_its_location() {
    let at = |lines: &[&str]| location(&item(lines));
    assert_eq!(
        at(&[
            "AC2.R1: weaker — tests/Feature/OrderTest.php",
            "   Evidence: tests/Feature/OrderTest.php:21 — x; app/X.php:3"
        ]),
        Some(Location {
            path: "tests/Feature/OrderTest.php".to_owned(),
            line: 21,
            base: false
        })
    );
    assert_eq!(
        at(&["- tests/Feature/OrderTest.php:21 (base) — a test — weakened — x"]),
        Some(Location {
            path: "tests/Feature/OrderTest.php".to_owned(),
            line: 21,
            base: true
        })
    );
    assert_eq!(
        at(&["- `app/Order.php:15-21` — x"]).map(|l| (l.path, l.line)),
        Some(("app/Order.php".to_owned(), 15))
    );
    assert_eq!(
        at(&["- .github/workflows/ci.yml:4 — x"]).map(|l| l.path),
        Some(".github/workflows/ci.yml".to_owned())
    );
    // An id is not a file, and neither is a time.
    assert_eq!(
        at(&["AC3: unclear — at 10:30", "   Why: AC1: no test"]),
        None
    );
    assert_eq!(at(&["- app/Order.php — changed"]), None);
}

// --- the diff's lines -----------------------------------------------------------------

const PATCH: &str = "\
diff --git a/app/Order.php b/app/Order.php
index 1..2 100644
--- a/app/Order.php
+++ b/app/Order.php
@@ -10,7 +10,8 @@ class Order
 x
@@ -40 +41,0 @@
-y
diff --git a/app/Old.php b/app/New.php
similarity index 90%
rename from app/Old.php
rename to app/New.php
--- a/app/Old.php
+++ b/app/New.php
@@ -1,3 +1,4 @@
 a
diff --git a/app/Added.php b/app/Added.php
new file mode 100644
--- /dev/null
+++ b/app/Added.php
@@ -0,0 +1,5 @@
+a
diff --git a/app/Gone.php b/app/Gone.php
deleted file mode 100644
--- a/app/Gone.php
+++ /dev/null
@@ -1,2 +0,0 @@
-a
diff --git \"a/app/caf\\303\\251.php\" \"b/app/caf\\303\\251.php\"
--- \"a/app/caf\\303\\251.php\"
+++ \"b/app/caf\\303\\251.php\"
@@ -1 +1 @@
";

#[test]
fn a_patch_is_read_into_the_lines_each_side_shows() {
    let files = parse_diff_lines(PATCH);
    assert_eq!(files.len(), 5);
    assert_eq!(files[0].new_path.as_deref(), Some("app/Order.php"));
    assert_eq!(files[0].old, [(10, 17), (40, 41)]);
    assert_eq!(files[0].new, [(10, 18), (41, 41)]);
    assert_eq!(files[1].old_path.as_deref(), Some("app/Old.php"));
    assert_eq!(files[1].new_path.as_deref(), Some("app/New.php"));
    assert_eq!(files[2].old_path, None);
    assert_eq!(files[3].new_path, None);
    assert_eq!(files[4].new_path, None, "a quoted path is left out");

    let at = |path: &str, line: u64, base: bool| {
        side_of(
            &files,
            &Location {
                path: path.to_owned(),
                line,
                base,
            },
        )
    };
    assert_eq!(at("app/Order.php", 10, false), Some("RIGHT"));
    assert_eq!(at("app/Order.php", 17, false), Some("RIGHT"));
    assert_eq!(at("app/Order.php", 18, false), None);
    assert_eq!(at("app/Order.php", 40, true), Some("LEFT"));
    assert_eq!(at("app/Order.php", 40, false), None);
    assert_eq!(at("app/New.php", 2, false), Some("RIGHT"));
    assert_eq!(at("app/Old.php", 2, false), None);
    assert_eq!(at("app/Old.php", 2, true), Some("LEFT"));
    assert_eq!(at("app/Added.php", 5, false), Some("RIGHT"));
    assert_eq!(at("app/Gone.php", 2, true), Some("LEFT"));
}

// --- the payload ----------------------------------------------------------------------

fn report_text() -> String {
    format!(
        "{}\n\n\
         ## Acceptance criteria\n\
         AC1: met — cancels\n   Evidence: app/Order.php:12 — `cancel()`\n\
         AC2: not met — the \"reserved\" stock\n   Evidence: app/Order.php:11 — a `\\` and a tab\there\n\
         \n\
         ## Locked acceptance tests\n\
         AC1: asserts — tests/OrderTest.php\n\
         AC2: weaker — tests/OrderTest.php\n   Evidence: tests/OrderTest.php:90 — status only\n\
         \n\
         ## Tests changed on the branch\n\
         - app/Order.php:40 (base) — keeps the order — removed — deleted ✓\n\
         - app/Order.php:13 — refuses — strengthened — AC2\n\
         - app/Order.php:14 — renames — neutral — nothing\n\
         \n\
         ## Changes outside Scope\n\
         None found.\n",
        heading()
    )
}

#[test]
fn the_payload_places_findings_and_escapes_every_character() {
    let report = parse(&report_text()).unwrap();
    let files = parse_diff_lines(PATCH);
    let value = payload(&report, BASE, &files);
    // Through JSON text and back: what `gh api --input -` reads.
    let text = value.to_string();
    let read: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(read, value);

    assert_eq!(read["event"], "COMMENT");
    assert_eq!(read["commit_id"], HEAD);
    let comments = read["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 2, "{comments:?}");
    assert_eq!(comments[0]["line"], 11);
    assert_eq!(comments[0]["side"], "RIGHT");
    assert_eq!(
        comments[0]["body"],
        "**invar reviewer** — Acceptance criteria\n\nAC2: not met — the \"reserved\" stock\n   \
         Evidence: app/Order.php:11 — a `\\` and a tab\there"
    );
    assert_eq!(comments[1]["line"], 40);
    assert_eq!(comments[1]["side"], "LEFT");
    assert!(comments[1]["body"].as_str().unwrap().ends_with("deleted ✓"));

    let body = read["body"].as_str().unwrap();
    assert!(body.starts_with(PROVENANCE), "{body}");
    assert!(body.contains(&format!(
        "Plan SHOP-214 sha256:abc, commit {HEAD}, base {BASE};"
    )));
    assert!(
        body.contains("2 finding(s) on lines of this diff are inline comments; 1 more are below.")
    );
    assert!(body.contains("\nMet: AC1\n"), "{body}");
    assert!(body.contains("\nLocked tests that assert: AC1\n"), "{body}");
    assert!(
        body.contains("\nTests strengthened: app/Order.php:13\n"),
        "{body}"
    );
    assert!(
        body.contains("\nTests neutral: app/Order.php:14\n"),
        "{body}"
    );
    assert!(body.contains("### Locked acceptance tests\n\nAC2: weaker — tests/OrderTest.php\n   Evidence: tests/OrderTest.php:90"));
    assert!(!body.contains("None found"));
    assert!(!text.contains("APPROVE") && !text.contains("REQUEST_CHANGES"));
}

#[test]
fn a_report_with_nothing_found_posts_only_its_body() {
    let report = parse(&format!(
        "{}\n## Acceptance criteria\nAC1: met — x\n   Evidence: app/Order.php:12 — y\n",
        heading()
    ))
    .unwrap();
    let value = payload(&report, BASE, &parse_diff_lines(PATCH));
    assert_eq!(value["comments"], json!([]));
    assert!(
        value["body"]
            .as_str()
            .unwrap()
            .contains("0 finding(s) on lines of this diff are inline comments.\n\nMet: AC1")
    );
}
