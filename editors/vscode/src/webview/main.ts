// The preview's script: draws mermaid blocks, shows the approve command as the
// flags are ticked, and passes clicks to the extension. It decides nothing:
// what to show is in the page already.

import { readFlags, skillCommand, type Flags } from "../approve";
import { mermaidConfig } from "../mermaid";

interface Mermaid {
  initialize(config: Record<string, unknown>): void;
  render(id: string, source: string): Promise<{ svg: string }>;
}
interface VsCodeApi {
  postMessage(message: unknown): void;
  getState(): unknown;
  setState(state: unknown): void;
}
declare const mermaid: Mermaid;
declare function acquireVsCodeApi(): VsCodeApi;

const vscode = acquireVsCodeApi();

function dark(): boolean {
  const classes = document.body.classList;
  return classes.contains("vscode-dark") || classes.contains("vscode-high-contrast");
}

/** Draws each block; one that mermaid cannot draw stays as its source, with why. */
async function drawDiagrams(): Promise<void> {
  mermaid.initialize(mermaidConfig(dark()));
  const blocks = Array.from(document.querySelectorAll<HTMLPreElement>("pre.mermaid-source"));
  for (const [index, block] of blocks.entries()) {
    const id = `diagram-${index}`;
    try {
      const { svg } = await mermaid.render(id, block.textContent ?? "");
      const drawn = document.createElement("div");
      drawn.className = "mermaid-drawn";
      drawn.innerHTML = svg;
      block.replaceWith(drawn);
    } catch (error) {
      document.getElementById(`d${id}`)?.remove();
      const note = document.createElement("p");
      note.className = "diagram-error";
      note.textContent = `Not drawn, shown as source: ${error instanceof Error ? error.message : String(error)}`;
      block.after(note);
    }
  }
}

// No link navigates by itself, a drawn diagram's included: the extension opens
// a file the render lists, or an https link, and nothing else.
document.addEventListener("click", (event) => {
  // A test plan's button says only which button: the extension builds the command again.
  const button = (event.target as Element | null)?.closest<HTMLButtonElement>("button[data-action]");
  if (button !== null && button !== undefined) {
    event.preventDefault();
    vscode.postMessage({ type: "testPlan", action: button.dataset.action });
    return;
  }
  const link = (event.target as Element | null)?.closest("a");
  if (link === null || link === undefined) return;
  event.preventDefault();
  const data = (link as HTMLElement).dataset;
  if (data.open !== undefined) {
    const line = data.line;
    vscode.postMessage({ type: "open", path: data.open, line: line === undefined ? undefined : Number(line) });
  } else if (data.external !== undefined) {
    vscode.postMessage({ type: "external", href: data.external });
  }
});

const form = document.querySelector<HTMLFormElement>("#approve-form");
const command = document.querySelector<HTMLElement>("#approve-command");

function flags(): Flags {
  const data = new FormData(form ?? undefined);
  return readFlags({
    acceptance: data.get("acceptance"),
    commit: data.get("commit"),
    message: data.get("message"),
    noStart: data.get("noStart") !== null,
  });
}

// The page is rebuilt on every refresh: keep the reader where they were, and
// the flags as they ticked them.
interface Saved {
  scrollY?: number;
  flags?: Flags;
}
const saved = (vscode.getState() ?? {}) as Saved;
function save(change: Saved): void {
  Object.assign(saved, change);
  vscode.setState(saved);
}

function showCommand(): void {
  if (command !== null) command.textContent = skillCommand(command.dataset.ticket ?? "", flags());
}

if (form !== null && saved.flags !== undefined) {
  const { acceptance, commit, message, noStart } = readFlags(saved.flags);
  for (const [name, value] of [["acceptance", acceptance], ["commit", commit]]) {
    const input = form.querySelector<HTMLInputElement>(`input[name="${name}"][value="${value}"]`);
    if (input !== null) input.checked = true;
  }
  const text = form.querySelector<HTMLInputElement>('input[name="message"]');
  if (text !== null) text.value = message;
  const start = form.querySelector<HTMLInputElement>('input[name="noStart"]');
  if (start !== null) start.checked = noStart;
  showCommand();
}

form?.addEventListener("input", () => {
  showCommand();
  save({ flags: flags() });
});
form?.addEventListener("submit", (event) => {
  event.preventDefault();
  vscode.postMessage({ type: "approve", flags: flags() });
});

// The ticket is not sent: the extension builds the command from the render.
document.querySelector("#audit-button")?.addEventListener("click", () => {
  vscode.postMessage({ type: "audit" });
});

window.addEventListener("scroll", () => save({ scrollY: window.scrollY }));

void drawDiagrams().then(() => {
  if (saved.scrollY !== undefined) window.scrollTo(0, saved.scrollY);
});
