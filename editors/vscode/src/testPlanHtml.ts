// The test plan preview's HTML, built from a test plan render and nothing else.
// Every value shown is a field of the render (test-plan-render.md), placed and
// escaped. The body goes through the Plan preview's own markdown, and the page
// is the same page, with the same policy.

import { escapeHtml, fileLink, markdownHtml } from "./html";
import { BUTTON, commandFor, previewActions, unanswered, type Action } from "./testPlans";
import type { Problem, Row, TestPlanRender } from "./testPlanRender";

function short(commit: string): string {
  return commit.slice(0, 7);
}

function sourceText(source: { repository: string; pr: string; commit: string }): string {
  return `${escapeHtml(source.repository)}#${escapeHtml(source.pr)} at <code>${escapeHtml(short(source.commit))}</code>`;
}

function banner(render: TestPlanRender): string {
  const lines: string[] = [];
  const time = render.approved_time ?? null;
  const approval =
    render.approved_by !== null || render.approved_at !== null
      ? `Approved by ${escapeHtml(render.approved_by ?? "—")} on ${escapeHtml(render.approved_at ?? "—")}` +
        (time === null ? "" : ` at <time>${escapeHtml(time)}</time>`)
      : "";
  if (render.state === "approved") {
    lines.push(`<p>${approval}. What is shown is the approved test plan: its checksum is the one recorded.</p>`);
  } else if (approval !== "") {
    lines.push(`<p>${approval}.</p>`);
  }
  const source = render.source.named ?? render.source.stored;
  if (source !== null) lines.push(`<p>Source: the Plan of ${sourceText(source)}</p>`);

  if (render.state === "stale source" && render.source.named !== null && render.source.stored !== null) {
    lines.push(
      `<dl class="checksums">` +
        `<dt>written for</dt><dd><code>${escapeHtml(render.source.named.checksum)}</code> (${sourceText(render.source.named)}, the test plan's header)</dd>` +
        `<dt>stored</dt><dd><code>${escapeHtml(render.source.stored.checksum)}</code> (${sourceText(render.source.stored)}, source.ref)</dd></dl>`,
    );
    const next =
      render.status === "approved"
        ? `See what changed with <code>invar test-plan diff ${escapeHtml(render.ticket)}</code>; to test the new Plan, Refresh from PR.`
        : `The test-designer updates the draft from <code>invar test-plan diff ${escapeHtml(render.ticket)}</code>, and you approve it again.`;
    lines.push(`<p class="next">${next}</p>`);
  } else if (render.state !== "approved" && render.checksum.recorded !== null) {
    lines.push(
      `<dl class="checksums"><dt>recorded</dt><dd><code>${escapeHtml(render.checksum.recorded)}</code></dd>` +
        `<dt>now</dt><dd><code>${escapeHtml(render.checksum.current ?? "—")}</code></dd></dl>`,
    );
  }
  return (
    `<header class="banner state-${render.state.replace(/[^a-z]+/g, "-")}">` +
    `<h1>${escapeHtml(render.ticket)} <span class="state">${escapeHtml(render.state)}</span></h1>` +
    `<p class="path">${fileLink(render.path)}</p>${lines.join("")}</header>`
  );
}

function problemList(title: string, css: string, problems: Problem[]): string {
  if (problems.length === 0) return "";
  const items = problems.map((p) => {
    const at = p.line === null ? fileLink(p.path) : fileLink(p.path, `${p.path}:${p.line}`, p.line);
    return `<li>${at}: ${escapeHtml(p.message).replace(/\n/g, "<br>")}</li>`;
  });
  return `<section class="${css}"><h2>${title}</h2><ul>${items.join("")}</ul></section>`;
}

function resultBadge(state: string): string {
  const css = state.startsWith("not run") ? "not-run" : state === "passed" ? "passed" : "not-passed";
  return `<span class="result result-${css}">${escapeHtml(state)}</span>`;
}

function found(row: Row): string {
  if (row.kind !== "test case") return "";
  if (row.found.length === 0) return `<span class="none">no title found</span>`;
  const links = row.found.map((p) => `<li>${fileLink(p.path, `${p.path}:${p.line}`, p.line)}</li>`).join("");
  const several = row.found.length > 1 ? ` <span class="result result-not-passed">several</span>` : "";
  return `<ul class="tests">${links}</ul>${several}`;
}

function testCell(row: Row): string {
  if (row.kind !== "test case") return `<span class="reason">${escapeHtml(row.reason ?? row.test)}</span>`;
  if (row.extends === null) return escapeHtml(row.test);
  if (row.extends.exists) return fileLink(row.extends.path);
  return `${escapeHtml(row.extends.path)} <span class="none">(no such file)</span>`;
}

function resultCell(row: Row): string {
  if (row.result === null) return "";
  const tests = row.result.tests
    .map((t) => `<li>${escapeHtml(t.name)}${t.where === null ? "" : ` <span class="link-target">(${escapeHtml(t.where)})</span>`}</li>`)
    .join("");
  return (
    `<span title="${escapeHtml(row.result.line)}">${resultBadge(row.result.state)}</span>` +
    (tests === "" ? "" : `<ul class="tests">${tests}</ul>`)
  );
}

function table(render: TestPlanRender): string {
  if (render.rows.length === 0) {
    return `<p class="none">The table cannot be read: the problems above say why. The test plan is shown as written below.</p>`;
  }
  const withResults = render.results !== null && render.results.withheld === null;
  const head = ["id", "covers", "type", "area", "level", "test", "run", "title found", ...(withResults ? ["result"] : [])];
  const rows = render.rows.map((row) => {
    const css = row.kind === "test case" ? "" : ` class="row-${row.kind.replace(/[^a-z]+/g, "-")}"`;
    const cells = [
      `<th scope="row">${fileLink(render.path, row.id, row.line)}</th>`,
      `<td>${row.kind === "retired" ? `<span class="none">retired</span>` : escapeHtml(row.covers.join(", "))}</td>`,
      ...[row.type, row.area, row.level].map((v) => `<td>${escapeHtml(v)}</td>`),
      `<td>${testCell(row)}</td>`,
      `<td>${escapeHtml(row.run)}</td>`,
      `<td>${found(row)}</td>`,
      ...(withResults ? [`<td>${resultCell(row)}</td>`] : []),
    ];
    return `<tr${css}>${cells.join("")}</tr>`;
  });
  return (
    `<table class="test-cases"><thead><tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr></thead>` +
    `<tbody>${rows.join("")}</tbody></table>`
  );
}

const AGE: Record<string, string> = {
  stale: `<span class="result result-not-passed">stale: not counted</span>`,
  unknown: `<span class="result result-age-unknown">age unknown</span>`,
};

/** Each report with its time, and what its age means for the results (§6). */
function reports(r: NonNullable<TestPlanRender["results"]>): string {
  const files = r.report_files ?? [];
  const warnings = r.warnings ?? [];
  if (files.length === 0 && warnings.length === 0) return "";
  const items = files.map((file) => {
    const when = file.time === null ? "made at a time it does not say" : `made <time>${escapeHtml(file.time)}</time>`;
    const badge = AGE[file.state] ?? (file.state === "fresh" ? "" : `<span class="result result-not-run">${escapeHtml(file.state)}</span>`);
    return `<li class="report report-${file.state.replace(/[^a-z]+/g, "-")}"><code>${escapeHtml(file.path)}</code>, ${when}${badge === "" ? "" : ` ${badge}`}</li>`;
  });
  const stale = files.some((file) => file.state === "stale")
    ? `<p class="stale-reports">A report was made before this approval: its tests are not counted, and no test case passes on it. Run the tests again.</p>`
    : "";
  const warned = warnings.map((w) => `<li>${escapeHtml(w)}</li>`).join("");
  return (
    stale +
    (items.length === 0 ? "" : `<ul class="reports">${items.join("")}</ul>`) +
    (warned === "" ? "" : `<ul class="results-warnings">${warned}</ul>`)
  );
}

function results(render: TestPlanRender): string {
  if (render.results === null) return "";
  const r = render.results;
  if (r.withheld !== null) return `<p class="note">${escapeHtml(r.withheld)}</p>`;
  return (r.summary === null ? "" : `<p class="summary">${escapeHtml(r.summary)}</p>`) + reports(r);
}

function notes(render: TestPlanRender): string {
  const all = [...(render.results?.notes ?? []), ...render.found_notes];
  if (all.length === 0) return "";
  return (
    `<section class="notes"><h2 class="part">Notes</h2><ul>` +
    all.map((n) => `<li>${escapeHtml(n)}</li>`).join("") +
    `</ul></section>`
  );
}

/** The open questions, as `approve` reads them, each at its line, answered or not. */
function openQuestions(render: TestPlanRender): string {
  const questions = render.open_questions ?? [];
  if (questions.length === 0) return "";
  const open = unanswered(render);
  const items = questions.map((q) => {
    const badge = q.answered
      ? `<span class="result result-passed">answered</span>`
      : `<span class="result result-not-passed">unanswered</span>`;
    return `<li>${fileLink(render.path, `line ${q.line}`, q.line)} ${badge} ${escapeHtml(q.text)}</li>`;
  });
  const accepted = render.accepted_open_questions ?? null;
  const summary =
    accepted !== null && render.status === "approved"
      ? `<p class="note">Approved with ${accepted} open ${accepted === 1 ? "question" : "questions"} accepted unanswered: the tests are written on what ${accepted === 1 ? "it assumes" : "they assume"}.</p>`
      : open > 0 && render.status !== "approved"
        ? `<p class="note">${open} of ${questions.length} ${questions.length === 1 ? "has" : "have"} no answer: <code>approve</code> refuses until each is answered after <code>A:</code> in the file, or accepted as it stands.</p>`
        : "";
  return (
    `<section class="open-questions"><h2 class="part">Open questions</h2>${summary}` +
    `<ul>${items.join("")}</ul></section>`
  );
}

function body(render: TestPlanRender): string {
  if (render.body === null) return "";
  return `<section class="plan"><h2 class="part">The test plan as written</h2>${markdownHtml(render.body)}</section>`;
}

/**
 * The buttons the state shows. The command under each is what will be typed; the
 * extension builds it again from the render, never from the page.
 */
function buttons(render: TestPlanRender): string {
  const shown = previewActions(render)
    .map((action): [Action, string | undefined] => [action, commandFor(render, action)])
    .filter((entry): entry is [Action, string] => entry[1] !== undefined);
  if (shown.length === 0) return "";
  const open = unanswered(render);
  const label = (action: Action): string =>
    action === "accept" ? `Approve, accepting ${open} unanswered ${open === 1 ? "question" : "questions"}` : BUTTON[action];
  const items = shown.map(
    ([action, command]) =>
      `<div class="action"><button type="button" data-action="${action}">${escapeHtml(label(action))}…</button>` +
      `<pre>${escapeHtml(command)}</pre>` +
      (action === "accept"
        ? `<p class="note">Or answer each after <code>A:</code> in the file, and approve without accepting.</p>`
        : "") +
      `</div>`,
  );
  return (
    `<section class="approve test-plan-actions"><h2 class="part">Actions</h2>${items.join("")}` +
    `<p class="note">Typed into Claude Code's prompt, or a terminal you pick, and not sent: you read it and press Enter.</p>` +
    `</section>`
  );
}

/** The preview of a test plan render: everything but the page around it. */
export function testPlanBody(render: TestPlanRender): string {
  return [
    banner(render),
    problemList("Problems", "problems", render.problems),
    problemList("Warnings", "warnings", render.warnings),
    `<section class="test-cases"><h2 class="part">Test cases</h2>${results(render)}${table(render)}</section>`,
    notes(render),
    // The questions sit with the buttons they decide, and add no line when there are none.
    openQuestions(render) + buttons(render),
    body(render),
  ].join("\n");
}
