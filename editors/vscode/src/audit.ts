// What the Audit button puts in front of the developer: `/invar:plan-audit <TICKET>`,
// typed and never sent, through the same path as Approve. Beginning an audit is the
// developer's (`invar plan audit begin` is developer-only), and pressing Enter is how
// they do it. Nothing here uses `vscode`, so the tree, the preview and the tests share
// one rule.

import { shellQuote } from "./approve";
import type { Render } from "./render";

/**
 * Whether the Plan can be audited: a draft with no problems. `invar plan audit begin`
 * refuses anything else (plan-audit.md §5): a Plan whose `Status` is `approved`, which
 * a Plan changed after approval and one approved without its values still are, and a
 * draft that does not pass `plan validate`. The button never offers a command that
 * would be refused.
 */
export function auditable(render: Pick<Render, "state" | "problems">): boolean {
  return render.state === "draft" && render.problems.length === 0;
}

/**
 * `/invar:plan-audit <TICKET>`, never with `--restart`: a second audit discards the
 * first one's findings, which the developer decides by typing it. The skill hands its
 * arguments to a shell, so the ticket is quoted for one.
 */
export function auditCommand(ticket: string): string {
  return ["/invar:plan-audit", shellQuote(ticket)].join(" ");
}

/**
 * The tree's `contextValue` for a Plan: `plan`, with ` audit` when it can be audited.
 * Review and Comments match `^plan( |$)`, so they are on both.
 */
export function planContextValue(render: Pick<Render, "state" | "problems"> | undefined): string {
  return render !== undefined && auditable(render) ? "plan audit" : "plan";
}
