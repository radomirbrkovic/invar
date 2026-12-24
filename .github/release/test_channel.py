#!/usr/bin/env python3
"""Tests for channel.py, run as release.yml runs it: a process with the
environment GitHub Actions sets. Run with `python3 -I .github/release/test_channel.py`."""

import json
import os
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "channel.py")
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def repo(directory, plugin="1.2.0", cargo="1.2.0"):
    os.makedirs(os.path.join(directory, "plugin", ".claude-plugin"))
    os.makedirs(os.path.join(directory, "core"))
    with open(os.path.join(directory, "plugin", ".claude-plugin", "plugin.json"), "w") as f:
        json.dump({"name": "invar", "version": plugin}, f)
    with open(os.path.join(directory, "core", "Cargo.toml"), "w") as f:
        f.write(f'[package]\nname = "invar"\nversion = "{cargo}"\n\n[dependencies]\nversion_check = "1.0.0"\n')
    return directory


def run(*args, env=None):
    base = {k: v for k, v in os.environ.items() if not k.startswith("GITHUB_")}
    return subprocess.run([sys.executable, "-I", SCRIPT, *args], env={**base, **(env or {})}, capture_output=True, text=True)


def tag(name):
    return {"GITHUB_EVENT_NAME": "push", "GITHUB_REF_TYPE": "tag", "GITHUB_REF_NAME": name}


def outputs(result):
    return dict(line.split("=", 1) for line in result.stdout.splitlines())


class Decide(unittest.TestCase):
    def decide(self, env, plugin="1.2.0", cargo="1.2.0"):
        with tempfile.TemporaryDirectory() as d:
            return run("decide", "--root", repo(d, plugin, cargo), env=env)

    def test_stable_tag_publishes_on_dist_as_invar(self):
        result = self.decide(tag("v1.2.0"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            outputs(result),
            {"publish": "true", "version": "1.2.0", "branch": "dist", "marketplace": "invar", "prerelease": "false"},
        )

    def test_beta_tag_publishes_on_dist_beta_as_invar_beta(self):
        result = self.decide(tag("v1.2.0-beta.1"), plugin="1.2.0-beta.1", cargo="1.2.0-beta.1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            outputs(result),
            {"publish": "true", "version": "1.2.0-beta.1", "branch": "dist-beta", "marketplace": "invar-beta", "prerelease": "true"},
        )

    def test_any_pre_release_part_is_a_beta(self):
        for name in ["v1.2.0-rc.1", "v2.0.0-alpha", "v1.2.0-0.3.7", "v1.2.0-x-y.1"]:
            with self.subTest(name):
                result = self.decide(tag(name), plugin=name[1:], cargo=name[1:])
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(outputs(result)["branch"], "dist-beta")

    def test_tag_and_files_that_disagree_fail(self):
        # The files are the stable 1.2.0; the tag is the beta.
        result = self.decide(tag("v1.2.0-beta.1"))
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertIn("::error::tag v1.2.0-beta.1, but", result.stderr)

    def test_plugin_and_cargo_that_disagree_fail_on_a_tag_and_without_one(self):
        for env in [tag("v1.2.0"), tag("v1.2.0-beta.1"), {"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF_TYPE": "branch", "GITHUB_REF_NAME": "main"}]:
            with self.subTest(env["GITHUB_REF_NAME"]):
                result = self.decide(env, plugin="1.2.0-beta.1", cargo="1.2.0")
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, "")
                self.assertIn("plugin.json is 1.2.0-beta.1, but core/Cargo.toml is 1.2.0", result.stderr)

    def test_malformed_tags_fail(self):
        for name in ["v1.2", "v1.2.0.1", "vnext", "v01.2.0", "v1.2.0-", "v1.2.0-beta..1", "v1.2.0-beta.01", "v1.2.0+build.5", "1.2.0", "v1.2.0 "]:
            with self.subTest(name):
                result = self.decide(tag(name))
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, "")
                self.assertIn("is not vMAJOR.MINOR.PATCH", result.stderr)

    def test_a_run_without_a_tag_publishes_nothing(self):
        result = self.decide({"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF_TYPE": "branch", "GITHUB_REF_NAME": "main"})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            outputs(result),
            {"publish": "false", "version": "1.2.0", "branch": "", "marketplace": "invar", "prerelease": "false"},
        )

    def test_a_manual_run_started_on_a_tag_publishes_nothing(self):
        for name in ["v1.2.0", "v1.2.0-beta.1"]:
            with self.subTest(name):
                env = {"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF_TYPE": "tag", "GITHUB_REF_NAME": name}
                result = self.decide(env)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(outputs(result)["publish"], "false")
                self.assertEqual(outputs(result)["branch"], "")

    def test_no_environment_at_all_publishes_nothing(self):
        result = self.decide({})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs(result)["publish"], "false")

    def test_missing_version_fails(self):
        with tempfile.TemporaryDirectory() as d:
            repo(d)
            with open(os.path.join(d, "core", "Cargo.toml"), "w") as f:
                f.write('[package]\nname = "invar"\n')
            result = run("decide", "--root", d, env=tag("v1.2.0"))
        self.assertEqual(result.returncode, 1)
        self.assertIn("core/Cargo.toml has no [package] version", result.stderr)

    def test_this_repository_agrees_with_itself(self):
        # plugin.json and Cargo.toml on this commit name the same version.
        result = run("decide", "--root", ROOT, env={})
        self.assertEqual(result.returncode, 0, result.stderr)


class Marketplace(unittest.TestCase):
    def write(self, name):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "marketplace.json")
            result = run("marketplace", "--name", name, "--source", os.path.join(ROOT, "plugin", "marketplace.json"), "--out", out)
            if result.returncode != 0:
                return result, None
            with open(out) as f:
                return result, f.read()

    def test_beta_renames_the_marketplace_and_not_the_plugin(self):
        result, text = self.write("invar-beta")
        self.assertEqual(result.returncode, 0, result.stderr)
        document = json.loads(text)
        self.assertEqual(document["name"], "invar-beta")
        self.assertEqual([p["name"] for p in document["plugins"]], ["invar"])

    def test_stable_is_the_source_unchanged(self):
        result, text = self.write("invar")
        self.assertEqual(result.returncode, 0, result.stderr)
        with open(os.path.join(ROOT, "plugin", "marketplace.json")) as f:
            self.assertEqual(json.loads(text), json.load(f))

    def test_any_other_name_is_refused(self):
        result, text = self.write("")
        self.assertEqual(result.returncode, 1)
        self.assertIsNone(text)


if __name__ == "__main__":
    unittest.main()
