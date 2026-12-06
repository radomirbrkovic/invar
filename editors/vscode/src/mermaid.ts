// How the preview's script starts mermaid. `strict` keeps a diagram's text
// from running anything: no `click` callbacks or links, and labels escaped.
// A Plan is written by an agent, so its diagrams are not trusted.

export function mermaidConfig(dark: boolean): Record<string, unknown> {
  return { startOnLoad: false, securityLevel: "strict", theme: dark ? "dark" : "default" };
}
