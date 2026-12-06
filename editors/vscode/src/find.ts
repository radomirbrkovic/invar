// Finding the `invar` binary, in the order #182 decides: the setting
// `invar.path`, then `invar` on PATH, then the binary of the Invar plugin
// installed in Claude Code. Kept apart from `vscode` and from the file system,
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

export type Found =
  | { kind: "found"; binary: string; via: "setting" | "path" | "plugin" }
  /** `invar.path` is set to something that is not an executable file. */
  | { kind: "bad setting"; binary: string }
  | { kind: "none" };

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
  if (plugin !== undefined) return { kind: "found", binary: plugin, via: "plugin" };
  return { kind: "none" };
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
  scope: string;
  installPath: string;
  projectPath: string | undefined;
}

/**
 * The plugin's launcher, `bin/invar` under the directory Claude Code installed
 * it in, as Claude Code records it in `plugins/installed_plugins.json`
 * (plugin/NOTES.md §28). An installation for this workspace comes before one
 * for the user. The launcher picks the platform's binary itself.
 *
 * The file is Claude Code's own, not a contract: a missing file, or any shape
 * but the one NOTES records, means "not found", never an error.
 */
function pluginBinary(env: Environment): string | undefined {
  const config = env.claudeConfigDir ?? path.join(env.home, ".claude");
  const text = env.readFile(path.join(config, "plugins", "installed_plugins.json"));
  if (text === undefined) return undefined;
  const installations = invarInstallations(text);
  const forWorkspace = installations.filter(
    (i) => i.scope !== "user" && i.projectPath !== undefined && samePath(i.projectPath, env.workspace),
  );
  const forUser = installations.filter((i) => i.scope === "user");
  for (const installation of [...forWorkspace, ...forUser]) {
    const binary = path.join(installation.installPath, "bin", "invar");
    if (env.isExecutable(binary)) return binary;
  }
  return undefined;
}

/**
 * The installations of `invar@<marketplace>` in the shape checked on Claude
 * Code 2.1.309: `{"version": 2, "plugins": {"<id>": [{"scope", "installPath", …}]}}`.
 * `version` is not read: a bump alone, with the same shape, still finds the
 * plugin. Anything else gives none; an entry of another shape is skipped.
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
      const projectPath = typeof entry.projectPath === "string" ? entry.projectPath : undefined;
      found.push({ scope: entry.scope, installPath: entry.installPath, projectPath });
    }
  }
  return found;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function samePath(a: string, b: string): boolean {
  return path.resolve(a) === path.resolve(b);
}
