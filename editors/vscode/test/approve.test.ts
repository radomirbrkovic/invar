import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";
import {
  claudeCodeUri,
  cliCommand,
  DEFAULT_FLAGS,
  readFlags,
  shellQuote,
  skillCommand,
  startsClaude,
  typeInto,
  uriString,
  type Flags,
} from "../src/approve";

const flags = (change: Partial<Flags>): Flags => ({ ...DEFAULT_FLAGS, ...change });

/** A commit message with every character a URI or a shell would read as its own. */
const MESSAGE = `chore: it's "SHOP-214" & $HOME + c=d; \`id\` #1 %20 é`;
const QUOTED = `'chore: it'\\''s "SHOP-214" & $HOME + c=d; \`id\` #1 %20 é'`;

/** What a POSIX shell makes of the words: each argument on its own line. */
function shellWords(words: string): string[] {
  return execFileSync("sh", ["-c", `printf '%s\\n' ${words}`], { encoding: "utf8" }).split("\n").slice(0, -1);
}

test("the --commit message is URL-encoded in the Claude Code URI", () => {
  const prompt = skillCommand("SHOP-214", flags({ commit: "message", message: MESSAGE }));
  assert.equal(prompt, `/invar:approve SHOP-214 --commit ${QUOTED}`);
  const uri = claudeCodeUri("cursor", prompt);
  assert.equal(uri.query, `prompt=${encodeURIComponent(prompt)}`);
  assert.equal(
    uriString(uri),
    "cursor://anthropic.claude-code/open?prompt=%2Finvar%3Aapprove%20SHOP-214%20--commit%20" +
      "'chore%3A%20it'%5C''s%20%22SHOP-214%22%20%26%20%24HOME%20%2B%20c%3Dd%3B%20%60id%60%20%231%20%2520%20%C3%A9'",
  );
  assert.equal(new URLSearchParams(uri.query).get("prompt"), prompt);
});

test("the --commit message is shell-quoted: the skill's shell and a terminal read it back whole", () => {
  const prompt = skillCommand("SHOP-214", flags({ commit: "message", message: MESSAGE }));
  // The skill runs its arguments in a shell, after its own command.
  assert.deepEqual(shellWords(prompt.slice("/invar:approve ".length)), ["SHOP-214", "--commit", MESSAGE]);
  const terminal = cliCommand("/opt/My Tools/invar", "SHOP-214", flags({ commit: "message", message: MESSAGE }));
  assert.ok(terminal.endsWith(` SHOP-214 --commit ${QUOTED}`));
  assert.deepEqual(shellWords(terminal), ["/opt/My Tools/invar", "plan", "approve", "SHOP-214", "--commit", MESSAGE]);
});

test("the issue's own example: /invar:approve SHOP-214, pre-filled in Claude Code", () => {
  const uri = claudeCodeUri("vscode", skillCommand("SHOP-214", DEFAULT_FLAGS));
  assert.equal(uriString(uri), "vscode://anthropic.claude-code/open?prompt=%2Finvar%3Aapprove%20SHOP-214");
});

test("the scheme is the editor's own, so forks open their Claude Code", () => {
  for (const scheme of ["cursor", "vscode-insiders", "windsurf"]) {
    const uri = claudeCodeUri(scheme, "/invar:approve SHOP-214");
    assert.equal(uri.scheme, scheme);
    assert.ok(uriString(uri).startsWith(`${scheme}://anthropic.claude-code/open?prompt=`));
  }
});

test("the prompt is the only parameter: no session, so a fresh conversation", () => {
  const uri = claudeCodeUri("vscode", "/invar:approve SHOP-214 --no-start");
  assert.deepEqual([...new URLSearchParams(uri.query).keys()], ["prompt"]);
});

test("every character of the prompt survives the encoding", () => {
  const text = skillCommand("SHOP-214", flags({ commit: "message", message: "chore: a+b & c=d 'é' #1 %20" }));
  const uri = claudeCodeUri("vscode", text);
  assert.doesNotMatch(uri.query.slice("prompt=".length), /[ &=+#/:]/);
  assert.equal(new URLSearchParams(uri.query).get("prompt"), text);
  assert.equal(decodeURIComponent(uri.query.slice("prompt=".length)), text);
});

test("the flags the developer ticked, and only the skill's flags", () => {
  assert.equal(skillCommand("SHOP-214", DEFAULT_FLAGS), "/invar:approve SHOP-214");
  assert.equal(
    skillCommand("SHOP-214", flags({ acceptance: "required", commit: "none", noStart: true })),
    "/invar:approve SHOP-214 --acceptance --no-commit --no-start",
  );
  assert.equal(skillCommand("SHOP-214", flags({ acceptance: "skipped" })), "/invar:approve SHOP-214 --no-acceptance");
  assert.equal(
    skillCommand("SHOP-214", flags({ commit: "message", message: "chore: approve SHOP-214" })),
    "/invar:approve SHOP-214 --commit 'chore: approve SHOP-214'",
  );
});

test("words are quoted for the shell the skill and the terminal hand them to", () => {
  assert.equal(shellQuote("SHOP-214"), "SHOP-214");
  assert.equal(shellQuote("it's $HOME `x`"), `'it'\\''s $HOME \`x\`'`);
  assert.equal(shellQuote(""), "''");
  assert.equal(
    shellQuote("/home/dev/.claude/plugins/cache/invar/invar/0.3.0/bin/invar"),
    "/home/dev/.claude/plugins/cache/invar/invar/0.3.0/bin/invar",
  );
  assert.equal(shellQuote("/Users/dev/My Tools/invar"), "'/Users/dev/My Tools/invar'");
});

test("the terminal's command is the CLI's, with the CLI's flags and without --no-start", () => {
  assert.equal(cliCommand("invar", "SHOP-214", DEFAULT_FLAGS), "invar plan approve SHOP-214");
  assert.equal(
    cliCommand(
      "/opt/My Tools/invar",
      "SHOP-214",
      flags({ acceptance: "skipped", commit: "message", message: "m", noStart: true }),
    ),
    "'/opt/My Tools/invar' plan approve SHOP-214 --no-acceptance --commit m",
  );
});

test("flags from the page are only values the page offers", () => {
  assert.deepEqual(readFlags(undefined), DEFAULT_FLAGS);
  assert.deepEqual(readFlags({ acceptance: "--reapprove", commit: "push", noStart: "yes", message: 3 }), DEFAULT_FLAGS);
  assert.deepEqual(readFlags({ acceptance: "skipped", commit: "message", message: "m", noStart: true }), {
    acceptance: "skipped",
    commit: "message",
    message: "m",
    noStart: true,
  });
});

/** A terminal that records what it is sent. */
function terminal(): { sent: [string, boolean | undefined][]; sendText(text: string, execute?: boolean): void } {
  const sent: [string, boolean | undefined][] = [];
  return { sent, sendText: (text, execute) => sent.push([text, execute]) };
}

test("typing never presses Enter", () => {
  const t = terminal();
  typeInto(t, "/invar:approve SHOP-214 --no-start");
  typeInto(t, cliCommand("invar", "SHOP-214", DEFAULT_FLAGS));
  assert.deepEqual(t.sent, [
    ["/invar:approve SHOP-214 --no-start", false],
    [cliCommand("invar", "SHOP-214", DEFAULT_FLAGS), false],
  ]);
});

test("text with a line break is never typed, since the break would submit it", () => {
  for (const message of ["a\nb", "a\rb", "a\r\nb"]) {
    const t = terminal();
    const text = skillCommand("SHOP-214", flags({ commit: "message", message }));
    assert.throws(() => typeInto(t, text));
    assert.deepEqual(t.sent, []);
  }
});

test("a command line that starts Claude Code is recognised, and others are not", () => {
  for (const line of ["claude", "  claude --resume", "/usr/local/bin/claude", "C:\\bin\\claude.exe -c"]) {
    assert.ok(startsClaude(line), line);
  }
  for (const line of ["claude-code-router", "echo claude", "vim claude.md", ""]) {
    assert.ok(!startsClaude(line), line);
  }
});
