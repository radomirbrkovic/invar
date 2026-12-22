// Finding the `invar` binary, in the order #182 and #247 decide: the setting
// `invar.path`, then `invar` on PATH, then the binary of the Invar plugin
// installed in Claude Code: for this folder, for the user, then for any other
// project. Kept apart from `vscode` and from the file system,
// so that each step can be tested.

import * as path from "node:path";

export interface Environment {
  /** The setting `invar.path`; "" when not set. */
  setting: string;
  /** The PATH the extension host runs with. */
  pathVariable: string | undefined;
  platform: NodeJS.Platform;
  home: string;
  /** `CLAUDE_CONFIG_DIR`, which moves Claude Code's `~/.claude`. */
  claudeConfigDir: string | undefined;
  /** The workspace folder invar will run in. */
  workspace: string;
  isExecutable(file: string): boolean;
  /** A file's text, or undefined when it cannot be read. */
  readFile(file: string): string | undefined;
}

/** Which installation of the plugin a binary came from, for saying so. */
export interface PluginSource {
  /** `invar@<marketplace>`. */
  id: string;
  /** As `installed_plugins.json` records it; undefined when it records none. */
  version: string | undefined;
  /** This folder's installation, the user's, or another project's (step 5). */
  tier: "folder" | "user" | "other";
  /** The project another project's installation is for, when it says. */
  projectPath: string | undefined;
}

export type Found =
  | { kind: "found"; binary: string; via: "setting" }
  | { kind: "found"; binary: string; via: "path" }
  | { kind: "found"; binary: string; via: "plugin"; plugin: PluginSource }
  /** `invar.path` is set to something that is not an executable file. */
  | { kind: "bad setting"; binary: string }
  | { kind: "none" };

/** The marketplace that publishes Invar: first among other projects' installations. */
export const PUBLISHED = "invar@invar";

/**
 * The two ways to install the plugin, as `docs/INSTALL.md` gives them (a test holds
 * them to it): for this folder, shared with the team through the repository, and for
 * every folder on this machine. Two lines each: run one, then the other.
 */
export const INSTALL_FOR_PROJECT =
  "claude plugin marketplace add radomirbrkovic/invar#dist --scope project\nclaude plugin install invar@invar --scope project";
export const INSTALL_FOR_USER = "claude plugin marketplace add radomirbrkovic/invar#dist\nclaude plugin install invar@invar";

/** What every "not found" says: the three places looked in. */
export const NOT_FOUND =
  "invar was not found: not in the setting invar.path, not on PATH, and not in any Claude Code installation of the Invar plugin.";

/** And the two ways to install it. */
export const HOW_TO_INSTALL =
  "Install the plugin for this folder, shared with your team through the repository (--scope project), " +
  "or for every folder on this machine (the user scope). Each takes two commands, run in this folder: run both.";

/** Both pairs of commands, as the preview shows them, ready to paste. */
export const INSTALL_COMMANDS =
  `# for this folder, shared through the repository\n${INSTALL_FOR_PROJECT}\n\n` +
  `# for every folder on this machine\n${INSTALL_FOR_USER}`;

export function findInvar(env: Environment): Found {
  if (env.setting.trim() !== "") {
    const binary = env.setting.trim();
    return env.isExecutable(binary)
      ? { kind: "found", binary, via: "setting" }
      : { kind: "bad setting", binary };
  }
  const onPath = searchPath(env);
  if (onPath !== undefined) return { kind: "found", binary: onPath, via: "path" };
  const plugin = pluginBinary(env);
  if (plugin !== undefined) return { kind: "found", binary: plugin.binary, via: "plugin", plugin: plugin.source };
  return { kind: "none" };
}

/**
 * Where the binary came from, without its path: `invar 1.0.0 (invar@invar) from the
 * installation for /home/rade/shop`. The Output channel, the Settings view and the
 * "outdated" messages say it.
 */
export function describeFound(found: Extract<Found, { kind: "found" }>): string {
  if (found.via === "setting") return "invar from the setting invar.path";
  if (found.via === "path") return "invar on PATH";
  const { id, version } = found.plugin;
  const name = version === undefined ? `invar (${id})` : `invar ${version} (${id})`;
  return `${name} ${installationOf(found.plugin)}`;
}

/** `from the installation for /home/rade/shop`, and the like. */
export function installationOf(source: PluginSource): string {
  switch (source.tier) {
    case "folder":
      return "from the installation for this folder";
    case "user":
      return "from your user installation";
    case "other":
      break;
  }
  return source.projectPath === undefined
    ? "from an installation for another project"
    : `from the installation for ${source.projectPath}`;
}

/** The Output channel's line, and the Settings view's tooltip: where invar came from, and its path. */
export function foundLine(found: Found): string | undefined {
  return found.kind === "found" ? `${describeFound(found)}: ${found.binary}` : undefined;
}

/**
 * The binary, as a message about it names it: its path, and for the plugin's,
 * which installation it is, so that an old one can be told apart.
 */
export function whoFound(found: Extract<Found, { kind: "found" }>): string {
  return found.via === "plugin" ? `${describeFound(found)} (${found.binary})` : found.binary;
}

function searchPath(env: Environment): string | undefined {
  const delimiter = env.platform === "win32" ? ";" : ":";
  const names = env.platform === "win32" ? ["invar.exe", "invar"] : ["invar"];
  for (const dir of (env.pathVariable ?? "").split(delimiter)) {
    if (dir === "") continue;
    for (const name of names) {
      const candidate = path.join(dir, name);
      if (env.isExecutable(candidate)) return candidate;
    }
  }
  return undefined;
}

interface Installation {
  id: string;
  scope: string;
  installPath: string;
  projectPath: string | undefined;
  version: string | undefined;
  lastUpdated: string | undefined;
  /** Its place in the file, the last tie-break. */
  index: number;
}

/**
 * The plugin's launcher, `bin/invar` under the directory Claude Code installed
 * it in, as Claude Code records it in `plugins/installed_plugins.json`
 * (plugin/NOTES.md §28). In order: an installation for this workspace, one for
 * the user, then any other, `invar@invar` before other marketplaces; within
 * each, the newest version first. The launcher picks the platform's binary
 * itself. One whose launcher is not executable is passed over.
 *
 * The file is Claude Code's own, not a contract: a missing file, or any shape
 * but the one NOTES records, means "not found", never an error.
 */
function pluginBinary(env: Environment): { binary: string; source: PluginSource } | undefined {
  const config = env.claudeConfigDir ?? path.join(env.home, ".claude");
  const text = env.readFile(path.join(config, "plugins", "installed_plugins.json"));
  if (text === undefined) return undefined;
  const installations = invarInstallations(text);
  const forFolder = (i: Installation) => i.scope !== "user" && i.projectPath !== undefined && samePath(i.projectPath, env.workspace);
  const tiers: [PluginSource["tier"], Installation[]][] = [
    ["folder", newestFirst(installations.filter(forFolder))],
    ["user", newestFirst(installations.filter((i) => i.scope === "user"))],
    [
      "other",
      [
        ...newestFirst(installations.filter((i) => !forFolder(i) && i.scope !== "user" && i.id === PUBLISHED)),
        ...newestFirst(installations.filter((i) => !forFolder(i) && i.scope !== "user" && i.id !== PUBLISHED)),
      ],
    ],
  ];
  for (const [tier, list] of tiers) {
    for (const installation of list) {
      const binary = path.join(installation.installPath, "bin", "invar");
      if (!env.isExecutable(binary)) continue;
      const projectPath = tier === "other" ? installation.projectPath : undefined;
      return { binary, source: { id: installation.id, version: installation.version, tier, projectPath } };
    }
  }
  return undefined;
}

/**
 * Newest first: a semver `version` above any that is not one, higher first;
 * then the latest `lastUpdated`, one that is no date last; then the file's order.
 */
export function newestFirst<T extends { version: string | undefined; lastUpdated: string | undefined; index: number }>(
  list: readonly T[],
): T[] {
  return [...list].sort((a, b) => {
    const va = parseSemver(a.version);
    const vb = parseSemver(b.version);
    if (va !== undefined && vb === undefined) return -1;
    if (va === undefined && vb !== undefined) return 1;
    if (va !== undefined && vb !== undefined) {
      const byVersion = compareSemver(vb, va);
      if (byVersion !== 0) return byVersion;
    }
    const byDate = timeOf(b.lastUpdated) - timeOf(a.lastUpdated);
    if (byDate !== 0) return byDate;
    return a.index - b.index;
  });
}

interface Semver {
  core: [number, number, number];
  /** Its pre-release identifiers; empty for a release. */
  pre: string[];
}

/** `MAJOR.MINOR.PATCH`, with an optional `-pre-release` and `+build`; undefined for anything else. */
export function parseSemver(text: string | undefined): Semver | undefined {
  if (text === undefined) return undefined;
  const match = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(
    text.trim(),
  );
  if (match === null) return undefined;
  return { core: [Number(match[1]), Number(match[2]), Number(match[3])], pre: match[4] === undefined ? [] : match[4].split(".") };
}

/** Semver precedence: negative when `a` is lower. */
export function compareSemver(a: Semver, b: Semver): number {
  for (let i = 0; i < 3; i++) if (a.core[i] !== b.core[i]) return a.core[i] - b.core[i];
  // A release is above its pre-releases.
  if (a.pre.length === 0 || b.pre.length === 0) return b.pre.length - a.pre.length;
  for (let i = 0; i < Math.min(a.pre.length, b.pre.length); i++) {
    const x = a.pre[i];
    const y = b.pre[i];
    if (x === y) continue;
    const xn = /^\d+$/.test(x);
    const yn = /^\d+$/.test(y);
    if (xn && yn) return Number(x) - Number(y);
    if (xn !== yn) return xn ? -1 : 1;
    return x < y ? -1 : 1;
  }
  return a.pre.length - b.pre.length;
}

function timeOf(date: string | undefined): number {
  const time = date === undefined ? NaN : Date.parse(date);
  return Number.isNaN(time) ? -Infinity : time;
}

/**
 * The installations of `invar@<marketplace>` in the shape checked on Claude
 * Code 2.1.309: `{"version": 2, "plugins": {"<id>": [{"scope", "installPath", …}]}}`,
 * with `projectPath` on a `project` or `local` one. The file's own `version` is
 * not read: a bump alone, with the same shape, still finds the plugin. Anything
 * else gives none; an entry of another shape is skipped.
 */
function invarInstallations(text: string): Installation[] {
  let document: unknown;
  try {
    document = JSON.parse(text);
  } catch {
    return [];
  }
  if (!isObject(document) || !isObject(document.plugins)) return [];
  const found: Installation[] = [];
  for (const [id, list] of Object.entries(document.plugins)) {
    if (!id.startsWith("invar@") || !Array.isArray(list)) continue;
    for (const entry of list as unknown[]) {
      if (!isObject(entry) || typeof entry.scope !== "string" || typeof entry.installPath !== "string") continue;
      found.push({
        id,
        scope: entry.scope,
        installPath: entry.installPath,
        projectPath: stringOr(entry.projectPath),
        version: stringOr(entry.version),
        lastUpdated: stringOr(entry.lastUpdated),
        index: found.length,
      });
    }
  }
  return found;
}

function stringOr(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function samePath(a: string, b: string): boolean {
  return path.resolve(a) === path.resolve(b);
}
