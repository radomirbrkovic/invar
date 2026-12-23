// The preview's HTML, built from a render and nothing else. Every value shown is
// a field of the render (plan-render.md), placed and escaped; markdown-it turns
// the Plan's own text into HTML, and mermaid blocks are left as source for the
// preview's script to draw.

import MarkdownIt from "markdown-it";
import { DEFAULT_FLAGS, skillCommand } from "./approve";
import { auditable, auditCommand } from "./audit";
import type { Case, Criterion, Render, Result } from "./render";

// A Plan is written by an agent, so nothing in its text runs: `html: false`
// escapes raw HTML, a link is live only when it is https (and then the
// extension opens it, after checking it again), and an image is shown as text,
// since the preview loads nothing from outside.
const markdown = new MarkdownIt({ html: false, linkify: false, typographer: false });

const defaultFence = markdown.renderer.rules.fence;
markdown.renderer.rules.fence = (tokens, index, options, env, self) => {
  const token = tokens[index];
  if (token.info.trim().split(/\s+/)[0] === "mermaid") return diagram(token.content);
  return defaultFence(tokens, index, options, env, self);
};

/** Whether a link may open, outside the editor: https and nothing else. */
export function isHttps(href: string): boolean {
  try {
    return new URL(href).protocol === "https:";
  } catch {
    return false;
  }
}

/** The target of a link shown as text, for its `link_close` (links do not nest). */
interface Env {
  textLink?: string;
}

markdown.renderer.rules.link_open = (tokens, index, _options, env) => {
  const href = String(tokens[index].attrGet("href") ?? "");
  if (isHttps(href)) return externalLink(href);
  (env as Env).textLink = href;
  return `<span class="link-text">`;
};
markdown.renderer.rules.link_close = (_tokens, _index, _options, env) => {
  const state = env as Env;
  if (state.textLink === undefined) return "</a>";
  const target = state.textLink;
  state.textLink = undefined;
  return `</span> <span class="link-target">(${escapeHtml(target)})</span>`;
};
markdown.renderer.rules.image = (tokens, index) => {
  const token = tokens[index];
  return (
    `<span class="image-text">[image: ${escapeHtml(token.content)}]</span> ` +
    `<span class="link-target">(${escapeHtml(String(token.attrGet("src") ?? ""))})</span>`
  );
};

/** An https link, opened by the extension: the page itself navigates nowhere. */
function externalLink(href: string): string {
  return `<a href="#" class="external" data-external="${escapeHtml(href)}" title="${escapeHtml(href)}">`;
}

export function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

/** Mermaid source, drawn by the preview's script, or left as source if it cannot be. */
function diagram(source: string): string {
  return `<div class="diagram"><pre class="mermaid-source">${escapeHtml(source)}</pre></div>\n`;
}

/**
 * Text an agent wrote, as HTML: the same markdown, escaping and link rules as a
 * Plan's own text. A test plan's body goes through here too.
 */
export function markdownHtml(text: string): string {
  return markdown.render(text);
}

/** A link that asks the extension to open a file of the project, at a line. */
export function fileLink(file: string, label: string = file, line?: number): string {
  const at = line === undefined ? "" : ` data-line="${line}"`;
  return `<a href="#" class="file" data-open="${escapeHtml(file)}"${at}>${escapeHtml(label)}</a>`;
}

function result(value: Result | null): string {
  if (value === null) return "";
  return `<span class="result result-${value.replace(/ /g, "-")}">${escapeHtml(value)}</span>`;
}

function tests(files: string[]): string {
  if (files.length === 0) return `<span class="none">no locked test</span>`;
  return `<ul class="tests">${files.map((f) => `<li>${fileLink(f)}</li>`).join("")}</ul>`;
}

function banner(render: Render): string {
  const lines: string[] = [];
  const approval =
    render.approved_by !== null || render.approved_at !== null
      ? `Approved by ${escapeHtml(render.approved_by ?? "—")} on ${escapeHtml(render.approved_at ?? "—")}`
      : "";
  if (render.state === "approved") {
    lines.push(`<p>${approval}. What is shown is the approved text: its checksum is the one recorded.</p>`);
  } else if (approval !== "") {
    lines.push(`<p>${approval}.</p>`);
  }
  if (render.state !== "approved" && render.checksum.recorded !== null) {
    lines.push(
      `<dl class="checksums"><dt>recorded</dt><dd><code>${escapeHtml(render.checksum.recorded)}</code></dd>` +
        `<dt>now</dt><dd><code>${escapeHtml(render.checksum.current)}</code></dd></dl>`,
    );
  }
  if (render.acceptance !== null) {
    lines.push(`<p>Acceptance: <strong>${escapeHtml(render.acceptance)}</strong></p>`);
  }
  const state = escapeHtml(render.state);
  return (
    `<header class="banner state-${render.state.replace(/[^a-z]+/g, "-")}">` +
    `<h1>${escapeHtml(render.ticket)} <span class="state">${state}</span></h1>` +
    `<p class="path">${fileLink(render.path)}</p>${lines.join("")}</header>`
  );
}

function problems(render: Render): string {
  if (render.problems.length === 0) return "";
  const items = render.problems.map((p) => {
    const at = p.line === null ? "" : `${fileLink(render.path, `line ${p.line}`, p.line)}: `;
    return `<li>${at}${escapeHtml(p.message)}</li>`;
  });
  return `<section class="problems"><h2>Problems</h2><ul>${items.join("")}</ul></section>`;
}

/** The Plan as written: every byte the checksum covers (plan-render.md §4.4). */
function planText(render: Render): string {
  const parts = [markdown.render(render.preamble)];
  for (const section of render.sections) {
    parts.push(`<h2>${escapeHtml(section.heading)}</h2>`);
    parts.push(markdown.render(section.text));
    parts.push(markdown.render(section.after));
  }
  return `<section class="plan"><h2 class="part">The Plan as written</h2>${parts.join("")}</section>`;
}

/** Cases in a run that share their columns: one table, as the Plan writes them. */
function caseTables(cases: Case[]): Case[][] {
  const signature = (c: Case) =>
    JSON.stringify([c.inputs.map((i) => i.column), c.results.map((r) => r.column), c.inv === null]);
  const tables: Case[][] = [];
  for (const c of cases) {
    const last = tables[tables.length - 1];
    if (last !== undefined && signature(last[0]) === signature(c)) last.push(c);
    else tables.push([c]);
  }
  return tables;
}

function caseTable(cases: Case[]): string {
  const first = cases[0];
  const withResults = cases.some((c) => c.result !== null);
  const head = [
    "case",
    ...first.inputs.map((i) => escapeHtml(i.column)),
    ...first.results.map((r) => `→ ${escapeHtml(r.column)}`),
    ...(first.inv === null ? [] : ["inv"]),
    "locked tests",
    ...(withResults ? ["result"] : []),
  ];
  const rows = cases.map((c) => {
    const cells = [
      `<th scope="row" id="${escapeHtml(c.id)}">${escapeHtml(c.id)}</th>`,
      ...c.inputs.map((i) => `<td>${escapeHtml(i.value)}</td>`),
      ...c.results.map((r) => `<td>${escapeHtml(r.value)}</td>`),
      ...(c.inv === null ? [] : [`<td>${escapeHtml(c.inv.join(", "))}</td>`]),
      `<td>${tests(c.tests)}</td>`,
      ...(withResults ? [`<td>${result(c.result)}</td>`] : []),
    ];
    return `<tr>${cells.join("")}</tr>`;
  });
  return (
    `<table class="cases"><thead><tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr></thead>` +
    `<tbody>${rows.join("")}</tbody></table>`
  );
}

function transitionTable(criterion: Criterion): string {
  const withResults = criterion.transitions.some((t) => t.result !== null);
  const rows = criterion.transitions.map(
    (t) =>
      `<tr><th scope="row" id="${escapeHtml(t.id)}">${escapeHtml(t.id)}</th>` +
      `<td>${escapeHtml(t.from)} → ${escapeHtml(t.to)}</td><td>${escapeHtml(t.text)}</td>` +
      `<td>${tests(t.tests)}</td>${withResults ? `<td>${result(t.result)}</td>` : ""}</tr>`,
  );
  return (
    `<table class="transitions"><thead><tr><th>transition</th><th>from → to</th><th></th>` +
    `<th>locked tests</th>${withResults ? "<th>result</th>" : ""}</tr></thead>` +
    `<tbody>${rows.join("")}</tbody></table>`
  );
}

function criterion(c: Criterion): string {
  const parts = [
    `<h3 id="${escapeHtml(c.id)}">${escapeHtml(c.id)} ${result(c.result)}</h3>`,
    `<p>${markdown.renderInline(c.text)}</p>`,
  ];
  if (c.invariants.length > 0) {
    parts.push(`<p class="cites">Cites ${escapeHtml(c.invariants.join(", "))}</p>`);
  }
  parts.push(`<div class="criterion-tests">Locked tests: ${tests(c.tests)}</div>`);
  parts.push(...caseTables(c.cases).map(caseTable));
  if (c.transitions.length > 0) parts.push(transitionTable(c));
  parts.push(...c.diagrams.map((d) => diagram(d.source)));
  return `<article class="criterion">${parts.join("")}</article>`;
}

function criteria(render: Render): string {
  const without =
    render.tests_without_ids.length === 0
      ? ""
      : `<div class="without-ids"><h3>Locked without ids</h3>${tests(render.tests_without_ids)}</div>`;
  const list =
    render.criteria.length === 0
      ? `<p class="none">No criterion with a valid id.</p>`
      : render.criteria.map(criterion).join("");
  return `<section class="criteria"><h2 class="part">Criteria</h2>${list}${without}</section>`;
}

function invariants(render: Render): string {
  if (render.invariants === null) return "";
  const rows = render.invariants.map(
    (i) =>
      `<tr><th scope="row">${escapeHtml(i.id)}</th>` +
      `<td>${i.named ? `<span class="named">named</span>` : `<span class="not-named">NOT NAMED</span>`}</td>` +
      `<td>${escapeHtml(i.text)}</td>` +
      `<td>${i.cited_by.length === 0 ? `<span class="none">—</span>` : escapeHtml(i.cited_by.join(", "))}</td></tr>`,
  );
  return (
    `<section class="invariants"><h2 class="part">Invariants</h2><table><thead><tr>` +
    `<th>invariant</th><th>Implementation context</th><th></th><th>cited by</th></tr></thead>` +
    `<tbody>${rows.join("")}</tbody></table></section>`
  );
}

function audit(render: Render): string {
  if (render.audit === null) return "";
  return (
    `<section class="audit"><h2 class="part">Plan audit</h2>` +
    `<pre>${escapeHtml(render.audit.join("\n"))}</pre></section>`
  );
}

/**
 * The Audit button, on a draft with no problems only: the one Plan an audit
 * can begin on (plan-audit.md §5). The command under it is what will be
 * typed; the extension builds it again from the render, never from the page.
 */
function auditForm(render: Render): string {
  if (!auditable(render)) return "";
  return (
    `<section class="begin-audit"><h2 class="part">Audit</h2>` +
    `<p>An optional check of this draft against the code, before you approve it.</p>` +
    `<pre id="audit-command">${escapeHtml(auditCommand(render.ticket))}</pre>` +
    `<button type="button" id="audit-button">Audit…</button>` +
    `<p class="note">Typed into Claude Code's prompt, or a terminal you pick, and not sent: you read it and press Enter.</p>` +
    `</section>`
  );
}

/**
 * The Approve button and the flags `/invar:approve` takes. The command line
 * under them is what will be typed; the extension builds it again from the
 * render's ticket and the flags, never from the page.
 */
function approveForm(render: Render): string {
  const radio = (name: string, value: string, label: string, checked = false) =>
    `<label><input type="radio" name="${name}" value="${value}"${checked ? " checked" : ""}> ${label}</label>`;
  return (
    `<section class="approve"><h2 class="part">Approve</h2><form id="approve-form">` +
    `<fieldset><legend>Acceptance tests</legend>` +
    radio("acceptance", "default", "as <code>invar.yaml</code> says", true) +
    radio("acceptance", "required", "<code>--acceptance</code>") +
    radio("acceptance", "skipped", "<code>--no-acceptance</code>") +
    `</fieldset><fieldset><legend>Commit the approval</legend>` +
    radio("commit", "default", "as <code>invar.yaml</code> says", true) +
    radio("commit", "none", "<code>--no-commit</code>") +
    radio("commit", "message", "<code>--commit</code>") +
    ` <input type="text" name="message" aria-label="commit message" placeholder="message">` +
    `</fieldset><label><input type="checkbox" name="noStart"> <code>--no-start</code>: do not start Phase 2</label>` +
    `<pre id="approve-command" data-ticket="${escapeHtml(render.ticket)}">${escapeHtml(skillCommand(render.ticket, DEFAULT_FLAGS))}</pre>` +
    `<button type="submit">${render.state === "approved" ? "Approve again" : "Approve"}…</button>` +
    `<p class="note">Typed into Claude Code's prompt, or a terminal you pick, and not sent: you read it and press Enter.</p>` +
    `</form></section>`
  );
}

/** The preview of a render: everything but the page around it. */
export function renderBody(render: Render): string {
  return [
    banner(render),
    problems(render),
    planText(render),
    criteria(render),
    invariants(render),
    audit(render),
    auditForm(render),
    approveForm(render),
  ].join("\n");
}

/** What the preview shows when there is no render to show. */
export function messageBody(
  title: string,
  detail: string,
  report = "",
  link?: { href: string; label: string },
): string {
  return (
    `<header class="banner state-none"><h1>${escapeHtml(title)}</h1></header>` +
    `<section class="message"><p>${escapeHtml(detail).replace(/\n/g, "<br>")}</p>` +
    (report === "" ? "" : `<pre>${escapeHtml(report)}</pre>`) +
    (link === undefined ? "" : `<p>${externalLink(link.href)}${escapeHtml(link.label)}</a></p>`) +
    `</section>`
  );
}

export interface Page {
  /** The webview's `cspSource`. */
  cspSource: string;
  nonce: string;
  /** Webview URIs of dist/preview.js, dist/mermaid.min.js and the stylesheet. */
  script: string;
  mermaid: string;
  style: string;
}

/**
 * The whole page. Scripts run only by nonce, and nothing is loaded from
 * outside the extension. Styles may be inline because mermaid writes its own
 * into the SVG it draws.
 */
export function page(body: string, p: Page): string {
  const csp = [
    "default-src 'none'",
    `img-src ${p.cspSource} data:`,
    `font-src ${p.cspSource}`,
    `style-src ${p.cspSource} 'unsafe-inline'`,
    `script-src 'nonce-${p.nonce}'`,
  ].join("; ");
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<link rel="stylesheet" href="${p.style}">
</head>
<body>
${body}
<script nonce="${p.nonce}" src="${p.mermaid}"></script>
<script nonce="${p.nonce}" src="${p.script}"></script>
</body>
</html>
`;
}
