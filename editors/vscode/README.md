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
    `.invar/approvers`. Each context file shows its size as the agents receive it, and the
    view's description the binding context against its limit, `8312 / 9000`, both from
    `invar context size --json`. A context file whose output is above 90% of the limit has
    a warning icon, and one over it, which invar refuses, an error icon; the tooltip says
    which output and how long. Sizes need `invar` 1.2.0 or later; with an older one the
    files are listed as before.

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
- **Audit**, on a draft Plan with no problems, in the Plans view and in the
  preview: puts `/invar:plan-audit <TICKET>` in Claude Code's prompt box, **not
  sent**, the same way. Approved Plans, Plans changed after approval and drafts
  with problems have no Audit button, since the audit begins only on a valid
  draft. It never adds `--restart`: to audit again, type it yourself.

- **Test plans**, in a test repository: a folder whose `invar.yaml` has a
  `tests` section. The Plans view shows a **Test plans** group, beside a
  **Plans** group when the folder has Plans too. Each test plan under
  `.invar/tests/` is listed with its state, as `invar test-plan check`
  classifies it: `draft`, `approved`, `changed after approval`,
  `approved without its values`, `stale source` or `invalid`, and its number of
  problems. A `tests` section that cannot be used is one line saying why.
  Everything shown comes from `invar test-plan list --json` and
  `invar test-plan render --json`; the extension reads no test plan itself.
  - **Plan Tests for a PR…**, on the Test plans group and the view's title:
    asks for the ticket and the link of the application's pull request, and
    puts `/invar:test-plan <TICKET> <link>` in Claude Code's prompt box, **not
    sent**.
  - On each test plan, by its state, each typed and **not sent**:

    | State | Buttons |
    |---|---|
    | `draft`, no problem | **Approve**: `/invar:test-approve <TICKET>`; in the preview, while an open question has no answer, **Approve, accepting N unanswered questions**: `/invar:test-approve <TICKET> --accept-open-questions` |
    | `changed after approval`, `approved without its values` | **Approve again**: `/invar:test-approve <TICKET> --reapprove`, with `--accept-open-questions` in the preview as above |
    | `approved` | **Write tests**: `/invar:test-write <TICKET>`; **Close**, once the tests are committed and reviewed: `/invar:test-done <TICKET>` |
    | every state | **Refresh from PR**: `/invar:test-plan <TICKET> <link> --refresh` |

    The link is built from the test plan's own `Source-repository` and
    `Source-pr`, as the CLI reads them, never from the folder's name. Without
    Claude Code's extension, Approve's new terminal gets
    `invar test-plan approve <TICKET>` typed in and not run.
  - **The test plan preview**, on a click: the state banner (for a stale
    source, both checksums, where each was read and the next step), the
    problems and warnings at their lines, the table of test cases (excluded
    rows with their reason, retired rows struck through), for each test case
    the file and line where its title is written (click to open; several are
    all listed, none is said), the notes, the buttons, and the test plan as
    written. A title is found by a text search under `tests.dir` and in the
    file a row extends, by the rule `invar test-plan results` matches a test
    with: the ticket, one test case id, and the row's covers in the last
    bracket, on one line. Files over 1 MiB are not searched. Once the test plan
    is closed, the ticket leaves the group, and an open preview says it was closed.
  - **Results**: with `invar.testResults` set, each test case of an approved
    test plan shows `passed`, `failed`, `not run (skipped)`,
    `not run (no test)` or `several`, as `invar test-plan results` reads the
    reports, and the notes it would print. Each report is listed with when it
    was made: one from before the approval is **stale: not counted**, and its
    test cases show `not run (stale report)`, never `passed`; one whose age
    cannot be checked is **age unknown**, with the reason.

  Test plans need `invar` 1.2.0 or later. With an older one, the Test plans
  group says so in a folder that has `.invar/tests/`, and Plans work as before.

The preview refreshes when a Plan or a test plan, a file it links to, a file
under the test plan's `tests.dir` (so a test `/invar:test-write` writes is
linked at once), or a report changes; the sidebar when anything under `.invar/` or a context file
changes.

## Requirements

The `invar` binary, 0.4.0 or later (1.2.0 or later for Test plans), found in this order:

1. the setting `invar.path`;
2. `invar` on `PATH`;
3. the binary of the Invar plugin installed in Claude Code: the installation for this
   folder, then yours for every folder, then one for any other project on this
   machine, `invar@invar` before another marketplace's and the newest version first.

The **Invar** Output channel says which one it uses, once and again when it changes:
`invar 1.2.0 (invar@invar) from the installation for /home/rade/shop`. The tooltip of
`invar.yaml` in the Settings view says it too. When none is found, the message offers
to copy the two commands that install the plugin for this folder (`--scope project`,
shared through the repository) or for every folder on this machine.

See [installing Invar](https://github.com/radomirbrkovic/invar/blob/main/docs/INSTALL.md#optional-the-plan-preview-in-vs-code).

## Settings

| Setting | Meaning |
|---|---|
| `invar.path` | The `invar` binary to run. User settings only: a workspace cannot choose the program the extension runs. |
| `invar.results` | JUnit reports, relative to the workspace folder, passed as `--results`. Empty: no results are shown. |
| `invar.testResults` | JUnit reports of the end-to-end tests, such as Playwright's `results/junit.xml`, relative to the workspace folder, passed to `invar test-plan render --results`. Apart from `invar.results`: a folder can be both an application and a test repository, and Playwright's report is not one `plan render` reads. Empty: no results are shown. |

## License

MIT OR Apache-2.0.
