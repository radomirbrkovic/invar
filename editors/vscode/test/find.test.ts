import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import {
  compareSemver,
  describeFound,
  findInvar,
  foundLine,
  INSTALL_FOR_PROJECT,
  INSTALL_FOR_USER,
  newestFirst,
  parseSemver,
  whoFound,
  type Environment,
  type Found,
} from "../src/find";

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

/** The binary found, or "none" / "bad setting". */
function binaryOf(found: Found): string {
  return found.kind === "found" ? found.binary : found.kind;
}

function launcher(installPath: string): string {
  return path.join(installPath, "bin", "invar");
}

// --- the order: setting, PATH, this folder, the user, any other --------------------

test("the setting comes first, even when invar is on PATH", () => {
  const env = environment({ "/opt/invar": true, "/usr/bin/invar": true }, { setting: "/opt/invar" });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/opt/invar", via: "setting" });
});

test("a setting that names no executable is said plainly, not passed over", () => {
  const env = environment({ "/usr/bin/invar": true }, { setting: "/opt/missing" });
  assert.deepEqual(findInvar(env), { kind: "bad setting", binary: "/opt/missing" });
});

test("then the first invar on PATH, before any installation", () => {
  const env = environment({
    "/usr/local/bin/invar": true,
    "/usr/bin/invar": true,
    [INSTALLED]: installed({ "invar@invar": [{ scope: "user", installPath: "/c/user" }] }),
    "/c/user/bin/invar": true,
  });
  assert.deepEqual(findInvar(env), { kind: "found", binary: "/usr/local/bin/invar", via: "path" });
});

test("then the installed plugin's launcher, from installed_plugins.json, with where it came from", () => {
  const installPath = "/home/dev/.claude/plugins/cache/invar/invar/0.3.0";
  const env = environment({
    [INSTALLED]: installed({
      "other@market": [{ scope: "user", installPath: "/c/other/1.0.0" }],
      "invar@invar": [{ scope: "user", installPath, version: "0.3.0" }],
    }),
    [launcher(installPath)]: true,
  });
  assert.deepEqual(findInvar(env), {
    kind: "found",
    binary: launcher(installPath),
    via: "plugin",
    plugin: { id: "invar@invar", version: "0.3.0", tier: "user", projectPath: undefined },
  });
});

/** Claude Code 2.1.309's own entries (NOTES §28): project and local carry projectPath. */
const EVERY_TIER = installed({
  "invar@invar": [
    { scope: "project", projectPath: "/work/blog", installPath: "/c/blog", version: "1.2.0" },
    { scope: "user", installPath: "/c/user", version: "1.0.0" },
    { scope: "local", installPath: "/c/here", version: "0.9.0", projectPath: "/work/shop" },
  ],
});

test("an installation for this folder comes first, local or project scope, even when older", () => {
  const env = environment({ [INSTALLED]: EVERY_TIER, "/c/blog/bin/invar": true, "/c/user/bin/invar": true, "/c/here/bin/invar": true });
  const found = findInvar(env);
  assert.equal(binaryOf(found), launcher("/c/here"));
  assert.equal(found.kind === "found" && found.via === "plugin" && found.plugin.tier, "folder");
});

test("then the user's, even when another project's is newer", () => {
  const env = environment({ [INSTALLED]: EVERY_TIER, "/c/blog/bin/invar": true, "/c/user/bin/invar": true });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/user"));
});

test("then any other project's installation, which says which project it is for", () => {
  const env = environment({ [INSTALLED]: EVERY_TIER, "/c/blog/bin/invar": true });
  const found = findInvar(env);
  assert.deepEqual(found, {
    kind: "found",
    binary: launcher("/c/blog"),
    via: "plugin",
    plugin: { id: "invar@invar", version: "1.2.0", tier: "other", projectPath: "/work/blog" },
  });
});

test("an installation for a subfolder of this one is another project's: projectPath is where it was run", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [{ scope: "project", projectPath: "/work/shop/sub", installPath: "/c/sub", version: "1.0.0" }],
    }),
    "/c/sub/bin/invar": true,
  });
  const found = findInvar(env);
  assert.equal(found.kind === "found" && found.via === "plugin" && found.plugin.tier, "other");
});

test("an installation without projectPath, not the user's, is still used as another's", () => {
  const env = environment({
    [INSTALLED]: installed({ "invar@invar": [{ scope: "project", installPath: "/c/somewhere" }] }),
    "/c/somewhere/bin/invar": true,
  });
  const found = findInvar(env);
  assert.equal(binaryOf(found), launcher("/c/somewhere"));
  assert.ok(found.kind === "found");
  assert.equal(describeFound(found), "invar (invar@invar) from an installation for another project");
});

// --- newest first --------------------------------------------------------------------

test("among other projects' installations, the newest version first", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [
        { scope: "project", projectPath: "/work/a", installPath: "/c/a", version: "1.2.0" },
        { scope: "project", projectPath: "/work/b", installPath: "/c/b", version: "1.10.0" },
        { scope: "local", projectPath: "/work/c", installPath: "/c/c", version: "1.9.3" },
      ],
    }),
    "/c/a/bin/invar": true,
    "/c/b/bin/invar": true,
    "/c/c/bin/invar": true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/b"));
});

test("within this folder's and the user's installations, the newest version first too", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [
        { scope: "user", installPath: "/c/u1", version: "1.0.0" },
        { scope: "user", installPath: "/c/u2", version: "1.1.0" },
      ],
    }),
    "/c/u1/bin/invar": true,
    "/c/u2/bin/invar": true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/u2"));
});

test("a launcher that is not executable is passed over, never an error: the next one is used", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [
        { scope: "project", projectPath: "/work/gone", installPath: "/c/gone", version: "2.0.0" },
        { scope: "project", projectPath: "/work/a", installPath: "/c/a", version: "1.0.0" },
      ],
    }),
    "/c/a/bin/invar": true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/a"));
});

test("a semver version comes before one missing or not semver; those go by lastUpdated, then the file's order", () => {
  const entry = (name: string, version: unknown, lastUpdated?: unknown) => ({
    scope: "project",
    projectPath: `/work/${name}`,
    installPath: `/c/${name}`,
    version,
    lastUpdated,
  });
  const entries = [
    entry("first-undated", "dev"),
    entry("missing", undefined, "2026-12-01T00:00:00.000Z"),
    entry("newer", "local build", "2026-12-20T00:00:00.000Z"),
    entry("number", 3, "2026-12-10T00:00:00.000Z"),
    entry("second-undated", "1.0", "not a date"),
    entry("old", "0.1.0", "2025-01-01T00:00:00.000Z"),
  ];
  const all = Object.fromEntries(entries.map((e) => [launcher(e.installPath), true as const]));
  const order: string[] = [];
  let left = [...entries];
  while (left.length > 0) {
    const files: Record<string, string | true> = { [INSTALLED]: installed({ "invar@invar": left }) };
    for (const e of left) files[launcher(e.installPath)] = all[launcher(e.installPath)];
    const found = findInvar(environment(files));
    assert.ok(found.kind === "found");
    const name = path.basename(path.dirname(path.dirname(found.binary)));
    order.push(name);
    left = left.filter((e) => e.installPath !== `/c/${name}`);
  }
  assert.deepEqual(order, ["old", "newer", "number", "missing", "first-undated", "second-undated"]);
});

test("the version rule: semver precedence, pre-releases below their release, build ignored", () => {
  const sorted = newestFirst(
    ["1.0.0-rc.1", "1.0.0", "0.9.9", "1.0.0-alpha", "1.0.0-rc.10", "1.0.0+build.5", "v1.2.0", "01.0.0"].map((version, index) => ({
      version,
      lastUpdated: undefined,
      index,
    })),
  ).map((v) => v.version);
  assert.deepEqual(sorted, ["1.0.0", "1.0.0+build.5", "1.0.0-rc.10", "1.0.0-rc.1", "1.0.0-alpha", "0.9.9", "v1.2.0", "01.0.0"]);
  assert.equal(parseSemver("v1.2.0"), undefined);
  assert.equal(parseSemver(undefined), undefined);
  const v = (text: string) => parseSemver(text)!;
  assert.ok(compareSemver(v("1.0.0-alpha.1"), v("1.0.0-alpha.beta")) < 0);
  assert.ok(compareSemver(v("1.0.0-alpha"), v("1.0.0-alpha.1")) < 0);
  assert.equal(compareSemver(v("1.2.3+a"), v("1.2.3+b")), 0);
});

test("the same version twice: the one updated last, then the file's order", () => {
  const sorted = newestFirst([
    { version: "1.0.0", lastUpdated: "2026-12-01T00:00:00.000Z", index: 0 },
    { version: "1.0.0", lastUpdated: "2026-12-05T00:00:00.000Z", index: 1 },
    { version: "1.0.0", lastUpdated: undefined, index: 2 },
    { version: "1.0.0", lastUpdated: "2026-12-05T00:00:00.000Z", index: 3 },
  ]).map((v) => v.index);
  assert.deepEqual(sorted, [1, 3, 0, 2]);
});

// --- marketplaces --------------------------------------------------------------------

test("among other projects' installations, invar@invar comes before a newer one from another marketplace", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@local-dev": [{ scope: "project", projectPath: "/work/dev", installPath: "/c/dev", version: "9.0.0" }],
      "invar@invar": [{ scope: "project", projectPath: "/work/blog", installPath: "/c/blog", version: "1.0.0" }],
    }),
    "/c/dev/bin/invar": true,
    "/c/blog/bin/invar": true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/blog"));
});

test("another marketplace's is used when invar@invar has none that runs, and is named", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@local-dev": [{ scope: "project", projectPath: "/work/dev", installPath: "/c/dev", version: "9.0.0" }],
      "invar@invar": [{ scope: "project", projectPath: "/work/blog", installPath: "/c/blog", version: "1.0.0" }],
    }),
    "/c/dev/bin/invar": true,
  });
  const found = findInvar(env);
  assert.equal(binaryOf(found), launcher("/c/dev"));
  assert.ok(found.kind === "found");
  assert.equal(describeFound(found), "invar 9.0.0 (invar@local-dev) from the installation for /work/dev");
});

test("for this folder and for the user, any marketplace counts as before", () => {
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [{ scope: "project", projectPath: "/work/blog", installPath: "/c/blog", version: "2.0.0" }],
      "invar@team": [{ scope: "user", installPath: "/c/team", version: "1.0.0" }],
    }),
    "/c/blog/bin/invar": true,
    "/c/team/bin/invar": true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher("/c/team"));
});

// --- a beta for this folder (#273) ---------------------------------------------------

/** A tester's machine: the beta from `dist-beta` for this folder, the stable elsewhere. */
const BETA_HERE = {
  scope: "project",
  projectPath: "/work/shop",
  installPath: "/home/dev/.claude/plugins/cache/invar-beta/invar/1.2.0-beta.1",
  version: "1.2.0-beta.1",
};

test("a beta installed for this folder is used, though the stable one for another project is a newer version", () => {
  const stable = "/home/dev/.claude/plugins/cache/invar/invar/1.2.0";
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [{ scope: "project", projectPath: "/work/blog", installPath: stable, version: "1.2.0" }],
      "invar@invar-beta": [BETA_HERE],
    }),
    [launcher(stable)]: true,
    [launcher(BETA_HERE.installPath)]: true,
  });
  const found = findInvar(env);
  assert.deepEqual(found, {
    kind: "found",
    binary: launcher(BETA_HERE.installPath),
    via: "plugin",
    plugin: { id: "invar@invar-beta", version: "1.2.0-beta.1", tier: "folder", projectPath: undefined },
  });
  assert.ok(found.kind === "found");
  assert.equal(describeFound(found), "invar 1.2.0-beta.1 (invar@invar-beta) from the installation for this folder");
});

test("a beta installed for this folder is used, though the stable one is installed for the user", () => {
  const stable = "/home/dev/.claude/plugins/cache/invar/invar/1.0.0";
  const env = environment({
    [INSTALLED]: installed({
      "invar@invar": [{ scope: "user", installPath: stable, version: "1.0.0" }],
      "invar@invar-beta": [BETA_HERE],
    }),
    [launcher(stable)]: true,
    [launcher(BETA_HERE.installPath)]: true,
  });
  assert.equal(binaryOf(findInvar(env)), launcher(BETA_HERE.installPath));
});

test("in another folder, the stable one for the user is used, not the beta installed for the tester's project", () => {
  const stable = "/home/dev/.claude/plugins/cache/invar/invar/1.0.0";
  const env = environment(
    {
      [INSTALLED]: installed({
        "invar@invar": [{ scope: "user", installPath: stable, version: "1.0.0" }],
        "invar@invar-beta": [BETA_HERE],
      }),
      [launcher(stable)]: true,
      [launcher(BETA_HERE.installPath)]: true,
    },
    { workspace: "/work/blog" },
  );
  assert.equal(binaryOf(findInvar(env)), launcher(stable));
});

// --- where the record is, and what it may look like ----------------------------------

test("CLAUDE_CONFIG_DIR moves where the installation is recorded", () => {
  const env = environment(
    {
      "/cfg/plugins/installed_plugins.json": installed({
        "invar@team": [{ scope: "project", projectPath: "/work/other", installPath: "/cfg/cache/invar" }],
      }),
      "/cfg/cache/invar/bin/invar": true,
      [INSTALLED]: installed({ "invar@invar": [{ scope: "user", installPath: "/c/user" }] }),
      "/c/user/bin/invar": true,
    },
    { claudeConfigDir: "/cfg" },
  );
  assert.equal(binaryOf(findInvar(env)), "/cfg/cache/invar/bin/invar");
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
  assert.equal(binaryOf(findInvar(env)), "/c/user/bin/invar");
});

test("a bump of the file's own version with the same shape still finds the plugin", () => {
  for (const version of [3, "3", undefined]) {
    const env = environment({
      [INSTALLED]: JSON.stringify({ version, plugins: { "invar@invar": [{ scope: "user", installPath: "/c/user" }] } }),
      "/c/user/bin/invar": true,
    });
    assert.equal(binaryOf(findInvar(env)), "/c/user/bin/invar", String(version));
  }
});

test("an installation made after a lookup is found by the next one: nothing is kept between them", () => {
  const files: Record<string, string | true> = {};
  const env = environment(files);
  assert.deepEqual(findInvar(env), { kind: "none" });
  files[INSTALLED] = installed({ "invar@invar": [{ scope: "user", installPath: "/c/user", version: "1.2.0" }] });
  files["/c/user/bin/invar"] = true;
  assert.equal(binaryOf(findInvar(env)), "/c/user/bin/invar");
});

// --- saying which one ----------------------------------------------------------------

test("which invar it is, as the Output channel, the tooltip and the messages say it", () => {
  const other: Found = {
    kind: "found",
    binary: "/c/blog/bin/invar",
    via: "plugin",
    plugin: { id: "invar@invar", version: "1.2.0", tier: "other", projectPath: "/home/rade/shop" },
  };
  assert.equal(describeFound(other), "invar 1.2.0 (invar@invar) from the installation for /home/rade/shop");
  assert.equal(foundLine(other), "invar 1.2.0 (invar@invar) from the installation for /home/rade/shop: /c/blog/bin/invar");
  assert.equal(whoFound(other), "invar 1.2.0 (invar@invar) from the installation for /home/rade/shop (/c/blog/bin/invar)");

  const folder: Found = { ...other, plugin: { ...other.plugin, tier: "folder", projectPath: undefined } };
  assert.equal(describeFound(folder), "invar 1.2.0 (invar@invar) from the installation for this folder");
  const user: Found = { ...other, plugin: { ...other.plugin, tier: "user", projectPath: undefined } };
  assert.equal(describeFound(user), "invar 1.2.0 (invar@invar) from your user installation");

  assert.equal(foundLine({ kind: "found", binary: "/usr/bin/invar", via: "path" }), "invar on PATH: /usr/bin/invar");
  assert.equal(whoFound({ kind: "found", binary: "/usr/bin/invar", via: "path" }), "/usr/bin/invar");
  assert.equal(foundLine({ kind: "found", binary: "/opt/invar", via: "setting" }), "invar from the setting invar.path: /opt/invar");
  assert.equal(foundLine({ kind: "none" }), undefined);
});

// --- the install commands are INSTALL's --------------------------------------------

test("the commands the extension copies are docs/INSTALL.md's, line for line", () => {
  const install = readFileSync(path.join("..", "..", "docs", "INSTALL.md"), "utf8");
  for (const commands of [INSTALL_FOR_PROJECT, INSTALL_FOR_USER]) {
    assert.ok(install.includes("```bash\n" + commands + "\n```"), commands);
  }
  assert.match(INSTALL_FOR_PROJECT, /--scope project\nclaude .* --scope project$/);
  assert.doesNotMatch(INSTALL_FOR_USER, /--scope/);
});
