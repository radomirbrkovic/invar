---
title: Invar
---

# Invar

**Keep the specification fixed while an AI agent writes the code against it.**

<!-- opening: the first paragraph of README.md, checked by build.py -->
Invar is a Claude Code plugin that takes each ticket through a fixed cycle: an
agent drafts a Plan, you approve it, a coder agent writes the code against it,
and you close it. Where spec-driven tools help you write a specification, Invar
is the enforcement layer for the one you approved: a change to the Plan is
refused until you approve again, and so is a change to its acceptance tests once
a test-writer agent has locked them, by checks that run without a model.

[Quickstart](QUICKSTART.md){ .md-button .md-button--primary }
[Install](INSTALL.md){ .md-button }

## One ticket, from the request to the close

--8<-- "USAGE.md:cycle"

## The Plan, as you approve it

<!--
  PLACEHOLDER: replace this admonition with
  ![The Plan preview in VS Code: the Plan's state, its acceptance criteria with their case tables and diagrams drawn, and its locked tests.](assets/plan-preview.png)
  once docs-site/assets/plan-preview.png is added.
-->
!!! warning "Placeholder: screenshot to come"

    A screenshot of the VS Code Plan preview goes here, as
    `docs-site/assets/plan-preview.png`.

The [VS Code extension](https://github.com/radomirbrkovic/invar/blob/main/editors/vscode/README.md)
shows a Plan with its state, its case tables and diagrams drawn, and its locked
tests. It decides nothing.

## Invar compared

<!-- comparison: the At a glance table of COMPARISON.md -->
| | Checks done by | Approval of the specification |
|---|---|---|
| [GitHub Spec Kit](COMPARISON.md#github-spec-kit) | a model, through the agent's commands | review between steps; a recorded approval not documented |
| [Kiro](COMPARISON.md#kiro) | a program runs optional property-based tests (IDE only) | approval gates between phases, in Feature Specs |
| [Traycer](COMPARISON.md#traycer) | a review skill an agent runs | you approve the tickets |
| [Plan mode](COMPARISON.md#an-agents-plan-mode) | not documented | you approve the plan at a prompt |
| [`CLAUDE.md`](COMPARISON.md#rules-in-claudemd) | nothing: context, not enforcement | the team, through version control |
| [Invar](COMPARISON.md#invar) | a program, the `invar` CLI; the review and the audit are a model, and advisory | you, recorded with a checksum |

Every fact about another tool comes from its own documentation, as of 2026-12.
What each one does, what stays in the repository after the work, and the
sources: [the full comparison](COMPARISON.md).

## Start

- [Quickstart](QUICKSTART.md): one ticket from Plan to close, in five minutes.
- [Install](INSTALL.md): the plugin for a team or for yourself, acceptance
  tests, the optional CI checks.
