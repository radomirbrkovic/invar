//! Tests for what the gate shows of a revised Plan (#186): the comparison by id and
//! heading, and its lines. Finding the approved text in git is tested end to end, in
//! `tests/plan_approve_revised.rs`.

use std::path::PathBuf;

use super::{Change, Kind, Revision, compare, gate_text};
use crate::format::plan::{Mode, Plan};

/// A light-mode draft with `criteria` and `scope`, and `extra` between the criteria
/// and the Implementation context.
fn plan(criteria: &str, scope: &str, extra: &str) -> Plan {
    let text = format!(
        "---\nTicket: SHOP-214\nModule: orders\nStatus: draft\nApproved-by:\nApproved-at:\n\
         Approved-checksum:\n---\n\n## Ticket\nCancel an unpaid order.\n\n## Intent\nIt.\n\n\
         ## Scope\n{scope}\n\n## Open questions / answers\nNone.\n\n\
         ## Rejected alternatives\nNone.\n\n## Acceptance criteria\n{criteria}\n\n{extra}\
         ## Implementation context\n- AI_CONTEXT: controllers stay thin.\n"
    );
    Plan::parse(&text, Mode::Light).unwrap_or_else(|problems| panic!("{problems}"))
}

const AC1: &str = "- AC1: Given an unpaid order, when its owner cancels it, then it is cancelled.";

const CASES: &str = "- AC2: Given an order, when its owner cancels it:\n\n\
    \x20 | case | status  | → response |\n\
    \x20 |------|---------|------------|\n\
    \x20 | R1   | pending | 200        |\n\
    \x20 | R2   | shipped | 409        |";

fn change(kind: Kind, what: &str, was: Option<&str>) -> Change {
    Change {
        kind,
        what: what.to_owned(),
        was: was.map(str::to_owned),
    }
}

#[test]
fn the_same_plan_has_no_changes() {
    let a = plan(&format!("{AC1}\n{CASES}"), "`orders` only.", "");
    assert_eq!(compare(&a, &a), []);
}

#[test]
fn criteria_cases_items_and_sections_are_compared_by_id_and_heading() {
    let before = plan(
        &format!("{AC1}\n{CASES}"),
        "`orders` only.",
        "## Notes\nGone later.\n\n",
    );
    let after = plan(
        &format!(
            "- AC1: Given an unpaid order, when its owner cancels it, then it is cancelled and \
             the customer is notified.\n{}\n- AC3: Given a paid order, when its owner cancels \
             it, then 403.",
            CASES
                .replace("| shipped | 409 ", "| shipped | 422 ")
                .replace(
                    "  | R2   | shipped | 422        |",
                    "  | R2   | shipped | 422        |\n  | R3   | paid    | 403        |"
                )
        ),
        "`orders` and `notifications`.",
        "## Changes from review\n- RC1 (https://e.com/1): log the order id.\n\n",
    );
    assert_eq!(
        compare(&before, &after),
        [
            change(
                Kind::Changed,
                "AC1",
                Some("Given an unpaid order, when its owner cancels it, then it is cancelled.")
            ),
            change(
                Kind::Changed,
                "AC2.R2",
                Some("status: shipped  →  response: 409")
            ),
            change(Kind::Added, "AC2.R3", None),
            change(Kind::Added, "AC3", None),
            change(Kind::Added, "RC1", None),
            change(Kind::Changed, "## Scope", None),
            change(Kind::Removed, "## Notes", None),
        ]
    );
}

#[test]
fn a_removed_criterion_and_item_show_their_earlier_text() {
    let before = plan(
        &format!("{AC1}\n- AC2: Given a paid order, when cancelled, then 403."),
        "x",
        "## Changes from review\n- RC1 (https://e.com/1): log the order id.\n\n",
    );
    let after = plan(AC1, "x", "");
    assert_eq!(
        compare(&before, &after),
        [
            change(
                Kind::Removed,
                "AC2",
                Some("Given a paid order, when cancelled, then 403.")
            ),
            change(
                Kind::Removed,
                "RC1",
                Some("(https://e.com/1): log the order id.")
            ),
        ]
    );
}

#[test]
fn a_new_citation_changes_the_criterion() {
    let before = plan(AC1, "x", "");
    let after = plan(&AC1.replace("AC1:", "AC1 (INV-2):"), "x", "");
    assert_eq!(compare(&before, &after)[0].what, "AC1");
}

#[test]
fn whitespace_at_the_ends_of_a_section_is_no_change() {
    let before = plan(AC1, "`orders` only.", "");
    let after = plan(AC1, "`orders` only.   \n", "");
    assert_eq!(compare(&before, &after), []);
}

#[test]
fn the_gate_lines_name_each_change_and_what_it_was() {
    let found = Revision::Found {
        entry: PathBuf::from(".invar/decisions/2026-10-09-101500-orders-cancel.md"),
        commit: "3f9a0c1b2d4e5f60718293a4b5c6d7e8f9a0b1c2".to_owned(),
        changes: vec![
            change(Kind::Changed, "AC2", Some("Given a paid order, then 403.")),
            change(Kind::Added, "AC2.R3", None),
            change(Kind::Changed, "## Scope", None),
        ],
    };
    assert_eq!(
        gate_text(&found),
        "Changed since the approval that .invar/decisions/2026-10-09-101500-orders-cancel.md \
         cancelled (3f9a0c1b2d4e):\n  changed  AC2\n    was: Given a paid order, then 403.\n  \
         added    AC2.R3\n  changed  ## Scope\n\n"
    );

    let nothing = Revision::Found {
        entry: PathBuf::from("e.md"),
        commit: "3f9a0c1b2d4e5f6".to_owned(),
        changes: Vec::new(),
    };
    assert_eq!(
        gate_text(&nothing),
        "Changed since the approval that e.md cancelled (3f9a0c1b2d4e): nothing — this is the Plan the entry cancelled; the review's comments are not in it\n\n"
    );

    let unavailable = Revision::Unavailable {
        entry: PathBuf::from("e.md"),
        why: "the entry records no `approved-checksum`".to_owned(),
    };
    assert_eq!(
        gate_text(&unavailable),
        "What changed since the approval that e.md cancelled cannot be shown: the entry \
         records no `approved-checksum`\n\n"
    );
}
