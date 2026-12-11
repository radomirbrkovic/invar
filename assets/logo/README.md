# Invar logo

Two hexagons: an outer frame held to a core that does not move, like the
alloy Invar is named after. The six corners of the frame are nodes of a graph,
each joined to the core: the roles of the cycle (the developer, the planner,
the plan auditor, the test-writer, the coder and the reviewer), connected only
through the approved Plan.

| File | Use |
|---|---|
| `invar-mark-light.svg` | The mark on a light background (README, docs site) |
| `invar-mark-dark.svg` | The mark on a dark background |
| `invar-icon.svg` | The mark on its tile: the VS Code extension icon (rendered to `editors/vscode/media/icon.png`, 256 px) and the site's favicon |
| `invar-24.svg` | One color (`currentColor`), 24 px: icons inside VS Code |
| `invar-16.svg` | One color, 16 px: the frame, its nodes and the core, without the spokes, for the smallest sizes |
| `invar-terminal.txt` | The mark in plain text, for a terminal |

Colors: frame `#1F2A37` (light background) or `#E8EEF4` (dark background),
core `#2E8B78` (light) or `#5FB3A1` (dark), tile `#1F2A37`.

`icon.png` is rendered from `invar-icon.svg`:
`rsvg-convert -w 256 -h 256 assets/logo/invar-icon.svg -o editors/vscode/media/icon.png`.
