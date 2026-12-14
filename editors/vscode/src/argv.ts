// Splitting the test command the developer typed into arguments, the way a
// POSIX shell splits a simple command: quotes and backslashes are respected,
// and nothing is expanded (`$HOME`, `*` and `~` stay as written). The
// arguments go to `invar init` without a shell, so `'{report}'` arrives as the
// argument `{report}`. An unquoted operator (`|`, `;`, `>`, a parenthesis …) or
// comment is refused: without a shell it would not mean what it says. Kept apart
// from `vscode`, so that it can be tested.

export type Split = { kind: "args"; args: string[] } | { kind: "error"; message: string };

const BLANK = new Set([" ", "\t", "\n"]);
const OPERATORS = new Set(["|", "&", ";", "<", ">", "(", ")"]);
/** What a backslash escapes inside double quotes; before anything else it is kept. */
const ESCAPED_IN_DOUBLE = new Set(["$", "`", '"', "\\", "\n"]);

export function splitCommand(text: string): Split {
  const args: string[] = [];
  /** The argument being read; undefined between arguments. */
  let word: string | undefined;
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (BLANK.has(c)) {
      if (word !== undefined) args.push(word);
      word = undefined;
      i++;
    } else if (c === "'") {
      const end = text.indexOf("'", i + 1);
      if (end < 0) return error("A single quote is not closed.");
      word = (word ?? "") + text.slice(i + 1, end);
      i = end + 1;
    } else if (c === '"') {
      let value = "";
      let j = i + 1;
      for (; j < text.length && text[j] !== '"'; j++) {
        if (text[j] === "\\" && j + 1 < text.length && ESCAPED_IN_DOUBLE.has(text[j + 1])) {
          if (text[j + 1] !== "\n") value += text[j + 1];
          j++;
        } else {
          value += text[j];
        }
      }
      if (j >= text.length) return error("A double quote is not closed.");
      word = (word ?? "") + value;
      i = j + 1;
    } else if (c === "\\") {
      if (i + 1 >= text.length) return error("The command ends with a backslash.");
      // A backslash before a newline joins the lines.
      if (text[i + 1] !== "\n") word = (word ?? "") + text[i + 1];
      i += 2;
    } else if (OPERATORS.has(c)) {
      return error(
        `${c} means something to a shell, and invar runs the command without one. Quote it to pass it as it is.`,
      );
    } else if (c === "#" && word === undefined) {
      return error("# would start a comment in a shell. Quote it to pass it as it is.");
    } else {
      word = (word ?? "") + c;
      i++;
    }
  }
  if (word !== undefined) args.push(word);
  return { kind: "args", args };
}

function error(message: string): Split {
  return { kind: "error", message };
}
