// The test plan render snapshots of core/tests/snapshots, read in place, so a change to
// the render is a change to these tests; and this extension's own HTML snapshots.

import { readFileSync, writeFileSync } from "node:fs";
import * as path from "node:path";
import assert from "node:assert/strict";
import { readTestPlanList, readTestPlanRender, type TestPlanList, type TestPlanRender } from "../src/testPlanRender";
import { SNAPSHOTS } from "./snapshots";

export function testPlanText(): string {
  return readFileSync(path.join(SNAPSHOTS, "test-plan-render-results.json"), "utf8");
}

/** The render of test-plan-render.md §10, a fresh copy each time. */
export function testPlanSnapshot(): TestPlanRender {
  const read = readTestPlanRender(testPlanText());
  if (read.kind !== "read") throw new Error(`the snapshot is render ${read.version}`);
  return read.value;
}

export function listSnapshot(): TestPlanList {
  const read = readTestPlanList(readFileSync(path.join(SNAPSHOTS, "test-plan-list.json"), "utf8"));
  if (read.kind !== "read") throw new Error(`the snapshot is list ${read.version}`);
  return read.value;
}

/** Compare with `test/snapshots/<name>`; `INVAR_BLESS_SNAPSHOTS=1` writes it. */
export function assertHtmlSnapshot(name: string, actual: string): void {
  const file = path.join(__dirname, "..", "test", "snapshots", name);
  if (process.env.INVAR_BLESS_SNAPSHOTS !== undefined) {
    writeFileSync(file, actual);
    return;
  }
  let expected: string;
  try {
    expected = readFileSync(file, "utf8");
  } catch (error) {
    throw new Error(`cannot read the snapshot ${file}; run with INVAR_BLESS_SNAPSHOTS=1 to write it`, { cause: error });
  }
  assert.equal(actual, expected, `the HTML differs from ${name}`);
}
