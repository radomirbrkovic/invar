// Parses every Mermaid block of the staged pages with Mermaid's own parser, the
// version the site loads (package.json), and fails on the first error, naming
// the file and line. Run by build.py as `node check-mermaid.mjs <staged dir>`.
//
// Only a top-level ```mermaid fence is a diagram: one inside another fence is
// an example of Markdown, which is how docs/USAGE.md shows a Plan.
//
// mermaid.parse() needs a DOM for some diagram types (a state diagram's labels
// go through DOMPurify), so jsdom provides one. Nothing is rendered.

import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { JSDOM } from 'jsdom';

const root = process.argv[2];
if (!root) {
  console.error('usage: node check-mermaid.mjs <staged docs dir>');
  process.exit(2);
}

const { window } = new JSDOM('');
globalThis.window = window;
globalThis.document = window.document;
const { default: mermaid } = await import('mermaid');

const FENCE = /^(\s*)(`{3,}|~{3,})\s*([^\s`]*)/;

// The Mermaid blocks of one Markdown text: { line, source }, line 1-based at
// the block's opening fence.
function mermaidBlocks(text) {
  const blocks = [];
  let open = null;
  const lines = text.split('\n');
  lines.forEach((line, i) => {
    if (open) {
      const close = line.match(/^\s*(`{3,}|~{3,})\s*$/);
      if (close && close[1][0] === open.fence[0] && close[1].length >= open.fence.length) {
        if (open.mermaid) {
          blocks.push({ line: open.line, source: open.body.join('\n') });
        }
        open = null;
      } else if (open.mermaid) {
        open.body.push(line.startsWith(open.indent) ? line.slice(open.indent.length) : line.trimStart());
      }
      return;
    }
    const m = line.match(FENCE);
    if (m) {
      open = { indent: m[1], fence: m[2], mermaid: m[3] === 'mermaid', line: i + 1, body: [] };
    }
  });
  return blocks;
}

function markdownFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return markdownFiles(path);
    return entry.name.endsWith('.md') ? [path] : [];
  });
}

let count = 0;
for (const file of markdownFiles(root).sort()) {
  for (const block of mermaidBlocks(readFileSync(file, 'utf8'))) {
    try {
      await mermaid.parse(block.source);
    } catch (error) {
      const first = String(error?.message ?? error).split('\n').slice(0, 3).join('\n  ');
      console.error(`${relative(root, file)}:${block.line}: Mermaid does not parse:\n  ${first}`);
      process.exit(1);
    }
    count += 1;
  }
}
console.log(`Mermaid: ${count} diagrams parse`);
