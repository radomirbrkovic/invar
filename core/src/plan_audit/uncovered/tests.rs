//! Tests for the uncovered input combinations (`plan-audit.md` §5.3).

use super::{LIMIT, Uncovered, compute, list};
use crate::context::MARKER;
use crate::context::facts::{Facts, Table, parse};
use crate::format::plan::{Criterion, Mode, Plan};

/// The criteria of a valid Plan whose `## Acceptance criteria` is `criteria`.
fn criteria(criteria: &str) -> Vec<Criterion> {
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

/// `AC1` with the case table `table`, header first.
fn one_table(table: &str) -> Vec<Criterion> {
    let rows: String = table.lines().map(|line| format!("  {line}\n")).collect();
    criteria(&format!(
        "- AC1: Given an order, when it is cancelled, then:\n\n{rows}"
    ))
}

/// The facts tables of a `BUSINESS_CONTEXT.md` whose facts section holds `tables`.
fn facts(tables: &str) -> Vec<Table> {
    match parse(&format!(
        "{MARKER}\n## Regional / parameterized facts\n{tables}"
    )) {
        Facts::Tables(tables) => tables,
        other => panic!("{other:?}"),
    }
}

/// The combinations listed for the only table, each as `a, b, …`.
fn listed(uncovered: &[Uncovered]) -> Vec<String> {
    assert_eq!(uncovered.len(), 1, "{uncovered:?}");
    uncovered[0]
        .listed
        .iter()
        .map(|combination| combination.join(", "))
        .collect()
}

/// The table of plan-header.md §6.7, as `plan-audit.md` §5.3 lists it.
const CONTRACT: &str = "\
| case | status  | paid | actor      | → response | → stock   |
|------|---------|------|------------|------------|-----------|
| R1   | pending | no   | owner      | 200        | released  |
| R2   | pending | yes  | owner      | 403        | unchanged |
| R3   | pending | no   | other team | 404        | unchanged |
| R4   | shipped | no   | owner      | 409        | unchanged |
";

#[test]
fn the_contracts_example_lists_four_in_nested_column_order() {
    let found = compute(&one_table(CONTRACT), &[]);
    assert_eq!(found[0].criterion, "AC1");
    assert_eq!(found[0].inputs, ["status", "paid", "actor"]);
    assert_eq!(found[0].total, 4);
    assert_eq!(
        listed(&found),
        [
            "pending, yes, other team",
            "shipped, no, other team",
            "shipped, yes, owner",
            "shipped, yes, other team",
        ]
    );
}

#[test]
fn the_list_is_in_the_form_of_the_contract() {
    let plan = one_table(CONTRACT);
    let line = plan[0].cases[0].table;
    assert_eq!(
        list(&plan, Some(&Facts::None)),
        format!(
            "  AC1, table at line {line} (status, paid, actor):\n\
             \x20   status: pending, paid: yes, actor: other team\n\
             \x20   status: shipped, paid: no, actor: other team\n\
             \x20   status: shipped, paid: yes, actor: owner\n\
             \x20   status: shipped, paid: yes, actor: other team\n"
        )
    );
}

#[test]
fn results_case_and_inv_are_not_inputs() {
    // `→ status` and `inv` would make two columns of combinations if they were read.
    let found = compute(
        &one_table(
            "| case | paid | actor | inv | → status |\n|---|---|---|---|---|\n\
             | R1 | no | owner | | cancelled |\n| R2 | yes | admin | | pending |\n",
        ),
        &[],
    );
    assert_eq!(found[0].inputs, ["paid", "actor"]);
    assert_eq!(listed(&found), ["no, admin", "yes, owner"]);
}

#[test]
fn an_empty_cell_covers_every_value_of_its_column_and_is_no_value() {
    // R2 says the actor does not matter for a paid order: it covers `yes` with both.
    // The empty cell adds no third actor.
    let found = compute(
        &one_table(
            "| case | paid | actor | → response |\n|---|---|---|---|\n\
             | R1 | no | owner | 200 |\n| R2 | yes | | 403 |\n| R3 | no | admin | 403 |\n",
        ),
        &[],
    );
    assert_eq!(found, []);

    let found = compute(
        &one_table(
            "| case | paid | actor | → response |\n|---|---|---|---|\n\
             | R1 | no | owner | 200 |\n| R2 | yes | owner | 403 |\n| R3 | | admin | 403 |\n",
        ),
        &[],
    );
    assert_eq!(found, []);
}

#[test]
fn a_column_whose_cells_are_all_empty_is_left_out() {
    // `channel` has no value: no row cares, so it is in no combination.
    let found = compute(
        &one_table(
            "| case | paid | actor | channel | → response |\n|---|---|---|---|---|\n\
             | R1 | no | owner | | 200 |\n| R2 | yes | admin | | 403 |\n",
        ),
        &[],
    );
    assert_eq!(found[0].inputs, ["paid", "actor"]);
    assert_eq!(listed(&found), ["no, admin", "yes, owner"]);
}

#[test]
fn values_compare_trimmed_and_case_insensitively_and_are_written_as_first_seen() {
    let found = compute(
        &one_table(
            "| case | paid | actor | → response |\n|---|---|---|---|\n\
             | R1 | Yes | Owner | 200 |\n| R2 | yes | admin | 403 |\n| R3 | no | OWNER | 403 |\n",
        ),
        &[],
    );
    assert_eq!(found[0].total, 1);
    assert_eq!(listed(&found), ["no, admin"]);
}

#[test]
fn one_input_column_or_no_table_lists_nothing() {
    let one = one_table(
        "| case | paid | → response |\n|---|---|---|\n| R1 | no | 200 |\n| R2 | yes | 403 |\n",
    );
    assert_eq!(compute(&one, &[]), []);
    assert_eq!(list(&one, Some(&Facts::None)), "");
    let none = criteria("- AC1: Given an order, when it is cancelled, then it is.\n");
    assert_eq!(list(&none, Some(&Facts::None)), "");
}

#[test]
fn a_table_every_combination_of_which_is_covered_lists_nothing() {
    let found = compute(
        &one_table(
            "| case | paid | actor | → response |\n|---|---|---|---|\n\
             | R1 | no | owner | 200 |\n| R2 | no | admin | 200 |\n\
             | R3 | yes | owner | 403 |\n| R4 | yes | admin | 403 |\n",
        ),
        &[],
    );
    assert_eq!(found, []);
}

#[test]
fn several_tables_in_one_criterion_are_listed_each_on_its_own() {
    let plan = criteria(
        "- AC1: Given an order, when it is cancelled, then:\n\n\
         \x20 | case | paid | actor | → response |\n  |---|---|---|---|\n\
         \x20 | R1 | no | owner | 200 |\n  | R2 | yes | admin | 403 |\n\n\
         \x20 and the stock:\n\n\
         \x20 | case | status | warehouse | → stock |\n  |---|---|---|---|\n\
         \x20 | R3 | pending | north | released |\n  | R4 | shipped | south | unchanged |\n\
         - AC2: Given an order, when it is shown, then:\n\n\
         \x20 | case | paid | role | → response |\n  |---|---|---|---|\n\
         \x20 | R1 | no | owner | 200 |\n  | R2 | no | admin | 200 |\n",
    );
    let found = compute(&plan, &[]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].criterion, "AC1");
    assert_eq!(found[0].line, plan[0].cases[0].table);
    assert_eq!(found[0].inputs, ["paid", "actor"]);
    assert_eq!(found[1].criterion, "AC1");
    assert_eq!(found[1].line, plan[0].cases[2].table);
    assert_ne!(found[0].line, found[1].line);
    assert_eq!(found[1].inputs, ["status", "warehouse"]);
    let second: Vec<String> = found[1].listed.iter().map(|c| c.join(", ")).collect();
    assert_eq!(second, ["pending, south", "shipped, north"]);
    // AC2 covers both of its combinations.
}

const PROVIDERS: &str = "| country | provider |\n|---|---|\n\
                         | DE | Stripe |\n| RS | Paypal |\n";

#[test]
fn a_combination_the_facts_tables_rule_out_is_left_out() {
    // RS with Stripe and DE with Paypal are not combinations the business has.
    let plan = one_table(
        "| case | country | provider | → response |\n|---|---|---|---|\n\
         | R1 | DE | Stripe | 200 |\n| R2 | RS | Paypal | 200 |\n",
    );
    assert_eq!(compute(&plan, &[]).first().map(|t| t.total), Some(2));
    assert_eq!(compute(&plan, &facts(PROVIDERS)), []);
}

#[test]
fn a_wildcard_in_the_facts_rules_nothing_out_in_its_column() {
    let plan = one_table(
        "| case | country | provider | → response |\n|---|---|---|---|\n\
         | R1 | DE | Stripe | 200 |\n| R2 | RS | Paypal | 200 |\n",
    );
    let with_wildcard = facts(&format!("{PROVIDERS}| * | Paypal |\n"));
    // `*` makes Paypal hold in every country: DE with Paypal is left in, RS with
    // Stripe is still ruled out.
    assert_eq!(listed(&compute(&plan, &with_wildcard)), ["DE, Paypal"]);
}

#[test]
fn the_facts_are_compared_on_inputs_only_never_on_results() {
    // `→ provider` is a result: a facts table on `provider` rules nothing out here,
    // and a table on `country` alone rules out every country it does not have.
    let plan = one_table(
        "| case | country | paid | → provider |\n|---|---|---|---|\n\
         | R1 | DE | no | Stripe |\n| R2 | FR | yes | Manual |\n",
    );
    assert_eq!(listed(&compute(&plan, &facts(PROVIDERS))), ["DE, yes"]);
    assert_eq!(listed(&compute(&plan, &[])), ["DE, yes", "FR, no"]);
}

#[test]
fn unreadable_facts_leave_everything_in_and_the_list_says_so() {
    let plan = one_table(
        "| case | country | provider | → response |\n|---|---|---|---|\n\
         | R1 | DE | Stripe | 200 |\n| R2 | RS | Paypal | 200 |\n",
    );
    let invalid = parse(&format!(
        "{MARKER}\n## Regional / parameterized facts\n| country | country |\n|---|---|\n| DE | DE |\n"
    ));
    assert!(matches!(invalid, Facts::Invalid(_)), "{invalid:?}");
    for facts in [Some(&invalid), None] {
        let text = list(&plan, facts);
        assert!(
            text.starts_with(
                "  the facts tables of BUSINESS_CONTEXT.md cannot be read, so no combination \
                 is left out for them\n  AC1, table at line "
            ),
            "{text}"
        );
        assert!(
            text.contains("    country: DE, provider: Paypal\n"),
            "{text}"
        );
        assert!(
            text.contains("    country: RS, provider: Stripe\n"),
            "{text}"
        );
    }
    // With nothing to list, the line is not printed either.
    let covered = one_table(
        "| case | country | provider | → response |\n|---|---|---|---|\n| R1 | DE | Stripe | 200 |\n",
    );
    assert_eq!(list(&covered, None), "");
}

#[test]
fn at_most_fifty_are_listed_and_the_rest_counted() {
    // 8 × 8 = 64 combinations, the 8 on the diagonal covered: 56 uncovered.
    let mut table = "| case | a | b | → r |\n|---|---|---|---|\n".to_owned();
    for n in 1..=8 {
        table.push_str(&format!("| R{n} | a{n} | b{n} | x |\n"));
    }
    let plan = one_table(&table);
    let found = compute(&plan, &[]);
    assert_eq!(found[0].total, 56);
    assert_eq!(found[0].listed.len(), LIMIT);
    assert_eq!(found[0].listed[0], ["a1", "b2"]);
    let text = list(&plan, Some(&Facts::None));
    assert_eq!(text.lines().count(), 1 + LIMIT + 1, "{text}");
    assert!(
        text.ends_with("    … and 6 more (56 uncovered)\n"),
        "{text}"
    );
}

#[test]
fn exactly_fifty_has_no_count_line() {
    // 10 × 6 = 60 combinations, and the 10 rows cover 10 of them: 50 uncovered.
    let mut table = "| case | a | b | → r |\n|---|---|---|---|\n".to_owned();
    for n in 1..=10 {
        table.push_str(&format!("| R{n} | a{n} | b{} | x |\n", (n - 1) % 6 + 1));
    }
    let text = list(&one_table(&table), Some(&Facts::None));
    assert_eq!(text.lines().count(), 1 + LIMIT, "{text}");
    assert!(!text.contains('…'), "{text}");
}

#[test]
fn the_same_plan_and_facts_give_the_same_bytes() {
    let plan = one_table(
        "| case | country | provider | paid | → response |\n|---|---|---|---|---|\n\
         | R1 | RS | Paypal | no | 200 |\n| R2 | DE | Stripe | yes | 200 |\n\
         | R3 | AT | | no | 403 |\n",
    );
    let facts = Facts::Tables(facts(&format!("{PROVIDERS}| AT | Stripe |\n")));
    let first = list(&plan, Some(&facts));
    assert!(!first.is_empty());
    for _ in 0..5 {
        assert_eq!(list(&plan, Some(&facts)), first);
    }
    // Values in the order they first appear in their column, not sorted.
    assert!(
        first
            .contains("(country, provider, paid):\n    country: RS, provider: Paypal, paid: yes\n"),
        "{first}"
    );
}

#[test]
fn past_a_million_combinations_nothing_is_enumerated_and_one_line_says_so() {
    // 8 values in each of 7 columns: 2,097,152 combinations, more than MOST.
    let mut table = "| case | c0 | c1 | c2 | c3 | c4 | c5 | c6 | → r |\n\
                     |---|---|---|---|---|---|---|---|---|\n"
        .to_owned();
    for n in 1..=8 {
        table.push_str(&format!("| R{n} |"));
        for column in 0..7 {
            table.push_str(&format!(" v{column}{n} |"));
        }
        table.push_str(" x |\n");
    }
    let plan = one_table(&table);
    let started = std::time::Instant::now();
    let found = compute(&plan, &[]);
    assert!(started.elapsed().as_secs() < 1, "{:?}", started.elapsed());
    assert_eq!(found[0].too_many, Some(2_097_152));
    assert_eq!((found[0].listed.len(), found[0].total), (0, 0));
    let line = plan[0].cases[0].table;
    assert_eq!(
        list(&plan, Some(&Facts::None)),
        format!(
            "  AC1, table at line {line} (c0, c1, c2, c3, c4, c5, c6): 2097152 combinations, \
             too many to list\n"
        )
    );
}

#[test]
fn a_table_within_the_bound_is_enumerated_as_before() {
    // 4 values in each of 4 columns: 256 combinations, far under MOST.
    let mut table = "| case | a | b | c | d | → r |\n|---|---|---|---|---|---|\n".to_owned();
    for n in 1..=4 {
        table.push_str(&format!("| R{n} | a{n} | b{n} | c{n} | d{n} | x |\n"));
    }
    let found = compute(&one_table(&table), &[]);
    assert_eq!(found[0].too_many, None);
    assert_eq!(found[0].total, 256 - 4);
}
