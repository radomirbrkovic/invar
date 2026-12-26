import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { atLeast, initArgs, MINIMUM_INIT, parseVersion, readVersion, runInit, tooOld } from "../src/init";

/** A stand-in for invar: a script that records its arguments and directory, then does `body`. */
function fakeInvar(body: string): { binary: string; dir: string } {
  const dir = mkdtempSync(path.join(tmpdir(), "invar-vscode-init-"));
  const binary = path.join(dir, "invar");
  writeFileSync(binary, `#!/bin/sh\nprintf '%s\\n' "$@" > "${dir}/args"\npwd > "${dir}/cwd"\n${body}\n`);
  chmodSync(binary, 0o755);
  return { binary, dir };
}

test("without a command acceptance tests are off; with one they are on, and it comes after --", () => {
  assert.deepEqual(initArgs(), ["init", "--no-acceptance"]);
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

test("Initialize without tests runs init --no-acceptance in the folder", async () => {
  const { binary, dir } = fakeInvar(`echo 'created invar.yaml'`);
  const outcome = await runInit(binary, dir);
  assert.deepEqual(outcome, { kind: "ran", ok: true, stdout: "created invar.yaml\n", stderr: "" });
  assert.equal(readFileSync(path.join(dir, "args"), "utf8"), "init\n--no-acceptance\n");
});

test("Initialize needs invar 1.0.0, whatever the rest of the extension accepts", () => {
  assert.equal(MINIMUM_INIT, "1.0.0");
  assert.equal(atLeast("1.0.0", MINIMUM_INIT), true);
  assert.equal(atLeast("1.2.10", MINIMUM_INIT), true);
  assert.equal(atLeast("2.0.0", MINIMUM_INIT), true);
  assert.equal(atLeast("0.4.0", MINIMUM_INIT), false);
  assert.equal(atLeast("0.99.99", MINIMUM_INIT), false);
  assert.equal(atLeast("1.0.0-rc.1", MINIMUM_INIT), false);
  assert.equal(atLeast("1.0.1-rc.1", MINIMUM_INIT), true);
  assert.equal(atLeast("1.2.0-beta.1", MINIMUM_INIT), true);
  // A pre-release ranks below its release (#273). Nothing compares a version with
  // MINIMUM_TEST_PLANS ("1.2.0"): test plans are detected by what invar answers. If
  // something did, a tester with 1.2.0-beta.1 would see a false "invar needs updating".
  assert.equal(atLeast("1.2.0-beta.1", "1.2.0"), false);
});

test("the version is read from invar --version", () => {
  assert.equal(parseVersion("invar 1.0.0\n"), "1.0.0");
  assert.equal(parseVersion("invar 0.4.0"), "0.4.0");
  assert.equal(parseVersion("invar 1.1.0-rc.2\n"), "1.1.0-rc.2");
  assert.equal(parseVersion("something else 1.0.0\n"), undefined);
  assert.equal(parseVersion(""), undefined);
});

test("an invar 0.4.0 is found too old before init is run, and says where it was found", async () => {
  const { binary, dir } = fakeInvar(`echo 'invar 0.4.0'`);
  const version = await readVersion(binary);
  assert.equal(version, "0.4.0");
  assert.equal(readFileSync(path.join(dir, "args"), "utf8"), "--version\n");
  assert.equal(
    tooOld(version, {
      kind: "found",
      binary: "/home/dev/.claude/plugins/cache/invar/bin/invar",
      via: "plugin",
      plugin: { id: "invar@invar", version: "0.4.0", tier: "other", projectPath: "/home/dev/blog" },
    }),
    "Initialize needs invar 1.0.0 or later; the invar found is 0.4.0 " +
      "(/home/dev/.claude/plugins/cache/invar/bin/invar, the Claude Code plugin invar@invar from the installation for /home/dev/blog). " +
      "Update the Claude Code plugin, or set invar.path.",
  );
});

test("an invar that does not say its version is not run either", async () => {
  const { binary } = fakeInvar(`echo "error: unexpected argument '--version'" >&2; exit 2`);
  const version = await readVersion(binary);
  assert.equal(version, undefined);
  assert.match(tooOld(version, { kind: "found", binary: "/usr/bin/invar", via: "path" }), /is of a version it does not say \(\/usr\/bin\/invar, on PATH\)/);
  assert.equal(await readVersion("/nonexistent/invar"), undefined);
});
