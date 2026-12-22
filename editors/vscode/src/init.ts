// Running `invar init` in a folder, when the developer clicks Initialize
// Invar: `--no-acceptance`, or `--acceptance-run -- <command>` with locked
// acceptance tests. The extension writes nothing itself: invar decides what to
// write, and whether the command is one it accepts. Kept apart from `vscode`,
// so that it can be tested.

import { execFile } from "node:child_process";
import { installationOf, type Found } from "./find";

/** The first release of invar whose `init` has `--acceptance-run` and `--no-acceptance`. */
export const MINIMUM_INIT = "1.0.0";

export type InitOutcome =
  /** invar ran: `ok` when it exited 0. Its output, as it wrote it. */
  | { kind: "ran"; ok: boolean; stdout: string; stderr: string }
  /** invar could not be started. */
  | { kind: "failed"; message: string };

/**
 * Without a command, acceptance tests are off: the section is written
 * commented out. With one, they are on, and the command's arguments come
 * after `--`, so none is read as an option.
 */
export function initArgs(command?: readonly string[]): string[] {
  return command === undefined ? ["init", "--no-acceptance"] : ["init", "--acceptance-run", "--", ...command];
}

export function runInit(binary: string, cwd: string, command?: readonly string[]): Promise<InitOutcome> {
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

/** The version in what `invar --version` prints (`invar 1.0.0`), or undefined. */
export function parseVersion(text: string): string | undefined {
  return /^invar (\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\s*$/m.exec(text)?.[1];
}

/** Whether `version` is `minimum` or later. A pre-release comes before its release. */
export function atLeast(version: string, minimum: string): boolean {
  const [a, aPre] = split(version);
  const [b, bPre] = split(minimum);
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i];
  return aPre === undefined || bPre !== undefined;
}

function split(version: string): [number[], string | undefined] {
  const [core, pre] = version.split(/-(.*)/s, 2);
  return [core.split(".").map(Number), pre];
}

/** The binary's version, from `invar --version`; undefined when it does not say one. */
export function readVersion(binary: string): Promise<string | undefined> {
  return new Promise((resolve) => {
    execFile(binary, ["--version"], { timeout: 10000, encoding: "utf8", windowsHide: true }, (error, stdout) => {
      resolve(error === null ? parseVersion(stdout) : undefined);
    });
  });
}

/** Where the binary was found, as Initialize says it. */
function where(found: Extract<Found, { kind: "found" }>): string {
  switch (found.via) {
    case "setting":
      return "the setting invar.path";
    case "path":
      return "on PATH";
    case "plugin":
      return `the Claude Code plugin ${found.plugin.id} ${installationOf(found.plugin)}`;
  }
}

/** What Initialize says when the invar found is older than `MINIMUM_INIT`, or does not say its version. */
export function tooOld(version: string | undefined, found: Extract<Found, { kind: "found" }>): string {
  const shown = version ?? "of a version it does not say";
  return (
    `Initialize needs invar ${MINIMUM_INIT} or later; the invar found is ${shown} (${found.binary}, ${where(found)}). ` +
    "Update the Claude Code plugin, or set invar.path."
  );
}
