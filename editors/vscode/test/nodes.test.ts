import assert from "node:assert/strict";
import { test } from "node:test";
import type * as vscode from "vscode";
import { plansContents, settingsContents, settingsTooltip, testPlansContents } from "../src/nodes";
import type { Folder, Plan } from "../src/workspace";
import { listSnapshot } from "./testPlanSnapshots";

const workspaceFolder = { name: "shop-e2e", uri: { fsPath: "/work/shop-e2e" }, index: 0 } as unknown as vscode.WorkspaceFolder;

function folder(testPlans: Folder["testPlans"], plans: Plan[] = []): Folder {
  return { folder: workspaceFolder, found: { kind: "found", binary: "invar", via: "path" }, plans, testPlans };
}

const plan = { folder: workspaceFolder, spec: ".invar/plans/SHOP-214-x/spec.md" } as unknown as Plan;

test("without test plans, the Plans view is the Plans, as before", () => {
  const f = folder({ kind: "hidden" }, [plan]);
  assert.deepEqual(plansContents(f), [{ kind: "plan", plan }]);
  assert.deepEqual(testPlansContents(f), []);
});

test("a test repository shows a Test plans group, beside a Plans group when it has Plans", () => {
  const list = { kind: "list" as const, list: listSnapshot() };
  assert.deepEqual(
    plansContents(folder(list)).map((n) => (n.kind === "group" ? n.group : n.kind)),
    ["testPlans"],
  );
  assert.deepEqual(
    plansContents(folder(list, [plan])).map((n) => (n.kind === "group" ? n.group : n.kind)),
    ["plans", "testPlans"],
  );
});

test("the group lists each test plan, in the CLI's order", () => {
  const f = folder({ kind: "list", list: listSnapshot() });
  assert.deepEqual(
    testPlansContents(f).map((n) => (n.kind === "testPlan" ? n.listed.ticket : n.kind)),
    ["SHOP-214", "SHOP-300"],
  );
});

test("an unusable tests section is one line first; no test plan is one line saying how to start", () => {
  const list = listSnapshot();
  const unusable = folder({
    kind: "list",
    list: { ...list, tests_section: { state: "unusable", problems: ["`tests.run` is empty"] } },
  });
  const nodes = testPlansContents(unusable);
  assert.equal(nodes[0].kind, "message");
  assert.equal(nodes.length, 3);
  const empty = testPlansContents(folder({ kind: "list", list: { ...list, test_plans: [] } }));
  assert.equal(empty.length, 1);
  assert.equal(empty[0].kind === "message" && empty[0].label, "No test plan yet: Plan tests for a PR…");
});

test("an invar too old for Test plans is one line in the group", () => {
  const nodes = testPlansContents(
    folder({ kind: "message", title: "invar needs updating", detail: "needs invar 1.2.0 or later" }),
  );
  assert.deepEqual(nodes, [
    { kind: "message", label: "invar needs updating", detail: "needs invar 1.2.0 or later", icon: "warning" },
  ]);
});

test("in the Settings view, invar.yaml's tooltip and the folder's say which invar is used", () => {
  const f: Folder = {
    ...folder({ kind: "hidden" }),
    found: {
      kind: "found",
      binary: "/c/blog/bin/invar",
      via: "plugin",
      plugin: { id: "invar@invar", version: "1.2.0", tier: "other", projectPath: "/work/blog" },
    },
  };
  const line = "invar 1.2.0 (invar@invar) from the installation for /work/blog: /c/blog/bin/invar";
  const nodes = settingsContents(f, [
    { path: "/work/shop-e2e/invar.yaml", name: "invar.yaml", dir: false },
    { path: "/work/shop-e2e/AI_CONTEXT.md", name: "AI_CONTEXT.md", dir: false },
  ]);
  assert.deepEqual(
    nodes.map((n) => (n.kind === "entry" ? n.tooltip : undefined)),
    [line, undefined],
  );
  assert.equal(settingsTooltip(f), line);
  assert.equal(settingsTooltip({ ...f, found: { kind: "none" } }), undefined);
});
