// Running `invar init --acceptance-run -- <command>` in a folder, when the
// developer clicks Initialize Invar. The extension writes nothing itself:
// invar decides what to write, and whether the command is one it accepts.
// Kept apart from `vscode`, so that it can be tested.

import { execFile } from "node:child_process";

export type InitOutcome =
  /** invar ran: `ok` when it exited 0. Its output, as it wrote it. */
  | { kind: "ran"; ok: boolean; stdout: string; stderr: string }
  /** invar could not be started. */
  | { kind: "failed"; message: string };

/** Acceptance tests are always on; the command's arguments come after `--`, so none is read as an option. */
export function initArgs(command: readonly string[]): string[] {
  return ["init", "--acceptance-run", "--", ...command];
}

export function runInit(binary: string, cwd: string, command: readonly string[]): Promise<InitOutcome> {
  return new Promise((resolve) => {
    execFile(
      binary,
      initArgs(command),
      { cwd, maxBuffer: 16 * 1024 * 1024, encoding: "utf8", windowsHide: true },
      (error, stdout, stderr) => {
        // A number is invar's exit code; anything else is a failure to start it.
        if (error !== null && typeof error.code !== "number") {
          resolve({ kind: "failed", message: `${binary}: ${error.message}` });
          return;
        }
        resolve({ kind: "ran", ok: error === null, stdout, stderr });
      },
    );
  });
}
