import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import {
  closed,
  hasNoTestPlan,
  lacksTestPlans,
  listArgs,
  MINIMUM_TEST_PLANS,
  notShown,
  runTestPlanList,
  runTestPlanRender,
  testPlanRenderArgs,
} from "../src/runTestPlans";
import { SNAPSHOTS } from "./snapshots";
import { listSnapshot, testPlanSnapshot } from "./testPlanSnapshots";

function fakeInvar(body: string): { binary: string; dir: string } {
  const dir = mkdtempSync(path.join(tmpdir(), "invar-vscode-"));
  const binary = path.join(dir, "invar");
  writeFileSync(binary, `#!/bin/sh\nprintf '%s\\n' "$@" > "${dir}/args"\n${body}\n`);
  chmodSync(binary, 0o755);
  return { binary, dir };
}

test("the ticket comes after --, and each report is joined to its flag", () => {
  assert.deepEqual(listArgs(), ["test-plan", "list", "--json"]);
  assert.deepEqual(testPlanRenderArgs("SHOP-214", []), ["test-plan", "render", "--json", "--", "SHOP-214"]);
  assert.deepEqual(testPlanRenderArgs("SHOP-214", ["results/junit.xml", "-odd.xml"]), [
    "test-plan",
    "render",
    "--json",
    "--results=results/junit.xml",
    "--results=-odd.xml",
    "--",
    "SHOP-214",
  ]);
});

test("a render and a list are read from stdout, in the folder given", async () => {
  const render = fakeInvar(`cat "${SNAPSHOTS}/test-plan-render-results.json"`);
  assert.deepEqual(await runTestPlanRender(render.binary, render.dir, "SHOP-214", ["r.xml"]), {
    kind: "read",
    value: testPlanSnapshot(),
  });
  assert.equal(readFileSync(path.join(render.dir, "args"), "utf8"), "test-plan\nrender\n--json\n--results=r.xml\n--\nSHOP-214\n");
  const list = fakeInvar(`cat "${SNAPSHOTS}/test-plan-list.json"`);
  assert.deepEqual(await runTestPlanList(list.binary, list.dir), { kind: "read", value: listSnapshot() });
});

test("a refusal keeps invar's stderr", async () => {
  const { binary } = fakeInvar(`echo 'error: there is no test plan for SHOP-214' >&2; exit 1`);
  assert.deepEqual(await runTestPlanRender(binary, tmpdir(), "SHOP-214", []), {
    kind: "refused",
    message: "error: there is no test plan for SHOP-214",
  });
});

test("an invar without the commands is outdated, by what clap says", async () => {
  for (const sub of ["test-plan", "list", "render"]) {
    assert.ok(lacksTestPlans(`error: unrecognized subcommand '${sub}'\n`), sub);
    const { binary } = fakeInvar(`echo "error: unrecognized subcommand '${sub}'" >&2; exit 2`);
    assert.deepEqual(await runTestPlanList(binary, tmpdir()), { kind: "outdated", binary });
  }
  assert.ok(!lacksTestPlans("error: there is no test plan"));
});

test("a document of another major version is unsupported, and garbage is a failure", async () => {
  const other = fakeInvar(`echo '{ "list": "2.0.0" }'`);
  assert.deepEqual(await runTestPlanList(other.binary, other.dir), { kind: "unsupported", version: "2.0.0" });
  const garbage = fakeInvar(`echo 'not json'`);
  const outcome = await runTestPlanList(garbage.binary, garbage.dir);
  assert.equal(outcome.kind, "failed");
  const missing = await runTestPlanList(path.join(tmpdir(), "no-such-invar"), tmpdir());
  assert.equal(missing.kind, "failed");
});

test("what is said instead names the minimum invar, and that Plans still work", () => {
  const said = notShown({ kind: "outdated", binary: "/usr/bin/invar" });
  assert.equal(said.title, "invar needs updating");
  assert.match(said.detail, new RegExp(`invar ${MINIMUM_TEST_PLANS.replace(/\./g, "\\.")} or later`));
  assert.match(said.detail, /Plans work as before/);
  assert.equal(MINIMUM_TEST_PLANS, "1.2.0");
  assert.equal(notShown({ kind: "refused", message: "no" }).detail, "no");
});

test("a test plan that is gone was closed, and is no error; any other refusal is one", async () => {
  // The words of `invar test-plan render` for a missing test plan (core/src/test_plan/render.rs).
  const { binary } = fakeInvar(
    `echo "error: there is no test plan for SHOP-214: it is written at .invar/tests/SHOP-214/test-plan.md" >&2; exit 1`,
  );
  assert.ok(hasNoTestPlan(await runTestPlanRender(binary, tmpdir(), "SHOP-214", [])));
  const other = fakeInvar(`echo "error: cannot read results/junit.xml" >&2; exit 1`);
  assert.ok(!hasNoTestPlan(await runTestPlanRender(other.binary, tmpdir(), "SHOP-214", [])));
  assert.ok(!hasNoTestPlan({ kind: "failed", message: "error: there is no test plan for SHOP-214" }));

  const said = closed("SHOP-214");
  assert.equal(said.title, "The test plan of SHOP-214 was closed");
  assert.match(said.detail, /The tests stay/);
  assert.doesNotMatch(said.title + said.detail, /error|refused/i);
});
