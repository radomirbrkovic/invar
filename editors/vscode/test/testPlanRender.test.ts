import assert from "node:assert/strict";
import { test } from "node:test";
import { opensFile, readTestPlanList, readTestPlanRender, shownFiles } from "../src/testPlanRender";
import { listSnapshot, testPlanSnapshot, testPlanText } from "./testPlanSnapshots";

test("the contract's example is read as a render of version 1", () => {
  const render = testPlanSnapshot();
  assert.equal(render.ticket, "SHOP-214");
  assert.equal(render.state, "approved");
  assert.equal(render.rows.length, 5);
  assert.equal(render.results?.summary, "results: SHOP-214 — 2 of 4 test cases passed, from 1 report");
});

test("the 1.1.0 keys are read: the approval's time, and each report with its time and age", () => {
  const render = testPlanSnapshot();
  assert.equal(render.render, "1.3.0");
  assert.equal(render.approved_time, "2026-12-21T09:12:05Z");
  assert.deepEqual(render.results?.report_files, [
    { path: "results/junit.xml", time: "2026-12-21T09:50:20Z", state: "fresh" },
  ]);
  assert.deepEqual(render.results?.warnings, []);
});

test("the 1.2.0 keys are read: the open questions and the count accepted", () => {
  const render = testPlanSnapshot();
  assert.deepEqual(render.open_questions, []);
  assert.equal(render.accepted_open_questions, null);
});

test("a render or a list of another major version is not read", () => {
  const other = testPlanText().replace('"render": "1.3.0"', '"render": "2.0.0"');
  assert.deepEqual(readTestPlanRender(other), { kind: "unsupported", version: "2.0.0" });
  assert.deepEqual(readTestPlanList('{ "list": "3.1.0", "test_plans": [] }'), { kind: "unsupported", version: "3.1.0" });
  assert.deepEqual(readTestPlanRender('{ "render": "0.9.0" }'), { kind: "unsupported", version: "0.9.0" });
});

test("a later minor version is read, its new keys ignored", () => {
  const later = testPlanText().replace('"render": "1.3.0"', '"render": "1.4.0",\n  "something": true');
  const read = readTestPlanRender(later);
  assert.equal(read.kind, "read");
});

test("the list snapshot is read", () => {
  const list = listSnapshot();
  assert.equal(list.tests_section.state, "ok");
  assert.deepEqual(
    list.test_plans.map((t) => [t.ticket, t.state, t.problem_count]),
    [
      ["SHOP-214", "approved", 0],
      ["SHOP-300", "invalid", 3],
    ],
  );
});

test("the preview opens the test plan, a problem's file, a title's file and an extended file that exists, and nothing else", () => {
  const render = testPlanSnapshot();
  render.problems = [{ path: "invar.yaml", line: 3, message: "x" }];
  render.rows[1].extends = { path: "tests/missing.spec.ts", exists: false };
  assert.ok(opensFile(render, ".invar/tests/SHOP-214/test-plan.md"));
  assert.ok(opensFile(render, "invar.yaml"));
  assert.ok(opensFile(render, "tests/orders/cancel.spec.ts"));
  assert.ok(opensFile(render, "tests/orders/history.spec.ts"));
  assert.ok(!opensFile(render, "tests/missing.spec.ts"));
  assert.ok(!opensFile(render, "../etc/passwd"));
  assert.ok(!opensFile(render, "tests/orders/other.spec.ts"));
});

test("the files a render shows are watched, each once", () => {
  assert.deepEqual(shownFiles(testPlanSnapshot()), ["tests/orders/cancel.spec.ts", "tests/orders/history.spec.ts"]);
});
