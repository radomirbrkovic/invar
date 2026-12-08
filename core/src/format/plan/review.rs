//! `## Changes from review` (plan-header.md §6.9, #186): the fixes a PR review asked
//! for that no criterion covers, one numbered item each, with the comment's link.
//!
//! Read line by line, as the criteria are: an item is `- RC<n> (<link>): <text>`,
//! unindented, and an indented line under it belongs to it. The core reads the id,
//! the link and the text, never what the text asks for: whether a fix is really not
//! a change of behavior is the planner's and the developer's judgement (D-32).

use crate::diagnostics::Diagnostics;
use crate::format::values::without_comments;

use super::criteria::{Numbered, check_sequence};
use super::sections::is_placeholder;

pub const CHANGES_FROM_REVIEW: &str = "Changes from review";

const ITEM_FORM: &str = "`- RC<n> (<https link>): <what changes>`";

/// One item of the section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewChange {
    /// `RC<n>`.
    pub id: String,
    /// The comment's address, `https://…`.
    pub link: String,
    /// What changes, with a wrapped item as one line.
    pub text: String,
    /// 1-based line of the item in the file.
    pub line: usize,
}

/// What one line of the section is.
enum Line<'a> {
    /// `- RC…`: an item, well formed or not.
    Item(Result<(u64, &'a str, &'a str), String>),
    /// Indented: part of the item above, if there is one.
    Continued(&'a str),
    /// Blank, a comment, or punctuation: not content (D-14).
    Nothing,
    /// Real text that is not an item.
    Other,
}

fn classify(visible: &str) -> Line<'_> {
    let text = visible.trim_end();
    if let Some(rest) = text.strip_prefix("- RC") {
        return Line::Item(item(rest));
    }
    if !text.chars().any(char::is_alphanumeric) {
        return Line::Nothing;
    }
    if text.starts_with("  ") || text.starts_with('\t') {
        return Line::Continued(text.trim());
    }
    Line::Other
}

/// What follows `- RC`: the number, the link and the text, or why it is not that.
fn item(rest: &str) -> Result<(u64, &str, &str), String> {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let number = &rest[..digits];
    let valid_number = !number.is_empty() && !number.starts_with('0');
    let Some(number) = number.parse::<u64>().ok().filter(|_| valid_number) else {
        return Err(format!(
            "`RC{number}` is not an id; an id is `RC` and a positive number with no leading \
             zero: {ITEM_FORM} (plan-header.md §6.9)"
        ));
    };
    let Some(after) = rest[digits..].strip_prefix(" (") else {
        return Err(format!(
            "`RC{number}` has no link; an item names the review comment it comes from: \
             {ITEM_FORM} (plan-header.md §6.9)"
        ));
    };
    let Some((link, text)) = after.split_once("): ") else {
        return Err(format!(
            "`RC{number}`: the link ends with `): ` and the text follows it: {ITEM_FORM} \
             (plan-header.md §6.9)"
        ));
    };
    let valid_link = link
        .strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty())
        && !link.contains(char::is_whitespace)
        && !link.contains(')');
    if !valid_link {
        return Err(format!(
            "`RC{number}`: `{link}` is not a link; write the comment's `https://` address, \
             with no space in it (plan-header.md §6.9)"
        ));
    }
    Ok((number, link, text.trim()))
}

/// The well-formed items, in order, a wrapped one as one line. `first_line` is the
/// line of the section's first content line in the file.
pub(super) fn parse(content: &str, first_line: usize) -> Vec<ReviewChange> {
    let mut items: Vec<ReviewChange> = Vec::new();
    let mut open = false;
    let mut in_comment = false;
    for (index, (raw, _)) in super::split_lines(content).into_iter().enumerate() {
        let visible = without_comments(raw, &mut in_comment);
        match classify(&visible) {
            Line::Item(Ok((number, link, text))) => {
                items.push(ReviewChange {
                    id: format!("RC{number}"),
                    link: link.to_owned(),
                    text: text.to_owned(),
                    line: first_line + index,
                });
                open = true;
            }
            Line::Continued(text) if open => {
                let item = items.last_mut().expect("an item is open");
                item.text = format!("{} {text}", item.text).trim().to_owned();
            }
            Line::Nothing => {}
            _ => open = false,
        }
    }
    items
}

/// Check the section, whose heading is on `heading_line` (§6.9). Every problem is
/// reported at its line.
pub(super) fn check(content: &str, heading_line: usize, found: &mut Diagnostics) {
    let first_line = heading_line + 1;
    let mut problems = Diagnostics::new();
    let mut ids: Vec<(u64, usize)> = Vec::new();
    let mut without_valid_id = 0;
    let mut items = 0;
    // The open item: its number, line and text so far, checked when it closes.
    let mut open: Option<(u64, usize, String)> = None;
    let mut in_comment = false;

    let close = |open: &mut Option<(u64, usize, String)>, problems: &mut Diagnostics| {
        if let Some((number, line, text)) = open.take()
            && (!text.chars().any(char::is_alphanumeric) || is_placeholder(&text))
        {
            problems.at(
                line,
                format!(
                    "`RC{number}` says nothing after its link; write what changes \
                     (plan-header.md §6.9)"
                ),
            );
        }
    };

    for (index, (raw, _)) in super::split_lines(content).into_iter().enumerate() {
        let line = first_line + index;
        let visible = without_comments(raw, &mut in_comment);
        match classify(&visible) {
            Line::Item(parsed) => {
                close(&mut open, &mut problems);
                items += 1;
                match parsed {
                    Ok((number, _, text)) => {
                        ids.push((number, line));
                        open = Some((number, line, text.to_owned()));
                    }
                    Err(problem) => {
                        without_valid_id += 1;
                        problems.at(line, problem);
                    }
                }
            }
            Line::Continued(text) if open.is_some() => {
                let (_, _, so_far) = open.as_mut().expect("checked above");
                so_far.push(' ');
                so_far.push_str(text);
            }
            Line::Nothing => {}
            Line::Continued(_) | Line::Other => {
                close(&mut open, &mut problems);
                problems.at(
                    line,
                    format!(
                        "every line of `## {CHANGES_FROM_REVIEW}` is an item, {ITEM_FORM}, \
                         or a line of one indented under it (plan-header.md §6.9)"
                    ),
                );
            }
        }
    }
    close(&mut open, &mut problems);

    if items == 0 {
        problems.at(
            heading_line,
            format!(
                "`## {CHANGES_FROM_REVIEW}` is empty; list each fix as {ITEM_FORM}, or remove \
                 the section: absent means none (plan-header.md §6.9)"
            ),
        );
    }
    check_sequence(&ids, without_valid_id, &Numbered::CHANGES, &mut problems);
    found.extend(problems);
}
