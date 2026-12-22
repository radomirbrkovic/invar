# docs/

Project documentation.

- [`QUICKSTART.md`](QUICKSTART.md): one ticket from Plan to close, in five
  minutes, with nothing optional.
- [`INSTALL.md`](INSTALL.md): installing the plugin in a project, the optional
  terminal CLI, troubleshooting, and publishing a release.
- [`USAGE.md`](USAGE.md): the cycle, step by step: every command the developer
  runs, and what each agent does.
- [`WORKFLOW.md`](WORKFLOW.md): the whole flow, one engineer, two repositories:
  who acts at each step, from the ticket to the end-to-end tests, and a test
  repository in five minutes.
- [`COMMANDS.md`](COMMANDS.md): the command reference: one entry per slash
  command and per CLI command, checked against the code.
- [`DESIGN.md`](DESIGN.md): how Invar works: its parts, the cycle in detail,
  and why it is built the way it is.
- [`COMPARISON.md`](COMPARISON.md): Invar beside GitHub Spec Kit, Kiro,
  Traycer, an agent's plan mode and rules in `CLAUDE.md`, from their own
  documentation.
- [`FAQ.md`](FAQ.md): the questions that keep coming back.

Section references in code, contracts and notes (§4d, §13a, …) point into the
previous design document, revision v3.1, kept in history at
[`docs/DESIGN.md` at c29122d](https://github.com/radomirbrkovic/invar/blob/c29122d/docs/DESIGN.md).
New work is tracked in
[GitHub issues](https://github.com/radomirbrkovic/invar/issues), not in files.

## Belongs here

Documents about the system as a whole, written for people who use or evaluate
Invar.

## Must not

- **No component documentation.** Each component's `README.md` lives with the
  component, so it is read and updated together with its code.
- **No specifications other components depend on.** Anything the core, the
  plugin or a later component must agree on is a contract and belongs in
  `contracts/`. This directory explains; it does not define.
- **No roadmap or internal planning.** That lives in issues and the project
  board.

## Changing these documents

A behavior change updates `USAGE.md`, and `DESIGN.md` where it affects how the
system works, in the same PR that changes the behavior.
A command or flag added, renamed or removed updates `COMMANDS.md` too:
`core/tests/commands_doc.rs` fails until it does.
