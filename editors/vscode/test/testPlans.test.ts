import assert from "node:assert/strict";
import { test } from "node:test";
import {
  actions,
  commandFor,
  contextValue,
  isTicket,
  previewActions,
  pullRequestForTests,
  refreshLink,
  sectionLine,
  showsTestPlans,
  testApproveCli,
  testPlanCommand,
  testPlanLabel,
  testDoneCommand,
  testWriteCommand,
} from "../src/testPlans";
import { listSnapshot, testPlanSnapshot } from "./testPlanSnapshots";

test("the buttons each state shows", () => {
  const table: [string, number, string[]][] = [
    ["draft", 0, ["approve", "refresh"]],
    ["draft", 2, ["refresh"]],
    ["approved", 0, ["write", "close", "refresh"]],
    ["changed after approval", 0, ["reapprove", "refresh"]],
    ["approved without its values", 0, ["reapprove", "refresh"]],
    ["stale source", 0, ["refresh"]],
    ["invalid", 3, ["refresh"]],
    ["a state of a later version", 0, ["refresh"]],
  ];
  for (const [state, problems, shown] of table) assert.deepEqual(actions(state, problems), shown, state);
  assert.equal(contextValue("draft", 0), "testPlan approve refresh");
  assert.equal(contextValue("changed after approval", 0), "testPlan reapprove refresh");
});

test("the menus' patterns tell approve from reapprove", () => {
  const approve = /^testPlan( |$).*\bapprove\b/;
  const reapprove = /^testPlan( |$).*\breapprove\b/;
  assert.ok(approve.test(contextValue("draft", 0)));
  assert.ok(!approve.test(contextValue("changed after approval", 0)));
  assert.ok(reapprove.test(contextValue("changed after approval", 0)));
  assert.ok(!reapprove.test(contextValue("draft", 0)));
});

test("each button types its skill, the ticket quoted for a shell", () => {
  assert.equal(testWriteCommand("SHOP-214"), "/invar:test-write SHOP-214");
  assert.equal(testDoneCommand("SHOP-214"), "/invar:test-done SHOP-214");
  assert.equal(
    testPlanCommand("SHOP-214", "https://github.com/example/shop/pull/88", true),
    "/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88 --refresh",
  );
  assert.equal(
    testPlanCommand("SHOP-214", "https://github.com/example/shop/pull/88", false),
    "/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88",
  );
  assert.equal(testApproveCli("/opt/my invar", "SHOP-214", true), "'/opt/my invar' test-plan approve SHOP-214 --reapprove");
});

test("a command is built from the render, for an action its state shows, and none otherwise", () => {
  const approved = testPlanSnapshot();
  assert.equal(commandFor(approved, "write"), "/invar:test-write SHOP-214");
  assert.equal(commandFor(approved, "close"), "/invar:test-done SHOP-214");
  assert.equal(commandFor(approved, "approve"), undefined);
  assert.equal(commandFor(approved, "reapprove"), undefined);
  assert.equal(
    commandFor(approved, "refresh"),
    "/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88 --refresh",
  );

  const draft = { ...testPlanSnapshot(), state: "draft" };
  assert.equal(commandFor(draft, "approve"), "/invar:test-approve SHOP-214");
  assert.equal(commandFor(draft, "write"), undefined);
  assert.equal(commandFor(draft, "close"), undefined);
  assert.equal(commandFor({ ...draft, problems: [{ path: "x", line: 1, message: "m" }] }, "approve"), undefined);

  const changed = { ...testPlanSnapshot(), state: "changed after approval" };
  assert.equal(commandFor(changed, "reapprove"), "/invar:test-approve SHOP-214 --reapprove");
  assert.equal(commandFor({ ...testPlanSnapshot(), state: "stale source" }, "write"), undefined);
});

test("with an unanswered open question the preview offers accepting it, and the tree stays", () => {
  const draft = {
    ...testPlanSnapshot(),
    state: "draft",
    open_questions: [
      { line: 32, text: "Q: Is a refund expected on cancel? Assumed: no. A: No.", answered: true },
      { line: 33, text: "Q: Does the history show who cancelled? Assumed: the customer only.", answered: false },
    ],
  };
  assert.deepEqual(previewActions(draft), ["accept", "refresh"]);
  assert.deepEqual(actions(draft.state, 0), ["approve", "refresh"]);
  assert.equal(commandFor(draft, "accept"), "/invar:test-approve SHOP-214 --accept-open-questions");
  // The tree's Approve still types the plain command: approve shows the questions and refuses.
  assert.equal(commandFor(draft, "approve"), "/invar:test-approve SHOP-214");

  const changed = { ...draft, state: "changed after approval" };
  assert.deepEqual(previewActions(changed), ["accept", "refresh"]);
  assert.equal(commandFor(changed, "accept"), "/invar:test-approve SHOP-214 --reapprove --accept-open-questions");
  assert.equal(
    testApproveCli("invar", "SHOP-214", true, true),
    "invar test-plan approve SHOP-214 --reapprove --accept-open-questions",
  );

  // Every question answered, none, or a render before 1.2.0: no accept.
  const answered = { ...draft, open_questions: [draft.open_questions[0]] };
  assert.deepEqual(previewActions(answered), ["approve", "refresh"]);
  assert.equal(commandFor(answered, "accept"), undefined);
  const before = { ...testPlanSnapshot(), state: "draft" };
  delete before.open_questions;
  assert.equal(commandFor(before, "accept"), undefined);
  assert.equal(commandFor({ ...draft, state: "approved" }, "accept"), undefined);
  assert.equal(commandFor({ ...draft, problems: [{ path: "x", line: 1, message: "m" }] }, "accept"), undefined);
});

test("the Refresh link is built from the CLI's repository and pull request, named first, then stored", () => {
  const render = testPlanSnapshot();
  assert.equal(refreshLink(render), "https://github.com/example/shop/pull/88");
  const stored = { ...render, source: { named: null, stored: { ...render.source.stored!, pr: "91" } } };
  assert.equal(refreshLink(stored), "https://github.com/example/shop/pull/91");
  assert.equal(refreshLink({ ...render, source: { named: null, stored: null } }), undefined);
  const odd = { ...render, source: { named: { ...render.source.named!, repository: "a/b/c" }, stored: null } };
  assert.equal(refreshLink(odd), undefined);
  assert.equal(commandFor({ ...render, source: { named: null, stored: null } }, "refresh"), undefined);
});

test("Plan tests for a PR takes a ticket and a github.com pull request's link", () => {
  assert.ok(isTicket("SHOP-214"));
  for (const bad of ["shop-214", "SHOP214", "../SHOP-214", "SHOP-214 x", ""]) assert.ok(!isTicket(bad), bad);
  assert.deepEqual(pullRequestForTests("https://github.com/example/shop/pull/88/files"), {
    kind: "link",
    link: "https://github.com/example/shop/pull/88",
  });
  assert.equal(pullRequestForTests("88").kind, "error");
  assert.equal(pullRequestForTests("https://gitlab.com/example/shop/pull/88").kind, "error");
  assert.equal(pullRequestForTests("not a link").kind, "error");
});

test("the group is shown for a tests section, usable or not, or for test plans", () => {
  const list = listSnapshot();
  assert.ok(showsTestPlans(list));
  assert.ok(!showsTestPlans({ ...list, tests_section: { state: "missing", problems: [] }, test_plans: [] }));
  assert.ok(showsTestPlans({ ...list, tests_section: { state: "missing", problems: [] } }));
  const unusable = { ...list, tests_section: { state: "unusable", problems: ["`tests.types` is empty"] } };
  assert.ok(showsTestPlans(unusable));
  assert.equal(sectionLine(unusable), "invar.yaml: the tests section cannot be used: `tests.types` is empty");
  assert.equal(sectionLine(list), undefined);
});

test("a test plan is labelled by its ticket, its state and its problems", () => {
  const [approved, invalid] = listSnapshot().test_plans;
  assert.deepEqual(testPlanLabel(approved), { label: "SHOP-214", description: "approved", icon: "pass" });
  assert.deepEqual(testPlanLabel(invalid), { label: "SHOP-300", description: "invalid · 3 problems", icon: "error" });
  assert.equal(testPlanLabel({ ...approved, state: "stale source" }).icon, "warning");
  assert.equal(testPlanLabel({ ...approved, state: "draft", problem_count: 1 }).description, "draft · 1 problem");
});
