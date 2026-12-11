// The Plans of a workspace folder, and how the tree labels each. Listing the
// directories under `.invar/plans/` is all the extension does on its own; what
// a Plan is, and its state, come from the render.

import { readdirSync, statSync } from "node:fs";
import * as path from "node:path";
import type { Outcome } from "./run";

export const PLANS = ".invar/plans";

/** Each `.invar/plans/<dir>/spec.md` of a folder, relative to it, in name order. */
export function listPlans(folder: string): string[] {
  let entries: string[];
  try {
    entries = readdirSync(path.join(folder, PLANS));
  } catch {
    return [];
  }
  return entries
    .sort()
    .map((dir) => `${PLANS}/${dir}/spec.md`)
    .filter((spec) => {
      try {
        return statSync(path.join(folder, spec)).isFile();
      } catch {
        return false;
      }
    });
}

export interface Label {
  label: string;
  description: string;
  /** A codicon id. */
  icon: string;
}

/** How the tree shows a Plan: the render's ticket and state, or why there is none. */
export function planLabel(spec: string, outcome: Outcome): Label {
  const dir = path.posix.basename(path.posix.dirname(spec));
  switch (outcome.kind) {
    case "render": {
      const { render } = outcome;
      const count = render.problems.length;
      const problems = count === 0 ? "" : ` · ${count} problem${count === 1 ? "" : "s"}`;
      return { label: render.ticket, description: `${render.state}${problems}`, icon: stateIcon(render.state) };
    }
    case "refused":
      return { label: dir, description: "cannot be read", icon: "error" };
    case "unsupported":
      return { label: dir, description: "the extension needs updating", icon: "warning" };
    case "failed":
      return { label: dir, description: "invar failed", icon: "error" };
    case "outdated":
      return { label: dir, description: "invar needs updating", icon: "warning" };
  }
}

function stateIcon(state: string): string {
  switch (state) {
    case "draft":
      return "edit";
    case "approved":
      return "pass";
    case "changed after approval":
    case "approved without its values":
      return "warning";
    default:
      return "circle-outline";
  }
}
