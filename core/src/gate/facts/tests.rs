use super::{Mismatch, check, warnings};
use crate::context::MARKER;
use crate::context::facts::{Facts, parse};
use crate::format::plan::{Cell, Mode, Plan};

/// A `BUSINESS_CONTEXT.md` whose facts section holds `tables`; the first table's
/// header is on line 3.
fn facts(tables: &str) -> Facts {
    parse(&format!(
        "{MARKER}\n## Regional / parameterized facts\n{tables}"
    ))
}

const PROVIDERS: &str = "| country | provider | cutoff |\n|---|---|---|\n\
                         | DE | Stripe | 18:00 |\n| AT | Stripe | 17:00 |\n\
                         | RS | Paypal | 16:00 |\n| * | Manual | 12:00 |\n";

/// A valid Plan whose `AC1` has the case table `table`, header first.
fn plan(table: &str) -> Plan {
    let rows: String = table.lines().map(|line| format!("  {line}\n")).collect();
    let text = format!(
        "---\nTicket: SHOP-214\nModule: orders\nStatus: draft\nApproved-by:\nApproved-at:\n\
         Approved-checksum:\n---\n\n## Ticket\nSHOP-214 — Pay.\n\n## Intent\nPay.\n\n\
         ## Scope\n`orders`.\n\n## Open questions / answers\nNone.\n\n\
         ## Rejected alternatives\nNone.\n\n## Acceptance criteria\n\
         - AC1: Given an order, when it is paid, then:\n\n{rows}\n\
         ## Implementation context\n- AI_CONTEXT: thin\n"
    );
    Plan::parse(&text, Mode::Light).unwrap_or_else(|problems| panic!("{problems}"))
}

fn mismatches(facts_tables: &str, table: &str) -> Vec<Mismatch> {
    check(&facts(facts_tables), &plan(table).criteria())
}

/// The cases each mismatch names.
fn cases(found: &[Mismatch]) -> Vec<&str> {
    found
        .iter()
        .map(|mismatch| mismatch.case.as_str())
        .collect()
}

const HEADER: &str = "| case | country | → provider | → response |\n|---|---|---|---|\n";

#[test]
fn a_row_whose_combination_the_table_has_holds() {
    assert!(mismatches(PROVIDERS, &format!("{HEADER}| R1 | DE | Stripe | 200 |\n")).is_empty());
}

#[test]
fn a_row_whose_combination_the_table_lacks_is_named_with_its_values_and_the_table() {
    let found = mismatches(
        PROVIDERS,
        &format!("{HEADER}| R1 | DE | Stripe | 200 |\n| R2 | RS | Stripe | 200 |\n"),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let mismatch = &found[0];
    assert_eq!(mismatch.case, "AC1.R2");
    assert_eq!(mismatch.table, 3);
    assert_eq!(
        mismatch.values,
        [
            Cell {
                column: "country".to_owned(),
                value: "RS".to_owned()
            },
            Cell {
                column: "provider".to_owned(),
                value: "Stripe".to_owned()
            },
        ]
    );
    assert_eq!(
        mismatch.text(),
        "`AC1.R2` has `country: RS`, `provider: Stripe`, a combination the facts table at \
         BUSINESS_CONTEXT.md:3 does not have"
    );
}

#[test]
fn a_result_column_meets_a_facts_column_by_its_name_without_the_arrow() {
    // `→ provider` is `provider`; the input alone would hold.
    let found = mismatches(PROVIDERS, &format!("{HEADER}| R1 | AT | Paypal | 200 |\n"));
    assert_eq!(cases(&found), ["AC1.R1"]);
}

#[test]
fn values_and_names_compare_trimmed_and_case_insensitively() {
    let table = "| case | Country | → PROVIDER | → response |\n|---|---|---|---|\n\
                 | R1 | de | STRIPE | 200 |\n| R2 |  rs  | paypal | 200 |\n";
    assert!(mismatches(PROVIDERS, table).is_empty());
}

#[test]
fn nothing_else_is_normalized() {
    let table = "| case | country | cutoff | → response |\n|---|---|---|---|\n\
                 | R1 | DE | 18.00 | 200 |\n";
    assert_eq!(cases(&mismatches(PROVIDERS, table)), ["AC1.R1"]);
}

#[test]
fn a_wildcard_in_the_facts_table_matches_any_value() {
    // `FR` is in no row but `*`, and `*` is `Manual`.
    let found = mismatches(
        PROVIDERS,
        &format!("{HEADER}| R1 | FR | Manual | 200 |\n| R2 | FR | Stripe | 200 |\n"),
    );
    assert_eq!(cases(&found), ["AC1.R2"]);
}

#[test]
fn an_empty_cell_is_not_compared() {
    // Paypal is `RS`'s provider, and no row has an empty country: the empty cell is
    // left out, so only `provider` is compared.
    let without_star = "| country | provider |\n|---|---|\n| DE | Stripe |\n| RS | Paypal |\n";
    let found = mismatches(without_star, &format!("{HEADER}| R1 | | Paypal | 200 |\n"));
    assert!(found.is_empty(), "{found:?}");
    // `RS` with any provider: compared on `country` alone.
    let found = mismatches(without_star, &format!("{HEADER}| R1 | RS | | 409 |\n"));
    assert!(found.is_empty(), "{found:?}");
    // The other shared cell is still compared.
    let found = mismatches(without_star, &format!("{HEADER}| R1 | FR | | 409 |\n"));
    assert_eq!(cases(&found), ["AC1.R1"]);
    assert_eq!(found[0].values.len(), 1, "{found:?}");
}

#[test]
fn a_row_whose_shared_cells_are_all_empty_is_not_compared() {
    let found = mismatches(PROVIDERS, &format!("{HEADER}| R1 | | | 200 |\n"));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_star_in_a_case_row_is_an_ordinary_value() {
    let only_de = "| country | provider |\n|---|---|\n| DE | Stripe |\n";
    let found = mismatches(only_de, &format!("{HEADER}| R1 | * | Stripe | 200 |\n"));
    assert_eq!(cases(&found), ["AC1.R1"]);
    let with_star = "| country | provider |\n|---|---|\n| * | Stripe |\n";
    assert!(mismatches(with_star, &format!("{HEADER}| R1 | * | Stripe | 200 |\n")).is_empty());
}

#[test]
fn only_the_shared_columns_are_compared() {
    // `cutoff` is not in the case table: `DE` with `Stripe` holds whatever the cutoff.
    // A case table sharing only `country` holds for a country the table lists, and
    // with a `*` row, for any.
    assert!(mismatches(PROVIDERS, &format!("{HEADER}| R1 | DE | Stripe | 200 |\n")).is_empty());
    let country_only = "| case | country | → response |\n|---|---|---|\n| R1 | FR | 200 |\n";
    assert!(mismatches(PROVIDERS, country_only).is_empty());
    let without_star = "| country | provider |\n|---|---|\n| DE | Stripe |\n";
    assert_eq!(cases(&mismatches(without_star, country_only)), ["AC1.R1"]);
}

#[test]
fn shared_values_must_match_one_row_not_each_some_row() {
    // `AT` exists, and `18:00` exists, but not together.
    let table = "| case | country | cutoff | → response |\n|---|---|---|---|\n\
                 | R1 | AT | 18:00 | 200 |\n";
    assert_eq!(cases(&mismatches(PROVIDERS, table)), ["AC1.R1"]);
}

#[test]
fn a_row_is_held_to_every_table_it_shares_a_column_with() {
    let tables = format!(
        "{PROVIDERS}\n| country | time zone |\n|---|---|\n| DE | Europe/Berlin |\n| RS | Europe/Belgrade |\n"
    );
    // `FR` holds against the first table (`*`) and not the second.
    let found = mismatches(
        &tables,
        &format!("{HEADER}| R1 | DE | Stripe | 200 |\n| R2 | FR | Manual | 200 |\n"),
    );
    assert_eq!(cases(&found), ["AC1.R2"]);
    assert_eq!(found[0].table, 10);
    assert_eq!(found[0].values.len(), 1);
}

#[test]
fn a_row_lacking_in_two_tables_is_named_once_for_each() {
    let tables =
        format!("{PROVIDERS}\n| country | time zone |\n|---|---|\n| DE | Europe/Berlin |\n");
    let found = mismatches(&tables, &format!("{HEADER}| R1 | RS | Stripe | 200 |\n"));
    let tables: Vec<usize> = found.iter().map(|mismatch| mismatch.table).collect();
    assert_eq!(tables, [3, 10]);
}

#[test]
fn a_table_sharing_no_column_is_not_compared() {
    let table = "| case | status | → response |\n|---|---|---|\n| R1 | paid | 403 |\n";
    assert!(mismatches(PROVIDERS, table).is_empty());
}

#[test]
fn the_inv_column_is_not_compared() {
    let invariants = "| inv | provider |\n|---|---|\n| INV-9 | Stripe |\n";
    let table =
        "| case | country | inv | → provider |\n|---|---|---|---|\n| R1 | DE | INV-1 | Stripe |\n";
    assert!(mismatches(invariants, table).is_empty());
}

#[test]
fn without_tables_or_with_a_malformed_one_nothing_is_compared() {
    let table = format!("{HEADER}| R1 | RS | Stripe | 200 |\n");
    for file in [
        "- VAT: 19% in DE.\n",
        "| country | provider |\n|---|---|\n",
        "| country | provider |\n| RS | Paypal |\n",
    ] {
        assert!(mismatches(file, &table).is_empty(), "{file}");
    }
    assert!(check(&Facts::None, &plan(&table).criteria()).is_empty());
}

#[test]
fn a_warning_is_at_the_rows_line_and_says_what_to_do() {
    let text_plan = plan(&format!("{HEADER}| R1 | RS | Stripe | 200 |\n"));
    let found = check(&facts(PROVIDERS), &text_plan.criteria());
    let rendered = warnings(&found).to_string();
    assert_eq!(
        rendered.trim_end(),
        format!(
            "line {}: warning: `AC1.R1` has `country: RS`, `provider: Stripe`, a combination the \
             facts table at BUSINESS_CONTEXT.md:3 does not have; correct the row, or ask the \
             developer whether the table is out of date (business-context.md §6)",
            found[0].line
        )
    );
    assert_eq!(found[0].line, 30);
}
