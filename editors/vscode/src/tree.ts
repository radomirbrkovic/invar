// The Invar sidebar: four views, each a tree. Plans lists every Plan under
// `.invar/plans/` with its state, and the files of its directory, and in a test
// repository a Test plans group beside them, each test plan with its state; Logs the
// decision log, newest first; Outputs `.invar/out/`; Settings the files the
// planner and the gate read about the project. With one workspace folder there
// is no folder level.

import * as path from "node:path";
import * as vscode from "vscode";
import { contextEntries, DECISIONS, listEntries, OUTPUTS } from "./entries";
import { levelIcon } from "./contextSize";
import { plansContents, settingsContents, settingsDescription, settingsTooltip, testPlansContents, type Node } from "./nodes";
import { planContextValue } from "./audit";
import { planLabel } from "./plans";
import { contextValue, testPlanLabel } from "./testPlans";
import type { Folder, Plan, Workspace } from "./workspace";

export type { Node } from "./nodes";

export type Section = "plans" | "logs" | "outputs" | "settings";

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
      case "group":
        return node.group === "plans" ? node.folder.plans.map((plan) => ({ kind: "plan", plan })) : testPlansContents(node.folder);
      case "testPlan":
        return entries(path.dirname(path.join(node.folder.folder.uri.fsPath, node.listed.path)));
      case "message":
        return [];
      case "entry":
        return node.entry.dir ? entries(node.entry.path, node.newestFirst) : [];
    }
  }

  private contents(folder: Folder): Node[] {
    const root = folder.folder.uri.fsPath;
    switch (this.section) {
      case "plans":
        return plansContents(folder);
      case "logs":
        return entries(path.join(root, DECISIONS), true);
      case "outputs":
        return entries(path.join(root, OUTPUTS));
      case "settings":
        return settingsContents(folder, contextEntries(root));
    }
  }

  getTreeItem(node: Node): vscode.TreeItem {
    switch (node.kind) {
      case "folder": {
        const item = new vscode.TreeItem(node.folder.folder.name, vscode.TreeItemCollapsibleState.Expanded);
        item.iconPath = vscode.ThemeIcon.Folder;
        if (this.section === "settings") {
          item.description = settingsDescription(node.folder);
          item.tooltip = settingsTooltip(node.folder);
        }
        return item;
      }
      case "plan": {
        const { plan } = node;
        const label = planLabel(plan.spec, plan.outcome);
        const item = new vscode.TreeItem(label.label, vscode.TreeItemCollapsibleState.Collapsed);
        item.description = label.description;
        item.iconPath = new vscode.ThemeIcon(label.icon);
        item.tooltip = plan.spec;
        // `plan audit` on a draft with no problems: the Audit button is shown only there.
        item.contextValue = planContextValue(plan.outcome.kind === "render" ? plan.outcome.render : undefined);
        item.command = { command: "invar.openPreview", title: "Open Plan Preview", arguments: [node] };
        return item;
      }
      case "group": {
        const label = node.group === "plans" ? "Plans" : "Test plans";
        const item = new vscode.TreeItem(label, vscode.TreeItemCollapsibleState.Expanded);
        item.iconPath = new vscode.ThemeIcon(node.group === "plans" ? "checklist" : "beaker");
        item.contextValue = node.group === "plans" ? "plansGroup" : "testPlansGroup";
        return item;
      }
      case "testPlan": {
        const { listed } = node;
        const label = testPlanLabel(listed);
        const item = new vscode.TreeItem(label.label, vscode.TreeItemCollapsibleState.Collapsed);
        item.description = label.description;
        item.iconPath = new vscode.ThemeIcon(label.icon);
        item.tooltip = listed.path;
        item.contextValue = contextValue(listed.state, listed.problem_count);
        item.command = { command: "invar.openTestPlanPreview", title: "Open Test Plan Preview", arguments: [node] };
        return item;
      }
      case "message": {
        const item = new vscode.TreeItem(node.label, vscode.TreeItemCollapsibleState.None);
        item.iconPath = new vscode.ThemeIcon(node.icon);
        item.tooltip = node.detail;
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
        if (node.size !== undefined) {
          // The view's description is plain text: the colour is on the file's icon.
          item.description = node.size.description;
          item.tooltip = node.size.tooltip;
          const icon = levelIcon(node.size.level);
          if (icon !== undefined) item.iconPath = new vscode.ThemeIcon(icon.id, new vscode.ThemeColor(icon.color));
        }
        if (node.tooltip !== undefined) item.tooltip = node.tooltip;
        if (!entry.dir) item.command = { command: "vscode.open", title: "Open", arguments: [uri] };
        return item;
      }
    }
  }
}

function entries(dir: string, newestFirst = false): Node[] {
  return listEntries(dir, newestFirst).map((entry) => ({ kind: "entry", entry, newestFirst }));
}
