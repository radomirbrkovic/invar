import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { renderArgs, runRender } from "../src/run";
import { SNAPSHOTS, snapshot } from "./snapshots";

/** A stand-in for invar: a script that records its arguments, then does `body`. */
function fakeInvar(body: string): { binary: string; dir: string } {
  const dir = mkdtempSync(path.join(tmpdir(), "invar-vscode-"));
  const binary = path.join(dir, "invar");
  writeFileSync(binary, `#!/bin/sh\nprintf '%s\\n' "$@" > "${dir}/args"\n${body}\n`);
  chmodSync(binary, 0o755);
  return { binary, dir };
}

test("the Plan comes after --, and each report is joined to its flag", () => {
  assert.deepEqual(renderArgs(".invar/plans/SHOP-214-x/spec.md", []), [
    "plan",
    "render",
    "--json",
    "--",
    ".invar/plans/SHOP-214-x/spec.md",
  ]);
  assert.deepEqual(renderArgs("p/spec.md", ["reports/a.xml", "-odd.xml"]), [
    "plan",
    "render",
    "--json",
    "--results=reports/a.xml",
    "--results=-odd.xml",
    "--",
    "p/spec.md",
  ]);
});

test("a render is read from stdout, in the folder given", async () => {
  const { binary, dir } = fakeInvar(`pwd > "$(dirname "$0")/cwd"; cat "${SNAPSHOTS}/plan-render-approved.json"`);
  const outcome = await runRender(binary, dir, "p/spec.md", ["r.xml"]);
  assert.deepEqual(outcome, { kind: "render", render: snapshot("approved") });
  assert.equal(readFileSync(path.join(dir, "args"), "utf8"), "plan\nrender\n--json\n--results=r.xml\n--\np/spec.md\n");
  assert.equal(readFileSync(path.join(dir, "cwd"), "utf8").trim(), dir);
});

test("a refusal keeps invar's stderr, and stdout for the problems of an unreadable header", async () => {
  const { binary } = fakeInvar(
    `echo 'spec.md:3: Status is missing'; echo 'error: SHOP-214: the Plan is not valid' >&2; exit 1`,
  );
  assert.deepEqual(await runRender(binary, tmpdir(), "p/spec.md", []), {
    kind: "refused",
    message: "error: SHOP-214: the Plan is not valid",
    report: "spec.md:3: Status is missing",
  });
});

test("a render of another major version is not shown", async () => {
  const { binary } = fakeInvar(`echo '{"render": "2.0.0"}'`);
  assert.deepEqual(await runRender(binary, tmpdir(), "p/spec.md", []), { kind: "unsupported", version: "2.0.0" });
});

test("a binary that cannot be run, or prints no render, fails with a message", async () => {
  const missing = await runRender("/nonexistent/invar", tmpdir(), "p/spec.md", []);
  assert.equal(missing.kind, "failed");
  const { binary } = fakeInvar(`echo 'invar 0.2.0'`);
  const old = await runRender(binary, tmpdir(), "p/spec.md", []);
  assert.equal(old.kind, "failed");
});

test("an invar without plan render (0.3.0 and earlier) is reported as outdated, not as a refusal", async () => {
  const { binary } = fakeInvar(
    `echo "error: unrecognized subcommand 'render'" >&2; echo; echo 'Usage: invar plan <COMMAND>' >&2; exit 2`,
  );
  assert.deepEqual(await runRender(binary, tmpdir(), "p/spec.md", []), { kind: "outdated", binary });
});

test("a refusal that mentions render for another reason stays a refusal", async () => {
  const { binary } = fakeInvar(`echo 'error: SHOP-214: render refused: the Plan is not valid' >&2; exit 1`);
  const outcome = await runRender(binary, tmpdir(), "p/spec.md", []);
  assert.equal(outcome.kind, "refused");
});
