import assert from "node:assert/strict";
import { test } from "node:test";
import { page } from "../src/html";
import { testPlanBody } from "../src/testPlanHtml";
import type { TestPlanRender } from "../src/testPlanRender";
import { assertHtmlSnapshot, testPlanSnapshot } from "./testPlanSnapshots";

const PAGE = { cspSource: "vscode-webview://x", nonce: "NONCE", script: "s.js", mermaid: "m.js", style: "p.css" };

function stale(): TestPlanRender {
  const render = testPlanSnapshot();
  render.state = "stale source";
  render.status = "approved";
  render.results = null;
  for (const row of render.rows) row.result = null;
  render.source.stored = {
    ...render.source.stored!,
    commit: "9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b",
    checksum: "sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61",
  };
  return render;
}

test("the approved test plan with results is the snapshot", () => {
  assertHtmlSnapshot("test-plan-results.html", testPlanBody(testPlanSnapshot()));
});

test("a stale source is the snapshot: both checksums, where each was read, and the next step", () => {
  const html = testPlanBody(stale());
  assertHtmlSnapshot("test-plan-stale.html", html);
  assert.match(html, /written for<\/dt><dd><code>sha256:a1214471/);
  assert.match(html, /stored<\/dt><dd><code>sha256:ca5eb81a/);
  assert.match(html, /invar test-plan diff SHOP-214/);
  assert.match(html, /data-action="refresh"/);
  assert.doesNotMatch(html, /data-action="write"/);
});

test("raw HTML in the body and the notes is escaped, on the Plan's page with its policy", () => {
  const render = testPlanSnapshot();
  render.body =
    "## Test cases\n\n| id |\n\n## Notes for the writer\n- <script>alert(1)</script>\n- <img src=x onerror=alert(2)>\n";
  render.found_notes = ["tests/a.spec.ts:1: <img src=x onerror=alert(3)>"];
  render.rows[0].test = "<script>alert(4)</script>";
  const body = testPlanBody(render);
  assertHtmlSnapshot("test-plan-escaped.html", body);
  assert.doesNotMatch(body, /<script/i);
  assert.doesNotMatch(body, /<img/i);
  assert.match(body, /&lt;script&gt;alert\(1\)&lt;\/script&gt;/);
  assert.match(body, /&lt;img src=x onerror=alert\(2\)&gt;/);
  const html = page(body, PAGE);
  assert.match(html, /script-src 'nonce-NONCE'/);
  assert.match(html, /default-src 'none'/);
  assert.equal(html.match(/<script/g)?.length, 2, "only the page's own two scripts");
});

test("retired rows are shown as retired and excluded rows with their reason", () => {
  const render = testPlanSnapshot();
  render.rows.push({
    id: "T5",
    line: 22,
    kind: "retired",
    covers: [],
    type: "",
    area: "",
    level: "",
    test: "removed: AC1.R5 is no longer in the Plan",
    run: "",
    reason: "removed: AC1.R5 is no longer in the Plan",
    extends: null,
    found: [],
    result: null,
  });
  const html = testPlanBody(render);
  assert.match(html, /<tr class="row-retired">.*?retired.*?removed: AC1\.R5 is no longer in the Plan/);
  assert.match(html, /<tr class="row-excluded">.*?AC1\.R3.*?covered by the developer&#39;s locked acceptance tests/);
});

test("titles link to their file and line, several are said, and none is said", () => {
  const render = testPlanSnapshot();
  render.rows[0].found.push({ path: "tests/orders/copy.spec.ts", line: 9 });
  render.rows[1].found = [];
  const html = testPlanBody(render);
  assert.match(html, /data-open="tests\/orders\/cancel\.spec\.ts" data-line="3">tests\/orders\/cancel\.spec\.ts:3</);
  assert.match(html, /data-open="tests\/orders\/copy\.spec\.ts" data-line="9"/);
  assert.match(html, /several<\/span>/);
  assert.match(html, /no title found/);
});

test("results are shown per test case, with the CLI's line, and withheld when not read", () => {
  const html = testPlanBody(testPlanSnapshot());
  assert.match(html, /results: SHOP-214 — 2 of 4 test cases passed, from 1 report/);
  assert.match(html, /result-passed">passed</);
  assert.match(html, /result-not-passed">failed</);
  assert.match(html, /title="T3 failed: SHOP-214 T3/);
  const draft = testPlanSnapshot();
  draft.state = "draft";
  draft.results = { reports: 1, summary: null, passed: null, total: null, notes: [], withheld: "the reports were not read" };
  for (const row of draft.rows) row.result = null;
  const withheld = testPlanBody(draft);
  assert.match(withheld, /the reports were not read/);
  assert.doesNotMatch(withheld, /<th>result<\/th>/);
});

test("the buttons are those of the state, each with the command it types", () => {
  const draft = { ...testPlanSnapshot(), state: "draft" };
  const html = testPlanBody(draft);
  assert.match(html, /data-action="approve">Approve…<\/button><pre>\/invar:test-approve SHOP-214<\/pre>/);
  assert.match(html, /<pre>\/invar:test-plan SHOP-214 https:\/\/github\.com\/example\/shop\/pull\/88 --refresh<\/pre>/);
  assert.doesNotMatch(html, /data-action="write"/);
  assert.match(testPlanBody(testPlanSnapshot()), /data-action="write">Write tests…/);
  assert.match(
    testPlanBody({ ...testPlanSnapshot(), state: "changed after approval" }),
    /<pre>\/invar:test-approve SHOP-214 --reapprove<\/pre>/,
  );
});

test("an unreadable table says so, and the body is shown as written", () => {
  const render = testPlanSnapshot();
  render.state = "invalid";
  render.rows = [];
  render.problems = [{ path: ".invar/tests/SHOP-214/test-plan.md", line: 18, message: "test case ids must be contiguous" }];
  const html = testPlanBody(render);
  assert.match(html, /The table cannot be read/);
  assert.match(html, /data-line="18">\.invar\/tests\/SHOP-214\/test-plan\.md:18<\/a>: test case ids must be contiguous/);
  assert.match(html, /<h2>Notes for the writer<\/h2>/);
});
