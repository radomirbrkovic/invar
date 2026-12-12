// The files the sidebar lists besides the Plans: the decision log, the
// outputs, the context files, and what is in each Plan's directory. Listing
// directories is all this does; it reads no file and decides nothing. Kept
// apart from `vscode`, so that it can be tested.

import { readdirSync, statSync } from "node:fs";
import * as path from "node:path";

export const DECISIONS = ".invar/decisions";
export const OUTPUTS = ".invar/out";
export const ARCHIVE = ".invar/archive";
/** What the planner and the gate read about the project, relative to the folder. */
export const CONTEXT = ["AI_CONTEXT.md", "BUSINESS_CONTEXT.md", "invar.yaml", ".invar/approvers"] as const;

export interface Entry {
  /** Its absolute path. */
  path: string;
  name: string;
  dir: boolean;
}

function entry(file: string): Entry | undefined {
  try {
    const stat = statSync(file);
    if (!stat.isFile() && !stat.isDirectory()) return undefined;
    return { path: file, name: path.basename(file), dir: stat.isDirectory() };
  } catch {
    return undefined;
  }
}

/**
 * What a directory holds: directories first, then files, each in name order,
 * or newest first when `newestFirst` (decision entries start with their date
 * and time). A directory that cannot be read holds nothing.
 */
export function listEntries(dir: string, newestFirst = false): Entry[] {
  let names: string[];
  try {
    names = readdirSync(dir);
  } catch {
    return [];
  }
  const entries = names.map((n) => entry(path.join(dir, n))).filter((e): e is Entry => e !== undefined);
  const byName = (a: Entry, b: Entry) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0);
  return entries.sort((a, b) => {
    if (a.dir !== b.dir) return a.dir ? -1 : 1;
    return newestFirst ? byName(b, a) : byName(a, b);
  });
}

/** The context files a folder has, in the order of `CONTEXT`. */
export function contextEntries(folder: string): Entry[] {
  return CONTEXT.map((f) => entry(path.join(folder, f))).filter((e): e is Entry => e !== undefined);
}

/** Whether a folder uses Invar: it has `.invar/` or `invar.yaml`. */
export function usesInvar(folder: string): boolean {
  return entry(path.join(folder, ".invar"))?.dir === true || entry(path.join(folder, "invar.yaml")) !== undefined;
}
