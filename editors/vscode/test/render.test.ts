import assert from "node:assert/strict";
import { test } from "node:test";
import { lockedFiles, readRender } from "../src/render";
import { NAMES, snapshot, snapshotText } from "./snapshots";

test("every snapshot is read as a render of version 1", () => {
  for (const name of NAMES) {
    const read = readRender(snapshotText(name));
    assert.equal(read.kind, "render", name);
  }
});

test("each snapshot's state is read as the CLI wrote it", () => {
  assert.equal(snapshot("draft").state, "draft");
  assert.equal(snapshot("approved").state, "approved");
  assert.equal(snapshot("changed").state, "changed after approval");
  assert.equal(snapshot("cases").state, "draft");
  assert.equal(snapshot("results").state, "approved");
});

test("a render of another major version is not read", () => {
  const document = JSON.parse(snapshotText("draft")) as Record<string, unknown>;
  for (const version of ["2.0.0", "0.9.0"]) {
    const read = readRender(JSON.stringify({ ...document, render: version }));
    assert.deepEqual(read, { kind: "unsupported", version });
  }
});

test("a later minor version is read, and keys it does not know are ignored", () => {
  const document = JSON.parse(snapshotText("draft")) as Record<string, unknown>;
  const read = readRender(JSON.stringify({ ...document, render: "1.4.0", later: [1] }));
  assert.equal(read.kind, "render");
});

test("output that is not JSON is an error, not a render", () => {
  assert.throws(() => readRender("error: no Plan\n"));
});

test("the locked files are every file the render lists, once each", () => {
  assert.deepEqual(lockedFiles(snapshot("draft")), []);
  assert.deepEqual(lockedFiles(snapshot("results")), [
    "tests/Acceptance/show_test.php",
    "tests/Acceptance/cancel_test.php",
  ]);
  const render = snapshot("cases");
  render.criteria[1].cases[0].tests = ["tests/a.php", "tests/b.php"];
  render.criteria[2].transitions[0].tests = ["tests/b.php"];
  render.criteria[0].tests = ["tests/c.php"];
  render.tests_without_ids = ["tests/old.php"];
  assert.deepEqual(lockedFiles(render), ["tests/c.php", "tests/a.php", "tests/b.php", "tests/old.php"]);
});
