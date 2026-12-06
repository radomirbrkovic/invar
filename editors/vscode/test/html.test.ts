import assert from "node:assert/strict";
import { test } from "node:test";
import { isHttps, messageBody, page, renderBody } from "../src/html";
import { mermaidConfig } from "../src/mermaid";
import { opens } from "../src/render";
import type { Render } from "../src/render";
import { NAMES, snapshot } from "./snapshots";

/** The text a reader sees: tags dropped, entities decoded. */
function visible(html: string): string {
  return html
    .replace(/<[^>]*>/g, " ")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, "&");
}

function words(text: string): string[] {
  return text.match(/[\p{L}\p{N}]+/gu) ?? [];
}

function part(html: string, name: string): string {
  const start = html.indexOf(`<section class="${name}">`);
  assert.notEqual(start, -1, `no ${name} part`);
  return html.slice(start, html.indexOf("</section>", start));
}

/**
 * Every word the checksum covers is shown, in order, in the Plan as written:
 * all but a fence's language, which is shown by drawing the block as one.
 */
function assertWholeText(render: Render): void {
  const shown = words(visible(part(renderBody(render), "plan")));
  const written = words(
    (render.preamble + render.sections.map((s) => `## ${s.heading}\n${s.text}${s.after}`).join("")).replace(
      /^(\s*```)\w+/gm,
      "$1",
    ),
  );
  let at = 0;
  for (const word of written) {
    const found = shown.indexOf(word, at);
    assert.notEqual(found, -1, `"${word}" is not shown after word ${at}`);
    at = found + 1;
  }
}

test("each snapshot shows every word of the Plan as written", () => {
  for (const name of NAMES) assertWholeText(snapshot(name));
});

test("a preamble and text after a level-1 heading are shown too", () => {
  const render = snapshot("draft");
  render.preamble = "# Cancel an order\n\nA note before the first section.\n\n";
  render.sections[0].after = "# Appendix\n\nUnder the appendix.\n";
  const html = renderBody(render);
  assert.match(html, /<h1>Cancel an order<\/h1>/);
  assert.match(html, /<h1>Appendix<\/h1>\n<p>Under the appendix.<\/p>/);
  assertWholeText(render);
});

test("the banner shows the state as the render gives it", () => {
  const draft = renderBody(snapshot("draft"));
  assert.match(draft, /<header class="banner state-draft"><h1>SHOP-214 <span class="state">draft<\/span>/);
  assert.doesNotMatch(draft, /Approved by/);

  const approved = renderBody(snapshot("approved"));
  assert.match(approved, /state-approved/);
  assert.match(approved, /Approved by rade on 2026-\d\d-\d\d\. What is shown is the approved text/);
  assert.match(approved, /Acceptance: <strong>required<\/strong>/);
  assert.doesNotMatch(approved, /class="checksums"/);

  const changed = snapshot("changed");
  const html = renderBody(changed);
  assert.match(html, /<span class="state">changed after approval<\/span>/);
  assert.doesNotMatch(html, /approved text/);
  assert.ok(html.includes(`<dt>recorded</dt><dd><code>${changed.checksum.recorded}</code>`));
  assert.ok(html.includes(`<dt>now</dt><dd><code>${changed.checksum.current}</code>`));
});

test("a state a later version announces is shown as given", () => {
  const render = snapshot("draft");
  render.state = "withdrawn";
  assert.match(renderBody(render), /<span class="state">withdrawn<\/span>/);
});

test("problems are listed under the banner, each at its line", () => {
  const render = snapshot("draft");
  render.problems = [
    { line: 28, message: "AC2: R3 has 3 cells; the table has 4 columns" },
    { line: null, message: "## Scope is missing" },
  ];
  const html = renderBody(render);
  assert.ok(html.indexOf('<section class="problems">') < html.indexOf('<section class="plan">'));
  assert.ok(
    html.includes(
      `<li><a href="#" class="file" data-open="${render.path}" data-line="28">line 28</a>: ` +
        "AC2: R3 has 3 cells; the table has 4 columns</li>",
    ),
  );
  assert.ok(html.includes("<li>## Scope is missing</li>"));
  assert.doesNotMatch(renderBody(snapshot("draft")), /class="problems"/);
});

test("case tables and mermaid are drawn from the Plan's text, and from the criteria", () => {
  const html = renderBody(snapshot("cases"));
  const plan = part(html, "plan");
  assert.match(plan, /<table>\n<thead>\n<tr>\n<th>case<\/th>/);
  assert.match(plan, /<pre class="mermaid-source">stateDiagram-v2\n {4}\[\*\] --&gt; pending/);
  const criteria = part(html, "criteria");
  assert.match(
    criteria,
    /<thead><tr><th>case<\/th><th>status<\/th><th>→ response<\/th><th>inv<\/th><th>locked tests<\/th><\/tr><\/thead>/,
  );
  assert.match(criteria, /<th scope="row" id="AC2.R2">AC2.R2<\/th><td>paid<\/td><td>403<\/td><td>INV-1<\/td>/);
  assert.match(criteria, /<th scope="row" id="AC3.T1">AC3.T1<\/th><td>pending → cancelled<\/td><td>cancel, unpaid<\/td>/);
  assert.match(criteria, /<pre class="mermaid-source">stateDiagram-v2/);
  assert.doesNotMatch(criteria, /<th>result<\/th>/);
});

test("an id with no locked test says so, and no result is shown without reports", () => {
  const html = renderBody(snapshot("cases"));
  assert.equal(html.match(/no locked test/g)?.length, 6);
  assert.doesNotMatch(html, /class="result /);
});

test("locked tests are links, and results are shown per finest id", () => {
  const html = part(renderBody(snapshot("results")), "criteria");
  assert.match(
    html,
    /<h3 id="AC1">AC1 <span class="result result-passed">passed<\/span><\/h3>.*Locked tests: <ul class="tests"><li><a href="#" class="file" data-open="tests\/Acceptance\/show_test.php">tests\/Acceptance\/show_test.php<\/a>/s,
  );
  assert.match(html, /id="AC2.R1">.*<span class="result result-passed">passed<\/span>/);
  assert.match(html, /id="AC2.R2">.*<span class="result result-not-passed">not passed<\/span>/);
  assert.match(html, /id="AC3.T1">.*<span class="result result-not-run">not run<\/span>/);
  assert.match(html, /<h3 id="AC2">AC2 <\/h3>/);
});

test("cases with other columns are another table", () => {
  const render = snapshot("cases");
  const [first, second] = render.criteria[1].cases;
  second.inputs = [{ column: "role", value: "guest" }];
  second.inv = null;
  const html = part(renderBody(render), "criteria");
  assert.equal(html.match(/<table class="cases">/g)?.length, 2);
  assert.ok(first.id === "AC2.R1");
  assert.match(html, /<th>case<\/th><th>role<\/th><th>→ response<\/th><th>locked tests<\/th>/);
});

test("files locked without ids are listed apart", () => {
  const render = snapshot("draft");
  render.tests_without_ids = ["tests/old_test.php"];
  assert.match(renderBody(render), /Locked without ids.*data-open="tests\/old_test.php"/s);
});

test("invariants are named or NOT NAMED, with what cites each", () => {
  const html = part(renderBody(snapshot("results")), "invariants");
  assert.match(html, /<th scope="row">INV-1<\/th><td><span class="named">named<\/span><\/td><td>A paid order is never cancelled; it goes through the refund flow.<\/td><td>AC2.R2<\/td>/);
  assert.match(html, /<th scope="row">INV-2<\/th><td><span class="not-named">NOT NAMED<\/span><\/td>/);
  const none = snapshot("draft");
  none.invariants = null;
  assert.doesNotMatch(renderBody(none), /class="invariants"/);
});

test("the audit lines are shown as given, and not at all when not run", () => {
  assert.doesNotMatch(renderBody(snapshot("draft")), /class="audit"/);
  const render = snapshot("draft");
  render.audit = ["plan audit: READY for this version of the Plan", "  Scope changed since the audit began"];
  assert.ok(
    renderBody(render).includes(
      "<pre>plan audit: READY for this version of the Plan\n  Scope changed since the audit began</pre>",
    ),
  );
});

test("text from the Plan is escaped, and raw HTML in it is not rendered", () => {
  const render = snapshot("draft");
  render.ticket = "<b>SHOP-214</b>";
  render.sections[1].text = "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n";
  render.criteria[0].text = "Given <i>x</i>, then `code`";
  const html = renderBody(render);
  assert.doesNotMatch(html, /<script>|<img|<b>SHOP|<i>x/);
  assert.match(html, /&lt;b&gt;SHOP-214&lt;\/b&gt;/);
  assert.match(html, /<code>code<\/code>/);
});

test("the page allows scripts by nonce only, and nothing from outside", () => {
  const html = page(messageBody("t", "d"), {
    cspSource: "vscode-resource:",
    nonce: "abc",
    script: "s.js",
    mermaid: "m.js",
    style: "p.css",
  });
  assert.ok(
    html.includes(
      `content="default-src 'none'; img-src vscode-resource: data:; font-src vscode-resource:; ` +
        `style-src vscode-resource: 'unsafe-inline'; script-src 'nonce-abc'"`,
    ),
  );
  assert.equal(html.match(/<script /g)?.length, 2);
  assert.equal(html.match(/<script nonce="abc" src=/g)?.length, 2);
  assert.doesNotMatch(html, /https?:/);
});

test("a message is escaped, with the CLI's report as written", () => {
  const html = messageBody("invar refused this Plan", "error: <no header>", "spec.md:3: Status is missing");
  assert.match(html, /error: &lt;no header&gt;/);
  assert.match(html, /<pre>spec.md:3: Status is missing<\/pre>/);
});

test("the Approve form shows the command it will type, and says it is not sent", () => {
  const html = part(renderBody(snapshot("draft")), "approve");
  assert.match(html, /<pre id="approve-command" data-ticket="SHOP-214">\/invar:approve SHOP-214<\/pre>/);
  for (const value of ["default", "required", "skipped"]) {
    assert.match(html, new RegExp(`name="acceptance" value="${value}"`));
  }
  for (const value of ["default", "none", "message"]) assert.match(html, new RegExp(`name="commit" value="${value}"`));
  assert.match(html, /name="noStart"/);
  assert.match(html, /<button type="submit">Approve…<\/button>/);
  assert.match(html, /not sent: you read it and press Enter/);
  assert.match(part(renderBody(snapshot("approved")), "approve"), /<button type="submit">Approve again…<\/button>/);
  assert.match(part(renderBody(snapshot("changed")), "approve"), /<button type="submit">Approve…<\/button>/);
});

/** A Plan an agent wrote to run something in the preview. */
function hostile(): Render {
  const render = snapshot("cases");
  render.preamble = "<img src=x onerror=alert(1)>\n\n";
  render.sections[1].text =
    "Open [a terminal](command:workbench.action.terminal.new) or <command:workbench.action.reloadWindow>.\n" +
    "See [the docs](https://example.com/docs), [plain http](http://example.com), " +
    "[a file](file:///etc/passwd), [the code](app/Actions/CancelOrder.php) and ![a pixel](https://example.com/p.png).\n" +
    'Inline <a href="command:x">html</a> and <script>alert(1)</script>.\n\n' +
    "```mermaid\nflowchart LR\n  A --> B\n  click A href \"javascript:alert(1)\"\n  click B call alert(1)\n```\n\n";
  render.criteria[0].text = "Given [x](command:workbench.action.terminal.new), then <img src=x onerror=alert(1)>";
  render.criteria[2].diagrams = [{ line: 1, source: 'flowchart LR\n  A --> B\n  click A href "command:x"' }];
  return render;
}

test("a Plan's raw HTML, command: links and mermaid click directives render nothing live", () => {
  const html = renderBody(hostile());
  // No element from the Plan's text: every tag below is one the extension writes.
  assert.doesNotMatch(html, /<img|<script|<a href="command|<[^>]*onerror=/);
  assert.match(html, /&lt;img src=x onerror=alert\(1\)&gt;/);
  assert.match(html, /&lt;a href=&quot;command:x&quot;&gt;html&lt;\/a&gt;/);
  // Every link in the page is the extension's, and navigates nowhere itself.
  for (const anchor of html.match(/<a [^>]*>/g) ?? []) {
    assert.match(anchor, /^<a href="#" class="(file|external)" data-(open|external)=/, anchor);
  }
  assert.doesNotMatch(html, /data-external="(?!https:)/);
  // Links that are not https are shown as text, with their target.
  assert.match(html, /<span class="link-text">a terminal<\/span> <span class="link-target">\(command:workbench.action.terminal.new\)<\/span>/);
  assert.match(html, /<span class="link-text">command:workbench.action.reloadWindow<\/span>/);
  assert.match(html, /<span class="link-text">plain http<\/span> <span class="link-target">\(http:\/\/example.com\)<\/span>/);
  // markdown-it itself refuses file: (and javascript:) as a link, and leaves it as written.
  assert.match(html, /\[a file\]\(file:\/\/\/etc\/passwd\)/);
  assert.match(html, /<span class="link-text">the code<\/span> <span class="link-target">\(app\/Actions\/CancelOrder.php\)<\/span>/);
  assert.match(html, /<span class="image-text">\[image: a pixel\]<\/span> <span class="link-target">\(https:\/\/example.com\/p.png\)<\/span>/);
  // An https link is live, opened by the extension.
  assert.match(html, /<a href="#" class="external" data-external="https:\/\/example.com\/docs" title="https:\/\/example.com\/docs">the docs<\/a>/);
  // Mermaid's click directives stay source, for mermaid in strict mode.
  assert.match(html, /<pre class="mermaid-source">flowchart LR\n {2}A --&gt; B\n {2}click A href &quot;javascript:alert\(1\)&quot;/);
  assert.match(html, /<pre class="mermaid-source">flowchart LR\n {2}A --&gt; B\n {2}click A href &quot;command:x&quot;<\/pre>/);
});

test("mermaid draws in strict mode, which runs no click directive", () => {
  for (const dark of [true, false]) assert.equal(mermaidConfig(dark).securityLevel, "strict");
  assert.equal(mermaidConfig(false).startOnLoad, false);
});

test("only https opens outside the editor", () => {
  assert.ok(isHttps("https://example.com/docs"));
  for (const href of ["http://example.com", "command:x", "javascript:alert(1)", "file:///etc/passwd", "vscode://x", "app/x.php", "", "https:"]) {
    assert.ok(!isHttps(href), href);
  }
});

test("only the Plan and the test files the render lists as locked are opened", () => {
  const render = snapshot("results");
  assert.ok(opens(render, render.path));
  assert.ok(opens(render, "tests/Acceptance/show_test.php"));
  assert.ok(opens(render, "tests/Acceptance/cancel_test.php"));
  for (const file of ["app/Actions/CancelOrder.php", "invar.yaml", "../secret", "/etc/passwd", "tests/Acceptance"]) {
    assert.ok(!opens(render, file), file);
  }
});
