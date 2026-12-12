import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { contextEntries, listEntries, usesInvar } from "../src/entries";

function folder(files: string[]): string {
  const root = mkdtempSync(path.join(tmpdir(), "invar-entries-"));
  for (const file of files) {
    const full = path.join(root, file);
    if (file.endsWith("/")) mkdirSync(full, { recursive: true });
    else {
      mkdirSync(path.dirname(full), { recursive: true });
      writeFileSync(full, "");
    }
  }
  return root;
}

test("a directory lists its directories first, then its files, in name order", () => {
  const root = folder([".invar/out/SHOP-214-pr.md", ".invar/out/SHOP-214-audit/", ".invar/out/SHOP-120-pr.md"]);
  assert.deepEqual(
    listEntries(path.join(root, ".invar/out")).map((e) => [e.name, e.dir]),
    [
      ["SHOP-214-audit", true],
      ["SHOP-120-pr.md", false],
      ["SHOP-214-pr.md", false],
    ],
  );
});

test("the decision log lists the newest entry first", () => {
  const root = folder([
    ".invar/decisions/2026-10-09-101500-orders-cancel.md",
    ".invar/decisions/2026-11-02-090000-orders-refund.md",
  ]);
  assert.deepEqual(
    listEntries(path.join(root, ".invar/decisions"), true).map((e) => e.name),
    ["2026-11-02-090000-orders-refund.md", "2026-10-09-101500-orders-cancel.md"],
  );
});

test("a directory that is not there lists nothing", () => {
  assert.deepEqual(listEntries(path.join(folder([]), ".invar/out")), []);
});

test("the context files are those there, in a fixed order", () => {
  const root = folder(["invar.yaml", "BUSINESS_CONTEXT.md", "AI_CONTEXT.md", "README.md"]);
  assert.deepEqual(
    contextEntries(root).map((e) => e.name),
    ["AI_CONTEXT.md", "BUSINESS_CONTEXT.md", "invar.yaml"],
  );
});

test("a folder uses Invar when it has .invar/ or invar.yaml", () => {
  assert.equal(usesInvar(folder([".invar/"])), true);
  assert.equal(usesInvar(folder(["invar.yaml"])), true);
  assert.equal(usesInvar(folder(["README.md"])), false);
});
