//! `## Open questions` (§6.7, *from 1.5.0*): what is a question, and when it is answered.
//!
//! HTML comments are removed first. The section is read in blocks: a top-level list item
//! (`- `, `* `, `+ `, `1. ` at column 0) with the indented and blank lines after it, or a
//! paragraph of prose. Each block is one question (D-27). Its answer is the text after an
//! `A:` token, up to `Assumed:` or the end of the block, when that text says something
//! (`plan-header.md` §6, D-14) and is not a placeholder. `A:` is a token only at the start
//! of a line's text, after the list marker or the indent, or after the end of a sentence:
//! `.`, `?`, `!` or `)` and whitespace (D-27). A section whose only content is `none`, in
//! any form, holds no question.

use crate::format::plan::says_something;
use crate::format::values::without_comments;

/// One question of `## Open questions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The 1-based line it starts at.
    pub line: usize,
    /// Its text, every run of whitespace one space, without the list marker.
    pub text: String,
    /// The answer, when it has one that says something.
    pub answer: Option<String>,
    /// A paragraph of prose, not a list item (D-27).
    pub prose: bool,
}

impl Question {
    pub fn answered(&self) -> bool {
        self.answer.is_some()
    }
}

/// A block of the section: its first line, whether it is prose, and the text of each of
/// its lines, without the indent and the list marker.
struct Block {
    line: usize,
    prose: bool,
    lines: Vec<String>,
}

/// The questions of a section whose lines are `content`, each with its 1-based number.
pub fn read(content: &[(usize, &str)]) -> Vec<Question> {
    let blocks = blocks(content);
    if let [only] = blocks.as_slice()
        && only.lines.len() == 1
        && is_none(&only.lines[0])
    {
        return Vec::new();
    }
    blocks
        .into_iter()
        .map(|block| Question {
            line: block.line,
            text: collapse(&block.lines.join(" ")),
            answer: answer(&block.lines),
            prose: block.prose,
        })
        .collect()
}

/// Every answer in the `## Open questions` section of `text`, a whole test plan or a
/// fragment of one, as the guard compares them (§14). With `fragment`, the text is read
/// as the section itself: the guard cannot tell where a fragment sits.
pub fn answers(text: &str, fragment: bool) -> Vec<String> {
    let mut in_section = fragment;
    let mut content = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_end();
        if trimmed == "##" || trimmed.starts_with("## ") {
            in_section = trimmed == "## Open questions";
            continue;
        }
        if in_section {
            content.push((index + 1, line));
        }
    }
    read(&content)
        .into_iter()
        .filter_map(|question| question.answer)
        .collect()
}

fn blocks(content: &[(usize, &str)]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut in_comment = false;
    // Whether the block last pushed is still open, and whether a blank line came since.
    let mut open = false;
    let mut after_blank = false;
    for (number, raw) in content {
        let visible = without_comments(raw, &mut in_comment);
        if visible.trim().is_empty() {
            if blocks.last().is_some_and(|block| block.prose) {
                open = false;
            }
            after_blank = true;
            continue;
        }
        let indented = visible.starts_with(char::is_whitespace);
        let item = (!indented).then(|| strip_marker(&visible)).flatten();
        match item {
            Some(text) => {
                blocks.push(Block {
                    line: *number,
                    prose: false,
                    lines: vec![text.trim().to_owned()],
                });
                open = true;
            }
            None if open && (indented || !after_blank) => {
                let text = visible.trim();
                let text = strip_marker(text).unwrap_or(text);
                if let Some(block) = blocks.last_mut() {
                    block.lines.push(text.trim().to_owned());
                }
            }
            None => {
                blocks.push(Block {
                    line: *number,
                    prose: true,
                    lines: vec![visible.trim().to_owned()],
                });
                open = true;
            }
        }
        after_blank = false;
    }
    blocks
}

/// The text after a list marker, `- `, `* `, `+ `, `1. ` or `1) `, or `None` when the line
/// starts with none.
fn strip_marker(line: &str) -> Option<&str> {
    let ends = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace);
    if let Some(rest) = line.strip_prefix(['-', '*', '+'])
        && ends(rest)
    {
        return Some(rest);
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(rest) = line[digits..].strip_prefix(['.', ')'])
        && ends(rest)
    {
        return Some(rest);
    }
    None
}

/// `none`, in any case, with any emphasis or trailing punctuation: `- None.`, `_none_`.
fn is_none(text: &str) -> bool {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '_' | '*' | '.' | ':' | '!'))
        .eq_ignore_ascii_case("none")
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The answer of a block whose lines are `lines`, when it says something.
fn answer(lines: &[String]) -> Option<String> {
    for (index, line) in lines.iter().enumerate() {
        if let Some(at) = token(line, "A:") {
            let mut rest = line[at + 2..].to_owned();
            for later in &lines[index + 1..] {
                rest.push(' ');
                rest.push_str(later);
            }
            let rest = match token(&rest, "Assumed:") {
                Some(end) => &rest[..end],
                None => &rest[..],
            };
            let rest = collapse(rest);
            return says_something(&rest).then_some(rest);
        }
    }
    None
}

/// Where `word` first stands as an answer's token in `line` (D-27): at its start, or
/// after the end of a sentence, `.`, `?`, `!` or `)`, then whitespace; and followed by
/// whitespace or the end of the line.
fn token(line: &str, word: &str) -> Option<usize> {
    line.match_indices(word).map(|(at, _)| at).find(|&at| {
        let after = &line[at + word.len()..];
        let ends = after.is_empty() || after.starts_with(char::is_whitespace);
        let before = &line[..at];
        let starts = before.is_empty()
            || (before.ends_with(char::is_whitespace)
                && before.trim_end().ends_with(['.', '?', '!', ')']));
        ends && starts
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn questions(section: &str) -> Vec<Question> {
        let lines: Vec<(usize, &str)> = section
            .lines()
            .enumerate()
            .map(|(index, line)| (index + 30, line))
            .collect();
        read(&lines)
    }

    fn answered(section: &str) -> Vec<bool> {
        questions(section).iter().map(Question::answered).collect()
    }

    #[test]
    fn no_section_content_and_none_hold_no_question() {
        for none in [
            "",
            "\n\n",
            "- None.",
            "None",
            "- none",
            "_none_",
            "* **None**",
            "<!-- the designer's -->\n- None.",
        ] {
            assert_eq!(questions(none), [], "{none:?}");
        }
        assert_eq!(questions("- None so far, but refunds?").len(), 1);
        assert_eq!(questions("- None.\n- None.").len(), 2);
    }

    #[test]
    fn an_answer_on_the_items_line_or_on_a_continuation_line() {
        let got = questions(
            "- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.\n\
             - Q: Does the history show who cancelled?\n  Assumed: the customer only.\n  A: Yes, \
             staff too.\n\
             - Q: Is stock released at once?\n  A: Yes.",
        );
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].line, 30);
        assert_eq!(got[0].answer.as_deref(), Some("No, refunds are SHOP-230."));
        assert_eq!(got[1].line, 31);
        assert_eq!(got[1].answer.as_deref(), Some("Yes, staff too."));
        assert_eq!(
            got[1].text,
            "Q: Does the history show who cancelled? Assumed: the customer only. A: Yes, staff \
             too."
        );
        assert_eq!(got[2].answer.as_deref(), Some("Yes."));
        // The answer runs up to `Assumed:`, when that comes after it.
        assert_eq!(
            questions("- Q: Refunds? A: No. Assumed: no.")[0]
                .answer
                .as_deref(),
            Some("No.")
        );
    }

    #[test]
    fn a_question_in_another_form_and_a_placeholder_answer_are_unanswered() {
        for unanswered in [
            "- BLOCKER: is a refund expected on cancel? Assumed no.",
            "- Q: Refunds? A: TODO",
            "- Q: Refunds? A: ?",
            "- Q: Refunds? A: -",
            "- Q: Refunds? A: _none_",
            "- Q: Refunds? A:",
            "- Q: Refunds? a: yes",
            "- Q: Refunds? Answer: yes",
            "- Q: Refunds?A: yes",
        ] {
            assert_eq!(answered(unanswered), [false], "{unanswered}");
        }
    }

    #[test]
    fn an_a_inside_a_sentence_is_not_an_answer() {
        assert_eq!(
            answered("- Q: Does plan A: the cheapest one, apply to refunds? Assumed: yes."),
            [false]
        );
        assert_eq!(
            answered("- Q: Plan A: or B? (see the ticket) A: plan B."),
            [true]
        );
        assert_eq!(answered("- Q: Plan B? Assumed: no! A: yes"), [true]);
        assert_eq!(answered("- Q: Plan B?\tA: yes"), [true]);
    }

    #[test]
    fn a_nested_item_is_part_of_its_parent_and_prose_is_a_question() {
        let got = questions(
            "- Q: Which payment states count as paid?\n  - captured\n  - A: captured only\n\
             \n\
             Refunds are still open with the team.\n\
             It blocks T2.\n\
             \n\
             - Q: Staff?\n\n  A: yes, after a blank line\n",
        );
        assert_eq!(got.len(), 3, "{got:#?}");
        assert!(!got[0].prose && got[0].answered());
        assert_eq!(got[0].answer.as_deref(), Some("captured only"));
        assert!(got[1].prose && !got[1].answered());
        assert_eq!(got[1].line, 34);
        assert_eq!(
            got[1].text,
            "Refunds are still open with the team. It blocks T2."
        );
        assert!(got[2].answered());
    }

    #[test]
    fn comments_are_not_read() {
        assert_eq!(
            answered("- Q: Refunds? <!-- A: yes -->\n<!--\n- Q: hidden\n-->"),
            [false]
        );
    }

    #[test]
    fn the_answers_of_a_test_plan_are_those_of_its_open_questions_section() {
        let text = "---\nTicket: SHOP-214\n---\n\n## Test cases\n\n- A: not here\n\n\
                    ## Notes for the writer\n- Q: x? A: nor here\n\n## Open questions\n\
                    - Q: Refunds? A: No.\n- Q: Staff? Assumed: no.\n";
        assert_eq!(answers(text, false), ["No."]);
        assert_eq!(answers("- Q: Refunds? A: No.", true), ["No."]);
        assert_eq!(
            answers("Does plan A: the cheapest one, apply?", true),
            Vec::<String>::new()
        );
    }
}
