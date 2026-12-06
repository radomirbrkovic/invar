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
  scope?: string;
  installPath?: string;
  projectPath?: string;
}

/**
 * The plugin's launcher, `bin/invar` under the directory Claude Code installed
 * it in, as Claude Code records it in `plugins/installed_plugins.json`
 * (plugin/NOTES.md §6). An installation for this workspace comes before one
 * for the user. The launcher picks the platform's binary itself.
 */
function pluginBinary(env: Environment): string | undefined {
  const config = env.claudeConfigDir ?? path.join(env.home, ".claude");
  const text = env.readFile(path.join(config, "plugins", "installed_plugins.json"));
  if (text === undefined) return undefined;
  let plugins: Record<string, Installation[]>;
  try {
    plugins = (JSON.parse(text) as { plugins?: Record<string, Installation[]> }).plugins ?? {};
  } catch {
    return undefined;
  }
  const installations = Object.entries(plugins)
    .filter(([id, list]) => id.startsWith("invar@") && Array.isArray(list))
    .flatMap(([, list]) => list);
  const forWorkspace = installations.filter(
    (i) => i.scope !== "user" && i.projectPath !== undefined && samePath(i.projectPath, env.workspace),
  );
  const forUser = installations.filter((i) => i.scope === "user");
  for (const installation of [...forWorkspace, ...forUser]) {
    if (typeof installation.installPath !== "string") continue;
    const binary = path.join(installation.installPath, "bin", "invar");
    if (env.isExecutable(binary)) return binary;
  }
  return undefined;
}

function samePath(a: string, b: string): boolean {
  return path.resolve(a) === path.resolve(b);
}
