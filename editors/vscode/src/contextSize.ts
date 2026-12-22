// `invar context size --json` (contracts/formats/context-size.md 1.0.0): how long the
// binding context and the conventions are, as printed, against `context.binding_limit`.
// The Settings view shows these numbers and decides nothing: the level, like every
// size, is the CLI's. Kept apart from `vscode`, so that it can be tested.

import { execFile } from "node:child_process";

export type Level = "ok" | "near" | "over";

export interface SizedFile {
  name: string;
  /** "absent", "unrecognized", "empty" or "loaded", or a later one, shown as given. */
  state: string;
  characters: number;
}

export interface SizedOutput {
  /** "binding" or "conventions". */
  kind: string;
  total: number;
  framing: number;
  /** A `Level`, or one a later minor version announces. */
  level: string;
  files: SizedFile[];
}

export interface ContextSize {
  size: string;
  limit: number;
  outputs: SizedOutput[];
}

/** The major version of the contract this extension reads. */
export const MAJOR = 1;

/** The first release of invar with `context size`. */
export const MINIMUM_CONTEXT_SIZE = "1.2.0";

export type SizeOutcome =
  | { kind: "read"; size: ContextSize }
  /** A document of a major version this extension does not read. */
  | { kind: "unsupported"; version: string }
  /** An invar without `context size`: the Settings view lists the files, without sizes. */
  | { kind: "outdated" }
  /** invar refused (an invalid `invar.yaml`, an unreadable file), or could not be run. */
  | { kind: "failed"; message: string };

/** A document of another major version is not read: its keys may mean something else. */
export function readContextSize(stdout: string): { kind: "read"; size: ContextSize } | { kind: "unsupported"; version: string } {
  const document = JSON.parse(stdout) as Record<string, unknown>;
  const value = document.size;
  const version = typeof value === "string" ? value : String(value);
  if (Number(version.split(".")[0]) !== MAJOR) return { kind: "unsupported", version };
  return { kind: "read", size: document as unknown as ContextSize };
}

/** What clap prints when `context` has no `size` subcommand (invar before 1.2.0). */
export function lacksSize(stderr: string): boolean {
  return /unrecognized subcommand '?size'?/.test(stderr);
}

export function sizeArgs(): string[] {
  return ["context", "size", "--json"];
}

export function runContextSize(binary: string, cwd: string): Promise<SizeOutcome> {
  return new Promise((resolve) => {
    execFile(binary, sizeArgs(), { cwd, maxBuffer: 1024 * 1024, encoding: "utf8", windowsHide: true }, (error, stdout, stderr) => {
      if (error !== null) {
        if (typeof error.code === "number" && lacksSize(stderr)) resolve({ kind: "outdated" });
        else resolve({ kind: "failed", message: typeof error.code === "number" ? stderr.trim() : `${binary}: ${error.message}` });
        return;
      }
      try {
        const read = readContextSize(stdout);
        resolve(read.kind === "read" ? { kind: "read", size: read.size } : read);
      } catch (e) {
        resolve({ kind: "failed", message: `${binary} printed no context size: ${String(e)}` });
      }
    });
  });
}

function output(size: ContextSize, kind: string): SizedOutput | undefined {
  return size.outputs.find((o) => o.kind === kind);
}

/** The Settings view's description: the binding context against the limit, `8312 / 9000`. */
export function viewDescription(size: ContextSize): string | undefined {
  const binding = output(size, "binding");
  return binding === undefined ? undefined : `${binding.total} / ${size.limit}`;
}

/** The worse of two levels: over, then near, then anything else. */
function worse(a: string, b: string): string {
  for (const level of ["over", "near"]) if (a === level || b === level) return level;
  return "ok";
}

/** The outputs a file is in, each with its level. */
function outputsOf(size: ContextSize, name: string): SizedOutput[] {
  return size.outputs.filter((o) => o.files.some((f) => f.name === name));
}

/** One file of the Settings view, as the sizes describe it; `undefined` for a file that is in no output. */
export interface FileSize {
  description: string;
  /** The worst level of the outputs the file is in. */
  level: string;
  tooltip: string;
}

const STATES: Record<string, string> = {
  absent: "absent",
  empty: "empty",
  unrecognized: "not loaded: no marker",
};

export function fileSize(size: ContextSize, name: string): FileSize | undefined {
  const outputs = outputsOf(size, name);
  const file = outputs[0]?.files.find((f) => f.name === name);
  if (file === undefined) return undefined;
  const description = file.state === "loaded" ? `${file.characters} characters` : (STATES[file.state] ?? file.state);
  const level = outputs.map((o) => o.level).reduce(worse, "ok");
  const lines = outputs.map((o) => `${o.kind === "binding" ? "Binding context" : "Conventions"}: ${o.total} of ${size.limit} characters${levelNote(o.level)}`);
  return { description, level, tooltip: [`${name}: ${description}`, ...lines].join("\n") };
}

function levelNote(level: string): string {
  if (level === "over") return ", over the limit: invar refuses it";
  if (level === "near") return ", above 90% of the limit";
  return "";
}

/**
 * The icon that colours a context file by its level: a theme colour, so that every
 * theme shows it as its own warning or error. `undefined` keeps the file's own icon.
 */
export function levelIcon(level: string): { id: string; color: string } | undefined {
  if (level === "over") return { id: "error", color: "problemsErrorIcon.foreground" };
  if (level === "near") return { id: "warning", color: "problemsWarningIcon.foreground" };
  return undefined;
}
