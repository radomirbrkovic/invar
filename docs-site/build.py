#!/usr/bin/env python3
"""Builds the documentation site from docs/.

    python3 docs-site/build.py

Needs Zensical from requirements.txt and the Node packages from package.json
(`npm ci` in docs-site/). Uses only Python's standard library itself.

1. Copies docs/ into build/docs, with CHANGELOG.md from the repository root,
   the home page (index.md), this directory's assets/, the logo and favicon
   from assets/logo/, and Mermaid from node_modules/.
2. Rewrites every relative link that leaves docs/ into a link to the same path
   on GitHub; a link inside docs/ is left as written.
3. Fails when a staged page is neither in the nav nor excluded, when the home
   page's opening or comparison differs from README.md or docs/COMPARISON.md,
   or when a Mermaid block does not parse (check-mermaid.mjs).
4. Runs `zensical build`, strict: a broken link or anchor fails it.
5. Checks the built site loads Mermaid from itself, never from unpkg.com.

docs/ is never written to: it stays plain Markdown that reads on GitHub.
"""

import posixpath
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
BUILD = HERE / "build"
STAGE = BUILD / "docs"
SITE = BUILD / "site"
CONFIG = HERE / "zensical.toml"

GITHUB = "https://github.com/radomirbrkovic/invar/blob/main/"

# The logo files the site uses: theme.logo and theme.favicon in zensical.toml,
# and the light-scheme logo in assets/stylesheets/invar.css.
LOGO = ["invar-mark-dark.svg", "invar-mark-light.svg", "invar-icon.svg"]

MERMAID = HERE / "node_modules" / "mermaid"


class BuildError(Exception):
    pass


# --- Links -------------------------------------------------------------------

FENCE_OPEN = re.compile(r"^\s*(`{3,}|~{3,})")
FENCE_CLOSE = re.compile(r"^\s*(`{3,}|~{3,})\s*$")
CODE_SPAN = re.compile(r"(`+).+?\1")
INLINE_LINK = re.compile(r"(\]\(\s*<?)([^)\s>]+)")
REFERENCE_DEFINITION = re.compile(r"^(\s{0,3}\[[^\]]+\]:\s*<?)([^\s>]+)")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")


def site_path(repo_path):
    """Where a repository file is in the staged site, or None if it is not."""
    if repo_path == "CHANGELOG.md":
        return "CHANGELOG.md"
    if repo_path.startswith("docs/") and repo_path != "docs/README.md":
        return repo_path[len("docs/"):]
    return None


def rewrite_target(target, source):
    """The link target as the site needs it, for a link in the repository file
    `source` (a path relative to the repository root, such as docs/USAGE.md).

    From a page in docs/, a target inside docs/ is returned as written, and one
    that leaves docs/ becomes the same path on GitHub, CHANGELOG.md included.
    From CHANGELOG.md, a target in docs/ is made relative to the staged page.
    URLs and anchors are left alone.
    """
    if not target or target.startswith(("#", "/")) or SCHEME.match(target):
        return target
    path, hash_, fragment = target.partition("#")
    if not path:
        return target
    resolved = posixpath.normpath(posixpath.join(posixpath.dirname(source), path))
    if resolved == ".." or resolved.startswith("../"):
        raise BuildError(f"{source}: link {target} leaves the repository")
    trailing = "/" if path.endswith("/") and resolved != "." else ""
    on_site = site_path(resolved)
    if source.startswith("docs/"):
        if on_site is not None and resolved.startswith("docs/"):
            return target
    elif on_site is not None:
        here = posixpath.dirname(site_path(source))
        return posixpath.relpath(on_site, here or ".") + trailing + hash_ + fragment
    if resolved == ".":
        resolved = ""
    return GITHUB + resolved + trailing + hash_ + fragment


def rewrite_links(text, source):
    """`text`, a Markdown file at `source`, with every link target rewritten by
    rewrite_target. Links in fenced code and code spans are examples, not
    links, and are left alone."""

    def outside_code_spans(line):
        parts, last = [], 0
        for span in CODE_SPAN.finditer(line):
            parts.append(rewrite_line(line[last:span.start()]))
            parts.append(span.group(0))
            last = span.end()
        parts.append(rewrite_line(line[last:]))
        return "".join(parts)

    def rewrite_line(segment):
        segment = REFERENCE_DEFINITION.sub(
            lambda m: m.group(1) + rewrite_target(m.group(2), source), segment
        )
        return INLINE_LINK.sub(
            lambda m: m.group(1) + rewrite_target(m.group(2), source), segment
        )

    out, fence = [], None
    for line in text.split("\n"):
        if fence:
            close = FENCE_CLOSE.match(line)
            if close and close.group(1)[0] == fence[0] and len(close.group(1)) >= len(fence):
                fence = None
            out.append(line)
            continue
        opening = FENCE_OPEN.match(line)
        if opening:
            fence = opening.group(1)
            out.append(line)
            continue
        out.append(outside_code_spans(line))
    return "\n".join(out)


# --- Staging -----------------------------------------------------------------


def stage():
    if BUILD.exists():
        shutil.rmtree(BUILD)
    shutil.copytree(REPO / "docs", STAGE)
    shutil.copy(REPO / "CHANGELOG.md", STAGE / "CHANGELOG.md")
    for page in sorted(STAGE.rglob("*.md")):
        rel = page.relative_to(STAGE).as_posix()
        source = "CHANGELOG.md" if rel == "CHANGELOG.md" else "docs/" + rel
        page.write_text(rewrite_links(page.read_text(encoding="utf-8"), source), encoding="utf-8")

    # The home page and the site's own assets are not in docs/, and their links
    # point at staged pages already.
    shutil.copy(HERE / "index.md", STAGE / "index.md")
    shutil.copytree(HERE / "assets", STAGE / "assets", dirs_exist_ok=True)
    (STAGE / "assets" / "logo").mkdir(parents=True, exist_ok=True)
    for name in LOGO:
        shutil.copy(REPO / "assets" / "logo" / name, STAGE / "assets" / "logo" / name)

    if not (MERMAID / "dist" / "mermaid.min.js").is_file():
        raise BuildError("no node_modules/mermaid: run `npm ci` in docs-site/ first")
    scripts = STAGE / "assets" / "javascripts"
    scripts.mkdir(parents=True, exist_ok=True)
    shutil.copy(MERMAID / "dist" / "mermaid.min.js", scripts / "mermaid.min.js")
    shutil.copy(MERMAID / "LICENSE", scripts / "mermaid.LICENSE.txt")


# --- Checks before the build -------------------------------------------------


def nav_pages(entries):
    for entry in entries:
        if isinstance(entry, str):
            yield entry
        elif isinstance(entry, dict):
            for value in entry.values():
                if isinstance(value, list):
                    yield from nav_pages(value)
                else:
                    yield value
        else:
            raise BuildError(f"zensical.toml: nav entry not understood: {entry!r}")


def excluded_pages(exclude_docs):
    """exclude_docs as a set of paths. Only anchored, literal paths are
    accepted, so the check below means what it says."""
    paths = set()
    for line in exclude_docs.splitlines():
        line = line.strip()
        if not line:
            continue
        if not line.startswith("/") or any(c in line for c in "*?[!"):
            raise BuildError(
                f"zensical.toml: exclude_docs pattern {line!r}: build.py accepts only "
                "anchored literal paths such as /README.md"
            )
        paths.add(line[1:])
    return paths


def check_nav(config, stage_dir):
    """Every staged page is in the nav or excluded, and every nav page exists."""
    pages = {p.relative_to(stage_dir).as_posix() for p in stage_dir.rglob("*.md")}
    listed = {p for p in nav_pages(config["project"]["nav"]) if not SCHEME.match(p)}
    excluded = excluded_pages(config["project"].get("exclude_docs", ""))
    problems = [f"{p} is neither in the nav nor excluded" for p in sorted(pages - listed - excluded)]
    problems += [f"{p} is in the nav but is not a page" for p in sorted(listed - pages)]
    if problems:
        raise BuildError("zensical.toml:\n  " + "\n  ".join(problems))


TABLE_ROW = re.compile(r"^\|(.*)\|\s*$")
LINK_TEXT = re.compile(r"^\[(.+?)\]\(")


def table_after(text, heading):
    """The first table after `heading` (a line of `text`), as a list of dicts
    from header to cell, keyed by the first cell's link text."""
    lines = text.split("\n")
    start = lines.index(heading)
    rows = []
    for line in lines[start + 1:]:
        match = TABLE_ROW.match(line)
        if match:
            rows.append([cell.strip() for cell in match.group(1).split("|")])
        elif rows:
            break
    header, body = rows[0], rows[2:]
    table = {}
    for row in body:
        name = LINK_TEXT.match(row[0])
        table[name.group(1) if name else row[0]] = dict(zip(header[1:], row[1:]))
    return header, table


def check_comparison(home_text, comparison_text):
    """The home page's comparison is the "At a glance" table of COMPARISON.md,
    with fewer columns: the same tools, and the same text in every cell."""
    home_header, home = table_after(home_text, "<!-- comparison: the At a glance table of COMPARISON.md -->")
    full_header, full = table_after(comparison_text, "## At a glance")
    problems = []
    if set(home) != set(full):
        problems.append(f"tools {sorted(home)}, COMPARISON.md has {sorted(full)}")
    for column in home_header[1:]:
        if column not in full_header:
            problems.append(f"column {column!r} is not in COMPARISON.md")
    for tool in sorted(set(home) & set(full)):
        for column, cell in home[tool].items():
            if column in full[tool] and full[tool][column] != cell:
                problems.append(f"{tool}, {column}: {cell!r}, COMPARISON.md has {full[tool][column]!r}")
    if problems:
        raise BuildError("docs-site/index.md, the comparison:\n  " + "\n  ".join(problems))


OPENING = "<!-- opening: the first paragraph of README.md, checked by build.py -->"


def check_opening(home_text, readme_text):
    """The home page's opening paragraph is the README's, word for word."""
    after = home_text.split(OPENING, 1)[1].strip()
    paragraph = " ".join(after.split("\n\n", 1)[0].split())
    readme = " ".join(readme_text.split())
    if paragraph not in readme:
        raise BuildError(
            "docs-site/index.md: the opening paragraph is not the one in README.md"
        )


def check_mermaid():
    result = subprocess.run(["node", "check-mermaid.mjs", str(STAGE)], cwd=HERE)
    if result.returncode != 0:
        raise BuildError(
            "a Mermaid block does not parse (the path is of the staged page; "
            "a docs/ page keeps its line numbers)"
        )


# --- The build, and the check after it --------------------------------------


def zensical_build():
    result = subprocess.run(
        [sys.executable, "-m", "zensical", "build", "--clean", "-f", str(CONFIG)], cwd=HERE
    )
    if result.returncode != 0:
        raise BuildError("zensical build failed")


MERMAID_GUARD = 'typeof mermaid=="undefined"'
LOCAL_MERMAID = re.compile(r'<script src="[^"]*assets/javascripts/mermaid\.min\.js"')


def check_site(site_dir):
    """The site loads the pinned Mermaid it carries, never one from unpkg.com.

    This relies on Zensical 0.1.6's behavior, not on a documented setting: its
    bundle loads https://unpkg.com/mermaid@12 only when no global `mermaid` is
    defined, and extra_javascript defines one. When a version bump changes
    that, this check fails; look at how the new bundle loads Mermaid before
    changing it.
    """
    scripts = site_dir / "assets" / "javascripts"
    bundles = sorted(scripts.glob("bundle.*.min.js"))
    if len(bundles) != 1:
        raise BuildError(f"expected one Zensical bundle in {scripts}, found {len(bundles)}")
    if MERMAID_GUARD not in bundles[0].read_text(encoding="utf-8"):
        raise BuildError(
            f"{bundles[0].name} no longer has `{MERMAID_GUARD}`: Zensical may load "
            "Mermaid from unpkg.com even though the site carries its own"
        )
    problems, diagrams = [], 0
    for path in sorted(site_dir.rglob("*")):
        if path.suffix not in (".html", ".js") or path == bundles[0]:
            continue
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(site_dir).as_posix()
        if "unpkg.com" in text:
            problems.append(f"{rel} references unpkg.com")
        if path.suffix == ".html" and 'class="mermaid"' in text:
            diagrams += 1
            if not LOCAL_MERMAID.search(text):
                problems.append(f"{rel} has a diagram but does not load assets/javascripts/mermaid.min.js")
    if diagrams == 0:
        problems.append("no built page has a diagram, so nothing above was checked")
    if problems:
        raise BuildError("the built site:\n  " + "\n  ".join(problems))


def main():
    try:
        config = tomllib.loads(CONFIG.read_text(encoding="utf-8"))
        stage()
        check_nav(config, STAGE)
        home = (STAGE / "index.md").read_text(encoding="utf-8")
        check_opening(home, (REPO / "README.md").read_text(encoding="utf-8"))
        check_comparison(home, (STAGE / "COMPARISON.md").read_text(encoding="utf-8"))
        check_mermaid()
        zensical_build()
        check_site(SITE)
    except BuildError as error:
        print(f"build.py: {error}", file=sys.stderr)
        return 1
    print(f"build.py: the site is in {SITE.relative_to(REPO)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
