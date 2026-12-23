import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { auditable, auditCommand, planContextValue } from "../src/audit";
import { renderBody } from "../src/html";
import type { Render } from "../src/render";
import { snapshot } from "./snapshots";

const STATES = ["draft", "approved", "changed after approval", "approved without its values"] as const;

function withState(state: string, problems: Render["problems"] = []): Render {
  const render = snapshot("draft");
  render.state = state;
  render.problems = problems;
  return render;
}

const PROBLEM = [{ line: 3, message: "Status is missing" }];

test("only a draft with no problems can be audited: the one Plan an audit can begin on", () => {
  for (const state of STATES) {
    assert.equal(auditable(withState(state)), state === "draft", state);
    assert.equal(auditable(withState(state, PROBLEM)), false, `${state} with a problem`);
  }
  assert.equal(auditable(snapshot("draft")), true);
  assert.equal(auditable(snapshot("cases")), true);
  assert.equal(auditable(snapshot("approved")), false);
  assert.equal(auditable(snapshot("changed")), false);
});

test("the typed command is /invar:plan-audit and the ticket, never --restart", () => {
  assert.equal(auditCommand("SHOP-214"), "/invar:plan-audit SHOP-214");
  // Quoted for the shell the skill hands its arguments to.
  assert.equal(auditCommand("SHOP 214; rm -rf ~"), "/invar:plan-audit 'SHOP 214; rm -rf ~'");
  assert.doesNotMatch(auditCommand("SHOP-214"), /--restart/);
});

test("the preview shows the Audit button on a draft with no problems, and nowhere else", () => {
  const html = renderBody(snapshot("draft"));
  const start = html.indexOf('<section class="begin-audit">');
  assert.notEqual(start, -1);
  const part = html.slice(start, html.indexOf("</section>", start));
  assert.match(part, /<pre id="audit-command">\/invar:plan-audit SHOP-214<\/pre>/);
  assert.match(part, /<button type="button" id="audit-button">Audit…<\/button>/);
  assert.match(part, /not sent: you read it and press Enter/);
  // The page carries no ticket for the button: the extension builds the command from the render.
  assert.doesNotMatch(part, /data-ticket/);
  // Before Approve.
  assert.ok(start < html.indexOf('<section class="approve">'));

  for (const state of STATES.filter((s) => s !== "draft")) {
    assert.doesNotMatch(renderBody(withState(state)), /begin-audit|audit-button/, state);
  }
  assert.doesNotMatch(renderBody(withState("draft", PROBLEM)), /begin-audit|audit-button/);
});

test("the tree's contextValue is `plan audit` on a draft with no problems, `plan` otherwise", () => {
  assert.equal(planContextValue(withState("draft")), "plan audit");
  assert.equal(planContextValue(withState("draft", PROBLEM)), "plan");
  for (const state of STATES.filter((s) => s !== "draft")) assert.equal(planContextValue(withState(state)), "plan");
  // A Plan that cannot be rendered.
  assert.equal(planContextValue(undefined), "plan");
});

interface MenuItem {
  command: string;
  when: string;
}

/** The `viewItem =~ /…/` of a menu item, or `viewItem == x` as an exact match. */
function viewItem(when: string): (value: string) => boolean {
  const regex = /viewItem =~ \/(.*)\/(?:\s|$)/.exec(when);
  if (regex !== null) {
    const re = new RegExp(regex[1]);
    return (value) => re.test(value);
  }
  const exact = /viewItem == (\S+)/.exec(when);
  assert.ok(exact !== null, when);
  return (value) => value === exact[1];
}

test("the tree's menus: Audit on an auditable Plan only, Review and Comments on every Plan", () => {
  const m = JSON.parse(readFileSync("package.json", "utf8")) as {
    contributes: { menus: Record<string, MenuItem[]> };
  };
  const items = m.contributes.menus["view/item/context"];
  const on = (command: string) => {
    const item = items.find((i) => i.command === command);
    assert.ok(item !== undefined, command);
    assert.match(item.when, /view == invar\.plans/);
    return viewItem(item.when);
  };
  const others = ["plansGroup", "testPlansGroup", "testPlan approve refresh", "directory", "file"];

  const audit = on("invar.audit");
  assert.ok(audit("plan audit"));
  assert.ok(!audit("plan"));
  for (const value of others) assert.ok(!audit(value), value);

  for (const command of ["invar.review", "invar.comments"]) {
    const shown = on(command);
    assert.ok(shown("plan"), `${command} on plan`);
    assert.ok(shown("plan audit"), `${command} on plan audit`);
    for (const value of others) assert.ok(!shown(value), `${command} on ${value}`);
  }

  // Not in the palette: it needs the Plan it was clicked on.
  const palette = m.contributes.menus.commandPalette.find((i) => i.command === "invar.audit");
  assert.equal(palette?.when, "false");
});
