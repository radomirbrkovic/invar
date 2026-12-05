use super::{Facts, Row, Table, compared, parse};
use crate::context::MARKER;
use crate::init::business_context;

/// A marked file whose facts section holds `facts`, with the section's heading on
/// line 7.
fn file(facts: &str) -> String {
    format!(
        "{MARKER}\n# BUSINESS_CONTEXT.md\n\n## Invariants\n\n- INV-1: scoped.\n\
         ## Regional / parameterized facts\n{facts}"
    )
}

/// The line of the first line of `facts` in [`file`].
const FIRST: usize = 8;

const PROVIDERS: &str = "| country | provider |\n|---|---|\n| DE | Stripe |\n| RS | Paypal |\n";

fn tables(text: &str) -> Vec<Table> {
    match parse(text) {
        Facts::Tables(tables) => tables,
        other => panic!("expected tables, got {other:?}"),
    }
}

fn problems(text: &str) -> Vec<(Option<usize>, String)> {
    match parse(text) {
        Facts::Invalid(found) => found
            .iter()
            .map(|problem| (problem.line, problem.message.clone()))
            .collect(),
        other => panic!("expected problems, got {other:?}"),
    }
}

fn lines(found: &[(Option<usize>, String)]) -> Vec<Option<usize>> {
    found.iter().map(|(line, _)| *line).collect()
}

#[test]
fn a_table_is_its_header_and_its_data_rows_as_compared() {
    assert_eq!(
        tables(&file(PROVIDERS)),
        vec![Table {
            line: FIRST,
            columns: vec!["country".to_owned(), "provider".to_owned()],
            rows: vec![
                Row {
                    line: FIRST + 2,
                    values: vec!["de".to_owned(), "stripe".to_owned()],
                },
                Row {
                    line: FIRST + 3,
                    values: vec!["rs".to_owned(), "paypal".to_owned()],
                },
            ],
        }]
    );
}

#[test]
fn names_and_values_are_trimmed_and_lowercase_with_escaped_pipes() {
    let table = &tables(&file(
        "|  Country | Provider\\|Fallback |\n|:--|--:|\n|  ÄLAND  | STRIPE \\| Manual |\n",
    ))[0];
    assert_eq!(table.columns, ["country", "provider|fallback"]);
    assert_eq!(table.rows[0].values, ["äland", "stripe | manual"]);
    assert_eq!(compared(" Stripe "), compared("STRIPE"));
}

#[test]
fn a_wildcard_and_an_empty_cell_are_kept_as_values() {
    let table = &tables(&file("| country | cutoff |\n|---|---|\n| * | |\n"))[0];
    assert_eq!(table.rows[0].values, ["*", ""]);
}

#[test]
fn prose_and_lists_in_the_section_are_not_read() {
    let text = file(&format!(
        "Ask which country applies.\n\n- VAT: 19% in DE.\n\n{PROVIDERS}\nMore prose.\n"
    ));
    let read = tables(&text);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].line, FIRST + 4);
}

#[test]
fn a_section_with_only_prose_has_no_tables() {
    assert_eq!(parse(&file("- VAT: 19% in DE, 20% in AT.\n")), Facts::None);
}

#[test]
fn several_tables_are_read_each_on_its_own() {
    let text = file(&format!(
        "{PROVIDERS}\n| country | time zone |\n|---|---|\n| DE | Europe/Berlin |\n"
    ));
    let read = tables(&text);
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].line, FIRST + 5);
    assert_eq!(read[1].columns, ["country", "time zone"]);
}

#[test]
fn a_line_that_is_not_a_row_ends_a_table() {
    let text = file("| a | b |\n|---|---|\n| 1 | 2 |\n\n| c |\n|---|\n| 3 |\n");
    assert_eq!(tables(&text).len(), 2);
}

#[test]
fn an_indented_table_is_read() {
    let read = tables(&file(
        "  | country | provider |\n  |---|---|\n  | DE | Stripe |\n",
    ));
    assert_eq!(read[0].rows[0].values, ["de", "stripe"]);
}

#[test]
fn several_sections_and_level_three_headings_are_read_as_one() {
    let text = format!(
        "{}\n### Payments\n\n{PROVIDERS}\n## Terms\n\n| x | y |\n|---|---|\n| 1 | 2 |\n\n\
         ## Regional / parameterized facts (more)\n\n| a |\n|---|\n| 1 |\n",
        file("")
    );
    let read = tables(&text);
    let columns: Vec<&[String]> = read.iter().map(|table| table.columns.as_slice()).collect();
    assert_eq!(
        columns,
        [
            &["country".to_owned(), "provider".to_owned()][..],
            &["a".to_owned()][..]
        ]
    );
}

#[test]
fn a_table_elsewhere_in_the_file_is_not_a_fact() {
    let text = format!("{MARKER}\n## Terms\n\n{PROVIDERS}");
    assert_eq!(parse(&text), Facts::None);
}

#[test]
fn a_table_in_a_fence_or_a_comment_is_not_read() {
    let text = file(&format!(
        "```\n{PROVIDERS}```\n<!--\n{PROVIDERS}-->\n| a | b |\n|---|---|\n| 1 | 2 | <!-- note -->\n"
    ));
    let read = tables(&text);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].rows[0].values, ["1", "2"]);
}

#[test]
fn a_table_with_no_data_row_is_no_table() {
    assert_eq!(
        parse(&file("| country | provider |\n|---|---|\n")),
        Facts::None
    );
    let read = tables(&file(&format!("| region |\n|---|\n\n{PROVIDERS}")));
    assert_eq!(read.len(), 1);
}

#[test]
fn the_scaffold_has_no_tables() {
    assert!(business_context().contains("| country | provider | cutoff |"));
    assert_eq!(parse(&business_context()), Facts::None);
}

#[test]
fn no_marker_no_section_or_no_text_is_nothing() {
    assert_eq!(
        parse(&format!("## Regional / parameterized facts\n{PROVIDERS}")),
        Facts::None
    );
    assert_eq!(parse(""), Facts::None);
    assert_eq!(parse(&file("")), Facts::None);
}

#[test]
fn crlf_and_a_bom_are_read() {
    let text = format!("\u{FEFF}{}", file(PROVIDERS).replace('\n', "\r\n"));
    assert_eq!(tables(&text)[0].rows[1].values, ["rs", "paypal"]);
}

// --- problems (§6.4) ---------------------------------------------------------------

#[test]
fn a_missing_delimiter_row_is_a_problem_at_the_second_row() {
    let found = problems(&file("| country | provider |\n| DE | Stripe |\n"));
    assert_eq!(lines(&found), [Some(FIRST + 1)]);
    assert!(found[0].1.contains("delimiter row"), "{found:?}");
}

#[test]
fn a_header_alone_is_a_missing_delimiter_row() {
    let found = problems(&file("| country | provider |\n\nprose\n"));
    assert_eq!(lines(&found), [Some(FIRST)]);
    assert!(found[0].1.contains("delimiter row"), "{found:?}");
}

#[test]
fn a_row_with_another_number_of_cells_is_a_problem_at_its_line() {
    let found = problems(&file(
        "| country | provider |\n|---|---|\n| DE | Stripe |\n| RS |\n| AT | Stripe | x |\n",
    ));
    assert_eq!(lines(&found), [Some(FIRST + 3), Some(FIRST + 4)]);
    assert!(
        found[0]
            .1
            .contains("1 cells and the facts table's header 2"),
        "{found:?}"
    );
}

#[test]
fn a_delimiter_row_with_another_number_of_cells_is_a_problem() {
    let found = problems(&file("| country | provider |\n|---|\n| DE | Stripe |\n"));
    assert_eq!(lines(&found), [Some(FIRST + 1)]);
}

#[test]
fn an_empty_header_cell_is_a_problem() {
    let found = problems(&file(
        "| country | | cutoff |\n|---|---|---|\n| DE | x | 18:00 |\n",
    ));
    assert_eq!(lines(&found), [Some(FIRST)]);
    assert!(found[0].1.contains("column 2"), "{found:?}");
}

#[test]
fn two_columns_with_one_name_after_comparing_are_a_problem() {
    let found = problems(&file("| Country | country  |\n|---|---|\n| DE | DE |\n"));
    assert_eq!(lines(&found), [Some(FIRST)]);
    assert!(
        found[0].1.contains("columns 1 and 2") && found[0].1.contains("`country`"),
        "{found:?}"
    );
}

#[test]
fn a_malformed_table_with_no_data_row_is_still_a_problem() {
    let found = problems(&file("| country | |\n|---|---|\n"));
    assert_eq!(lines(&found), [Some(FIRST)]);
}

#[test]
fn every_problem_of_every_table_is_reported_and_no_table_is_kept() {
    let text = file(&format!(
        "{PROVIDERS}\n| a | a |\n|---|---|\n| 1 | 2 |\n\n| b |\n| 1 |\n"
    ));
    let found = problems(&text);
    assert_eq!(lines(&found), [Some(FIRST + 5), Some(FIRST + 10)]);
}

// --- the contract's examples ------------------------------------------------------

/// The first ```markdown block under `### <number> ` of the contract.
fn contract_example(number: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../contracts/formats/business-context.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let after = text.split_once(&format!("### {number} ")).unwrap().1;
    let body = after.split_once("```markdown\n").unwrap().1;
    body.split_once("\n```\n").unwrap().0.to_owned() + "\n"
}

#[test]
fn contract_8_4_has_two_tables_and_no_third() {
    let read = tables(&contract_example("8.4"));
    let lines: Vec<usize> = read.iter().map(|table| table.line).collect();
    assert_eq!(lines, [6, 12]);
    assert_eq!(read[0].rows[2].values, ["*", "manual"]);
    assert_eq!(read[1].columns, ["country", "time zone"]);
}

#[test]
fn contract_8_5_names_its_problems_on_the_lines_it_says() {
    let found = problems(&contract_example("8.5"));
    assert_eq!(lines(&found), [Some(4), Some(4), Some(5), Some(6)]);
}

#[test]
fn contract_6_1_is_one_table_of_four_rows() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../contracts/formats/business-context.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let after = text.split_once("### 6.1 ").unwrap().1;
    let body = after.split_once("```markdown\n").unwrap().1;
    let block = body.split_once("\n```\n").unwrap().0;
    let read = tables(&format!("{MARKER}\n{block}\n"));
    assert_eq!(read[0].rows.len(), 4);
}
