// Invar for VS Code: shows a Plan, and decides nothing. Every value it shows
// comes from `invar plan render --json`; it never writes a file in the workspace.

import * as path from "node:path";
import * as vscode from "vscode";
import { ClaudeTerminals } from "./approval";
import { Previews } from "./preview";
import { PlansTree, type Node } from "./tree";
import { Watcher } from "./watch";
import { Workspace } from "./workspace";

export function activate(context: vscode.ExtensionContext): void {
  const workspace = new Workspace();
  const claude = new ClaudeTerminals();
  const previews = new Previews(context.extensionUri, workspace, claude);
  context.subscriptions.push(
    workspace,
    claude,
    previews,
    new Watcher(workspace, previews),
    vscode.window.registerTreeDataProvider("invar.plans", new PlansTree(workspace)),
    vscode.commands.registerCommand("invar.refresh", () => refresh(workspace, previews)),
    vscode.commands.registerCommand("invar.openPreview", (target?: Node | vscode.Uri) => openPreview(previews, target)),
    vscode.workspace.onDidChangeWorkspaceFolders(() => refresh(workspace, previews)),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("invar")) void refresh(workspace, previews);
    }),
  );
  void workspace.refresh();
}

async function refresh(workspace: Workspace, previews: Previews): Promise<void> {
  await Promise.all([workspace.refresh(), previews.refresh()]);
}

/** From the tree, with its node; from the editor title or the palette, with the Plan open. */
async function openPreview(previews: Previews, target?: Node | vscode.Uri): Promise<void> {
  if (target !== undefined && !(target instanceof vscode.Uri)) {
    if (target.kind === "plan") await previews.show(target.plan.folder, target.plan.spec);
    return;
  }
  const uri = target ?? vscode.window.activeTextEditor?.document.uri;
  const folder = uri === undefined ? undefined : vscode.workspace.getWorkspaceFolder(uri);
  if (uri === undefined || folder === undefined) {
    void vscode.window.showInformationMessage("Open a Plan's spec.md, or pick a Plan in Invar Plans.");
    return;
  }
  const spec = path.relative(folder.uri.fsPath, uri.fsPath).split(path.sep).join("/");
  await previews.show(folder, spec);
}

export function deactivate(): void {}
