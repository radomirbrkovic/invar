// The documents `invar test-plan render --json` and `invar test-plan list --json`
// print: contracts/formats/test-plan-render.md 1.2.0. The extension reads them and
// nothing else about a test plan; every value it shows is one of these fields. A key
// new in 1.1.0 or 1.2.0 is optional here: an earlier CLI does not write it.

export type TestPlanState =
  | "stale source"
  | "invalid"
  | "draft"
  | "approved without its values"
  | "changed after approval"
  | "approved";

export type RowResultState =
  | "passed"
  | "failed"
  | "not run (skipped)"
  | "not run (no test)"
  | "not run (stale report)"
  | "several";

export interface SourceValues {
  repository: string;
  pr: string;
  commit: string;
  checksum: string;
}

export interface Problem {
  path: string;
  line: number | null;
  message: string;
}

export interface Place {
  path: string;
  line: number;
}

export interface RowResult {
  // A `RowResultState`, or one a later minor version announces, shown as given.
  state: string;
  line: string;
  tests: { name: string; where: string | null }[];
}

export interface Row {
  id: string;
  line: number;
  // "test case", "excluded" or "retired", or one a later minor version announces.
  kind: string;
  covers: string[];
  type: string;
  area: string;
  level: string;
  test: string;
  run: string;
  reason: string | null;
  extends: { path: string; exists: boolean } | null;
  found: Place[];
  result: RowResult | null;
}

/** One report given, dated against the approval (§6, new in 1.1.0). */
export interface ReportFile {
  path: string;
  /** UTC, `YYYY-MM-DDThh:mm:ssZ`; null when the report does not say. */
  time: string | null;
  /** "fresh", "stale" or "unknown", or one a later minor version announces. */
  state: string;
}

export interface Results {
  reports: number;
  /** New in 1.1.0. */
  report_files?: ReportFile[];
  summary: string | null;
  passed: number | null;
  total: number | null;
  notes: string[];
  /** Why an age cannot be checked. New in 1.1.0. */
  warnings?: string[];
  withheld: string | null;
}

export interface TestPlanRender {
  render: string;
  ticket: string;
  path: string;
  // A `TestPlanState`, or one a later minor version announces, shown as given.
  state: string;
  status: string | null;
  approved_by: string | null;
  approved_at: string | null;
  /** `Approved-time`, UTC. New in 1.1.0; null for a test plan approved before it. */
  approved_time?: string | null;
  /** `Accepted-open-questions`. New in 1.2.0. */
  accepted_open_questions?: number | null;
  checksum: { recorded: string | null; current: string | null };
  source: { named: SourceValues | null; stored: SourceValues | null };
  problems: Problem[];
  warnings: Problem[];
  body: string | null;
  /** `tests.dir`, the directory the title search read, relative to the folder; null without one. */
  tests_dir: string | null;
  rows: Row[];
  found_notes: string[];
  /** The questions of `## Open questions`, as `approve` reads them (§4.6). New in 1.2.0. */
  open_questions?: OpenQuestion[];
  results: Results | null;
}

/** One open question (§4.6, new in 1.2.0). */
export interface OpenQuestion {
  line: number;
  text: string;
  answered: boolean;
}

export interface Listed {
  ticket: string;
  path: string;
  state: string;
  problem_count: number;
}

export interface TestPlanList {
  list: string;
  /** `state` is "ok", "unusable" or "missing" (§8), or one a later minor version announces. */
  tests_section: { state: string; problems: string[] };
  test_plans: Listed[];
}

/** The major version of the contract this extension reads. */
export const MAJOR = 1;

export type Read<T> = { kind: "read"; value: T } | { kind: "unsupported"; version: string };

/** A document of another major version is not read: its keys may mean something else (§11). */
function versioned<T>(stdout: string, key: "render" | "list"): Read<T> {
  const document = JSON.parse(stdout) as Record<string, unknown>;
  const value = document[key];
  const version = typeof value === "string" ? value : String(value);
  if (Number(version.split(".")[0]) !== MAJOR) return { kind: "unsupported", version };
  return { kind: "read", value: document as T };
}

export function readTestPlanRender(stdout: string): Read<TestPlanRender> {
  return versioned<TestPlanRender>(stdout, "render");
}

export function readTestPlanList(stdout: string): Read<TestPlanList> {
  return versioned<TestPlanList>(stdout, "list");
}

/**
 * Whether the preview may open a file: the test plan, a file a problem or warning is
 * in, a title's file, or the file a row extends when it exists. Never a path written
 * in the test plan's prose.
 */
export function opensFile(render: TestPlanRender, file: string): boolean {
  if (file === render.path) return true;
  if ([...render.problems, ...render.warnings].some((p) => p.path === file)) return true;
  return render.rows.some(
    (row) => row.found.some((place) => place.path === file) || (row.extends?.exists === true && row.extends.path === file),
  );
}

/** Every file a render shows a link to, for watching: titles' files and extended files. */
export function shownFiles(render: TestPlanRender): string[] {
  const files = new Set<string>();
  for (const row of render.rows) {
    row.found.forEach((place) => files.add(place.path));
    if (row.extends !== null) files.add(row.extends.path);
  }
  return [...files];
}
