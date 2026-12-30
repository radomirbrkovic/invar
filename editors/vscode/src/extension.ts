// Invar for VS Code: shows a Plan and a test plan, and decides nothing. Every value
// it shows comes from `invar plan render --json`, `invar test-plan list --json` or
// `invar test-plan render --json`. It writes no file itself: Initialize
// Invar runs `invar init` in a folder when the developer clicks it.

import { execFile } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import { audit, ClaudeTerminals, typeForClaude } from "./approval";
import { splitCommand } from "./argv";
import { contextEntries } from "./entries";
import { atLeast, MINIMUM_INIT, readVersion, runInit, tooOld } from "./init";
import { Previews } from "./preview";
import {
  claudeWith,
  commentsCommand,
  notReviewable,
  parsePullRequest,
  remoteRepositories,
  reviewCommand,
  wrongRepository,
  type PullRequest,
  type Repository,
} from "./pulls";
import { EXAMPLE, suggestCommand } from "./suggest";
import { planTests, treeAction } from "./testPlanCommands";
import { settingsViewDescription } from "./nodes";
import type { Action } from "./testPlans";
import { InvarTree, ticketOf, type Node, type Section } from "./tree";
import { Watcher } from "./watch";
import { INSTALL, Workspace, type Plan } from "./workspace";
import { foundLine, HOW_TO_INSTALL, INSTALL_FOR_PROJECT, INSTALL_FOR_USER, NOT_FOUND } from "./find";

const SECTIONS: readonly Section[] = ["plans", "logs", "outputs", "settings"];

export function activate(context: vscode.ExtensionContext): void {
  const output = vscode.window.createOutputChannel("Invar");
  const workspace = new Workspace((line) => output.appendLine(line));
  const claude = new ClaudeTerminals();
  const previews = new Previews(context.extensionUri, workspace, claude);
  context.subscriptions.push(
    workspace,
    claude,
    previews,
    output,
    new Watcher(workspace, previews),
    ...SECTIONS.filter((section) => section !== "settings").map((section) =>
      vscode.window.registerTreeDataProvider(`invar.${section}`, new InvarTree(workspace, section)),
    ),
    ...settingsView(workspace),
    vscode.commands.registerCommand("invar.refresh", () => refresh(workspace, previews)),
    vscode.commands.registerCommand("invar.openPreview", (target?: Node | vscode.Uri) => openPreview(previews, target)),
    vscode.commands.registerCommand("invar.comments", (node?: Node) => comments(workspace, claude, node)),
    vscode.commands.registerCommand("invar.review", (node?: Node) => review(workspace, claude, node)),
    // From the tree only, on a Plan it shows the button for; the render decides again.
    vscode.commands.registerCommand("invar.audit", (node?: Node) => {
      if (node?.kind === "plan" && node.plan.outcome.kind === "render") {
        void audit(node.plan.folder, node.plan.outcome.render, claude);
      }
    }),
    vscode.commands.registerCommand("invar.openTestPlanPreview", (node?: Node) => {
      if (node?.kind === "testPlan") void previews.showTestPlan(node.folder.folder, node.listed.ticket);
    }),
    vscode.commands.registerCommand("invar.planTests", (node?: Node) =>
      planTests(workspace, claude, node?.kind === "group" ? node.folder : undefined),
    ),
    ...(
      [
        ["invar.testApprove", "approve"],
        ["invar.testReapprove", "reapprove"],
        ["invar.testWrite", "write"],
        ["invar.testDone", "close"],
        ["invar.testRefresh", "refresh"],
      ] as const
    ).map(([command, action]: readonly [string, Action]) =>
      vscode.commands.registerCommand(command, (node?: Node) => {
        if (node?.kind === "testPlan") void treeAction(workspace, claude, node.folder, node.listed.ticket, action);
      }),
    ),
    vscode.commands.registerCommand("invar.copyInstallForFolder", () => copyInstall(INSTALL_FOR_PROJECT)),
    vscode.commands.registerCommand("invar.copyInstallForUser", () => copyInstall(INSTALL_FOR_USER)),
    vscode.commands.registerCommand("invar.init", () => initialize(workspace, previews, output, false)),
    vscode.commands.registerCommand("invar.initWithTests", () => initialize(workspace, previews, output, true)),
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

/**
 * `/invar:review <TICKET>`: the reviewer agent against the approved Plan, on the code
 * here, or with `--pr <link>` on a pull request at its head.
 */
async function review(workspace: Workspace, claude: ClaudeTerminals, node?: Node): Promise<void> {
  const plan = await pickPlan(workspace, node, "Review");
  if (plan === undefined) return;
  const where = await vscode.window.showQuickPick(
    [
      { label: "This working tree", description: "the code committed on this branch", pr: false },
      { label: "A pull request", description: "at its head commit; your branch is not touched", pr: true },
    ],
    { title: `Review ${ticketOf(plan)}`, placeHolder: "Review this working tree, or a pull request?" },
  );
  if (where === undefined) return;
  let pr: PullRequest | undefined;
  if (where.pr) {
    const text = await vscode.window.showInputBox({
      title: `Review a pull request for ${ticketOf(plan)}`,
      prompt: "The pull request's link. It is reviewed at its head commit; the report is posted on it only if you say so.",
      placeHolder: "https://github.com/acme/shop/pull/123",
      ignoreFocusOut: true,
      validateInput: (value) => {
        const parsed = parsePullRequest(value);
        return typeof parsed === "string" ? parsed : notReviewable(parsed);
      },
    });
    if (text === undefined) return;
    const parsed = parsePullRequest(text);
    if (typeof parsed === "string" || notReviewable(parsed) !== undefined) return;
    const wrong = wrongRepository(parsed, await remotes(plan.folder), "/invar:review");
    if (wrong !== undefined) {
      void vscode.window.showErrorMessage(wrong);
      return;
    }
    pr = parsed;
  }
  const prompt = reviewCommand(ticketOf(plan), pr);
  await typeForClaude(plan.folder, prompt, claudeWith(prompt), claude, {
    title: "Where should /invar:review be typed?",
    terminalName: `Review ${ticketOf(plan)}`,
  });
}

/**
 * Initialize Invar: the folder (asked only when several do not use Invar), an
 * invar recent enough, then `invar init` in that folder. Without tests it asks
 * nothing more and runs `invar init --no-acceptance`; with them it asks for the
 * test command and runs `invar init --acceptance-run -- <command>`.
 */
async function initialize(
  workspace: Workspace,
  previews: Previews,
  output: vscode.OutputChannel,
  withTests: boolean,
): Promise<void> {
  const folder = await pickUninitialized(workspace);
  if (folder === undefined) return;
  const found = workspace.find(folder);
  if (found.kind !== "found") {
    await notFound(found.kind === "bad setting" ? found.binary : undefined);
    return;
  }
  const version = await readVersion(found.binary);
  if (version === undefined || !atLeast(version, MINIMUM_INIT)) {
    const install = "Install Invar";
    const choice = await vscode.window.showErrorMessage(tooOld(version, found), install);
    if (choice === install) await vscode.env.openExternal(vscode.Uri.parse(INSTALL));
    return;
  }
  const root = folder.uri.fsPath;
  let command: string[] | undefined;
  let shown = "invar init --no-acceptance";
  if (withTests) {
    const text = await askTestCommand(folder);
    if (text === undefined) return;
    const split = splitCommand(text);
    if (split.kind === "error") return;
    command = split.args;
    shown = `invar init --acceptance-run -- ${text.trim()}`;
  }

  output.appendLine(`${folder.name}: ${foundLine(found)}`);
  output.appendLine(`$ cd ${root}`);
  output.appendLine(`$ ${shown}`);
  const outcome = await runInit(found.binary, root, command);
  if (outcome.kind === "failed") {
    output.appendLine(outcome.message);
    await failed(outcome.message, output);
  } else {
    if (outcome.stdout !== "") output.append(outcome.stdout);
    if (outcome.stderr !== "") output.append(outcome.stderr);
    if (outcome.ok) {
      void vscode.window.showInformationMessage(`Invar is set up in ${folder.name}.`);
    } else {
      await failed(outcome.stderr.trim() || `invar init failed in ${folder.name}.`, output);
    }
  }
  output.appendLine("");
  await refresh(workspace, previews);
}

/** The test command, prefilled with a suggestion from the folder's files; undefined on Escape. */
async function askTestCommand(folder: vscode.WorkspaceFolder): Promise<string | undefined> {
  const root = folder.uri.fsPath;
  const suggestion = suggestCommand({
    exists: (file) => existsSync(path.join(root, file)),
    read: (file) => {
      try {
        return readFileSync(path.join(root, file), "utf8");
      } catch {
        return undefined;
      }
    },
  });
  return vscode.window.showInputBox({
    title: `Initialize Invar in ${folder.name}, with locked acceptance tests`,
    prompt:
      "The command that runs this project's tests, with '{report}' where the JUnit report goes and '{files}' " +
      "where the test files go. It is run without a shell.",
    value: suggestion ?? "",
    placeHolder: EXAMPLE,
    ignoreFocusOut: true,
    validateInput: (value) => {
      const split = splitCommand(value);
      return split.kind === "error" ? split.message : undefined;
    },
  });
}

interface FolderChoice extends vscode.QuickPickItem {
  folder: vscode.WorkspaceFolder;
}

/** The folder to initialize: the only one without Invar, or the one the developer picks. */
async function pickUninitialized(workspace: Workspace): Promise<vscode.WorkspaceFolder | undefined> {
  const folders = workspace.uninitialized();
  if (folders.length === 0) {
    void vscode.window.showInformationMessage("Every folder of this workspace uses Invar already.");
    return undefined;
  }
  if (folders.length === 1) return folders[0];
  const choices: FolderChoice[] = folders.map((folder) => ({
    label: folder.name,
    description: folder.uri.fsPath,
    folder,
  }));
  const picked = await vscode.window.showQuickPick(choices, {
    title: "Initialize Invar",
    placeHolder: "Which folder?",
  });
  return picked?.folder;
}

/**
 * The "invar was not found" message: the two ways to install the plugin, each a
 * button that copies its commands, and the setting.
 */
async function notFound(badSetting: string | undefined): Promise<void> {
  const setting = "Set invar.path";
  if (badSetting !== undefined) {
    const install = "Install Invar";
    const choice = await vscode.window.showErrorMessage(
      `invar.path is set to ${badSetting}, which is not an executable file.`,
      install,
      setting,
    );
    if (choice === install) await vscode.env.openExternal(vscode.Uri.parse(INSTALL));
    if (choice === setting) await vscode.commands.executeCommand("workbench.action.openSettings", "invar.path");
    return;
  }
  const forFolder = "Copy for this folder";
  const forUser = "Copy for this machine";
  const choice = await vscode.window.showErrorMessage(`${NOT_FOUND} ${HOW_TO_INSTALL}`, forFolder, forUser, setting);
  if (choice === forFolder) await copyInstall(INSTALL_FOR_PROJECT);
  if (choice === forUser) await copyInstall(INSTALL_FOR_USER);
  if (choice === setting) await vscode.commands.executeCommand("workbench.action.openSettings", "invar.path");
}

/** Copies one pair of install commands, and says what to do with them. */
async function copyInstall(commands: string): Promise<void> {
  await vscode.env.clipboard.writeText(`${commands}\n`);
  void vscode.window.showInformationMessage(
    "The two commands are copied. Run both in a terminal in this folder, then Refresh, or run Initialize Invar again.",
  );
}

async function failed(message: string, output: vscode.OutputChannel): Promise<void> {
  const show = "Show Output";
  if ((await vscode.window.showErrorMessage(message, show)) === show) output.show();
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

/**
 * The Settings view, as a TreeView: its description shows the binding context against
 * the limit, `8312 / 9000`, as `invar context size` says. A description is plain text,
 * so the warning and error colours are on the context files' icons.
 */
function settingsView(workspace: Workspace): vscode.Disposable[] {
  const view = vscode.window.createTreeView("invar.settings", { treeDataProvider: new InvarTree(workspace, "settings") });
  const describe = () => {
    // The folders the view lists: one of them shows no folder line of its own.
    view.description = settingsViewDescription(workspace.folders.filter((f) => contextEntries(f.folder.uri.fsPath).length > 0));
  };
  describe();
  return [view, workspace.onDidChange(describe)];
}
