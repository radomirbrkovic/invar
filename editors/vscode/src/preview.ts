// The preview beside the editor: one webview per Plan, showing its render, and one
// per test plan, showing its test plan render.

import { randomBytes } from "node:crypto";
import * as vscode from "vscode";
import { approve, audit, type ClaudeTerminals } from "./approval";
import { readFlags } from "./approve";
import { isHttps, messageBody, page, renderBody } from "./html";
import { opens } from "./render";
import { MINIMUM_INVAR, runRender, type Outcome } from "./run";
import { closed, hasNoTestPlan, notShown, runTestPlanRender, type TestPlanOutcome } from "./runTestPlans";
import { typeTestPlanAction } from "./testPlanCommands";
import { testPlanBody } from "./testPlanHtml";
import { opensFile, type TestPlanRender } from "./testPlanRender";
import type { Action } from "./testPlans";
import { INSTALL, results, testResults, type Workspace } from "./workspace";
import { HOW_TO_INSTALL, INSTALL_COMMANDS, NOT_FOUND, whoFound } from "./find";

export type Target = { kind: "plan"; spec: string } | { kind: "testPlan"; ticket: string };

export interface Preview {
  panel: vscode.WebviewPanel;
  folder: vscode.WorkspaceFolder;
  target: Target;
  /** What a Plan's panel shows now: the render's lists say which files it may open. */
  outcome: Outcome | undefined;
  /** What a test plan's panel shows now. */
  testPlan: TestPlanOutcome<TestPlanRender> | undefined;
}

const ACTIONS: readonly Action[] = ["approve", "reapprove", "accept", "write", "close", "refresh"];

export class Previews implements vscode.Disposable {
  private readonly previews = new Map<string, Preview>();
  private readonly changed = new vscode.EventEmitter<void>();
  /** Fires after a preview is rendered again, or closed. */
  readonly onDidChange = this.changed.event;

  constructor(
    private readonly extension: vscode.Uri,
    private readonly workspace: Workspace,
    private readonly claude: ClaudeTerminals,
  ) {}

  /** Every open preview, with what it shows. */
  all(): readonly Preview[] {
    return [...this.previews.values()];
  }

  async show(folder: vscode.WorkspaceFolder, spec: string): Promise<void> {
    return this.open(folder, { kind: "plan", spec }, `Plan ${spec.split("/").slice(-2, -1)[0]}`);
  }

  async showTestPlan(folder: vscode.WorkspaceFolder, ticket: string): Promise<void> {
    return this.open(folder, { kind: "testPlan", ticket }, `Test plan ${ticket}`);
  }

  private async open(folder: vscode.WorkspaceFolder, target: Target, title: string): Promise<void> {
    const key = `${folder.uri.toString()}|${target.kind}|${target.kind === "plan" ? target.spec : target.ticket}`;
    const open = this.previews.get(key);
    if (open !== undefined) {
      open.panel.reveal(undefined, true);
      return this.update(open);
    }
    const dist = vscode.Uri.joinPath(this.extension, "dist");
    const panel = vscode.window.createWebviewPanel(
      "invar.preview",
      title,
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      { enableScripts: true, enableCommandUris: false, localResourceRoots: [dist] },
    );
    const icons = vscode.Uri.joinPath(this.extension, "media", "icons");
    panel.iconPath = {
      light: vscode.Uri.joinPath(icons, "invar-light.svg"),
      dark: vscode.Uri.joinPath(icons, "invar-dark.svg"),
    };
    const preview: Preview = { panel, folder, target, outcome: undefined, testPlan: undefined };
    this.previews.set(key, preview);
    panel.onDidDispose(() => {
      this.previews.delete(key);
      this.changed.fire();
    });
    panel.webview.onDidReceiveMessage((message: unknown) => this.receive(preview, message));
    return this.update(preview);
  }

  /** Renders every open preview again, or those of one folder. */
  async refresh(folder?: vscode.WorkspaceFolder): Promise<void> {
    await Promise.all(
      this.all()
        .filter((p) => folder === undefined || p.folder.uri.toString() === folder.uri.toString())
        .map((p) => this.update(p)),
    );
  }

  private async update(preview: Preview): Promise<void> {
    const found = this.workspace.find(preview.folder);
    let body: string;
    if (found.kind !== "found") {
      preview.outcome = undefined;
      body =
        found.kind === "bad setting"
          ? messageBody("invar was not found", `invar.path is set to ${found.binary}, which is not an executable file.`, "", {
              href: INSTALL,
              label: "Installing Invar",
            })
          : messageBody("invar was not found", `${NOT_FOUND}\n${HOW_TO_INSTALL}`, INSTALL_COMMANDS, {
              href: INSTALL,
              label: "Installing Invar",
            });
    } else if (preview.target.kind === "testPlan") {
      const outcome = await runTestPlanRender(
        found.binary,
        preview.folder.uri.fsPath,
        preview.target.ticket,
        testResults(preview.folder),
      );
      preview.testPlan = outcome;
      body =
        outcome.kind === "read"
          ? testPlanBody(outcome.value)
          : (({ title, detail }) => messageBody(title, detail))(
              hasNoTestPlan(outcome) ? closed(preview.target.ticket) : notShown(outcome, whoFound(found)),
            );
    } else {
      const outcome = await runRender(found.binary, preview.folder.uri.fsPath, preview.target.spec, results(preview.folder));
      preview.outcome = outcome;
      body = this.body(outcome, whoFound(found));
      if (outcome.kind === "render") preview.panel.title = `Plan ${outcome.render.ticket}`;
    }
    preview.panel.webview.html = this.page(preview.panel.webview, body);
    this.changed.fire();
  }

  /** `who` names the binary, and for the plugin's, which installation it is. */
  private body(outcome: Outcome, who: string): string {
    switch (outcome.kind) {
      case "render":
        return renderBody(outcome.render);
      case "refused":
        return messageBody("invar refused this Plan", outcome.message, outcome.report);
      case "unsupported":
        return messageBody(
          "This extension needs updating",
          `invar printed a render of version ${outcome.version}, and this extension reads version 1. ` +
            "Update the Invar extension to see this Plan.",
        );
      case "failed":
        return messageBody("invar could not be run", outcome.message);
      case "outdated":
        return messageBody(
          "invar needs updating",
          `${who} has no "plan render", which this extension reads: it needs invar ${MINIMUM_INVAR} or later. ` +
            "Update the Invar plugin in Claude Code, or point the setting invar.path at a newer binary.",
          "claude plugin marketplace update invar\nclaude plugin update invar@invar",
        );
    }
  }

  private page(webview: vscode.Webview, body: string): string {
    const dist = (file: string) => webview.asWebviewUri(vscode.Uri.joinPath(this.extension, "dist", file)).toString();
    return page(body, {
      cspSource: webview.cspSource,
      nonce: randomBytes(16).toString("base64"),
      script: dist("preview.js"),
      mermaid: dist("mermaid.min.js"),
      style: dist("preview.css"),
    });
  }

  private async receive(preview: Preview, message: unknown): Promise<void> {
    const m = message as {
      type?: unknown;
      path?: unknown;
      line?: unknown;
      flags?: unknown;
      href?: unknown;
      action?: unknown;
    };
    // An https link, checked again here: the page is not trusted to have.
    if (m.type === "external") {
      if (typeof m.href === "string" && isHttps(m.href)) await vscode.env.openExternal(vscode.Uri.parse(m.href, true));
      return;
    }
    if (preview.target.kind === "testPlan") return this.receiveTestPlan(preview, m);
    if (preview.outcome?.kind !== "render") return;
    const render = preview.outcome.render;
    if (m.type === "approve") {
      // The ticket is the render's, never the page's.
      const found = this.workspace.find(preview.folder);
      return approve(preview.folder, render.ticket, readFlags(m.flags), found, this.claude);
    }
    // The command is the render's, for a draft with no problems; never the page's.
    if (m.type === "audit") return audit(preview.folder, render, this.claude);
    // Opens a file the preview links to: the Plan, or a test the render lists. Nothing else.
    if (m.type !== "open" || typeof m.path !== "string" || !opens(render, m.path)) return;
    await openAt(preview.folder, m.path, m.line);
  }

  /** A test plan's button, or a link to a file its render lists. Nothing else. */
  private async receiveTestPlan(preview: Preview, m: { type?: unknown; path?: unknown; line?: unknown; action?: unknown }): Promise<void> {
    if (preview.testPlan?.kind !== "read") return;
    const render = preview.testPlan.value;
    if (m.type === "testPlan") {
      const action = ACTIONS.find((a) => a === m.action);
      if (action === undefined) return;
      // The command is the render's, for the action its state shows; never the page's.
      return typeTestPlanAction(preview.folder, render, action, this.workspace.find(preview.folder), this.claude);
    }
    if (m.type !== "open" || typeof m.path !== "string" || !opensFile(render, m.path)) return;
    await openAt(preview.folder, m.path, m.line);
  }

  dispose(): void {
    for (const p of this.previews.values()) p.panel.dispose();
    this.changed.dispose();
  }
}

/** Opens a file of the folder, at a 1-based line. */
async function openAt(folder: vscode.WorkspaceFolder, file: string, line: unknown): Promise<void> {
  const uri = vscode.Uri.joinPath(folder.uri, ...file.split("/"));
  const at = typeof line === "number" && line >= 1 ? line - 1 : 0;
  const position = new vscode.Position(at, 0);
  await vscode.window.showTextDocument(uri, {
    viewColumn: vscode.ViewColumn.One,
    selection: new vscode.Range(position, position),
  });
}
