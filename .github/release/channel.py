#!/usr/bin/env python3
"""Which channel a run of release.yml publishes on, and the marketplace for it (#273).

Two commands, each run by the workflow and by test_channel.py:

  channel.py decide --root <repo>
      Reads GITHUB_EVENT_NAME, GITHUB_REF_TYPE and GITHUB_REF_NAME, and the
      versions in plugin/.claude-plugin/plugin.json and core/Cargo.toml under
      <repo>. Prints `key=value` lines for $GITHUB_OUTPUT:

        publish      true on a pushed v* tag, false otherwise
        version      the version both files name
        branch       dist or dist-beta; empty when publish is false
        marketplace  invar or invar-beta
        prerelease   true for a tag with a pre-release part

      Exits 1, with a ::error:: line, when the two files disagree, when a tag
      is not vMAJOR.MINOR.PATCH with an optional -pre-release part, or when the
      tag names another version than the files.

  channel.py marketplace --name <name> --source <file> --out <file>
      Writes the marketplace file with its `name` set to <name>. The plugin's
      own name is not touched, so its commands stay /invar:...

Only a pushed tag publishes. A manual run (workflow_dispatch), even one started
on a tag, builds and checks and publishes nothing: `dist` changes only on a
stable tag someone pushed.
"""

import json
import os
import re
import sys
import tomllib

STABLE = {"branch": "dist", "marketplace": "invar"}
BETA = {"branch": "dist-beta", "marketplace": "invar-beta"}

# Semver 2.0.0 without build metadata: a `+build` in a tag would publish a
# version the plugin and Cargo cannot tell apart from the one without it.
NUMBER = r"(?:0|[1-9]\d*)"
IDENT = r"(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)"
TAG = re.compile(rf"^v({NUMBER}\.{NUMBER}\.{NUMBER})(?:-({IDENT}(?:\.{IDENT})*))?$")


class Refusal(Exception):
    pass


def plugin_version(root):
    path = os.path.join(root, "plugin", ".claude-plugin", "plugin.json")
    try:
        with open(path, encoding="utf-8") as f:
            version = json.load(f).get("version")
    except (OSError, ValueError) as e:
        raise Refusal(f"cannot read the version in plugin/.claude-plugin/plugin.json: {e}")
    if not isinstance(version, str):
        raise Refusal("plugin/.claude-plugin/plugin.json has no version")
    return version


def cargo_version(root):
    path = os.path.join(root, "core", "Cargo.toml")
    try:
        with open(path, "rb") as f:
            version = tomllib.load(f).get("package", {}).get("version")
    except (OSError, ValueError) as e:
        raise Refusal(f"cannot read the version in core/Cargo.toml: {e}")
    if not isinstance(version, str):
        raise Refusal("core/Cargo.toml has no [package] version")
    return version


def decide(root, env):
    plugin = plugin_version(root)
    cargo = cargo_version(root)
    if plugin != cargo:
        raise Refusal(f"plugin/.claude-plugin/plugin.json is {plugin}, but core/Cargo.toml is {cargo}")

    pushed_tag = env.get("GITHUB_EVENT_NAME") == "push" and env.get("GITHUB_REF_TYPE") == "tag"
    if not pushed_tag:
        return {"publish": "false", "version": plugin, "branch": "", "marketplace": STABLE["marketplace"], "prerelease": "false"}

    tag = env.get("GITHUB_REF_NAME", "")
    match = TAG.match(tag)
    if match is None:
        raise Refusal(f"tag {tag!r} is not vMAJOR.MINOR.PATCH, with an optional -pre-release part")
    tagged = tag[1:]
    if tagged != plugin:
        raise Refusal(f"tag {tag}, but plugin/.claude-plugin/plugin.json and core/Cargo.toml are {plugin}")
    channel = BETA if match.group(2) is not None else STABLE
    return {
        "publish": "true",
        "version": tagged,
        "branch": channel["branch"],
        "marketplace": channel["marketplace"],
        "prerelease": "true" if channel is BETA else "false",
    }


def marketplace(name, source, out):
    with open(source, encoding="utf-8") as f:
        document = json.load(f)
    document["name"] = name
    with open(out, "w", encoding="utf-8") as f:
        json.dump(document, f, indent=2)
        f.write("\n")


def main(argv):
    args = dict(zip(argv[1::2], argv[2::2]))
    try:
        if argv[:1] == ["decide"] and set(args) == {"--root"}:
            for key, value in decide(args["--root"], os.environ).items():
                print(f"{key}={value}")
            return 0
        if argv[:1] == ["marketplace"] and set(args) == {"--name", "--source", "--out"}:
            if args["--name"] not in (STABLE["marketplace"], BETA["marketplace"]):
                raise Refusal(f"marketplace name {args['--name']!r} is neither invar nor invar-beta")
            marketplace(args["--name"], args["--source"], args["--out"])
            return 0
    except Refusal as e:
        print(f"::error::{e}", file=sys.stderr)
        return 1
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
