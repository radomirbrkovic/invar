// The nodes of the Invar views, and what the Plans view holds for a folder. Nothing
// here uses `vscode`, so it can be tested.

import type { Entry } from "./entries";
import { sectionLine } from "./testPlans";
import type { Listed } from "./testPlanRender";
import type { Folder, Plan } from "./workspace";

export type Node =
  | { kind: "folder"; folder: Folder }
  | { kind: "plan"; plan: Plan }
  | { kind: "group"; folder: Folder; group: "plans" | "testPlans" }
  | { kind: "testPlan"; folder: Folder; listed: Listed }
  | { kind: "message"; label: string; detail: string; icon: string }
  | { kind: "entry"; entry: Entry; newestFirst: boolean };

/**
 * A folder's Plans view: its Plans, as before; in a test repository, a Plans group
 * when there are Plans, and a Test plans group beside it.
 */
export function plansContents(folder: Folder): Node[] {
  const plans: Node[] = folder.plans.map((plan) => ({ kind: "plan", plan }));
  if (folder.testPlans.kind === "hidden") return plans;
  const groups: Node[] = [];
  if (plans.length > 0) groups.push({ kind: "group", folder, group: "plans" });
  groups.push({ kind: "group", folder, group: "testPlans" });
  return groups;
}

/** The Test plans group's children: its test plans, or the one line the CLI's answer gives. */
export function testPlansContents(folder: Folder): Node[] {
  const t = folder.testPlans;
  switch (t.kind) {
    case "hidden":
      return [];
    case "message":
      return [{ kind: "message", label: t.title, detail: t.detail, icon: "warning" }];
    case "list": {
      const line = sectionLine(t.list);
      const nodes: Node[] = line === undefined ? [] : [{ kind: "message", label: line, detail: line, icon: "warning" }];
      nodes.push(...t.list.test_plans.map((listed): Node => ({ kind: "testPlan", folder, listed })));
      if (nodes.length === 0) {
        nodes.push({
          kind: "message",
          label: "No test plan yet: Plan tests for a PR…",
          detail: "Plan the end-to-end tests of a ticket from the application's pull request.",
          icon: "info",
        });
      }
      return nodes;
    }
  }
}
