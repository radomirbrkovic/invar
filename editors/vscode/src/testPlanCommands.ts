// The Test plans buttons: Plan tests for a PR…, and on a test plan Approve, Write
// tests, Close and Refresh from PR. Each types its command into Claude Code and sends
// nothing, as the Plan buttons do. The command is built from the CLI's render, for
// an action its state shows; nothing is taken from the page or the folder's name.

import * as vscode from "vscode";
import { typeForClaude, type ClaudeTerminals } from "./approval";
import { whoFound, type Found } from "./find";
import { claudeWith } from "./pulls";
import { notShown, runTestPlanRender } from "./runTestPlans";
import {
  BUTTON,
  commandFor,
  isTicket,
  pullRequestForTests,
  testApproveCli,
  testPlanCommand,
  type Action,
} from "./testPlans";
import type { TestPlanRender } from "./testPlanRender";
import type { Folder, Workspace } from "./workspace";

/** Types the command of `action` for the test plan `render`, or says why there is none. */
export async function typeTestPlanAction(
  folder: vscode.WorkspaceFolder,
  render: TestPlanRender,
  action: Action,
  found: Found,
  claude: ClaudeTerminals,
): Promise<void> {
  const prompt = commandFor(render, action);
  if (prompt === undefined) {
    void vscode.window.showInformationMessage(
      action === "refresh"
        ? `${render.ticket}: the test plan names no pull request to fetch the Plan from.`
        : `${render.ticket} is ${render.state}: ${BUTTON[action]} does not apply.`,
    );
    return;
  }
  let fallback = claudeWith(prompt);
  if (action === "approve" || action === "reapprove" || action === "accept") {
    // `invar` when it is on PATH; the binary found otherwise, which a shell has no other way to reach.
    const binary = found.kind === "found" && found.via !== "path" ? found.binary : "invar";
    fallback = testApproveCli(binary, render.ticket, prompt.includes(" --reapprove"), action === "accept");
  }
  await typeForClaude(folder, prompt, fallback, claude, {
    title: `Where should ${prompt.split(" ")[0]} be typed?`,
    terminalName: `${BUTTON[action]} ${render.ticket}`,
  });
}

/** A test plan's button in the tree: the render is read again, so the state is the CLI's now. */
export async function treeAction(
  workspace: Workspace,
  claude: ClaudeTerminals,
  folder: Folder,
  ticket: string,
  action: Action,
): Promise<void> {
  const found = workspace.find(folder.folder);
  if (found.kind !== "found") return;
  const outcome = await runTestPlanRender(found.binary, folder.folder.uri.fsPath, ticket, []);
  if (outcome.kind !== "read") {
    const { title, detail } = notShown(outcome, whoFound(found));
    void vscode.window.showErrorMessage(`${title}: ${detail}`);
    return;
  }
  await typeTestPlanAction(folder.folder, outcome.value, action, found, claude);
}

interface FolderChoice extends vscode.QuickPickItem {
  folder: Folder;
}

/** Plan tests for a PR…: the ticket, then the pull request's link; types `/invar:test-plan`. */
export async function planTests(workspace: Workspace, claude: ClaudeTerminals, given?: Folder): Promise<void> {
  const folders = workspace.folders.filter((f) => f.testPlans.kind !== "hidden");
  let folder = given;
  if (folder === undefined) {
    if (folders.length === 0) {
      void vscode.window.showInformationMessage(
        "No folder of this workspace is a test repository: its invar.yaml needs a tests section.",
      );
      return;
    }
    folder =
      folders.length === 1
        ? folders[0]
        : (
            await vscode.window.showQuickPick(
              folders.map((f): FolderChoice => ({ label: f.folder.name, description: f.folder.uri.fsPath, folder: f })),
              { title: "Plan tests for a PR", placeHolder: "In which test repository?" },
            )
          )?.folder;
  }
  if (folder === undefined) return;
  const ticket = await vscode.window.showInputBox({
    title: "Plan tests for a PR",
    prompt: "The ticket whose approved Plan the tests are planned from.",
    placeHolder: "SHOP-214",
    ignoreFocusOut: true,
    validateInput: (value) =>
      isTicket(value.trim()) ? undefined : "A ticket id: capital letters, a dash and digits, such as SHOP-214.",
  });
  if (ticket === undefined) return;
  const text = await vscode.window.showInputBox({
    title: `Plan tests for ${ticket.trim()}`,
    prompt: "The link of the application's pull request that holds the approved Plan.",
    placeHolder: "https://github.com/acme/shop/pull/123",
    ignoreFocusOut: true,
    validateInput: (value) => {
      const link = pullRequestForTests(value);
      return link.kind === "error" ? link.message : undefined;
    },
  });
  if (text === undefined) return;
  const link = pullRequestForTests(text);
  if (link.kind === "error") return;
  const prompt = testPlanCommand(ticket.trim(), link.link, false);
  await typeForClaude(folder.folder, prompt, claudeWith(prompt), claude, {
    title: "Where should /invar:test-plan be typed?",
    terminalName: `Plan tests ${ticket.trim()}`,
  });
}
