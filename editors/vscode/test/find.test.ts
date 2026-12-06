import assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";
import { findInvar, type Environment } from "../src/find";

function environment(files: Record<string, string | true>, overrides: Partial<Environment> = {}): Environment {
  return {
    setting: "",
    pathVariable: "/usr/local/bin:/usr/bin",
    platform: "linux",
    home: "/home/dev",
    claudeConfigDir: undefined,
    workspace: "/work/shop",
    isExecutable: (file) => files[file] === true,
    readFile: (file) => {
      const text = files[file];
      return typeof text === "string" ? text : undefined;
    },
    ...overrides,
  };
}

const INSTALLED = "/home/dev/.claude/plugins/installed_plugins.json";

function installed(plugins: Record<string, unknown[]>): string {
  return JSON.stringify({ version: 2, plugins });
}

test("the setting comes first, even when invar is on PATH", () => {
  const env = environment({ "/opt/invar": true, "/usr/bin/invar": true }, { setting: "/opt/invar" });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/opt/invar", via: "setting" });
});

test("a setting that names no executable is said plainly, not passed over", () => {
  const env = environment({ "/usr/bin/invar": true }, { setting: "/opt/missing" });
  assert.deepEqual(findInvar(env), { kind: "bad setting", binary: "/opt/missing" });
});

test("then the first invar on PATH", () => {
  const env = environment({ "/usr/local/bin/invar": true, "/usr/bin/invar": true });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/usr/local/bin/invar", via: "path" });
});

test("then the installed plugin's launcher, from installed_plugins.json", () => {
  const env = environment({
    [INSTALLED]: installed({
      "other@market": [{ scope: "user", installPath: "/c/other/1.0.0" }],
      "invar@invar": [{ scope: "user", installPath: "/home/dev/.claude/plugins/cache/invar/invar/0.3.0" }],
    }),
    "/home/dev/.claude/plugins/cache/invar/invar/0.3.0/bin/invar": true,
  });
  assert.deepEqual(findInvar(env), {
    kind: "found",
    binary: path.join("/home/dev/.claude/plugins/cache/invar/invar/0.3.0", "bin", "invar"),
    via: "plugin",
  });
});

test("an installation for this workspace comes before the user's", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [
        { scope: "user", installPath: "/c/user" },
        { scope: "project", installPath: "/c/elsewhere", projectPath: "/work/other" },
        { scope: "project", installPath: "/c/here", projectPath: "/work/shop" },
      ],
    }),
    "/c/user/bin/invar": true,
    "/c/elsewhere/bin/invar": true,
    "/c/here/bin/invar": true,
  });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/c/here/bin/invar", via: "plugin" });
});

test("another project's installation is not used", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [{ scope: "project", installPath: "/c/elsewhere", projectPath: "/work/other" }],
    }),
    "/c/elsewhere/bin/invar": true,
  });
  assert.deepEqual(findInvar(env), { kind: "none" });
});

test("CLAUDE_CONFIG_DIR moves where the installation is recorded", () => {
  const env = environment(
    {
      "/cfg/plugins/installed_plugins.json": installed({
        "invar@team": [{ scope: "user", installPath: "/cfg/cache/invar" }],
      }),
      "/cfg/cache/invar/bin/invar": true,
    },
    { claudeConfigDir: "/cfg" },
  );
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/cfg/cache/invar/bin/invar", via: "plugin" });
});

test("an installation whose launcher is gone, or an unreadable file, finds nothing", () => {
  assert.deepEqual(
    findInvar(environment({ [INSTALLED]: installed({ "invar@invar": [{ scope: "user", installPath: "/gone" }] }) })),
    { kind: "none" },
  );
  assert.deepEqual(findInvar(environment({ [INSTALLED]: "{ not json" })), { kind: "none" });
  assert.deepEqual(findInvar(environment({})), { kind: "none" });
});

test("installed_plugins.json of another shape is 'not found', never an error", () => {
  const valid = { "invar@invar": [{ scope: "user", installPath: "/c/user" }] };
  const shapes = [
    "",
    "null",
    "[]",
    '"plugins"',
    JSON.stringify({ version: 2 }),
    JSON.stringify({ version: 2, installed: valid }),
    JSON.stringify({ version: 3, plugins: [valid] }),
    JSON.stringify({ version: 2, plugins: [] }),
    JSON.stringify({ version: 2, plugins: { "invar@invar": "/c/user" } }),
    JSON.stringify({ version: 2, plugins: { "invar@invar": { scope: "user", installPath: "/c/user" } } }),
    JSON.stringify({
      version: 2,
      plugins: { "invar@invar": [null, 3, "x", [], { scope: "user" }, { scope: "user", installPath: 5 }, { installPath: "/c/user" }] },
    }),
  ];
  for (const text of shapes) {
    const env = environment({ [INSTALLED]: text, "/c/user/bin/invar": true });
    assert.deepEqual(findInvar(env), { kind: "none" }, text);
  }
});

test("an entry of another shape is skipped, and a good one after it is used", () => {
  const env = environment({
    [INSTALLED]: JSON.stringify({
      version: 2,
      plugins: { "invar@invar": [null, { scope: "user", installPath: 5 }, { scope: "user", installPath: "/c/user" }] },
    }),
    "/c/user/bin/invar": true,
  });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/c/user/bin/invar", via: "plugin" });
});

test("a version bump with the same shape still finds the plugin", () => {
  for (const version of [3, "3", undefined]) {
    const env = environment({
      [INSTALLED]: JSON.stringify({ version, plugins: { "invar@invar": [{ scope: "user", installPath: "/c/user" }] } }),
      "/c/user/bin/invar": true,
    });
    assert.deepEqual(findInvar(env), { kind: "found", binary: "/c/user/bin/invar", via: "plugin" }, String(version));
  }
});
