# Changelog

The extension's version follows the release of Invar it is made for. Invar's
own changes are in its [CHANGELOG](https://github.com/radomirbrkovic/invar/blob/main/CHANGELOG.md).

## Unreleased

- The **Open Plan Preview to the Side** button and the preview's tab show the
  Invar mark instead of a generic preview icon.

## 0.4.0

The first release, for Invar 0.4.0.

- **Invar Plans** in the Explorer: every Plan under `.invar/plans/`, with its
  state.
- **Invar: Open Plan Preview to the Side**: the state banner, what stops the
  Plan from being approved, the Plan as written with its case tables and
  mermaid diagrams drawn, each criterion with the tests locked for it and their
  results, the business invariants named or not, and the Plan audit.
- **Approve**: builds `/invar:approve <TICKET>` with the flags you tick and puts
  it in Claude Code's prompt box, not sent.
- Every value comes from `invar plan render --json`; the extension never writes
  a file in your workspace. With an `invar` older than 0.4.0, which has no
  `plan render`, it says what to update instead of showing the error.
