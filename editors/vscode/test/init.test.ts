import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { initArgs, runInit } from "../src/init";

/** A stand-in for invar: a script that records its arguments and directory, then does `body`. */
function fakeInvar(body: string): { binary: string; dir: string } {
  const dir = mkdtempSync(path.join(tmpdir(), "invar-vscode-init-"));
  const binary = path.join(dir, "invar");
  writeFileSync(binary, `#!/bin/sh\nprintf '%s\\n' "$@" > "${dir}/args"\npwd > "${dir}/cwd"\n${body}\n`);
  chmodSync(binary, 0o755);
  return { binary, dir };
}

test("acceptance tests are always on, and the command comes after --", () => {
  assert.deepEqual(initArgs(["pytest", "--junit-xml", "{report}", "{files}"]), [
    "init",
    "--acceptance-run",
    "--",
    "pytest",
    "--junit-xml",
    "{report}",
    "{files}",
  ]);
});

test("init runs in the folder, each argument as it is, with no shell", async () => {
  const { binary, dir } = fakeInvar(`echo 'created invar.yaml'`);
  const outcome = await runInit(binary, dir, ["pytest", "--junit-xml", "{report}", "a b", "$HOME"]);
  assert.deepEqual(outcome, { kind: "ran", ok: true, stdout: "created invar.yaml\n", stderr: "" });
  assert.equal(
    readFileSync(path.join(dir, "args"), "utf8"),
    "init\n--acceptance-run\n--\npytest\n--junit-xml\n{report}\na b\n$HOME\n",
  );
  assert.equal(readFileSync(path.join(dir, "cwd"), "utf8").trim(), dir);
});

test("a refusal keeps invar's own text", async () => {
  const { binary, dir } = fakeInvar(`echo 'error: \`invar init\` must run inside a git repository' >&2; exit 1`);
  assert.deepEqual(await runInit(binary, dir, ["pytest"]), {
    kind: "ran",
    ok: false,
    stdout: "",
    stderr: "error: `invar init` must run inside a git repository\n",
  });
});

test("a binary that cannot be started fails with a message", async () => {
  const outcome = await runInit("/nonexistent/invar", tmpdir(), ["pytest"]);
  assert.equal(outcome.kind, "failed");
});
