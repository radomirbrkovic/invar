// The document `invar plan render --json` prints: contracts/formats/plan-render.md
// 1.0.0. The extension reads it and nothing else; every value it shows is one of
// these fields, as the CLI computed it.

export type State =
  | "draft"
  | "approved"
  | "changed after approval"
  | "approved without its values";

export type Result = "passed" | "not passed" | "not run";

export interface Cell {
  column: string;
  value: string;
}

export interface Case {
  id: string;
  line: number;
  inputs: Cell[];
  results: Cell[];
  inv: string[] | null;
  tests: string[];
  result: Result | null;
}

export interface Transition {
  id: string;
  line: number;
  from: string;
  to: string;
  text: string;
  tests: string[];
  result: Result | null;
}

export interface Diagram {
  line: number;
  source: string;
}

export interface Criterion {
  id: string;
  text: string;
  invariants: string[];
  cases: Case[];
  transitions: Transition[];
  diagrams: Diagram[];
  tests: string[];
  result: Result | null;
}

export interface Invariant {
  id: string;
  text: string;
  named: boolean;
  cited_by: string[];
}

export interface Section {
  heading: string;
  text: string;
  after: string;
}

export interface Render {
  render: string;
  ticket: string;
  path: string;
  // A `State`, or one a later minor version announces (§9), shown as given.
  state: string;
  checksum: { recorded: string | null; current: string };
  approved_by: string | null;
  approved_at: string | null;
  acceptance: string | null;
  problems: { line: number | null; message: string }[];
  preamble: string;
  sections: Section[];
  criteria: Criterion[];
  invariants: Invariant[] | null;
  audit: string[] | null;
  tests_without_ids: string[];
}

/** The major version of the contract this extension reads. */
export const MAJOR = 1;

export type Read =
  | { kind: "render"; render: Render }
  | { kind: "unsupported"; version: string };

/**
 * Reads the render's stdout. A document of another major version is not
 * shown: its keys may mean something else (plan-render.md §9).
 */
export function readRender(stdout: string): Read {
  const document = JSON.parse(stdout) as Render;
  const version = typeof document.render === "string" ? document.render : String(document.render);
  if (Number(version.split(".")[0]) !== MAJOR) {
    return { kind: "unsupported", version };
  }
  return { kind: "render", render: document };
}

/** Every locked test file the render lists, once each, in the order first met. */
export function lockedFiles(render: Render): string[] {
  const files = new Set<string>();
  for (const criterion of render.criteria) {
    criterion.tests.forEach((f) => files.add(f));
    criterion.cases.forEach((c) => c.tests.forEach((f) => files.add(f)));
    criterion.transitions.forEach((t) => t.tests.forEach((f) => files.add(f)));
  }
  render.tests_without_ids.forEach((f) => files.add(f));
  return [...files];
}

/**
 * Whether the preview may open a file: the Plan's own `spec.md`, or a test file
 * the render lists as locked. Never a path written in the Plan's text.
 */
export function opens(render: Render, file: string): boolean {
  return file === render.path || lockedFiles(render).includes(file);
}
