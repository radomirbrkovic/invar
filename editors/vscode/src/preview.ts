// The preview beside the editor: one webview per Plan, showing its render.

import { randomBytes } from "node:crypto";
import * as vscode from "vscode";
import { approve, type ClaudeTerminals } from "./approval";
import { readFlags } from "./approve";
import { isHttps, messageBody, page, renderBody } from "./html";
import { opens } from "./render";
import { MINIMUM_INVAR, runRender, type Outcome } from "./run";
import { INSTALL, results, type Workspace } from "./workspace";

interface Preview {
  panel: vscode.WebviewPanel;
  folder: vscode.WorkspaceFolder;
  spec: string;
  /** What the panel shows now: the render's lists say which files it may open. */
  outcome: Outcome | undefined;
}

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
    const key = `${folder.uri.toString()}|${spec}`;
    const open = this.previews.get(key);
    if (open !== undefined) {
      open.panel.reveal(undefined, true);
      return this.update(open);
    }
    const dist = vscode.Uri.joinPath(this.extension, "dist");
    const panel = vscode.window.createWebviewPanel(
      "invar.preview",
      `Plan ${spec.split("/").slice(-2, -1)[0]}`,
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      { enableScripts: true, enableCommandUris: false, localResourceRoots: [dist] },
    );
    const icons = vscode.Uri.joinPath(this.extension, "media", "icons");
    panel.iconPath = {
      light: vscode.Uri.joinPath(icons, "invar-light.svg"),
      dark: vscode.Uri.joinPath(icons, "invar-dark.svg"),
    };
    const preview: Preview = { panel, folder, spec, outcome: undefined };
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
      body = messageBody(
        "invar was not found",
        found.kind === "bad setting"
          ? `invar.path is set to ${found.binary}, which is not an executable file.`
          : "Not in the setting invar.path, not on PATH, and not in an installed Claude Code plugin.",
        "",
        { href: INSTALL, label: "Installing Invar" },
      );
    } else {
      const outcome = await runRender(found.binary, preview.folder.uri.fsPath, preview.spec, results(preview.folder));
      preview.outcome = outcome;
      body = this.body(outcome);
      if (outcome.kind === "render") preview.panel.title = `Plan ${outcome.render.ticket}`;
    }
    preview.panel.webview.html = this.page(preview.panel.webview, body);
    this.changed.fire();
  }

  private body(outcome: Outcome): string {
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
          `${outcome.binary} has no "plan render", which this extension reads: it needs invar ${MINIMUM_INVAR} or later. ` +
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
    const m = message as { type?: unknown; path?: unknown; line?: unknown; flags?: unknown; href?: unknown };
    // An https link, checked again here: the page is not trusted to have.
    if (m.type === "external") {
      if (typeof m.href === "string" && isHttps(m.href)) await vscode.env.openExternal(vscode.Uri.parse(m.href, true));
      return;
    }
    if (preview.outcome?.kind !== "render") return;
    const render = preview.outcome.render;
    if (m.type === "approve") {
      // The ticket is the render's, never the page's.
      const found = this.workspace.find(preview.folder);
      return approve(preview.folder, render.ticket, readFlags(m.flags), found, this.claude);
    }
    // Opens a file the preview links to: the Plan, or a test the render lists. Nothing else.
    if (m.type !== "open" || typeof m.path !== "string" || !opens(render, m.path)) return;
    const uri = vscode.Uri.joinPath(preview.folder.uri, ...m.path.split("/"));
    const line = typeof m.line === "number" && m.line >= 1 ? m.line - 1 : 0;
    const position = new vscode.Position(line, 0);
    await vscode.window.showTextDocument(uri, {
      viewColumn: vscode.ViewColumn.One,
      selection: new vscode.Range(position, position),
    });
  }

  dispose(): void {
    for (const p of this.previews.values()) p.panel.dispose();
    this.changed.dispose();
  }
}
