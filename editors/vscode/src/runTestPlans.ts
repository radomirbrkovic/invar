// Running `invar test-plan list --json` and `invar test-plan render <TICKET> --json`,
// and reading what they print. The Plans part keeps working with an older invar: only
// the Test plans say it must be updated.

import { execFile } from "node:child_process";
import { readTestPlanList, readTestPlanRender, type Read, type TestPlanList, type TestPlanRender } from "./testPlanRender";

/**
 * The first release of invar with `test-plan list` and `test-plan render`. One constant,
 * so that it is one change if the release is tagged otherwise.
 */
export const MINIMUM_TEST_PLANS = "1.2.0";

export type TestPlanOutcome<T> =
  | { kind: "read"; value: T }
  /** A document of a major version this extension does not read. */
  | { kind: "unsupported"; version: string }
  /** invar refused: its stderr. */
  | { kind: "refused"; message: string }
  /** invar could not be run, or printed something that is not the document. */
  | { kind: "failed"; message: string }
  /** An invar without these commands. */
  | { kind: "outdated"; binary: string };

/** What clap prints when `test-plan`, or its `list` or `render`, does not exist. */
export function lacksTestPlans(stderr: string): boolean {
  return /unrecognized subcommand '?(test-plan|list|render)'?/.test(stderr);
}

export function listArgs(): string[] {
  return ["test-plan", "list", "--json"];
}

/** The ticket comes after `--` and each report is joined to its flag, so neither is read as an option. */
export function testPlanRenderArgs(ticket: string, results: readonly string[]): string[] {
  return ["test-plan", "render", "--json", ...results.map((r) => `--results=${r}`), "--", ticket];
}

function run<T>(binary: string, cwd: string, args: string[], read: (stdout: string) => Read<T>): Promise<TestPlanOutcome<T>> {
  return new Promise((resolve) => {
    execFile(
      binary,
      args,
      { cwd, maxBuffer: 64 * 1024 * 1024, encoding: "utf8", windowsHide: true },
      (error, stdout, stderr) => {
        if (error !== null) {
          // A number is invar's exit code; anything else is a failure to start it.
          if (typeof error.code === "number") {
            resolve(lacksTestPlans(stderr) ? { kind: "outdated", binary } : { kind: "refused", message: stderr.trim() });
          } else {
            resolve({ kind: "failed", message: `${binary}: ${error.message}` });
          }
          return;
        }
        try {
          resolve(read(stdout));
        } catch (e) {
          resolve({ kind: "failed", message: `${binary} printed no ${args[1]}: ${String(e)}` });
        }
      },
    );
  });
}

export function runTestPlanList(binary: string, cwd: string): Promise<TestPlanOutcome<TestPlanList>> {
  return run(binary, cwd, listArgs(), readTestPlanList);
}

export function runTestPlanRender(
  binary: string,
  cwd: string,
  ticket: string,
  results: readonly string[],
): Promise<TestPlanOutcome<TestPlanRender>> {
  return run(binary, cwd, testPlanRenderArgs(ticket, results), readTestPlanRender);
}

/** What invar says of a ticket whose test plan is not there (test-plan-render.md §2). */
export function hasNoTestPlan(outcome: TestPlanOutcome<unknown>): boolean {
  return outcome.kind === "refused" && /^error: there is no test plan for /m.test(outcome.message);
}

/**
 * What an open preview says once its test plan is gone. A preview is opened on a test
 * plan that is there, so it was closed, or its file deleted: not an error either way.
 */
export function closed(ticket: string): { title: string; detail: string } {
  return {
    title: `The test plan of ${ticket} was closed`,
    detail:
      `.invar/tests/${ticket}/test-plan.md is no longer there. The tests stay as they are. ` +
      "To plan tests for this ticket again, use Plan Tests for a PR….",
  };
}

/** What the Test plans group or a preview says when there is no document to show. */
export function notShown(
  outcome: Exclude<TestPlanOutcome<unknown>, { kind: "read" }>,
  /** The binary as `whoFound` names it; its path when not given. */
  who?: string,
): { title: string; detail: string } {
  switch (outcome.kind) {
    case "outdated":
      return {
        title: "invar needs updating",
        detail:
          `${who ?? outcome.binary} has no "test-plan list" or "test-plan render", which Test plans read: ` +
          `they need invar ${MINIMUM_TEST_PLANS} or later. Plans work as before. ` +
          "Update the Invar plugin in Claude Code, or point the setting invar.path at a newer binary.",
      };
    case "unsupported":
      return {
        title: "This extension needs updating",
        detail: `invar printed a test plan document of version ${outcome.version}, and this extension reads version 1.`,
      };
    case "refused":
      return { title: "invar refused", detail: outcome.message };
    case "failed":
      return { title: "invar could not be run", detail: outcome.message };
  }
}
