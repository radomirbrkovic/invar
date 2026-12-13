# docs-site/

The documentation site, https://radomirbrkovic.github.io/invar/, built with
[Zensical](https://zensical.org/) from [`docs/`](../docs/) and published to
GitHub Pages by [`.github/workflows/docs.yml`](../.github/workflows/docs.yml)
on every push to `main` that changes it.

`docs/` stays plain Markdown that reads on GitHub; nothing in it needs the site.
Everything the site adds lives here.

| File | What it is |
|---|---|
| `zensical.toml` | The site's configuration: navigation, theme, Markdown extensions |
| `build.py` | Stages `docs/`, rewrites links, checks, builds (standard library only) |
| `test_build.py` | Tests of the link rewriting and the navigation |
| `check-mermaid.mjs` | Parses every Mermaid block with Mermaid's own parser |
| `index.md` | The home page |
| `assets/` | The home page's images and the site's stylesheet |
| `requirements.in`, `requirements.txt` | Zensical, pinned with hashes |
| `package.json`, `package-lock.json` | Mermaid, for the parse check and for the site, and jsdom for the check |

## Building it

Python 3.11 or later and Node 22 or later:

```bash
python3 -m venv docs-site/.venv
docs-site/.venv/bin/pip install --require-hashes -r docs-site/requirements.txt
(cd docs-site && npm ci --ignore-scripts)
docs-site/.venv/bin/python docs-site/build.py
python3 -m http.server -d docs-site/build/site 8000
```

`build.py` copies `docs/` into `build/docs`, with `CHANGELOG.md`, the home page
and the assets, and builds into `build/site`; both are gitignored. A link in
`docs/` that leaves it (`../contracts/…`) becomes a link to the same path on
GitHub. The build fails on a broken link or anchor, a page missing from the
navigation, a Mermaid block that does not parse, and a site that would load
Mermaid from anywhere but itself.

Tests: `python3 -m unittest discover -s docs-site`.

## Mermaid

The site carries its own `mermaid.min.js`, copied from the version pinned in
`package.json`, instead of the one Zensical loads from unpkg.com by default,
whose major version floats. That relies on Zensical 0.1.6's behavior, not on a
documented setting: its bundle loads Mermaid from unpkg only when no global
`mermaid` is defined. `build.py` checks the built site and fails when a version
bump changes it.

## Updating Zensical or Mermaid

Zensical: change `requirements.in`, then
`uv pip compile requirements.in --generate-hashes --python-version 3.11 -o requirements.txt`.
Mermaid: change its version in `package.json`, then `npm install`. Build the
site and look at a page with a diagram before merging either.
