# Invar for VS Code

Shows an [Invar](https://github.com/radomirbrkovic/invar) Plan the way the gate
needs it read: its state, its acceptance criteria with case tables and state
diagrams drawn, the business invariants it names or does not, the Plan audit,
and the acceptance tests locked for each criterion, case and transition.

It **decides nothing**. Every value it shows comes from
`invar plan render <TICKET> --json`, so it shows what `invar plan check`, the
gate and `invar acceptance run` would say, and nothing else. It writes no file
itself: the one thing that changes your workspace is **Initialize Invar**, which
runs `invar init` when you click it.

Works in VS Code, Cursor and other VS Code forks (from Open VSX).

## What you get

- **Initialize Invar**, in a folder that has neither `.invar/` nor
  `invar.yaml`: the Plans view says "This folder doesn't use Invar yet" and
  offers two buttons, the way Source Control offers *Initialize Repository*.
  Each asks which folder when several have no Invar yet, and needs `invar`
  1.0.0 or later: with an older one it says which it found, where, and runs
  nothing.
  - **Initialize Invar** runs `invar init --no-acceptance` in the folder at
    once, with no questions: locked acceptance tests are off, and `invar.yaml`
    holds their section commented out.
  - **Initialize with locked acceptance tests…** asks for the command that runs
    your tests, with `'{report}'` where the JUnit report goes and `'{files}'`
    where the test files go, and runs `invar init --acceptance-run -- <command>`.
    The box is filled with a suggestion from your project's files when there
    is one:

    | Found | Suggested |
    |---|---|
    | `vendor/bin/pest` | `vendor/bin/pest --colors=never --log-junit '{report}' '{files}'` |
    | `vendor/bin/phpunit` | `vendor/bin/phpunit --colors=never --log-junit '{report}' '{files}'` |
    | `pyproject.toml` or `pytest.ini` naming pytest | `pytest --junit-xml '{report}' '{files}'` |
    | `vitest` in `package.json`'s `devDependencies` | `npx vitest run --reporter=junit --outputFile '{report}' '{files}'` |

    The suggestion only fills the box: edit it or confirm it; Escape cancels
    and nothing is written. Jest gets no suggestion, because `jest-junit` takes
    the report's path from an environment variable or a config file, not from
    an argument. The command is split into arguments as a shell would split
    it, quotes respected and nothing expanded, and runs with no shell.

  The output of `invar init` is in the **Invar** output channel; if `invar`
  refuses (not a git repository, a command `invar.yaml` cannot hold), its own
  message is shown. The views appear as soon as the folder has `.invar/`. With
  some folders already using Invar, both are in the Plans view's title and in
  the command palette.

  To turn acceptance tests on later, uncomment the `acceptance` section in
  `invar.yaml` and set `run` to your test command (docs/INSTALL.md,
  [Acceptance tests](https://github.com/radomirbrkovic/invar/blob/main/docs/INSTALL.md#acceptance-tests)).
- **The Invar sidebar**, behind the Invar icon in the activity bar, with four
  views:
  - **Plans**: every Plan under `.invar/plans/`, with its state (`draft`,
    `approved`, `changed after approval`); expand one for the files of its
    directory. `/invar:done` deletes a Plan, so a closed cycle is not listed;
  - **Logs**: the decision log, `.invar/decisions/`, newest first;
  - **Outputs**: what Invar wrote under `.invar/out/`, such as Plan audits and
    PR descriptions;
  - **Settings**: what the team fills in once, `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`, `invar.yaml` and
    `.invar/approvers`.

  Click a file to open it.
- **Review**, on the Plans view and on each Plan: asks whether to review this
  working tree or a pull request, and puts `/invar:review <TICKET>`, or
  `/invar:review <TICKET> --pr <link>` with the pull request's link, in Claude
  Code's prompt box, **not sent**. A pull request needs its link on github.com,
  and one in another repository than the folder's remotes is refused.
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
