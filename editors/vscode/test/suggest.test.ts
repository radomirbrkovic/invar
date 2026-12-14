import assert from "node:assert/strict";
import { test } from "node:test";
import { suggestCommand, type ProjectFiles } from "../src/suggest";

/** A folder with these files: `true` exists without text worth reading, a string is its text. */
function project(files: Record<string, string | true>): ProjectFiles {
  return {
    exists: (file) => files[file] !== undefined,
    read: (file) => {
      const text = files[file];
      return typeof text === "string" ? text : undefined;
    },
  };
}

const PEST = "vendor/bin/pest --colors=never --log-junit '{report}' '{files}'";
const PHPUNIT = "vendor/bin/phpunit --colors=never --log-junit '{report}' '{files}'";
const PYTEST = "pytest --junit-xml '{report}' '{files}'";
const VITEST = "npx vitest run --reporter=junit --outputFile '{report}' '{files}'";

test("Pest, from vendor/bin/pest, comes before PHPUnit, which Pest installs too", () => {
  assert.equal(suggestCommand(project({ "vendor/bin/pest": true, "vendor/bin/phpunit": true })), PEST);
});

test("PHPUnit, from vendor/bin/phpunit", () => {
  assert.equal(suggestCommand(project({ "vendor/bin/phpunit": true, "package.json": '{"devDependencies":{"vitest":"5"}}' })), PHPUNIT);
});

test("pytest, from a pyproject.toml or a pytest.ini that names it", () => {
  assert.equal(suggestCommand(project({ "pyproject.toml": "[tool.pytest.ini_options]\ntestpaths = ['tests']\n" })), PYTEST);
  assert.equal(suggestCommand(project({ "pytest.ini": "[pytest]\naddopts = -q\n" })), PYTEST);
  assert.equal(suggestCommand(project({ "pyproject.toml": "[project]\nname = 'shop'\n" })), undefined);
});

test("Vitest, from package.json's devDependencies only", () => {
  assert.equal(suggestCommand(project({ "package.json": '{"devDependencies":{"vitest":"^5.1.2"}}' })), VITEST);
  assert.equal(suggestCommand(project({ "package.json": '{"dependencies":{"vitest":"^5.1.2"}}' })), undefined);
  assert.equal(suggestCommand(project({ "package.json": '{"devDependencies":{"vitest-mock":"1"}}' })), undefined);
});

test("pytest comes before Vitest in a folder with both", () => {
  const files = { "pytest.ini": "[pytest]\n", "package.json": '{"devDependencies":{"vitest":"5"}}' };
  assert.equal(suggestCommand(project(files)), PYTEST);
});

test("Jest gives no suggestion: jest-junit takes no report path as an argument", () => {
  assert.equal(suggestCommand(project({ "package.json": '{"devDependencies":{"jest":"30","jest-junit":"16"}}' })), undefined);
});

test("nothing to go by, or a package.json that is not JSON, gives no suggestion", () => {
  assert.equal(suggestCommand(project({})), undefined);
  assert.equal(suggestCommand(project({ "package.json": "{ not json" })), undefined);
  assert.equal(suggestCommand(project({ "package.json": '{"devDependencies":["vitest"]}' })), undefined);
});
