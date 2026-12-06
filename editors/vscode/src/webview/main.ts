// The preview's script: draws mermaid blocks, and passes clicks on file links
// to the extension. It decides nothing: what to show is in the page already.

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
  mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: dark() ? "dark" : "default" });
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

document.addEventListener("click", (event) => {
  const link = (event.target as Element | null)?.closest<HTMLAnchorElement>("a[data-open]");
  if (link === null || link === undefined) return;
  event.preventDefault();
  const line = link.dataset.line;
  vscode.postMessage({ type: "open", path: link.dataset.open, line: line === undefined ? undefined : Number(line) });
});

// The page is rebuilt on every refresh: keep the reader where they were.
const saved = vscode.getState() as { scrollY?: number } | undefined;
window.addEventListener("scroll", () => vscode.setState({ scrollY: window.scrollY }));

void drawDiagrams().then(() => {
  if (saved?.scrollY !== undefined) window.scrollTo(0, saved.scrollY);
});
