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
