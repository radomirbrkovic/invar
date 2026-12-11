// Running `invar plan render <PLAN> --json [--results …]`, and reading what it
// prints. The only command the extension runs by itself.

import { execFile } from "node:child_process";
import { readRender, type Render } from "./render";

export type Outcome =
  | { kind: "render"; render: Render }
  /** A render of a major version this extension does not read. */
  | { kind: "unsupported"; version: string }
  /**
   * invar refused: `message` is its stderr, and `report` its stdout, which
   * holds `plan validate`'s problems when the header cannot be read.
   */
  | { kind: "refused"; message: string; report: string }
  /** invar could not be run, or printed something that is not a render. */
  | { kind: "failed"; message: string }
  /** An invar older than 0.4.0, which has no `plan render`. */
  | { kind: "outdated"; binary: string };

/** The first release of invar with `plan render --json`. */
export const MINIMUM_INVAR = "0.4.0";

/** What clap prints when `plan` has no `render` subcommand (invar 0.3.0 and earlier). */
function lacksRender(stderr: string): boolean {
  return /unrecognized subcommand '?render'?/.test(stderr);
}

/**
 * The arguments for a Plan, given as its `spec.md` relative to `cwd`. The Plan
 * comes after `--` and each report is joined to its flag, so neither can be
 * read as an option.
 */
export function renderArgs(plan: string, results: readonly string[]): string[] {
  return ["plan", "render", "--json", ...results.map((r) => `--results=${r}`), "--", plan];
}

export function runRender(
  binary: string,
  cwd: string,
  plan: string,
  results: readonly string[],
): Promise<Outcome> {
  return new Promise((resolve) => {
    execFile(
      binary,
      renderArgs(plan, results),
      { cwd, maxBuffer: 64 * 1024 * 1024, encoding: "utf8", windowsHide: true },
      (error, stdout, stderr) => {
        if (error !== null) {
          // A number is invar's exit code; anything else is a failure to start it.
          if (typeof error.code === "number") {
            if (lacksRender(stderr)) {
              resolve({ kind: "outdated", binary });
              return;
            }
            resolve({ kind: "refused", message: stderr.trim(), report: stdout.trim() });
          } else {
            resolve({ kind: "failed", message: `${binary}: ${error.message}` });
          }
          return;
        }
        try {
          const read = readRender(stdout);
          resolve(read.kind === "render" ? read : { kind: "unsupported", version: read.version });
        } catch (e) {
          resolve({ kind: "failed", message: `${binary} printed no render: ${String(e)}` });
        }
      },
    );
  });
}
