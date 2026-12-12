// The Invar sidebar: four views, each a tree. Plans lists every Plan under
// `.invar/plans/` with its state, and the files of its directory; Logs the
// decision log, newest first; Outputs `.invar/out/`; Settings the files the
// planner and the gate read about the project. With one workspace folder there
// is no folder level.

import * as path from "node:path";
import * as vscode from "vscode";
import { ARCHIVE, contextEntries, DECISIONS, listEntries, OUTPUTS, type Entry } from "./entries";
import { planLabel } from "./plans";
import type { Folder, Plan, Workspace } from "./workspace";

export type Section = "plans" | "logs" | "outputs" | "settings";

export type Node =
  | { kind: "folder"; folder: Folder }
  | { kind: "plan"; plan: Plan }
  | { kind: "archive"; folder: Folder }
  | { kind: "entry"; entry: Entry; newestFirst: boolean };

/** The ticket a Plan is for: as rendered, or its directory's name when it cannot be. */
export function ticketOf(plan: Plan): string {
  if (plan.outcome.kind === "render") return plan.outcome.render.ticket;
  return path.posix.basename(path.posix.dirname(plan.spec));
}

export class InvarTree implements vscode.TreeDataProvider<Node> {
  readonly onDidChangeTreeData: vscode.Event<void>;

  constructor(
    private readonly workspace: Workspace,
    private readonly section: Section,
  ) {
    this.onDidChangeTreeData = workspace.onDidChange;
  }

  getChildren(node?: Node): Node[] {
    if (node === undefined) {
      const folders = this.workspace.folders.filter((f) => this.contents(f).length > 0);
      // One folder needs no level of its own.
      if (folders.length === 1) return this.contents(folders[0]);
      return folders.map((folder) => ({ kind: "folder", folder }));
    }
    switch (node.kind) {
      case "folder":
        return this.contents(node.folder);
      case "plan":
        return entries(path.dirname(path.join(node.plan.folder.uri.fsPath, node.plan.spec)));
      case "archive":
        return entries(path.join(node.folder.folder.uri.fsPath, ARCHIVE));
      case "entry":
        return node.entry.dir ? entries(node.entry.path, node.newestFirst) : [];
    }
  }

  private contents(folder: Folder): Node[] {
    const root = folder.folder.uri.fsPath;
    switch (this.section) {
      case "plans": {
        const plans: Node[] = folder.plans.map((plan) => ({ kind: "plan", plan }));
        const archived = listEntries(path.join(root, ARCHIVE)).length > 0;
        return archived ? [...plans, { kind: "archive", folder }] : plans;
      }
      case "logs":
        return entries(path.join(root, DECISIONS), true);
      case "outputs":
        return entries(path.join(root, OUTPUTS));
      case "settings":
        return contextEntries(root).map((entry) => ({ kind: "entry", entry, newestFirst: false }));
    }
  }

  getTreeItem(node: Node): vscode.TreeItem {
    switch (node.kind) {
      case "folder": {
        const item = new vscode.TreeItem(node.folder.folder.name, vscode.TreeItemCollapsibleState.Expanded);
        item.iconPath = vscode.ThemeIcon.Folder;
        return item;
      }
      case "archive": {
        const item = new vscode.TreeItem("Archive", vscode.TreeItemCollapsibleState.Collapsed);
        item.description = "closed cycles";
        item.iconPath = new vscode.ThemeIcon("archive");
        return item;
      }
      case "plan": {
        const { plan } = node;
        const label = planLabel(plan.spec, plan.outcome);
        const item = new vscode.TreeItem(label.label, vscode.TreeItemCollapsibleState.Collapsed);
        item.description = label.description;
        item.iconPath = new vscode.ThemeIcon(label.icon);
        item.tooltip = plan.spec;
        item.contextValue = "plan";
        item.command = { command: "invar.openPreview", title: "Open Plan Preview", arguments: [node] };
        return item;
      }
      case "entry": {
        const { entry } = node;
        const uri = vscode.Uri.file(entry.path);
        const item = new vscode.TreeItem(
          uri,
          entry.dir ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.None,
        );
        item.contextValue = entry.dir ? "directory" : "file";
        if (!entry.dir) item.command = { command: "vscode.open", title: "Open", arguments: [uri] };
        return item;
      }
    }
  }
}

function entries(dir: string, newestFirst = false): Node[] {
  return listEntries(dir, newestFirst).map((entry) => ({ kind: "entry", entry, newestFirst }));
}
