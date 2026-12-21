// What to watch besides `.invar/`: the files each open preview's render lists,
// locked tests for a Plan, titles' and extended files for a test plan, and the
// reports it was given. The renders' own lists, and nothing read anywhere else
// (#182, #235).

import * as path from "node:path";
import { lockedFiles, type Render } from "./render";
import { shownFiles, type TestPlanRender } from "./testPlanRender";

export interface Shown {
  /** The workspace folder, as a path. */
  folder: string;
  render: Render | undefined;
  /** A test plan's render, for a test plan's preview. */
  testPlan?: TestPlanRender;
  reports: readonly string[];
}

/** Every file to watch, as an absolute path, each once, in the order first met. */
export function watchedFiles(shown: readonly Shown[]): string[] {
  const files = new Set<string>();
  for (const s of shown) {
    const listed = [
      ...(s.render === undefined ? [] : lockedFiles(s.render)),
      ...(s.testPlan === undefined ? [] : shownFiles(s.testPlan)),
    ];
    for (const file of [...listed, ...s.reports]) files.add(path.resolve(s.folder, file));
  }
  return [...files];
}

/**
 * Every directory to watch whole, as an absolute path, each once: the `tests_dir` of
 * each open test plan preview, where /invar:test-write writes the tests its links name.
 */
export function watchedDirs(shown: readonly Shown[]): string[] {
  const dirs = new Set<string>();
  for (const s of shown) {
    const dir = s.testPlan?.tests_dir;
    if (dir !== undefined && dir !== null) dirs.add(path.resolve(s.folder, dir));
  }
  return [...dirs];
}

/** A file name as a glob that matches only itself. */
export function globEscape(name: string): string {
  return name.replace(/[*?[\]{}]/g, (c) => `[${c}]`);
}
