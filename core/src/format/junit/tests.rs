//! Tests for JUnit reports (`contracts/formats/test-results.md`).
//!
//! The first group runs every report in `contracts/fixtures/junit/`, real and
//! synthetic, against `results.json`, the hand-written expectation shared with any
//! other implementation. The rest pin down single rules, so a failure names the
//! rule that broke.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{
    Criterion, JunitError, Outcome, TestCase, criterion, criterion_ids, criterion_of, ids, read,
    read_mapped,
};

const ROOT: &str = "/project";

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/fixtures/junit")
}

fn results() -> Value {
    let raw = fs::read_to_string(fixtures_dir().join("results.json")).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn cases(xml: &str) -> Vec<TestCase> {
    read(xml.as_bytes(), Path::new(ROOT)).unwrap()
}

fn error(xml: &str) -> JunitError {
    read(xml.as_bytes(), Path::new(ROOT)).unwrap_err()
}

fn one(name: &str) -> Criterion {
    Criterion::One(name.to_owned())
}

// --- fixtures ---------------------------------------------------------------

fn expected_case(case: &Value) -> TestCase {
    TestCase {
        name: case["name"].as_str().unwrap().to_owned(),
        file: case["file"].as_str().unwrap().to_owned(),
        outcome: match case["outcome"].as_str().unwrap() {
            "passed" => Outcome::Passed,
            "failure" => Outcome::Failure,
            "error" => Outcome::Error,
            "skipped" => Outcome::Skipped,
            other => panic!("unknown outcome {other}"),
        },
        criterion: match &case["criterion"] {
            Value::Null => Criterion::None,
            Value::String(id) => Criterion::One(id.clone()),
            Value::Array(ids) => Criterion::Several(
                ids.iter()
                    .map(|id| id.as_str().unwrap().to_owned())
                    .collect(),
            ),
            other => panic!("unknown criterion {other}"),
        },
        failure_type: None,
        message: None,
    }
}

fn assert_error_is(report: &str, err: &JunitError, expected: &Value) {
    let kind = expected["kind"].as_str().unwrap();
    let line = expected["line"].as_u64().map(|line| line as usize);
    let name = expected["name"].as_str();
    match err {
        JunitError::Empty => assert_eq!(kind, "empty", "{report}: {err}"),
        JunitError::NotXml { .. } => assert_eq!(kind, "not-xml", "{report}: {err}"),
        JunitError::WrongRoot { found } => {
            assert_eq!(kind, "wrong-root", "{report}: {err}");
            assert_eq!(Some(found.as_str()), name, "{report}");
        }
        JunitError::NoName { line: found } => {
            assert_eq!(kind, "no-name", "{report}: {err}");
            assert_eq!(Some(*found), line, "{report}");
        }
        JunitError::NoFile {
            name: found,
            line: at,
        } => {
            assert_eq!(kind, "no-file", "{report}: {err}");
            assert_eq!(Some(found.as_str()), name, "{report}");
            assert_eq!(Some(*at), line, "{report}");
        }
        JunitError::OutsideRoot { name: found, .. } => {
            assert_eq!(kind, "outside-root", "{report}: {err}");
            assert_eq!(Some(found.as_str()), name, "{report}");
        }
    }
}

#[test]
fn every_report_reads_as_results_json_says() {
    let results = results();
    let reports = results["reports"].as_array().unwrap();
    assert!(!reports.is_empty());

    let cases_of = |report: &str| {
        reports
            .iter()
            .find(|entry| entry["report"] == report)
            .and_then(|entry| entry["cases"].as_array())
            .unwrap_or_else(|| panic!("no cases for {report}"))
    };

    for entry in reports {
        let report = entry["report"].as_str().unwrap();
        // Bytes, never a line-oriented reader.
        let bytes = fs::read(fixtures_dir().join(report)).unwrap();
        let root = Path::new(entry["root"].as_str().unwrap());
        let got = read(&bytes, root);

        if let Some(expected) = entry.get("error") {
            match got {
                Err(err) => assert_error_is(report, &err, expected),
                Ok(found) => panic!("{report}: expected an error, read {found:?}"),
            }
            continue;
        }
        let expected = match entry.get("same_cases_as") {
            Some(other) => cases_of(other.as_str().unwrap()),
            None => cases_of(report),
        };
        let expected: Vec<TestCase> = expected.iter().map(expected_case).collect();
        // `results.json` says nothing about messages, which have tests of their own.
        let got: Vec<TestCase> = got
            .unwrap_or_else(|err| panic!("{report}: {err}"))
            .into_iter()
            .map(|case| TestCase {
                failure_type: None,
                message: None,
                ..case
            })
            .collect();
        assert_eq!(got, expected, "{report}");
    }
}

#[test]
fn every_report_on_disk_is_in_the_table() {
    let results = results();
    let listed: Vec<&str> = results["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["report"].as_str().unwrap())
        .collect();
    for directory in ["real", "synthetic"] {
        for file in fs::read_dir(fixtures_dir().join(directory)).unwrap() {
            let name = file.unwrap().file_name();
            let report = format!("{directory}/{}", name.to_str().unwrap());
            assert!(listed.contains(&report.as_str()), "{report}");
        }
    }
}

#[test]
fn the_fixtures_hold_real_reports_from_both_runners_and_every_outcome() {
    let results = results();
    let reports = results["reports"].as_array().unwrap();
    for runner in ["real/pest-", "real/phpunit-"] {
        let real: Vec<&Value> = reports
            .iter()
            .filter(|entry| entry["report"].as_str().unwrap().starts_with(runner))
            .collect();
        assert!(!real.is_empty(), "{runner}");
        let outcomes: Vec<&str> = real
            .iter()
            .filter_map(|entry| entry["cases"].as_array())
            .flatten()
            .map(|case| case["outcome"].as_str().unwrap())
            .collect();
        for outcome in ["passed", "failure", "error", "skipped"] {
            assert!(outcomes.contains(&outcome), "{runner}: {outcome}");
        }
    }
}

// --- outcomes -----------------------------------------------------------------

#[test]
fn a_failure_is_not_an_error() {
    let read = cases(
        "<testsuite>\
         <testcase name=\"a\" file=\"t.php\"><failure>x</failure></testcase>\
         <testcase name=\"b\" file=\"t.php\"><error>x</error></testcase>\
         </testsuite>",
    );
    assert_eq!(read[0].outcome, Outcome::Failure);
    assert_eq!(read[1].outcome, Outcome::Error);
}

#[test]
fn an_outcome_applies_only_to_its_own_test_case() {
    let read = cases(
        "<testsuite>\
         <testcase name=\"a\" file=\"t.php\"><error/></testcase>\
         <testcase name=\"b\" file=\"t.php\"/>\
         <testcase name=\"c\" file=\"t.php\"></testcase>\
         </testsuite>",
    );
    let outcomes: Vec<Outcome> = read.iter().map(|case| case.outcome).collect();
    assert_eq!(outcomes, [Outcome::Error, Outcome::Passed, Outcome::Passed]);
}

// --- what is read ---------------------------------------------------------------

#[test]
fn an_empty_report_is_empty_and_a_report_with_no_tests_is_not() {
    for empty in ["", " \n\t", "\u{FEFF}", "\u{FEFF}\n"] {
        assert_eq!(error(empty), JunitError::Empty, "{empty:?}");
    }
    assert!(cases("<testsuites/>").is_empty());
    assert!(cases("<testsuite></testsuite>").is_empty());
}

#[test]
fn what_is_not_well_formed_is_refused_with_its_line() {
    for (xml, line) in [
        ("hello\n", "line 1"),
        (
            "<testsuite>\n<testcase name=\"a\" file=\"b\"></testsuite>\n",
            "line 2",
        ),
        (
            "<testsuite>\n<testcase name=\"a\" file=\"b\" name=\"c\"/>\n</testsuite>",
            "line 2",
        ),
        ("<testsuite/>\n\n<testsuite/>", "line 3"),
        ("<testsuite/>\nstray", "line 1"),
        ("<testsuite>\n", "line 2"),
        ("</testsuite>", "line 1"),
    ] {
        match error(xml) {
            JunitError::NotXml { reason } => assert!(reason.contains(line), "{xml:?}: {reason}"),
            other => panic!("{xml:?}: {other:?}"),
        }
    }
    assert!(matches!(
        read(b"<testsuite>\xE9</testsuite>", Path::new(ROOT)),
        Err(JunitError::NotXml { .. })
    ));
}

#[test]
fn no_entity_is_resolved_from_a_dtd() {
    let doctype = "<!DOCTYPE t [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]>\n";
    // In an attribute, it is refused.
    assert!(matches!(
        error(&format!(
            "{doctype}<testsuite><testcase name=\"&xxe;\" file=\"a\"/></testsuite>"
        )),
        JunitError::NotXml { .. }
    ));
    // In an element's text, it is in what is not read, and is not read.
    let read = cases(&format!(
        "{doctype}<testsuite><testcase name=\"AC1\" file=\"a\"><failure>&xxe;</failure></testcase>\
         </testsuite>"
    ));
    assert_eq!(read[0].outcome, Outcome::Failure);
    assert_eq!(read[0].name, "AC1");
}

#[test]
fn a_wrong_root_names_what_it_found() {
    assert_eq!(
        error("<html/>"),
        JunitError::WrongRoot {
            found: "html".to_owned()
        }
    );
}

// --- paths ----------------------------------------------------------------------

fn file_of(file: &str, root: &str) -> Result<String, JunitError> {
    let xml = format!("<testsuite><testcase name=\"t\" file=\"{file}\"/></testsuite>");
    read(xml.as_bytes(), Path::new(root)).map(|cases| cases[0].file.clone())
}

#[test]
fn a_path_is_relative_to_the_root_however_the_root_is_written() {
    for root in ["/project", "/project/", "/project/./", "/other/../project"] {
        assert_eq!(
            file_of("/project/tests/A.php", root).unwrap(),
            "tests/A.php",
            "{root}"
        );
    }
    assert_eq!(file_of("/a/b/c/t.php", "/a/b").unwrap(), "c/t.php");
    assert_eq!(
        file_of("C:\\proj\\tests\\A.php", "C:\\proj").unwrap(),
        "tests/A.php"
    );
    // A root of `/` holds every absolute path.
    assert_eq!(file_of("/tests/A.php", "/").unwrap(), "tests/A.php");
}

#[test]
fn a_path_outside_the_root_is_an_error_naming_the_test_case_and_the_value() {
    for file in [
        "/other/A.php",
        "/projectile/A.php",
        "/project/../other/A.php",
        "../A.php",
        "tests/../../A.php",
        "/project",
        "/project/",
        ".",
        "C:/project/A.php",
    ] {
        assert_eq!(
            file_of(file, ROOT),
            Err(JunitError::OutsideRoot {
                name: "t".to_owned(),
                file: file.to_owned(),
            }),
            "{file}"
        );
    }
    // A drive is compared exactly.
    assert!(file_of("D:/proj/A.php", "C:/proj").is_err());
}

fn mapped(file: &str, report_root: &str) -> Result<String, JunitError> {
    let xml = format!("<testsuite><testcase name=\"t\" file=\"{file}\"/></testsuite>");
    read_mapped(
        xml.as_bytes(),
        Path::new(ROOT),
        Some(Path::new(report_root)),
    )
    .map(|cases| cases[0].file.clone())
}

#[test]
fn a_path_under_the_report_root_is_mapped_to_the_project_root() {
    // Laravel Sail mounts the project at `/var/www/html` (§3.1).
    for report_root in ["/var/www/html", "/var/www/html/", "/var/www/./html"] {
        assert_eq!(
            mapped("/var/www/html/tests/Acceptance/A.php", report_root).unwrap(),
            "tests/Acceptance/A.php",
            "{report_root}"
        );
    }
    // The project root still holds, and a relative path is unchanged.
    assert_eq!(
        mapped("/project/tests/A.php", "/var/www/html").unwrap(),
        "tests/A.php"
    );
    assert_eq!(
        mapped("tests/A.php", "/var/www/html").unwrap(),
        "tests/A.php"
    );
    // Under neither, or the report root itself, is outside.
    for file in [
        "/var/www/other/A.php",
        "/var/www/htmlx/A.php",
        "/var/www/html",
    ] {
        assert!(
            matches!(
                mapped(file, "/var/www/html"),
                Err(JunitError::OutsideRoot { .. })
            ),
            "{file}"
        );
    }
}

#[test]
fn only_a_suffix_of_exactly_the_name_is_removed() {
    let of = |name: &str, file: &str| {
        let xml = format!("<testsuite><testcase name=\"{name}\" file=\"{file}\"/></testsuite>");
        cases(&xml).remove(0).file
    };
    assert_eq!(of("n", "a.php::n"), "a.php");
    assert_eq!(of("a::b", "a.php::a::b"), "a.php");
    assert_eq!(of("n", "a.php::other"), "a.php::other");
    assert_eq!(of("n", "a.phpn"), "a.phpn");
    assert_eq!(of("n", "a.php::n::n"), "a.php::n");
    assert_eq!(of("&lt;x&gt;", "a.php::&lt;x&gt;"), "a.php");
}

// --- the criterion ----------------------------------------------------------------

#[test]
fn the_token_rule_holds() {
    for (name, id) in [
        ("AC1", "AC1"),
        ("ac1", "AC1"),
        ("aC_1", "AC1"),
        ("Ac-1", "AC1"),
        ("AC123", "AC123"),
        ("test_ac3_rejects", "AC3"),
        ("it('AC3: rejects')", "AC3"),
        ("rejects (ac-3)", "AC3"),
        ("AC3\u{2192}x", "AC3"),
        ("\u{2192}AC3", "AC3"),
    ] {
        assert_eq!(criterion(name), one(id), "{name}");
    }
    for name in [
        "", "A", "C", "AC", "ACME", "vac3", "vAC3", "AC3x", "xAC3", "9AC3", "AC39x", "AC03", "AC0",
        "AC_0", "AC_", "AC-", "AC__3", "AC_-3", "AC--3", "AC 3", "éAC3", "AC3é", "AC٣", "ac1ac2",
        "ACME3",
    ] {
        assert_eq!(criterion(name), Criterion::None, "{name}");
    }
}

#[test]
fn the_same_token_twice_is_one_and_different_ones_are_all_reported() {
    assert_eq!(criterion("AC3 ac_3 Ac-3"), one("AC3"));
    assert_eq!(
        criterion("AC3 AC1 ac-3 AC2"),
        Criterion::Several(vec!["AC3".into(), "AC1".into(), "AC2".into()])
    );
    // AC1 is not a prefix of AC10.
    assert_eq!(
        criterion("AC1 AC10"),
        Criterion::Several(vec!["AC1".into(), "AC10".into()])
    );
}

#[test]
fn the_name_of_a_data_set_counts_as_part_of_the_name() {
    // Reported rather than guessed: what the runner adds is in the name (§4).
    assert_eq!(
        criterion("test_ac1 with data set \"ac2\""),
        Criterion::Several(vec!["AC1".into(), "AC2".into()])
    );
}

#[test]
fn a_number_too_long_for_any_integer_is_still_a_token() {
    let long = format!("AC{}", "9".repeat(40));
    assert_eq!(criterion(&long), one(&long));
}

// --- a case or a transition (§4.1, 1.3.0) ----------------------------------------

#[test]
fn a_case_or_a_transition_is_one_whole_token() {
    for (name, id) in [
        ("AC2.R3", "AC2.R3"),
        ("ac2.r3", "AC2.R3"),
        ("it AC2.R3: refuses a paid order", "AC2.R3"),
        ("test_ac2_r3_rejects", "AC2.R3"),
        ("it AC-2-R3: refuses", "AC2.R3"),
        ("AC_2_R3", "AC2.R3"),
        ("ac_4.t1", "AC4.T1"),
        ("AC4-t1", "AC4.T1"),
        ("AC12_T10", "AC12.T10"),
        ("[AC2.R3]", "AC2.R3"),
        ("AC2.R3.", "AC2.R3"),
        ("AC2.R3.R4", "AC2.R3"),
    ] {
        assert_eq!(criterion(name), one(id), "{name}");
    }
}

#[test]
fn a_case_part_that_is_no_token_leaves_the_criterion_as_before() {
    // `AC2` before a `.` is a token of §4, as it was under 1.2.0.
    for name in [
        "AC2.R03", "AC2..R3", "AC2.R3x", "AC2.R0", "AC2. R3", "AC2.X3", "AC2._R3", "AC2.R",
        "AC2.Rx3", "AC2_R3é",
    ] {
        assert_eq!(criterion(name), one("AC2"), "{name}");
    }
    // `AC2` followed by a letter is no token either.
    for name in ["ac2r3", "AC2R3", "AC2T1", "vac2.r3"] {
        assert_eq!(criterion(name), Criterion::None, "{name}");
    }
}

#[test]
fn the_longest_token_wins_and_a_name_names_one_id() {
    // The `AC2` inside `test_ac2_r3` is not a token of its own (D-12).
    assert_eq!(criterion("test_ac2_r3"), one("AC2.R3"));
    assert_eq!(criterion("AC2.R3 and ac2_r3"), one("AC2.R3"));
    for (name, several) in [
        ("AC2.R3 and AC2.R4", &["AC2.R3", "AC2.R4"][..]),
        ("AC2.R3 and AC5", &["AC2.R3", "AC5"]),
        ("AC2.R3 and AC2", &["AC2.R3", "AC2"]),
        ("AC2 then AC2.T1", &["AC2", "AC2.T1"]),
        ("AC2.R1 AC2.T1", &["AC2.R1", "AC2.T1"]),
    ] {
        let several: Vec<String> = several.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(criterion(name), Criterion::Several(several), "{name}");
    }
}

#[test]
fn criterion_ids_reads_a_case_as_its_criterion_as_before() {
    // What a whole file names, for the PR description: unchanged by 1.3.0.
    assert_eq!(
        ids("test_ac2_r3 test_ac2_r4 AC1"),
        ["AC2.R3", "AC2.R4", "AC1"]
    );
    assert_eq!(criterion_ids("test_ac2_r3 test_ac2_r4 AC1"), ["AC2", "AC1"]);
    assert_eq!(criterion_ids("ac2r3 AC2.R03"), ["AC2"]);
    assert_eq!(criterion_of("AC2.R3"), "AC2");
    assert_eq!(criterion_of("AC4.T1"), "AC4");
    assert_eq!(criterion_of("AC2"), "AC2");
}

// --- messages -----------------------------------------------------------------

#[test]
fn every_error_says_what_is_wrong_and_where() {
    for (error, expected) in [
        (JunitError::Empty, &["empty", "cannot load"][..]),
        (
            JunitError::NotXml {
                reason: "line 2: x".to_owned(),
            },
            &["not well-formed", "line 2"],
        ),
        (
            JunitError::WrongRoot {
                found: "html".to_owned(),
            },
            &["`<html>`", "`<testsuites>`"],
        ),
        (JunitError::NoName { line: 4 }, &["line 4", "`name`"]),
        (
            JunitError::NoFile {
                name: "AC1 x".to_owned(),
                line: 5,
            },
            &["line 5", "`AC1 x`", "`file`", "lock line"],
        ),
        (
            JunitError::OutsideRoot {
                name: "AC1 x".to_owned(),
                file: "/other/a.php".to_owned(),
            },
            &["`AC1 x`", "`/other/a.php`", "project root"],
        ),
    ] {
        let message = error.to_string();
        for part in expected {
            assert!(message.contains(part), "{part}: {message}");
        }
    }
}

// --- the message (§2.2) -----------------------------------------------------

fn only(xml: &str) -> TestCase {
    let mut all = cases(xml);
    assert_eq!(all.len(), 1, "{xml}");
    all.remove(0)
}

fn case_with(child: &str) -> TestCase {
    only(&format!(
        "<testsuite><testcase name=\"AC1\" file=\"a.php\">{child}</testcase></testsuite>"
    ))
}

#[test]
fn a_failure_keeps_its_type_and_its_text() {
    let case = case_with("<error type=\"Error\">\n  Class \"X\" not found\n  at a.php:3\n</error>");
    assert_eq!(case.outcome, Outcome::Error);
    assert_eq!(case.failure_type.as_deref(), Some("Error"));
    assert_eq!(
        case.message.as_deref(),
        Some("Class \"X\" not found\n  at a.php:3")
    );
}

#[test]
fn a_real_report_keeps_the_type_and_the_message_of_a_failure() {
    let bytes = fs::read(fixtures_dir().join("real/phpunit-13.4.5.xml")).unwrap();
    let all = read(&bytes, Path::new(ROOT)).unwrap();
    let failed = all
        .iter()
        .find(|case| case.outcome == Outcome::Failure)
        .unwrap();
    assert!(failed.failure_type.is_some(), "{failed:?}");
    assert!(failed.message.is_some(), "{failed:?}");
    let passed = all
        .iter()
        .find(|case| case.outcome == Outcome::Passed)
        .unwrap();
    assert_eq!(passed.message, None);
}

#[test]
fn the_attribute_is_used_only_when_there_is_no_text() {
    let by_attribute = case_with("<failure message=\"short\"/>");
    assert_eq!(by_attribute.message.as_deref(), Some("short"));
    let by_text = case_with("<failure message=\"short\">the long one</failure>");
    assert_eq!(by_text.message.as_deref(), Some("the long one"));
    let blank = case_with("<failure message=\"short\">  \n </failure>");
    assert_eq!(blank.message.as_deref(), Some("short"));
}

#[test]
fn the_message_is_that_of_the_child_that_decided_the_outcome() {
    let case = case_with(
        "<failure type=\"F\">first</failure><error type=\"E\">second</error>\
         <failure type=\"G\">third</failure>",
    );
    assert_eq!(case.outcome, Outcome::Error);
    assert_eq!(case.failure_type.as_deref(), Some("E"));
    assert_eq!(case.message.as_deref(), Some("second"));
}

#[test]
fn entities_and_cdata_in_a_message_read_and_nothing_else_is_resolved() {
    let case = case_with("<error>a &amp; b &#65; <![CDATA[<raw>]]> &unknown;</error>");
    assert_eq!(case.message.as_deref(), Some("a & b A <raw> &unknown;"));
}

#[test]
fn text_of_a_child_inside_the_message_is_not_read() {
    let case = case_with("<error>outer<detail>inner</detail></error>");
    assert_eq!(case.message.as_deref(), Some("outer"));
}

#[test]
fn a_message_is_bounded_on_a_character() {
    let long = "é".repeat(5000);
    let in_text = case_with(&format!("<error>{long}</error>"));
    assert_eq!(in_text.message.unwrap().chars().count(), 2000);
    let in_attribute = case_with(&format!("<error message=\"{long}\"/>"));
    assert_eq!(in_attribute.message.unwrap().chars().count(), 2000);
}

#[test]
fn text_elsewhere_stays_unread_so_an_unknown_entity_there_is_still_fine() {
    let case = only(
        "<testsuite><system-out>&nope;</system-out><testcase name=\"AC1\" file=\"a.php\">\
         <system-err>&nope;</system-err></testcase></testsuite>",
    );
    assert_eq!(case.outcome, Outcome::Passed);
    assert_eq!(case.message, None);
}

// --- §2.4, §4.3, §4.4: a test plan's results ------------------------------------

use super::{ReportTime, TitledCase, last_bracket, names_ticket, read_titled, test_case_ids};

fn titled(xml: &str) -> Vec<TitledCase> {
    read_titled(xml.as_bytes(), Path::new(ROOT), None)
        .unwrap()
        .cases
}

fn time_of(xml: &str) -> ReportTime {
    read_titled(xml.as_bytes(), Path::new(ROOT), None)
        .unwrap()
        .time
}

#[test]
fn read_titled_needs_no_file_and_reads_classname_and_project() {
    let cases = titled(
        r#"<testsuites>
<testsuite name="orders/cancel.spec.ts" hostname="mobile">
<testsuite name="inner">
<testcase name="SHOP-214 T2: a [AC1]" classname="orders/cancel.spec.ts"><failure message="the 403">  [mobile] › header line
the rest</failure></testcase>
</testsuite>
<testcase name="no class" file="tests/A.spec.ts"/>
</testsuite>
<testsuite name="x"><testcase name="no project" classname="c"/></testsuite>
</testsuites>"#,
    );
    assert_eq!(cases.len(), 3);
    assert_eq!(cases[0].file, None);
    assert_eq!(cases[0].classname.as_deref(), Some("orders/cancel.spec.ts"));
    // The nearest enclosing suite with a `hostname`.
    assert_eq!(cases[0].project.as_deref(), Some("mobile"));
    assert_eq!(cases[0].outcome, Outcome::Failure);
    // The attribute before the text (§2.4).
    assert_eq!(cases[0].message.as_deref(), Some("the 403"));
    assert_eq!(cases[1].file.as_deref(), Some("tests/A.spec.ts"));
    assert_eq!(cases[1].classname, None);
    assert_eq!(cases[1].project.as_deref(), Some("mobile"));
    assert_eq!(cases[2].project, None);
}

#[test]
fn read_titled_keeps_every_other_error_and_the_text_without_an_attribute() {
    let cases = titled(
        r#"<testsuite><testcase name="a" file=""><error>boom</error></testcase></testsuite>"#,
    );
    assert_eq!(cases[0].file, None);
    assert_eq!(cases[0].message.as_deref(), Some("boom"));
    let outside = |xml: &str| read_titled(xml.as_bytes(), Path::new(ROOT), None).unwrap_err();
    assert!(matches!(
        outside(r#"<testsuite><testcase name="a" file="/other/A.ts"/></testsuite>"#),
        JunitError::OutsideRoot { .. }
    ));
    assert!(matches!(
        outside(r#"<testsuite><testcase classname="c"/></testsuite>"#),
        JunitError::NoName { .. }
    ));
    assert_eq!(outside(""), JunitError::Empty);
    // Read by §2.1, the same report is still `No file`.
    assert!(matches!(
        error(r#"<testsuite><testcase name="a" classname="c"/></testsuite>"#),
        JunitError::NoFile { .. }
    ));
}

#[test]
fn the_real_playwright_report_without_file_reads_by_section_2_4() {
    let bytes = fs::read(fixtures_dir().join("real/playwright-1.66.1.xml")).unwrap();
    let cases = read_titled(&bytes, Path::new(ROOT), None).unwrap().cases;
    assert_eq!(cases.len(), 24);
    assert!(cases.iter().all(|case| case.file.is_none()));
    let t2: Vec<&TitledCase> = cases
        .iter()
        .filter(|case| case.name.starts_with("orders › cancel › SHOP-214 T2"))
        .collect();
    assert_eq!(t2.len(), 2);
    assert_eq!(t2[1].classname.as_deref(), Some("orders/cancel.spec.ts"));
    assert_eq!(t2[1].project.as_deref(), Some("mobile"));
    assert_eq!(t2[1].message.as_deref(), Some("the 403 on a small screen"));
}

#[test]
fn a_test_case_id_is_a_capital_t_and_a_number_as_a_whole_token() {
    for (name, expected) in [
        (
            "SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]",
            vec![3],
        ),
        ("orders › cancel › SHOP-214 T2: …", vec![2]),
        ("SHOP-214 › T4: …", vec![4]),
        ("test_T5_cancels", vec![5]),
        ("T3 and T3 again", vec![3]),
        ("T2: covers what T3 covers", vec![2, 3]),
        ("T12", vec![12]),
        ("AC2 T3", vec![3]),
    ] {
        assert_eq!(test_case_ids(name, "SHOP-214"), expected, "{name}");
    }
    for name in [
        "T03", "T0", "t3", "T3x", "AT3", "AC2.T3", "ac2_t3", "AC-2-T3", "AC2T3", "T", "T 3",
    ] {
        assert_eq!(test_case_ids(name, "SHOP-214"), Vec::<u64>::new(), "{name}");
    }
    // A case part that is not a token leaves `AC2`, and what follows is read on its own.
    assert_eq!(test_case_ids("AC2.T03 T4", "SHOP-214"), vec![4]);
}

#[test]
fn a_ticket_token_holds_no_test_case_id() {
    // The ticket grammar allows `T2-5`: where it is a token, its `T2` is not read.
    for (name, expected) in [
        ("T2-5 T1: x [AC1]", vec![1]),
        ("T2-5 › T1: x [AC1]", vec![1]),
        ("T2-5: no test case id [AC1]", vec![]),
        ("T2-5 T2: the id the ticket starts with [AC1]", vec![2]),
        // Not the ticket's token: `T2-50` is another ticket, and holds `T2`.
        ("T2-50 T1", vec![2, 1]),
    ] {
        assert_eq!(test_case_ids(name, "T2-5"), expected, "{name}");
    }
    // Under another ticket, `T2-5` holds `T2` as before.
    assert_eq!(test_case_ids("T2-5 T1", "SHOP-214"), vec![2, 1]);
}

#[test]
fn a_ticket_is_named_exactly_as_a_whole_token() {
    for name in [
        "SHOP-214 T3: …",
        "SHOP-214 › T3: …",
        "[SHOP-214] T3",
        "x_SHOP-214_T3",
    ] {
        assert!(names_ticket(name, "SHOP-214"), "{name}");
    }
    for name in ["SHOP-2140 T3", "XSHOP-214", "shop-214 T3", "SHOP-21 T3", ""] {
        assert!(!names_ticket(name, "SHOP-214"), "{name}");
    }
    // Found later in the name, after a match that is not a token.
    assert!(names_ticket("SHOP-2140 and SHOP-214", "SHOP-214"));
    assert!(!names_ticket("anything", ""));
}

#[test]
fn the_covers_are_in_the_last_bracket() {
    assert_eq!(
        last_bracket("SHOP-214 T3: cancels [AC1.R4, AC2.T3]"),
        Some("AC1.R4, AC2.T3")
    );
    assert_eq!(
        last_bracket("AC1 cancel › SHOP-214 T3: … [AC2.T3]"),
        Some("AC2.T3")
    );
    assert_eq!(last_bracket("SHOP-214 T2: … [AC2] @nightly"), Some("AC2"));
    assert_eq!(last_bracket("… [AC1.R4] [flaky]"), Some("flaky"));
    assert_eq!(last_bracket("… (AC1)"), None);
    assert_eq!(last_bracket("… [AC1"), None);
    assert_eq!(last_bracket("[AC1] … ["), None);
}

// --- §2.5: when a report was made ----------------------------------------------------

#[test]
fn the_real_playwright_reports_are_dated_by_their_suites_in_utc() {
    let at = |text: &str| crate::calendar::parse_utc_time(text).unwrap();
    for (file, expected) in [
        ("real/playwright-1.66.1.xml", "2026-12-21T09:50:17Z"),
        ("real/playwright-1.66.1-file.xml", "2026-12-21T09:50:20Z"),
    ] {
        let bytes = fs::read(fixtures_dir().join(file)).unwrap();
        let read = read_titled(&bytes, Path::new(ROOT), None).unwrap();
        assert_eq!(read.time, ReportTime::At(at(expected)), "{file}");
    }
}

#[test]
fn the_real_phpunit_and_pest_reports_have_no_time() {
    for file in ["real/phpunit-13.4.5.xml", "real/pest-4.7.8.xml"] {
        let bytes = fs::read(fixtures_dir().join(file)).unwrap();
        let read = read_titled(&bytes, Path::new(ROOT), None).unwrap();
        assert_eq!(read.time, ReportTime::Absent, "{file}");
    }
}

#[test]
fn the_earliest_suite_decides_and_one_that_cannot_be_read_makes_it_unknown() {
    let at = |text: &str| crate::calendar::parse_utc_time(text).unwrap();
    assert_eq!(
        time_of(
            r#"<testsuites timestamp="2026-12-25T11:00:00Z">
<testsuite timestamp="2026-12-25T12:30:00+02:00"><testcase name="a"/></testsuite>
<testsuite timestamp=" "/><testsuite/>
</testsuites>"#
        ),
        ReportTime::At(at("2026-12-25T10:30:00Z"))
    );
    assert_eq!(
        time_of(
            r#"<testsuites><testsuite timestamp="2026-12-25T11:00:00Z"/>
<testsuite timestamp="2026-12-25T10:00:00"/><testsuite timestamp="soon"/></testsuites>"#
        ),
        ReportTime::NoZone("2026-12-25T10:00:00".into())
    );
    assert_eq!(
        time_of(r#"<testsuite timestamp="soon"><testcase name="a"/></testsuite>"#),
        ReportTime::Malformed("soon".into())
    );
    assert_eq!(time_of("<testsuites/>"), ReportTime::Absent);
}
