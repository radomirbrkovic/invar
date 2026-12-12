# Invar for VS Code

Shows an [Invar](https://github.com/radomirbrkovic/invar) Plan the way the gate
needs it read: its state, its acceptance criteria with case tables and state
diagrams drawn, the business invariants it names or does not, the Plan audit,
and the acceptance tests locked for each criterion, case and transition.

It **decides nothing**. Every value it shows comes from
`invar plan render <TICKET> --json`, so it shows what `invar plan check`, the
gate and `invar acceptance run` would say, and nothing else. It never writes a
file in your workspace.

Works in VS Code, Cursor and other VS Code forks (from Open VSX).

## What you get

- **The Invar sidebar**, behind the Invar icon in the activity bar, with four
  views:
  - **Plans**: every Plan under `.invar/plans/`, with its state (`draft`,
    `approved`, `changed after approval`); expand one for the files of its
    directory, and **Archive** for the closed cycles under `.invar/archive/`;
  - **Logs**: the decision log, `.invar/decisions/`, newest first;
  - **Outputs**: what Invar wrote under `.invar/out/`, such as Plan audits and
    PR descriptions;
  - **Settings**: what the team fills in once, `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`, `invar.yaml` and
    `.invar/approvers`.

  Click a file to open it.
- **Review**, on the Plans view and on each Plan: puts `/invar:review <TICKET>`
  in Claude Code's prompt box, **not sent**.
- **Comments on a Pull Request**, on the Plans view and on each Plan: paste the
  pull request's link (or its number), and it puts
  `/invar:comments <TICKET> <NUMBER>` in Claude Code's prompt box, **not
  sent**. A link to another repository than the folder's remotes is refused,
  since the skill reads the pull request from the folder's own repository.
- **Invar: Open Plan Preview to the Side**, from the tree or the editor title of
  a `spec.md`:
  - the state banner, with who approved and when, and both checksums when the
    Plan changed after approval;
  - what stops the Plan from being approved, each problem at its line;
  - the Plan as written, every section and anything before them, with tables
    and mermaid diagrams drawn: every byte the approval checksum covers;
  - each criterion, its cases and transitions, with the test files locked for
    each (click to open) and, when reports are set, `passed`, `not passed` or
    `not run`;
  - the business invariants, named or **NOT NAMED**, and what cites each;
  - the Plan audit lines, as the gate prints them.
- **Approve**: builds `/invar:approve <TICKET>` with the flags you tick, and
  puts it in Claude Code's prompt box, **not sent**. You read it and press
  Enter. Without Claude Code's extension, you pick a terminal running Claude
  Code, or a new terminal with `invar plan approve <TICKET>` typed in and not
  run. Review and Comments work the same way; their new terminal gets
  `claude '<command>'` typed in and not run.

The preview refreshes when a Plan, one of its locked tests or a report changes;
the sidebar when anything under `.invar/` or a context file changes.

## Requirements

The `invar` binary, 0.4.0 or later, found in this order:

1. the setting `invar.path`;
2. `invar` on `PATH`;
3. the binary of the Invar plugin installed in Claude Code.

See [installing Invar](https://github.com/radomirbrkovic/invar/blob/main/docs/INSTALL.md#optional-the-plan-preview-in-vs-code).

## Settings

| Setting | Meaning |
|---|---|
| `invar.path` | The `invar` binary to run. User settings only: a workspace cannot choose the program the extension runs. |
| `invar.results` | JUnit reports, relative to the workspace folder, passed as `--results`. Empty: no results are shown. |

## License

MIT OR Apache-2.0.
