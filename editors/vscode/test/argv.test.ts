import assert from "node:assert/strict";
import { test } from "node:test";
import { splitCommand } from "../src/argv";

function args(text: string): string[] {
  const split = splitCommand(text);
  assert.equal(split.kind, "args", split.kind === "error" ? split.message : "");
  return split.kind === "args" ? split.args : [];
}

function refused(text: string): string {
  const split = splitCommand(text);
  assert.equal(split.kind, "error", text);
  return split.kind === "error" ? split.message : "";
}

test("the placeholders, quoted, arrive as arguments of their own", () => {
  assert.deepEqual(args("vendor/bin/pest --colors=never --log-junit '{report}' '{files}'"), [
    "vendor/bin/pest",
    "--colors=never",
    "--log-junit",
    "{report}",
    "{files}",
  ]);
});

test("blanks separate arguments, however many", () => {
  assert.deepEqual(args("  pytest\t--junit-xml   {report}\n{files} "), ["pytest", "--junit-xml", "{report}", "{files}"]);
  assert.deepEqual(args(""), []);
  assert.deepEqual(args("   "), []);
});

test("single quotes keep everything as written, blanks and backslashes too", () => {
  assert.deepEqual(args(`echo 'a  b' 'c\\d' 'it'"'"'s'`), ["echo", "a  b", "c\\d", "it's"]);
});

test("double quotes keep blanks, and a backslash escapes only $ ` \" \\ and a newline", () => {
  assert.deepEqual(args(`echo "a  b" "x\\"y" "c\\d" "\\$HOME" "\\\\"`), ["echo", "a  b", 'x"y', "c\\d", "$HOME", "\\"]);
  assert.deepEqual(args('echo "a\\\nb"'), ["echo", "ab"]);
});

test("quotes join with what touches them into one argument, and empty quotes are an empty argument", () => {
  assert.deepEqual(args(`--log-junit='{report}' a"b"'c' ''`), ["--log-junit={report}", "abc", ""]);
});

test("outside quotes a backslash escapes the next character, and before a newline joins the lines", () => {
  assert.deepEqual(args("a\\ b c\\'d"), ["a b", "c'd"]);
  assert.deepEqual(args("pytest \\\n  '{files}'"), ["pytest", "{files}"]);
});

test("nothing is expanded", () => {
  assert.deepEqual(args("run $HOME ~/x *.php `id` '$(id)'"), ["run", "$HOME", "~/x", "*.php", "`id`", "$(id)"]);
});

test("an unclosed quote or a trailing backslash is refused", () => {
  assert.match(refused("pytest '{files}"), /single quote/);
  assert.match(refused('pytest "{files}'), /double quote/);
  assert.match(refused("pytest \\"), /backslash/);
});

test("a shell operator or comment is refused, and passes once quoted", () => {
  assert.match(refused("pytest '{files}' | tee log"), /shell/);
  assert.match(refused("pytest; rm x"), /shell/);
  assert.match(refused("pytest > out"), /shell/);
  assert.match(refused("pytest $(id)"), /shell/);
  assert.match(refused("pytest '{files}' # all"), /comment/);
  assert.deepEqual(args("pytest -k 'a or b' '|' a#b"), ["pytest", "-k", "a or b", "|", "a#b"]);
});
