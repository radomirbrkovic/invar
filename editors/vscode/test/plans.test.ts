import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { listPlans, planLabel } from "../src/plans";
import { snapshot } from "./snapshots";

test("the Plans are the spec.md of each directory under .invar/plans, in name order", () => {
  const folder = mkdtempSync(path.join(tmpdir(), "invar-plans-"));
  for (const dir of ["SHOP-214-cancel", "SHOP-120-refund", "notes"]) {
    mkdirSync(path.join(folder, ".invar/plans", dir), { recursive: true });
  }
  writeFileSync(path.join(folder, ".invar/plans/SHOP-214-cancel/spec.md"), "");
  writeFileSync(path.join(folder, ".invar/plans/SHOP-120-refund/spec.md"), "");
  writeFileSync(path.join(folder, ".invar/plans/README.md"), "");
  assert.deepEqual(listPlans(folder), [
    ".invar/plans/SHOP-120-refund/spec.md",
    ".invar/plans/SHOP-214-cancel/spec.md",
  ]);
});

test("a folder without .invar/plans has none", () => {
  assert.deepEqual(listPlans(mkdtempSync(path.join(tmpdir(), "invar-plans-"))), []);
});

test("a rendered Plan is labelled by its ticket and its state", () => {
  const spec = ".invar/plans/SHOP-214-cancel-order/spec.md";
  assert.deepEqual(planLabel(spec, { kind: "render", render: snapshot("draft") }), {
    label: "SHOP-214",
    description: "draft",
    icon: "edit",
  });
  assert.deepEqual(planLabel(spec, { kind: "render", render: snapshot("approved") }), {
    label: "SHOP-214",
    description: "approved",
    icon: "pass",
  });
  assert.deepEqual(planLabel(spec, { kind: "render", render: snapshot("changed") }), {
    label: "SHOP-214",
    description: "changed after approval",
    icon: "warning",
  });
  const withProblems = snapshot("draft");
  withProblems.problems = [{ line: 3, message: "a" }, { line: null, message: "b" }];
  assert.equal(planLabel(spec, { kind: "render", render: withProblems }).description, "draft · 2 problems");
});

test("a Plan without a render is labelled by its directory, and why", () => {
  const spec = ".invar/plans/SHOP-214-cancel-order/spec.md";
  assert.deepEqual(planLabel(spec, { kind: "refused", message: "error", report: "" }), {
    label: "SHOP-214-cancel-order",
    description: "cannot be read",
    icon: "error",
  });
  assert.equal(planLabel(spec, { kind: "unsupported", version: "2.0.0" }).description, "the extension needs updating");
  assert.equal(planLabel(spec, { kind: "failed", message: "x" }).description, "invar failed");
});
