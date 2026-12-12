// Invar for VS Code: shows a Plan, and decides nothing. Every value it shows
// comes from `invar plan render --json`; it never writes a file in the workspace.

import { execFile } from "node:child_process";
import * as path from "node:path";
import * as vscode from "vscode";
import { ClaudeTerminals, typeForClaude } from "./approval";
import { Previews } from "./preview";
import {
  claudeWith,
  commentsCommand,
  parsePullRequest,
  remoteRepositories,
  reviewCommand,
  wrongRepository,
  type Repository,
} from "./pulls";
import { InvarTree, ticketOf, type Node, type Section } from "./tree";
import { Watcher } from "./watch";
import { Workspace, type Plan } from "./workspace";

const SECTIONS: readonly Section[] = ["plans", "logs", "outputs", "settings"];

export function activate(context: vscode.ExtensionContext): void {
  const workspace = new Workspace();
  const claude = new ClaudeTerminals();
  const previews = new Previews(context.extensionUri, workspace, claude);
  context.subscriptions.push(
    workspace,
    claude,
    previews,
    new Watcher(workspace, previews),
    ...SECTIONS.map((section) =>
      vscode.window.registerTreeDataProvider(`invar.${section}`, new InvarTree(workspace, section)),
    ),
    vscode.commands.registerCommand("invar.refresh", () => refresh(workspace, previews)),
    vscode.commands.registerCommand("invar.openPreview", (target?: Node | vscode.Uri) => openPreview(previews, target)),
    vscode.commands.registerCommand("invar.comments", (node?: Node) => comments(workspace, claude, node)),
    vscode.commands.registerCommand("invar.review", (node?: Node) => review(workspace, claude, node)),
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

interface PlanChoice extends vscode.QuickPickItem {
  plan: Plan;
}

/** The Plan a button is for: the one it was clicked on, the only one, or the one the developer picks. */
async function pickPlan(workspace: Workspace, node: Node | undefined, title: string): Promise<Plan | undefined> {
  if (node?.kind === "plan") return node.plan;
  const plans = workspace.folders.flatMap((f) => f.plans);
  if (plans.length === 0) {
    void vscode.window.showInformationMessage("There is no Plan under .invar/plans/ in this workspace.");
    return undefined;
  }
  if (plans.length === 1) return plans[0];
  const several = workspace.folders.filter((f) => f.plans.length > 0).length > 1;
  const choices: PlanChoice[] = plans.map((plan) => ({
    label: ticketOf(plan),
    description: plan.outcome.kind === "render" ? plan.outcome.render.state : undefined,
    detail: several ? plan.folder.name : undefined,
    plan,
  }));
  return (await vscode.window.showQuickPick(choices, { title, placeHolder: "Which ticket?" }))?.plan;
}

/** `/invar:comments <TICKET> <NUMBER>`, from the pull request's link. */
async function comments(workspace: Workspace, claude: ClaudeTerminals, node?: Node): Promise<void> {
  const plan = await pickPlan(workspace, node, "Comments on a pull request");
  if (plan === undefined) return;
  const text = await vscode.window.showInputBox({
    title: `Comments on a pull request for ${ticketOf(plan)}`,
    prompt: "The pull request's link or number. Its review comments are set against the approved Plan.",
    placeHolder: "https://github.com/acme/shop/pull/123",
    ignoreFocusOut: true,
    validateInput: (value) => {
      const pr = parsePullRequest(value);
      return typeof pr === "string" ? pr : undefined;
    },
  });
  if (text === undefined) return;
  const pr = parsePullRequest(text);
  if (typeof pr === "string") return;
  const wrong = wrongRepository(pr, await remotes(plan.folder));
  if (wrong !== undefined) {
    void vscode.window.showErrorMessage(wrong);
    return;
  }
  const prompt = commentsCommand(ticketOf(plan), pr);
  await typeForClaude(plan.folder, prompt, claudeWith(prompt), claude, {
    title: "Where should /invar:comments be typed?",
    terminalName: `Comments ${ticketOf(plan)}`,
  });
}

/** `/invar:review <TICKET>`: the reviewer agent, on the code here, against the approved Plan. */
async function review(workspace: Workspace, claude: ClaudeTerminals, node?: Node): Promise<void> {
  const plan = await pickPlan(workspace, node, "Review");
  if (plan === undefined) return;
  const prompt = reviewCommand(ticketOf(plan));
  await typeForClaude(plan.folder, prompt, claudeWith(prompt), claude, {
    title: "Where should /invar:review be typed?",
    terminalName: `Review ${ticketOf(plan)}`,
  });
}

/** The repositories the folder's git remotes name; none when git cannot say. */
function remotes(folder: vscode.WorkspaceFolder): Promise<Repository[]> {
  return new Promise((resolve) => {
    execFile("git", ["remote", "-v"], { cwd: folder.uri.fsPath, timeout: 5000 }, (error, stdout) => {
      resolve(error === null ? remoteRepositories(stdout) : []);
    });
  });
}

export function deactivate(): void {}
