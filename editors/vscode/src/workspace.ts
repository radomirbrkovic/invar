// The Plans of the open workspace folders, each with what invar rendered for
// it. The tree and the preview read from here; nothing here reads a Plan.

import { accessSync, constants, readFileSync, statSync } from "node:fs";
import { homedir } from "node:os";
import * as path from "node:path";
import * as vscode from "vscode";
import { runContextSize, type SizeOutcome } from "./contextSize";
import { usesInvar } from "./entries";
import { findInvar, foundLine, whoFound, type Environment, type Found } from "./find";
import { listPlans } from "./plans";
import { runRender, type Outcome } from "./run";
import { notShown, runTestPlanList } from "./runTestPlans";
import { showsTestPlans } from "./testPlans";
import { TESTS } from "./watched";
import type { TestPlanList } from "./testPlanRender";

export interface Plan {
  folder: vscode.WorkspaceFolder;
  /** Its `spec.md`, relative to the folder, with `/`. */
  spec: string;
  /** Rendered without reports: the tree shows the state, which needs none. */
  outcome: Outcome;
}

/** What the Plans view shows of a folder's test plans (test-plan-render.md §8). */
export type TestPlans =
  /** Not a test repository: no group. */
  | { kind: "hidden" }
  | { kind: "list"; list: TestPlanList }
  /** The group, with one line instead of its test plans: invar must be updated, or failed. */
  | { kind: "message"; title: string; detail: string };

export interface Folder {
  folder: vscode.WorkspaceFolder;
  found: Found;
  plans: Plan[];
  testPlans: TestPlans;
  /** What `invar context size --json` said; absent when invar was not found. */
  context?: SizeOutcome;
}

export { TESTS };

function hasTestsDir(root: string): boolean {
  try {
    return statSync(path.join(root, TESTS)).isDirectory();
  } catch {
    return false;
  }
}

export const INSTALL = "https://github.com/radomirbrkovic/invar/blob/main/docs/INSTALL.md#optional-the-plan-preview-in-vs-code";

function environment(folder: vscode.WorkspaceFolder): Environment {
  return {
    setting: vscode.workspace.getConfiguration("invar").get<string>("path", ""),
    pathVariable: process.env.PATH,
    platform: process.platform,
    home: homedir(),
    claudeConfigDir: process.env.CLAUDE_CONFIG_DIR,
    workspace: folder.uri.fsPath,
    isExecutable: (file) => {
      try {
        accessSync(file, constants.X_OK);
        return statSync(file).isFile();
      } catch {
        return false;
      }
    },
    readFile: (file) => {
      try {
        return readFileSync(file, "utf8");
      } catch {
        return undefined;
      }
    },
  };
}

/** The reports of `invar.testResults` for a folder: the test plans' own, apart from `invar.results`. */
export function testResults(folder: vscode.WorkspaceFolder): string[] {
  return vscode.workspace.getConfiguration("invar", folder.uri).get<string[]>("testResults", []);
}

/** The reports of `invar.results` for a folder, as written, relative to it. */
export function results(folder: vscode.WorkspaceFolder): string[] {
  return vscode.workspace.getConfiguration("invar", folder.uri).get<string[]>("results", []);
}

export class Workspace implements vscode.Disposable {
  private readonly changed = new vscode.EventEmitter<void>();
  readonly onDidChange = this.changed.event;
  /** The folders that use Invar (have Plans, `.invar/` or `invar.yaml`), in workspace order. */
  folders: Folder[] = [];
  private generation = 0;
  private lastBadSetting: string | undefined;
  /** What the Output channel last said each folder's invar is, by folder URI. */
  private readonly announced = new Map<string, string>();

  /** `log` is the Output channel's: one line when a folder's invar changes. */
  constructor(private readonly log: (line: string) => void = () => {}) {}

  /** The workspace folders that do not use Invar: neither `.invar/` nor `invar.yaml`. */
  uninitialized(): vscode.WorkspaceFolder[] {
    return (vscode.workspace.workspaceFolders ?? []).filter((f) => !usesInvar(f.uri.fsPath));
  }

  find(folder: vscode.WorkspaceFolder): Found {
    return findInvar(environment(folder));
  }

  async refresh(): Promise<void> {
    const generation = ++this.generation;
    const all = vscode.workspace.workspaceFolders ?? [];
    const loaded = await Promise.all(all.map((f) => this.load(f)));
    if (generation !== this.generation) return;
    this.folders = loaded.filter((f): f is Folder => f !== undefined);
    // Every folder without Invar: the views show one welcome with Initialize Invar.
    // Only some: the views show the others, and Initialize Invar is in the title.
    await vscode.commands.executeCommand("setContext", "invar.uninitialized", all.length > 0 && this.folders.length === 0);
    await vscode.commands.executeCommand("setContext", "invar.canInitialize", this.folders.length < all.length);
    await vscode.commands.executeCommand(
      "setContext",
      "invar.hasTestPlans",
      this.folders.some((f) => f.testPlans.kind !== "hidden"),
    );
    // Only a folder with Plans needs the binary: the other views list files.
    const missing = this.folders.find(
      (f) => f.found.kind !== "found" && (listPlans(f.folder.uri.fsPath).length > 0 || hasTestsDir(f.folder.uri.fsPath)),
    );
    await vscode.commands.executeCommand("setContext", "invar.notFound", missing !== undefined);
    this.warnBadSetting(missing?.found);
    this.announce();
    this.changed.fire();
  }

  private async load(folder: vscode.WorkspaceFolder): Promise<Folder | undefined> {
    const specs = listPlans(folder.uri.fsPath);
    if (specs.length === 0 && !usesInvar(folder.uri.fsPath)) return undefined;
    const found = this.find(folder);
    if (found.kind !== "found") return { folder, found, plans: [], testPlans: { kind: "hidden" } };
    const [plans, testPlans, context] = await Promise.all([
      Promise.all(
        specs.map(async (spec) => ({ folder, spec, outcome: await runRender(found.binary, folder.uri.fsPath, spec, []) })),
      ),
      this.loadTestPlans(found, folder.uri.fsPath),
      runContextSize(found.binary, folder.uri.fsPath),
    ]);
    return { folder, found, plans, testPlans, context };
  }

  /**
   * A context file changed: only the sizes are asked again, for every folder, and no
   * Plan is rendered.
   */
  async refreshContext(): Promise<void> {
    const generation = this.generation;
    const sized = await Promise.all(
      this.folders.map((f) => (f.found.kind === "found" ? runContextSize(f.found.binary, f.folder.uri.fsPath) : Promise.resolve(undefined))),
    );
    // A full refresh started meanwhile has newer sizes.
    if (generation !== this.generation) return;
    this.folders = this.folders.map((f, i) => ({ ...f, context: sized[i] }));
    this.changed.fire();
  }

  /**
   * The folder's test plans, as `invar test-plan list --json` says. When it cannot
   * say, the group shows why only in a folder that has `.invar/tests/`: in any other,
   * an invar too old for Test plans is not a problem.
   */
  private async loadTestPlans(found: Extract<Found, { kind: "found" }>, root: string): Promise<TestPlans> {
    const outcome = await runTestPlanList(found.binary, root);
    if (outcome.kind === "read") {
      return showsTestPlans(outcome.value) ? { kind: "list", list: outcome.value } : { kind: "hidden" };
    }
    if (!hasTestsDir(root)) return { kind: "hidden" };
    return { kind: "message", ...notShown(outcome, whoFound(found)) };
  }

  /**
   * Says in the Output channel which invar each folder uses: once, and again only
   * when it changes, never at every refresh.
   */
  private announce(): void {
    for (const f of this.folders) {
      const line = foundLine(f.found);
      const key = f.folder.uri.toString();
      if (line === undefined || this.announced.get(key) === line) continue;
      this.announced.set(key, line);
      this.log(`${f.folder.name}: ${line}`);
    }
  }

  /** Says once, not at every refresh, that `invar.path` names nothing to run. */
  private warnBadSetting(found: Found | undefined): void {
    const bad = found?.kind === "bad setting" ? found.binary : undefined;
    if (bad !== undefined && bad !== this.lastBadSetting) {
      void vscode.window.showWarningMessage(`invar.path is set to ${bad}, which is not an executable file.`);
    }
    this.lastBadSetting = bad;
  }

  /** Tells the views that a file they list changed, without rendering any Plan again. */
  filesChanged(): void {
    this.changed.fire();
  }

  dispose(): void {
    this.changed.dispose();
  }
}
