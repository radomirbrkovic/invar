import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const manifest = JSON.parse(readFileSync("package.json", "utf8")) as {
  engines: { vscode: string };
  devDependencies: Record<string, string>;
  contributes: {
    configuration: { properties: Record<string, { scope: string }> };
  };
};

test("invar.path is a machine setting, so a workspace cannot choose the binary", () => {
  assert.equal(manifest.contributes.configuration.properties["invar.path"].scope, "machine");
});

test("the API types are those of the oldest VS Code the extension accepts", () => {
  assert.equal(manifest.engines.vscode, `^${manifest.devDependencies["@types/vscode"]}`);
});

test("the sidebar has the four views, and its buttons are commands that exist", () => {
  const m = JSON.parse(readFileSync("package.json", "utf8")) as {
    contributes: {
      views: Record<string, { id: string }[]>;
      commands: { command: string }[];
      menus: Record<string, { command: string }[]>;
    };
  };
  assert.deepEqual(
    m.contributes.views.invar.map((v) => v.id),
    ["invar.plans", "invar.logs", "invar.outputs", "invar.settings"],
  );
  const commands = new Set(m.contributes.commands.map((c) => c.command));
  for (const items of Object.values(m.contributes.menus)) {
    for (const item of items) assert.ok(commands.has(item.command), item.command);
  }
});
