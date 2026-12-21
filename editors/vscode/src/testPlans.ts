// The Test plans of a test repository: how the tree labels each, which buttons each
// state shows, and the command each button types. The state is the CLI's
// (test-plan-render.md §4.1); nothing here reads a test plan. Nothing here uses
// `vscode`, so the preview's script builds the same text.

import { shellQuote } from "./approve";
import { parsePullRequest, pullRequestLink } from "./pulls";
import type { Listed, SourceValues, TestPlanList, TestPlanRender } from "./testPlanRender";

/** The shape of a ticket id (test-plan.md §2). */
export function isTicket(text: string): boolean {
  return /^[A-Z][A-Z0-9]*-[0-9]+$/.test(text);
}

/**
 * Whether the folder shows a Test plans group: it has a `tests` section, usable or
 * not, or test plans already.
 */
export function showsTestPlans(list: TestPlanList): boolean {
  return list.tests_section.state !== "missing" || list.test_plans.length > 0;
}

/** The one line the group shows instead of its test plans, or none. */
export function sectionLine(list: TestPlanList): string | undefined {
  if (list.tests_section.state !== "unusable") return undefined;
  const first = list.tests_section.problems[0];
  return `invar.yaml: the tests section cannot be used${first === undefined ? "" : `: ${first}`}`;
}

export interface Label {
  label: string;
  description: string;
  /** A codicon id. */
  icon: string;
}

export function testPlanLabel(listed: Listed): Label {
  const count = listed.problem_count;
  const problems = count === 0 ? "" : ` · ${count} problem${count === 1 ? "" : "s"}`;
  return { label: listed.ticket, description: `${listed.state}${problems}`, icon: stateIcon(listed.state) };
}

function stateIcon(state: string): string {
  switch (state) {
    case "draft":
      return "edit";
    case "approved":
      return "pass";
    case "invalid":
      return "error";
    case "stale source":
    case "changed after approval":
    case "approved without its values":
      return "warning";
    default:
      return "circle-outline";
  }
}

export type Action = "approve" | "reapprove" | "write" | "refresh";

/**
 * The buttons a test plan shows, by its state and its number of problems.
 * Refresh from PR is always offered: whether there is a pull request to fetch is
 * known from the render, when it is clicked.
 */
export function actions(state: string, problemCount: number): Action[] {
  const shown: Action[] = [];
  if (state === "draft" && problemCount === 0) shown.push("approve");
  if (state === "changed after approval" || state === "approved without its values") shown.push("reapprove");
  if (state === "approved") shown.push("write");
  shown.push("refresh");
  return shown;
}

/** The tree item's context value: `testPlan` and each action, which the menus match. */
export function contextValue(state: string, problemCount: number): string {
  return ["testPlan", ...actions(state, problemCount)].join(" ");
}

/** `/invar:test-approve <TICKET>`, with `--reapprove` for an approval that no longer holds. */
export function testApproveCommand(ticket: string, reapprove: boolean): string {
  return ["/invar:test-approve", shellQuote(ticket), ...(reapprove ? ["--reapprove"] : [])].join(" ");
}

/** The CLI's own command, for a terminal without Claude Code. */
export function testApproveCli(binary: string, ticket: string, reapprove: boolean): string {
  return [shellQuote(binary), "test-plan", "approve", shellQuote(ticket), ...(reapprove ? ["--reapprove"] : [])].join(" ");
}

export function testWriteCommand(ticket: string): string {
  return ["/invar:test-write", shellQuote(ticket)].join(" ");
}

/** `/invar:test-plan <TICKET> <link> [--refresh]`. */
export function testPlanCommand(ticket: string, link: string, refresh: boolean): string {
  return ["/invar:test-plan", shellQuote(ticket), link, ...(refresh ? ["--refresh"] : [])].join(" ");
}

/**
 * The pull request the test plan was read from, as the skill takes it: from the
 * header's `Source-` values, else `source.ref`'s. Never from the folder's name.
 */
export function refreshLink(render: TestPlanRender): string | undefined {
  const source: SourceValues | null = render.source.named ?? render.source.stored;
  if (source === null) return undefined;
  const [owner, repo, ...rest] = source.repository.split("/");
  const number = Number(source.pr);
  if (owner === undefined || repo === undefined || rest.length > 0 || !Number.isSafeInteger(number) || number <= 0) {
    return undefined;
  }
  return pullRequestLink({ host: "github.com", owner, repo }, number);
}

/**
 * The link `/invar:test-plan` takes, from what the tester pasted: a pull request on
 * github.com, by its link, since the Plan is fetched from that repository and not
 * from this folder's.
 */
export function pullRequestForTests(text: string): { kind: "link"; link: string } | { kind: "error"; message: string } {
  const pr = parsePullRequest(text);
  if (typeof pr === "string") return { kind: "error", message: pr };
  if (pr.repository === undefined) {
    return {
      kind: "error",
      message:
        "Paste the pull request's link, such as https://github.com/acme/shop/pull/123: the Plan is fetched from its repository.",
    };
  }
  if (pr.repository.host !== "github.com") {
    return { kind: "error", message: "Only a pull request on github.com can be read: the skill fetches it with gh." };
  }
  return { kind: "link", link: pullRequestLink(pr.repository, pr.number) };
}

/**
 * The command a button types, built again from the render: the page only says which
 * button, and one its state does not show types nothing.
 */
export function commandFor(render: TestPlanRender, action: Action): string | undefined {
  const problems = render.problems.length;
  if (!actions(render.state, problems).includes(action)) return undefined;
  switch (action) {
    case "approve":
      return testApproveCommand(render.ticket, false);
    case "reapprove":
      return testApproveCommand(render.ticket, true);
    case "write":
      return testWriteCommand(render.ticket);
    case "refresh": {
      const link = refreshLink(render);
      return link === undefined ? undefined : testPlanCommand(render.ticket, link, true);
    }
  }
}

/** What a button is called. */
export const BUTTON: Record<Action, string> = {
  approve: "Approve",
  reapprove: "Approve again",
  write: "Write tests",
  refresh: "Refresh from PR",
};
