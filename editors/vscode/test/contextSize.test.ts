import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import type * as vscode from "vscode";
import {
  fileSize,
  lacksSize,
  levelIcon,
  readContextSize,
  runContextSize,
  sizeArgs,
  viewDescription,
  type ContextSize,
} from "../src/contextSize";
import type { Entry } from "../src/entries";
import { settingsContents, settingsViewDescription } from "../src/nodes";
import type { Folder } from "../src/workspace";
import { SNAPSHOTS } from "./snapshots";

/** The core's own output for the contract's example: limit 1000, binding 906 (near), conventions 899 (ok). */
function snapshotText(): string {
  return readFileSync(path.join(SNAPSHOTS, "context-size.json"), "utf8");
}

function snapshot(): ContextSize {
  const read = readContextSize(snapshotText());
  if (read.kind !== "read") throw new Error(`context-size ${read.version}`);
  return read.size;
}

/** A size with the binding context at `binding` and the conventions at `conventions`, limit 1000. */
function sized(binding: { total: number; level: string }, conventions: { total: number; level: string }): ContextSize {
  return {
    size: "1.0.0",
    limit: 1000,
    outputs: [
      {
        kind: "binding",
        total: binding.total,
        framing: 276,
        level: binding.level,
        files: [
          { name: "AI_CONTEXT.md", state: "loaded", characters: 500 },
          { name: "BUSINESS_CONTEXT.md", state: "loaded", characters: binding.total - 776 },
        ],
      },
      {
        kind: "conventions",
        total: conventions.total,
        framing: 269,
        level: conventions.level,
        files: [{ name: "AI_CONTEXT.md", state: "loaded", characters: 500 }],
      },
    ],
  };
}

function fakeInvar(body: string): string {
  const dir = mkdtempSync(path.join(tmpdir(), "invar-vscode-"));
  const binary = path.join(dir, "invar");
  writeFileSync(binary, `#!/bin/sh\n${body}\n`);
  chmodSync(binary, 0o755);
  return binary;
}

test("the core's snapshot is read, and a document of another major version is not", () => {
  const size = snapshot();
  assert.equal(size.limit, 1000);
  assert.deepEqual(
    size.outputs.map((o) => [o.kind, o.total, o.level]),
    [
      ["binding", 906, "near"],
      ["conventions", 899, "ok"],
    ],
  );
  assert.deepEqual(readContextSize('{"size": "2.0.0", "limit": 9000, "outputs": []}'), { kind: "unsupported", version: "2.0.0" });
  assert.equal(readContextSize('{"size": "1.4.0", "limit": 9000, "outputs": []}').kind, "read");
});

test("the view's description is the binding context against the limit", () => {
  assert.equal(viewDescription(snapshot()), "906 / 1000");
  assert.equal(viewDescription({ size: "1.0.0", limit: 9000, outputs: [] }), undefined);
});

test("each context file shows its characters, or its state when it is not loaded", () => {
  const size = snapshot();
  assert.equal(fileSize(size, "AI_CONTEXT.md")?.description, "630 characters");
  assert.equal(fileSize(size, "BUSINESS_CONTEXT.md")?.description, "not loaded: no marker");
  assert.equal(fileSize(size, "invar.yaml"), undefined);
  const states = (state: string) =>
    fileSize(
      { size: "1.0.0", limit: 9000, outputs: [{ kind: "binding", total: 0, framing: 0, level: "ok", files: [{ name: "AI_CONTEXT.md", state, characters: 0 }] }] },
      "AI_CONTEXT.md",
    )?.description;
  assert.equal(states("absent"), "absent");
  assert.equal(states("empty"), "empty");
  assert.equal(states("a later state"), "a later state");
});

test("a file takes the worse level of the outputs it is in, and the tooltip names each", () => {
  // AI_CONTEXT.md is in both outputs; BUSINESS_CONTEXT.md only in the binding context.
  const ai = fileSize(snapshot(), "AI_CONTEXT.md");
  assert.equal(ai?.level, "near");
  assert.equal(
    ai?.tooltip,
    "AI_CONTEXT.md: 630 characters\nBinding context: 906 of 1000 characters, above 90% of the limit\nConventions: 899 of 1000 characters",
  );
  const over = sized({ total: 950, level: "near" }, { total: 1001, level: "over" });
  assert.equal(fileSize(over, "AI_CONTEXT.md")?.level, "over");
  assert.equal(fileSize(over, "BUSINESS_CONTEXT.md")?.level, "near");
  assert.match(fileSize(over, "AI_CONTEXT.md")?.tooltip ?? "", /Conventions: 1001 of 1000 characters, over the limit: invar refuses it/);
  assert.equal(fileSize(sized({ total: 900, level: "ok" }, { total: 890, level: "ok" }), "AI_CONTEXT.md")?.level, "ok");
});

test("the colour follows the CLI's level: none at ok, warning near, error over", () => {
  assert.equal(levelIcon("ok"), undefined);
  assert.deepEqual(levelIcon("near"), { id: "warning", color: "problemsWarningIcon.foreground" });
  assert.deepEqual(levelIcon("over"), { id: "error", color: "problemsErrorIcon.foreground" });
  // A level a later minor version announces colours nothing.
  assert.equal(levelIcon("a later level"), undefined);
});

test("an invar without context size is outdated, and the rest of the outcomes", async () => {
  assert.deepEqual(sizeArgs(), ["context", "size", "--json"]);
  // What clap prints for invar 1.0.0.
  const clap = "error: unrecognized subcommand 'size'\n\nUsage: invar context <COMMAND>\n";
  assert.ok(lacksSize(clap));
  assert.ok(!lacksSize("error: invar.yaml: context.binding_limit: 20000 is above 10000"));

  const old = fakeInvar(`printf '%s' "${clap}" >&2; exit 1`);
  assert.deepEqual(await runContextSize(old, tmpdir()), { kind: "outdated" });

  const refused = fakeInvar(`echo "error: not inside an invar project" >&2; exit 1`);
  assert.deepEqual(await runContextSize(refused, tmpdir()), { kind: "failed", message: "error: not inside an invar project" });

  const json = snapshotText().replace(/'/g, "'\\''");
  const current = fakeInvar(`printf '%s' '${json}'`);
  const read = await runContextSize(current, tmpdir());
  assert.equal(read.kind, "read");

  const later = fakeInvar(`printf '%s' '{"size": "2.0.0"}'`);
  assert.deepEqual(await runContextSize(later, tmpdir()), { kind: "unsupported", version: "2.0.0" });

  const garbage = fakeInvar("echo not json");
  assert.equal((await runContextSize(garbage, tmpdir())).kind, "failed");
});

const workspaceFolder = { name: "shop", uri: { fsPath: "/work/shop" }, index: 0 } as unknown as vscode.WorkspaceFolder;

function folder(context: Folder["context"]): Folder {
  return { folder: workspaceFolder, found: { kind: "found", binary: "invar", via: "path" }, plans: [], testPlans: { kind: "hidden" }, context };
}

const entries: Entry[] = ["AI_CONTEXT.md", "BUSINESS_CONTEXT.md", "invar.yaml"].map((name) => ({ path: `/work/shop/${name}`, name, dir: false }));

test("the Settings items carry the sizes, and only the context files do", () => {
  const nodes = settingsContents(folder({ kind: "read", size: snapshot() }), entries);
  assert.deepEqual(
    nodes.map((n) => (n.kind === "entry" ? [n.entry.name, n.size?.description, n.size?.level] : n.kind)),
    [
      ["AI_CONTEXT.md", "630 characters", "near"],
      ["BUSINESS_CONTEXT.md", "not loaded: no marker", "near"],
      ["invar.yaml", undefined, undefined],
    ],
  );
  assert.equal(settingsViewDescription([folder({ kind: "read", size: snapshot() })]), "906 / 1000");
});

test("with an older invar, or none, the Settings view lists the files as before", () => {
  for (const context of [{ kind: "outdated" as const }, { kind: "failed" as const, message: "x" }, { kind: "unsupported" as const, version: "2.0.0" }, undefined]) {
    const nodes = settingsContents(folder(context), entries);
    assert.ok(nodes.every((n) => n.kind === "entry" && n.size === undefined), JSON.stringify(context));
    assert.equal(settingsViewDescription([folder(context)]), undefined);
  }
});

test("with several folders the view's description says nothing; each folder's line does", () => {
  const read = folder({ kind: "read", size: snapshot() });
  assert.equal(settingsViewDescription([read, read]), undefined);
});
