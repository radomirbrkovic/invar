"""Tests of build.py: python3 -m unittest discover -s docs-site"""

import re
import tomllib
import unittest
from pathlib import Path

import build
from build import GITHUB, BuildError, rewrite_links, rewrite_target


class RewriteTarget(unittest.TestCase):
    def test_a_link_inside_docs_is_left_as_written(self):
        for target in ["INSTALL.md", "INSTALL.md#signed-approvals", "media/split.gif", "./USAGE.md"]:
            self.assertEqual(rewrite_target(target, "docs/USAGE.md"), target)

    def test_a_link_that_leaves_docs_goes_to_github(self):
        cases = {
            "../contracts/formats/plan-render.md": GITHUB + "contracts/formats/plan-render.md",
            "../contracts/formats/": GITHUB + "contracts/formats/",
            "../README.md#status": GITHUB + "README.md#status",
            "../CHANGELOG.md": GITHUB + "CHANGELOG.md",
            "../core/tests/commands_doc.rs": GITHUB + "core/tests/commands_doc.rs",
        }
        for target, expected in cases.items():
            self.assertEqual(rewrite_target(target, "docs/USAGE.md"), expected)

    def test_docs_readme_is_not_a_page_so_it_goes_to_github(self):
        self.assertEqual(rewrite_target("README.md", "docs/USAGE.md"), GITHUB + "docs/README.md")

    def test_urls_and_anchors_are_left_alone(self):
        for target in ["https://example.com/a.md", "mailto:a@example.com", "#status", "/abs.md"]:
            self.assertEqual(rewrite_target(target, "docs/USAGE.md"), target)

    def test_a_link_out_of_the_repository_fails(self):
        with self.assertRaises(BuildError):
            rewrite_target("../../elsewhere.md", "docs/USAGE.md")

    def test_the_changelog_links_into_docs_relative_and_elsewhere_to_github(self):
        self.assertEqual(rewrite_target("docs/USAGE.md#x", "CHANGELOG.md"), "USAGE.md#x")
        self.assertEqual(rewrite_target("docs/media/split.gif", "CHANGELOG.md"), "media/split.gif")
        self.assertEqual(
            rewrite_target("editors/vscode/CHANGELOG.md", "CHANGELOG.md"),
            GITHUB + "editors/vscode/CHANGELOG.md",
        )


class RewriteLinks(unittest.TestCase):
    def test_inline_image_and_reference_links(self):
        text = "\n".join([
            "See [the format](../contracts/formats/plan-header.md) and",
            "[the guide\n](INSTALL.md).",
            "![a cycle](media/full-cycle.gif)",
            "[ref]: ../README.md",
        ])
        self.assertEqual(
            rewrite_links(text, "docs/USAGE.md"),
            "\n".join([
                f"See [the format]({GITHUB}contracts/formats/plan-header.md) and",
                "[the guide\n](INSTALL.md).",
                "![a cycle](media/full-cycle.gif)",
                f"[ref]: {GITHUB}README.md",
            ]),
        )

    def test_code_is_not_rewritten(self):
        text = "\n".join([
            "Write `[x](../README.md)` in a span.",
            "````markdown",
            "```mermaid",
            "[x](../README.md)",
            "```",
            "[y](../README.md)",
            "````",
            "~~~",
            "[z](../README.md)",
            "~~~",
        ])
        self.assertEqual(rewrite_links(text, "docs/USAGE.md"), text)


LINK = re.compile(r"\]\(\s*<?([^)\s>]+)")


class TheRealDocs(unittest.TestCase):
    """Over docs/ as it is: a link inside docs/ is byte for byte the same, and
    the only lines that change are those with a link that leaves it."""

    def test_only_links_that_leave_docs_change(self):
        docs = build.REPO / "docs"
        changed = 0
        for page in sorted(docs.rglob("*.md")):
            source = "docs/" + page.relative_to(docs).as_posix()
            before = page.read_text(encoding="utf-8").split("\n")
            after = rewrite_links("\n".join(before), source).split("\n")
            self.assertEqual(len(before), len(after), source)
            for old, new in zip(before, after):
                if old == new:
                    continue
                changed += 1
                old_targets, new_targets = LINK.findall(old), LINK.findall(new)
                self.assertEqual(len(old_targets), len(new_targets), f"{source}: {old}")
                for o, n in zip(old_targets, new_targets):
                    if o == n:
                        continue
                    self.assertTrue(o.startswith("../") or o == "README.md", f"{source}: {o} changed")
                    self.assertTrue(n.startswith(GITHUB), f"{source}: {o} became {n}")
        self.assertGreater(changed, 0, "no link leaves docs/, so nothing was checked")


class Nav(unittest.TestCase):
    def setUp(self):
        self.config = tomllib.loads(build.CONFIG.read_text(encoding="utf-8"))

    def test_the_nav_is_in_the_agreed_order(self):
        titles = [next(iter(entry)) for entry in self.config["project"]["nav"]]
        self.assertEqual(
            titles,
            ["Home", "Quickstart", "Install", "Usage", "Workflow", "Commands", "Comparison", "FAQ", "Design", "Changelog"],
        )

    def test_every_page_of_docs_is_in_the_nav_or_excluded(self):
        pages = {p.name for p in (build.REPO / "docs").glob("*.md")} | {"index.md", "CHANGELOG.md"}
        listed = set(build.nav_pages(self.config["project"]["nav"]))
        excluded = build.excluded_pages(self.config["project"]["exclude_docs"])
        self.assertEqual(pages - listed - excluded, set())

    def test_an_unanchored_exclude_pattern_is_refused(self):
        with self.assertRaises(BuildError):
            build.excluded_pages("*.tmp")


if __name__ == "__main__":
    unittest.main()
