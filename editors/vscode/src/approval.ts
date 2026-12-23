// Where the Approve, Audit, Comments and Review buttons type their command. In order: Claude Code's VS Code
// extension, by its URI; a terminal the developer picks, those seen running
// Claude Code first; a new terminal with the CLI's own command. In every case
// the command is typed and not sent, and the developer presses Enter.

import * as vscode from "vscode";
import {
  assertOneLine,
  claudeCodeUri,
  cliCommand,
  skillCommand,
  startsClaude,
  typeInto,
  type Flags,
} from "./approve";
import { auditable, auditCommand } from "./audit";
import type { Found } from "./find";
import { claudeWith } from "./pulls";
import type { Render } from "./render";

const CLAUDE_CODE = "anthropic.claude-code";

/**
 * The terminals shell integration saw start Claude Code, until it ended. Only
 * what started after the extension activated, in a shell with integration on:
 * so it orders the developer's choice, and never makes it.
 */
export class ClaudeTerminals implements vscode.Disposable {
  private readonly running = new Map<vscode.Terminal, vscode.TerminalShellExecution>();
  private readonly subscriptions: vscode.Disposable[];

  constructor() {
    this.subscriptions = [
      vscode.window.onDidStartTerminalShellExecution((e) => {
        if (startsClaude(e.execution.commandLine.value)) this.running.set(e.terminal, e.execution);
      }),
      vscode.window.onDidEndTerminalShellExecution((e) => {
        if (this.running.get(e.terminal) === e.execution) this.running.delete(e.terminal);
      }),
      vscode.window.onDidCloseTerminal((t) => this.running.delete(t)),
    ];
  }

  has(terminal: vscode.Terminal): boolean {
    return this.running.has(terminal);
  }

  dispose(): void {
    for (const s of this.subscriptions) s.dispose();
  }
}

interface Choice extends vscode.QuickPickItem {
  terminal?: vscode.Terminal;
}

export async function approve(
  folder: vscode.WorkspaceFolder,
  ticket: string,
  flags: Flags,
  found: Found,
  claude: ClaudeTerminals,
): Promise<void> {
  const prompt = skillCommand(ticket, flags);
  // `invar` when it is on PATH; the binary found otherwise, which a shell has no other way to reach.
  const binary = found.kind === "found" && found.via !== "path" ? found.binary : "invar";
  await typeForClaude(folder, prompt, cliCommand(binary, ticket, flags), claude, {
    title: "Where should the approval be typed?",
    terminalName: `Approve ${ticket}`,
  });
}

/**
 * `/invar:plan-audit <TICKET>`, from the render and never from the page or the tree:
 * nothing is typed unless the render is of a draft with no problems. Without Claude
 * Code, a new terminal gets `claude` with the command: the audit needs the agent, so the
 * CLI alone cannot run it.
 */
export async function audit(folder: vscode.WorkspaceFolder, render: Render, claude: ClaudeTerminals): Promise<void> {
  if (!auditable(render)) return;
  const prompt = auditCommand(render.ticket);
  await typeForClaude(folder, prompt, claudeWith(prompt), claude, {
    title: "Where should /invar:plan-audit be typed?",
    terminalName: `Audit ${render.ticket}`,
  });
}

export interface Where {
  /** The title of the terminal pick. */
  title: string;
  /** The name of a new terminal. */
  terminalName: string;
}

/**
 * Puts `prompt` in front of the developer, typed and not sent: in Claude
 * Code's prompt box, in a terminal they pick, or, in a new terminal,
 * `fallback` typed and not run.
 */
export async function typeForClaude(
  folder: vscode.WorkspaceFolder,
  prompt: string,
  fallback: string,
  claude: ClaudeTerminals,
  where: Where,
): Promise<void> {
  try {
    assertOneLine(prompt);
    assertOneLine(fallback);
  } catch (error) {
    void vscode.window.showErrorMessage(String(error instanceof Error ? error.message : error));
    return;
  }

  if (vscode.extensions.getExtension(CLAUDE_CODE) !== undefined) {
    const uri = claudeCodeUri(vscode.env.uriScheme, prompt);
    // From its parts, so the prompt stays encoded as built.
    await vscode.env.openExternal(vscode.Uri.from(uri));
    return;
  }

  const terminals = [...vscode.window.terminals].sort((a, b) => Number(claude.has(b)) - Number(claude.has(a)));
  let target: vscode.Terminal | undefined;
  if (terminals.length > 0) {
    const choices: Choice[] = [
      ...terminals.map((terminal) => ({
        label: terminal.name,
        description: claude.has(terminal) ? "running claude" : undefined,
        detail: `Types ${prompt}`,
        terminal,
      })),
      { label: "New terminal", detail: `Types ${fallback}` },
    ];
    const choice = await vscode.window.showQuickPick(choices, {
      title: where.title,
      placeHolder: "It is typed and not sent: you read it and press Enter.",
    });
    if (choice === undefined) return;
    target = choice.terminal;
  }
  if (target !== undefined) {
    target.show();
    typeInto(target, prompt);
    return;
  }
  const terminal = vscode.window.createTerminal({ name: where.terminalName, cwd: folder.uri });
  terminal.show();
  typeInto(terminal, fallback);
}
