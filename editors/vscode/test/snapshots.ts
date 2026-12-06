// The plan-render snapshots of core/tests/snapshots: the contract's own
// outputs, read in place, so a change to the render is a change to these tests.

import { readFileSync } from "node:fs";
import * as path from "node:path";
import { readRender, type Render } from "../src/render";

export const SNAPSHOTS = path.join(__dirname, "..", "..", "..", "core", "tests", "snapshots");

export const NAMES = ["draft", "approved", "changed", "cases", "results"] as const;

export function snapshotText(name: (typeof NAMES)[number]): string {
  return readFileSync(path.join(SNAPSHOTS, `plan-render-${name}.json`), "utf8");
}

export function snapshot(name: (typeof NAMES)[number]): Render {
  const read = readRender(snapshotText(name));
  if (read.kind !== "render") throw new Error(`snapshot ${name} is render ${read.version}`);
  return read.render;
}
