//! Tests for the Plan's finest ids (`acceptance-lock.md` §9.3, D-42, D-44).

use super::{Kind, Named, finest, named};
use crate::format::plan::{Criterion, Mode, Plan};

/// The criteria of a valid Plan whose `## Acceptance criteria` is `criteria`.
pub(crate) fn criteria(criteria: &str) -> Vec<Criterion> {
    let text = format!(
        "---\nTicket: SHOP-214\nModule: orders\nStatus: draft\nApproved-by:\nApproved-at:\n\
         Approved-checksum:\n---\n\n## Ticket\nSHOP-214 — Cancel.\n\n## Intent\nCancel.\n\n\
         ## Scope\n`orders`.\n\n## Open questions / answers\nNone.\n\n\
         ## Rejected alternatives\nNone.\n\n## Acceptance criteria\n{criteria}\n\
         ## Implementation context\n- AI_CONTEXT: thin\n"
    );
    Plan::parse(&text, Mode::Light)
        .unwrap_or_else(|problems| panic!("{problems}"))
        .criteria()
}

pub(crate) const PLAN: &str = "\
- AC1: Given an order, when it is shown, then its total is shown.
- AC2: Given an order, when its owner cancels it, then:

  | case | status  | → response |
  |------|---------|------------|
  | R1   | pending | 200        |
  | R2   | paid    |            |

- AC3: Given an order, then its status changes only as drawn:

  ```mermaid
  stateDiagram-v2
      pending --> cancelled: T1 cancel, unpaid
  ```
";

#[test]
fn the_finest_ids_are_the_cases_and_transitions_or_the_criterion() {
    let found = finest(&criteria(PLAN));
    let ids: Vec<&str> = found.iter().map(|plan| plan.id.as_str()).collect();
    assert_eq!(ids, ["AC1", "AC2.R1", "AC2.R2", "AC3.T1"]);
    assert_eq!(
        found[0].what,
        "Given an order, when it is shown, then its total is shown."
    );
    assert_eq!(found[1].what, "status: pending  →  response: 200");
    assert_eq!(found[2].what, "status: paid  →  response: (empty)");
    assert_eq!(found[3].what, "pending → cancelled: cancel, unpaid");
}

#[test]
fn an_id_is_finest_plain_of_no_such_kind_or_unknown() {
    let plan = criteria(PLAN);
    for id in ["AC1", "AC2.R1", "AC2.R2", "AC3.T1"] {
        assert_eq!(named(&plan, id), Named::Finest, "{id}");
    }
    assert_eq!(
        named(&plan, "AC2"),
        Named::Plain(vec!["AC2.R1".into(), "AC2.R2".into()])
    );
    assert_eq!(named(&plan, "AC3"), Named::Plain(vec!["AC3.T1".into()]));
    assert_eq!(
        named(&plan, "AC1.R1"),
        Named::NoneOfKind {
            criterion: "AC1".into(),
            kind: Kind::Case
        }
    );
    assert_eq!(
        named(&plan, "AC2.T1"),
        Named::NoneOfKind {
            criterion: "AC2".into(),
            kind: Kind::Transition
        }
    );
    for id in ["AC4", "AC4.R1", "AC2.R3", "AC3.T2"] {
        assert_eq!(named(&plan, id), Named::Unknown, "{id}");
    }
}

#[test]
fn a_case_line_shows_the_inv_column_when_its_table_has_one() {
    let plan = criteria(
        "- AC1: Given an order, when someone cancels it, then:\n\n  \
         | case | status  | inv          | → response |\n  \
         |------|---------|--------------|------------|\n  \
         | R1   | pending |              | 200        |\n  \
         | R2   | paid    | INV-1, INV-3 | 403        |\n",
    );
    let found = finest(&plan);
    assert_eq!(
        found[0].what,
        "status: pending  →  response: 200; inv: (empty)"
    );
    assert_eq!(
        found[1].what,
        "status: paid  →  response: 403; inv: INV-1, INV-3"
    );
    // Without the column, nothing is added (the PLAN of the other tests).
    assert_eq!(
        finest(&criteria(PLAN))[1].what,
        "status: pending  →  response: 200"
    );
}
