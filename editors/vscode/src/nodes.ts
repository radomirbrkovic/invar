// The nodes of the Invar views, and what the Plans view holds for a folder. Nothing
// here uses `vscode`, so it can be tested.

import { fileSize, viewDescription, type FileSize } from "./contextSize";
import type { Entry } from "./entries";
import { foundLine } from "./find";
import { sectionLine } from "./testPlans";
import type { Listed } from "./testPlanRender";
import type { Folder, Plan } from "./workspace";

export type Node =
  | { kind: "folder"; folder: Folder }
  | { kind: "plan"; plan: Plan }
  | { kind: "group"; folder: Folder; group: "plans" | "testPlans" }
  | { kind: "testPlan"; folder: Folder; listed: Listed }
  | { kind: "message"; label: string; detail: string; icon: string }
  | { kind: "entry"; entry: Entry; newestFirst: boolean; size?: FileSize; tooltip?: string };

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

/**
 * A folder's Settings view: its context files, each with its size when `invar context
 * size` gave one. A file the sizes do not name (`invar.yaml`, `.invar/approvers`), or any
 * file with an invar too old to say, is listed as before.
 */
export function settingsContents(folder: Folder, entries: readonly Entry[]): Node[] {
  const size = folder.context?.kind === "read" ? folder.context.size : undefined;
  return entries.map((entry): Node => {
    const sized = size === undefined || entry.dir ? undefined : fileSize(size, entry.name);
    const node: Node =
      sized === undefined ? { kind: "entry", entry, newestFirst: false } : { kind: "entry", entry, newestFirst: false, size: sized };
    // invar.yaml is what the binary reads: its tooltip says which invar that is.
    const line = entry.name === "invar.yaml" ? foundLine(folder.found) : undefined;
    return line === undefined ? node : { ...node, tooltip: line };
  });
}

/** A folder's line in the Settings view, when there are several: which invar it uses. */
export function settingsTooltip(folder: Folder): string | undefined {
  return foundLine(folder.found);
}

/** `<binding> / <limit>` for a folder, when its sizes were read. */
export function settingsDescription(folder: Folder): string | undefined {
  return folder.context?.kind === "read" ? viewDescription(folder.context.size) : undefined;
}

/**
 * The Settings view's own description: one folder's `<binding> / <limit>`. With several
 * folders each folder's line says it instead, and the view's says nothing.
 */
export function settingsViewDescription(folders: readonly Folder[]): string | undefined {
  return folders.length === 1 ? settingsDescription(folders[0]) : undefined;
}
