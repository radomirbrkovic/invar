import assert from "node:assert/strict";
import { test } from "node:test";
import { globEscape, watchedFiles } from "../src/watched";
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
