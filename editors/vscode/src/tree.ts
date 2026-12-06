// The Plans tree, in the Explorer: every Plan under `.invar/plans/`, with its state.

import * as vscode from "vscode";
import { planLabel } from "./plans";
import type { Folder, Plan, Workspace } from "./workspace";

export type Node = { kind: "folder"; folder: Folder } | { kind: "plan"; plan: Plan };

export class PlansTree implements vscode.TreeDataProvider<Node> {
  readonly onDidChangeTreeData: vscode.Event<void>;

  constructor(private readonly workspace: Workspace) {
    this.onDidChangeTreeData = workspace.onDidChange;
  }

  getChildren(node?: Node): Node[] {
    if (node?.kind === "folder") return node.folder.plans.map((plan) => ({ kind: "plan", plan }));
    if (node !== undefined) return [];
    const folders = this.workspace.folders.filter((f) => f.plans.length > 0);
    // One folder needs no level of its own.
    if (folders.length === 1) return this.getChildren({ kind: "folder", folder: folders[0] });
    return folders.map((folder) => ({ kind: "folder", folder }));
  }

  getTreeItem(node: Node): vscode.TreeItem {
    if (node.kind === "folder") {
      const item = new vscode.TreeItem(node.folder.folder.name, vscode.TreeItemCollapsibleState.Expanded);
      item.iconPath = vscode.ThemeIcon.Folder;
      return item;
    }
    const { plan } = node;
    const label = planLabel(plan.spec, plan.outcome);
    const item = new vscode.TreeItem(label.label, vscode.TreeItemCollapsibleState.None);
    item.description = label.description;
    item.iconPath = new vscode.ThemeIcon(label.icon);
    item.tooltip = plan.spec;
    item.contextValue = "plan";
    item.command = { command: "invar.openPreview", title: "Open Plan Preview", arguments: [node] };
    return item;
  }
}
