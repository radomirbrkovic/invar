// Refreshing when a file under `.invar/`, a context file, a file an open preview
// lists, or a report changes. A burst of changes, such as a save that writes
// several files, refreshes once. Only a change under `.invar/plans/` or
// `.invar/tests/`, or of `invar.yaml`, renders the Plans and lists the test plans
// again; any other change under `.invar/` only lists the files again.

import * as path from "node:path";
import * as vscode from "vscode";
import { CONTEXT } from "./entries";
import { PLANS } from "./plans";
import type { Previews } from "./preview";
import { globEscape, watchedDirs, watchedFiles, type Shown } from "./watched";
import { results, testResults, TESTS, type Workspace } from "./workspace";

const SETTLE_MS = 300;

export class Watcher implements vscode.Disposable {
  private plans: vscode.FileSystemWatcher[] = [];
  private readonly files = new Map<string, vscode.FileSystemWatcher>();
  private readonly dirs = new Map<string, vscode.FileSystemWatcher>();
  private readonly subscriptions: vscode.Disposable[];
  private timer: ReturnType<typeof setTimeout> | undefined;
  private plansChanged = false;
  private filesChanged = false;
  private previewsChanged = false;

  constructor(
    private readonly workspace: Workspace,
    private readonly previews: Previews,
  ) {
    this.watchPlans();
    this.subscriptions = [
      vscode.workspace.onDidChangeWorkspaceFolders(() => this.watchPlans()),
      previews.onDidChange(() => this.watchFiles()),
    ];
  }

  private watchPlans(): void {
    for (const w of this.plans) w.dispose();
    const plans = `${PLANS}/`;
    const tests = `${TESTS}/`;
    const patterns = [".invar/**", `{${CONTEXT.filter((f) => !f.startsWith(".invar/")).join(",")}}`];
    this.plans = (vscode.workspace.workspaceFolders ?? []).flatMap((folder) =>
      patterns.map((pattern) => {
        const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(folder, pattern));
        const changed = (uri: vscode.Uri) => {
          const file = path.relative(folder.uri.fsPath, uri.fsPath).split(path.sep).join("/");
          // `.invar/` itself appearing or going can add or remove the folder.
          const rendered =
            file.startsWith(plans) ||
            file === PLANS ||
            file.startsWith(tests) ||
            file === TESTS ||
            file === ".invar" ||
            file === "invar.yaml";
          if (rendered) this.schedule(true);
          else this.scheduleFiles();
        };
        watcher.onDidCreate(changed);
        watcher.onDidChange(changed);
        watcher.onDidDelete(changed);
        return watcher;
      }),
    );
  }

  /** Watches what the open previews list now, and stops watching what they no longer do. */
  private watchFiles(): void {
    const shown: Shown[] = this.previews.all().map((p) => ({
      folder: p.folder.uri.fsPath,
      render: p.outcome?.kind === "render" ? p.outcome.render : undefined,
      testPlan: p.testPlan?.kind === "read" ? p.testPlan.value : undefined,
      reports: p.target.kind === "testPlan" ? testResults(p.folder) : results(p.folder),
    }));
    this.watchDirs(new Set(watchedDirs(shown)));
    const wanted = new Set(watchedFiles(shown));
    for (const [file, watcher] of this.files) {
      if (!wanted.has(file)) {
        watcher.dispose();
        this.files.delete(file);
      }
    }
    for (const file of wanted) {
      if (this.files.has(file)) continue;
      const pattern = new vscode.RelativePattern(vscode.Uri.file(path.dirname(file)), globEscape(path.basename(file)));
      const watcher = vscode.workspace.createFileSystemWatcher(pattern);
      const changed = () => this.schedule(false);
      watcher.onDidCreate(changed);
      watcher.onDidChange(changed);
      watcher.onDidDelete(changed);
      this.files.set(file, watcher);
    }
  }

  /** A test plan's `tests_dir`, whole: a test written there renders its previews again. */
  private watchDirs(wanted: Set<string>): void {
    for (const [dir, watcher] of this.dirs) {
      if (!wanted.has(dir)) {
        watcher.dispose();
        this.dirs.delete(dir);
      }
    }
    for (const dir of wanted) {
      if (this.dirs.has(dir)) continue;
      const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(dir), "**"));
      const changed = () => this.schedule(false);
      watcher.onDidCreate(changed);
      watcher.onDidChange(changed);
      watcher.onDidDelete(changed);
      this.dirs.set(dir, watcher);
    }
  }

  /** Another file under `.invar/` or a context file: the views list again, and nothing is rendered. */
  private scheduleFiles(): void {
    this.filesChanged = true;
    this.arm();
  }

  /** A Plan changing refreshes the tree too; a test or a report only the previews. */
  private schedule(plans: boolean): void {
    this.plansChanged ||= plans;
    this.previewsChanged = true;
    this.arm();
  }

  private arm(): void {
    if (this.timer !== undefined) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      const refreshTree = this.plansChanged;
      const refreshPreviews = this.previewsChanged;
      const listFiles = this.filesChanged;
      this.timer = undefined;
      this.plansChanged = false;
      this.previewsChanged = false;
      this.filesChanged = false;
      if (refreshTree) void this.workspace.refresh();
      else if (listFiles) this.workspace.filesChanged();
      if (refreshPreviews) void this.previews.refresh();
    }, SETTLE_MS);
  }

  dispose(): void {
    if (this.timer !== undefined) clearTimeout(this.timer);
    for (const w of [...this.plans, ...this.files.values(), ...this.dirs.values(), ...this.subscriptions]) w.dispose();
  }
}
