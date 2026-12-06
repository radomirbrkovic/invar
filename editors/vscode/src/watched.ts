// What to watch besides `.invar/plans/`: the files each open preview's render
// lists as locked tests, and the reports it was given. The render's own lists,
// and nothing read anywhere else (#182).

import * as path from "node:path";
import { lockedFiles, type Render } from "./render";

export interface Shown {
  /** The workspace folder, as a path. */
  folder: string;
  render: Render | undefined;
  reports: readonly string[];
}

/** Every file to watch, as an absolute path, each once, in the order first met. */
export function watchedFiles(shown: readonly Shown[]): string[] {
  const files = new Set<string>();
  for (const s of shown) {
    const listed = s.render === undefined ? [] : lockedFiles(s.render);
    for (const file of [...listed, ...s.reports]) files.add(path.resolve(s.folder, file));
  }
  return [...files];
}

/** A file name as a glob that matches only itself. */
export function globEscape(name: string): string {
  return name.replace(/[*?[\]{}]/g, (c) => `[${c}]`);
}
