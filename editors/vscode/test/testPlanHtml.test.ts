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
  assert.match(html, /<tr class="row-excluded">.*?AC1\.R3.*?lower-level: the 404 for another team&#39;s order/);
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

test("the approval's time and each report's are shown", () => {
  const html = testPlanBody(testPlanSnapshot());
  assert.match(html, /Approved by rade on 2026-12-21 at <time>2026-12-21T09:12:05Z<\/time>/);
  assert.match(html, /<li class="report report-fresh"><code>results\/junit\.xml<\/code>, made <time>2026-12-21T09:50:20Z<\/time><\/li>/);
  assert.doesNotMatch(html, /stale/);
});

/** The snapshot as `render` writes it when its one report was made before the approval. */
function staleReport(): TestPlanRender {
  const render = testPlanSnapshot();
  const results = render.results!;
  results.report_files = [{ path: "results/junit.xml", time: "2026-12-20T09:50:20Z", state: "stale" }];
  results.summary = "results: SHOP-214 — 0 of 4 test cases passed, from 1 report, and it is stale";
  results.passed = 0;
  results.notes = [];
  for (const row of render.rows) {
    if (row.result === null) continue;
    row.result = {
      ...row.result,
      state: "not run (stale report)",
      line: `${row.id} not run (stale report): ${row.result.tests[0].name}, only in a stale report`,
    };
  }
  return render;
}

test("a stale report is shown as not counted, and no row is shown passed from it", () => {
  const html = testPlanBody(staleReport());
  assertHtmlSnapshot("test-plan-stale-report.html", html);
  assert.match(html, /report-stale"><code>results\/junit\.xml<\/code>, made <time>2026-12-20T09:50:20Z<\/time> <span class="result result-not-passed">stale: not counted<\/span>/);
  assert.match(html, /A report was made before this approval: its tests are not counted/);
  assert.match(html, /result-not-run">not run \(stale report\)</);
  assert.doesNotMatch(html, /result-passed/);
});

test("an age that cannot be checked is shown with its warning", () => {
  const render = testPlanSnapshot();
  render.approved_time = null;
  render.results!.report_files = [{ path: "junit.xml", time: null, state: "unknown" }];
  render.results!.warnings = ["the age of junit.xml cannot be checked: its suites have no `timestamp`"];
  const html = testPlanBody(render);
  assert.match(html, /Approved by rade on 2026-12-21\./);
  assert.match(html, /<code>junit\.xml<\/code>, made at a time it does not say <span class="result result-age-unknown">age unknown<\/span>/);
  assert.match(html, /<ul class="results-warnings"><li>the age of junit\.xml cannot be checked: its suites have no `timestamp`<\/li><\/ul>/);
  assert.doesNotMatch(html, /stale-reports/);
});

test("a test plan with no test case shows the CLI's summary and warning, and nothing passed", () => {
  const render = testPlanSnapshot();
  render.rows = [
    {
      ...render.rows.find((row) => row.kind === "excluded")!,
      covers: ["AC1", "AC2", "AC3"],
      test: "accepted-risk: the cancel is used by two internal people",
      reason: "accepted-risk: the cancel is used by two internal people",
    },
  ];
  render.results = {
    ...render.results!,
    summary: "results: SHOP-214 — no test case to check: every id of the Plan is excluded, from 1 report",
    passed: 0,
    total: 0,
    notes: [],
    warnings: ["no test case to check: the test plan excludes every id of its Plan, so these reports say nothing about the ticket"],
  };
  const html = testPlanBody(render);
  assert.match(html, /<p class="summary">results: SHOP-214 — no test case to check: every id of the Plan is excluded, from 1 report<\/p>/);
  assert.match(html, /<ul class="results-warnings"><li>no test case to check: the test plan excludes every id of its Plan/);
  assert.match(html, /<span class="reason">accepted-risk: the cancel is used by two internal people<\/span>/);
  assert.doesNotMatch(html, /result-passed|\bpassed\b/);
});

test("a 1.0.0 render, without the keys of 1.1.0, is shown as before", () => {
  const render = testPlanSnapshot();
  delete render.approved_time;
  delete render.results!.report_files;
  delete render.results!.warnings;
  const html = testPlanBody(render);
  assert.match(html, /Approved by rade on 2026-12-21\./);
  assert.doesNotMatch(html, /class="reports"|results-warnings|stale-reports/);
  assert.match(html, /results: SHOP-214 — 2 of 4 test cases passed/);
});

test("the buttons are those of the state, each with the command it types", () => {
  const draft = { ...testPlanSnapshot(), state: "draft" };
  const html = testPlanBody(draft);
  assert.match(html, /data-action="approve">Approve…<\/button><pre>\/invar:test-approve SHOP-214<\/pre>/);
  assert.match(html, /<pre>\/invar:test-plan SHOP-214 https:\/\/github\.com\/example\/shop\/pull\/88 --refresh<\/pre>/);
  assert.doesNotMatch(html, /data-action="write"/);
  assert.match(testPlanBody(testPlanSnapshot()), /data-action="write">Write tests…/);
  assert.doesNotMatch(html, /data-action="close"/);
  assert.match(testPlanBody(testPlanSnapshot()), /data-action="close">Close…<\/button><pre>\/invar:test-done SHOP-214</);
  assert.match(
    testPlanBody({ ...testPlanSnapshot(), state: "changed after approval" }),
    /<pre>\/invar:test-approve SHOP-214 --reapprove<\/pre>/,
  );
});

function withQuestions(): TestPlanRender {
  const render = testPlanSnapshot();
  render.state = "draft";
  render.status = "draft";
  render.approved_by = null;
  render.approved_at = null;
  render.approved_time = null;
  render.results = null;
  for (const row of render.rows) row.result = null;
  render.open_questions = [
    { line: 32, text: "Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.", answered: true },
    { line: 33, text: "Q: Does the history show who <b>cancelled</b>? Assumed: the customer only.", answered: false },
  ];
  return render;
}

test("open questions are the snapshot: each at its line, answered or not, and Approve accepts them", () => {
  const html = testPlanBody(withQuestions());
  assertHtmlSnapshot("test-plan-open-questions.html", html);
  assert.match(html, /data-line="33">line 33<\/a> <span class="result result-not-passed">unanswered<\/span>/);
  assert.match(html, /who &lt;b&gt;cancelled&lt;\/b&gt;/);
  assert.match(html, /1 of 2 have no answer/);
  assert.match(
    html,
    /data-action="accept">Approve, accepting 1 unanswered question…<\/button><pre>\/invar:test-approve SHOP-214 --accept-open-questions<\/pre>/,
  );
  assert.doesNotMatch(html, /data-action="approve"/);
  assert.ok(html.indexOf('class="open-questions"') < html.indexOf("test-plan-actions"));
});

test("answered questions keep Approve, and an approval that accepted some says so", () => {
  const render = withQuestions();
  render.open_questions = [render.open_questions![0]];
  const html = testPlanBody(render);
  assert.match(html, /data-action="approve">Approve…/);
  assert.doesNotMatch(html, /data-action="accept"|have no answer/);

  const approved = { ...testPlanSnapshot(), accepted_open_questions: 2 };
  approved.open_questions = withQuestions().open_questions;
  assert.match(testPlanBody(approved), /Approved with 2 open questions accepted unanswered/);
  assert.doesNotMatch(testPlanBody(testPlanSnapshot()), /open-questions/);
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
