import assert from "node:assert/strict";
import { test } from "node:test";
import { changeKind, globEscape, watchedDirs, watchedFiles } from "../src/watched";
import { snapshot } from "./snapshots";
import { testPlanSnapshot } from "./testPlanSnapshots";

test("the locked tests the render lists and the reports given are watched, once each", () => {
  assert.deepEqual(
    watchedFiles([
      { folder: "/work/shop", render: snapshot("results"), reports: ["reports/junit.xml", "/tmp/other.xml"] },
      { folder: "/work/shop", render: snapshot("results"), reports: [] },
      { folder: "/work/admin", render: snapshot("draft"), reports: ["junit.xml"] },
      { folder: "/work/broken", render: undefined, reports: ["r.xml"] },
    ]),
    [
      "/work/shop/tests/Acceptance/show_test.php",
      "/work/shop/tests/Acceptance/cancel_test.php",
      "/work/shop/reports/junit.xml",
      "/tmp/other.xml",
      "/work/admin/junit.xml",
      "/work/broken/r.xml",
    ],
  );
});

test("a file name is a glob matching only itself", () => {
  assert.equal(globEscape("show_test.php"), "show_test.php");
  assert.equal(globEscape("a[1]*?{b}.xml"), "a[[]1[]][*][?][{]b[}].xml");
});

test("a test plan preview watches its titles' and extended files, and its reports", () => {
  assert.deepEqual(
    watchedFiles([{ folder: "/work/shop-e2e", render: undefined, testPlan: testPlanSnapshot(), reports: ["results/junit.xml"] }]),
    [
      "/work/shop-e2e/tests/orders/cancel.spec.ts",
      "/work/shop-e2e/tests/orders/history.spec.ts",
      "/work/shop-e2e/results/junit.xml",
    ],
  );
});

test("a test plan preview watches its tests_dir whole, once per folder, and none without one", () => {
  const render = testPlanSnapshot();
  assert.deepEqual(
    watchedDirs([
      { folder: "/work/shop-e2e", render: undefined, testPlan: render, reports: [] },
      { folder: "/work/shop-e2e", render: undefined, testPlan: render, reports: [] },
      { folder: "/work/other-e2e", render: undefined, testPlan: { ...render, tests_dir: "e2e/specs" }, reports: [] },
      { folder: "/work/none", render: undefined, testPlan: { ...render, tests_dir: null }, reports: [] },
      { folder: "/work/shop", render: snapshot("results"), reports: [] },
    ]),
    ["/work/shop-e2e/tests", "/work/other-e2e/e2e/specs"],
  );
});

test("a context file asks only for the sizes; invar.yaml and the Plans render again", () => {
  assert.equal(changeKind("AI_CONTEXT.md"), "context");
  assert.equal(changeKind("BUSINESS_CONTEXT.md"), "context");
  // invar.yaml holds the limit: a full refresh, which asks for the sizes too.
  assert.equal(changeKind("invar.yaml"), "render");
  assert.equal(changeKind(".invar/plans/SHOP-214-x/spec.md"), "render");
  assert.equal(changeKind(".invar/tests/SHOP-214/test-plan.md"), "render");
  assert.equal(changeKind(".invar"), "render");
  assert.equal(changeKind(".invar/decisions/2026-10-06-163700-orders-shop-1.md"), "files");
  assert.equal(changeKind(".invar/approvers"), "files");
  // Only the files at the folder's root are the context files.
  assert.equal(changeKind("docs/AI_CONTEXT.md"), "files");
});
