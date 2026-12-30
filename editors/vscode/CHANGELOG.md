# Changelog

The extension's major version follows the release of Invar it is made for;
its minor and patch versions are its own. Up to 1.0.0 the minor version
followed Invar's too. Invar's own changes are in its [CHANGELOG](https://github.com/radomirbrkovic/invar/blob/main/CHANGELOG.md).

## Unreleased

### Added

- **Close a test plan** (#281). An approved test plan has a **Close** button, in the
  tree and in its preview, that types `/invar:test-done <TICKET>` into Claude Code,
  **not sent**. After closing, the ticket leaves **Test plans**, and an open preview
  says the test plan was closed instead of showing invar's refusal.

- **A test plan with no test case is not shown as passed** (#268). With an `invar`
  that writes render 1.3.0, the preview shows `results`' own summary,
  `no test case to check: every id of the Plan is excluded`, and its warning, under the
  results; nothing is shown as passed. The warnings under the results are no longer
  styled as age warnings only. An excluded row's reason starts with its kind, such as
  `lower-level: …`, shown as written.

- **Open questions in the test plan's preview** (#267). Each question of the test
  plan's `## Open questions` is listed at its line, **answered** or **unanswered**,
  as `invar test-plan approve` reads it, above the buttons. While one has no
  answer, Approve becomes **Approve, accepting N unanswered questions…**, which
  types `/invar:test-approve <TICKET> --accept-open-questions`, **not sent**; answer
  each after `A:` in the file and Approve comes back. An approval that accepted
  questions says how many. The tree's buttons are unchanged. With an `invar` that
  writes render 1.1.0 or earlier, the preview is as before.

- **A stale report is not shown as passed** (#265). With `invar.testResults`
  set, the test plan's preview lists each report with when it was made. A report
  from before the approval is marked **stale: not counted**, a note says to run
  the tests again, and its test cases show `not run (stale report)`, never
  `passed`. A report whose age cannot be checked is marked **age unknown**, with
  the CLI's warning. The banner shows the time of the approval. With an `invar`
  that writes render 1.0.0, the preview is as before.

- **Audit** (#261). On a draft Plan with no problems, an **Audit** button in the
  Plans view and in the Plan's preview types `/invar:plan-audit <TICKET>` into Claude
  Code's prompt box, **not sent**, through the same path as Approve; without Claude
  Code's extension, a new terminal gets `claude '/invar:plan-audit <TICKET>'` typed in
  and not run. The command is built from the render, never from the page. An approved
  Plan, one changed after approval or approved without its values, and a draft with
  problems have no button: the audit begins only on a valid draft. Never with
  `--restart`: auditing again discards the earlier findings, so you type that yourself.

- **invar from any installation of the plugin** (#247). After the setting, `PATH`,
  the installation for this folder and yours, the extension uses an installation of
  the plugin for any other project on this machine: `invar@invar` before another
  marketplace's, the newest version first. Initialize Invar now works in a new folder
  when the plugin is installed for any project. The Output channel says which one it
  uses, once and when it changes, and so does the tooltip of `invar.yaml` in Settings;
  a message about an old `invar` names its installation. When none is found, the
  message copies the commands that install the plugin for this folder or for every
  folder on this machine, exactly as `docs/INSTALL.md` gives them.

- **Context sizes in Settings** (#245). Each context file shows its size as the agents
  receive it, and the Settings view's description shows the binding context against
  `context.binding_limit`, `8312 / 9000`, from `invar context size --json`. Above 90% of
  the limit a context file's icon is the theme's warning, over it the theme's error. A
  view's description cannot be coloured, so the colour is on the files. Editing
  `AI_CONTEXT.md` or `BUSINESS_CONTEXT.md` asks for the sizes again, and renders no Plan.
  Needs `invar` 1.2.0 or later; with an older one the files are listed as before.

- **Test plans** (#235). In a test repository, the Plans view shows a **Test
  plans** group: each test plan under `.invar/tests/` with its state, as
  `invar test-plan check` classifies it, from `invar test-plan list --json`.
  **Plan Tests for a PR…** asks for the ticket and the pull request's link and
  types `/invar:test-plan <TICKET> <link>`; on a test plan, by its state,
  **Approve** (`/invar:test-approve`, `--reapprove` for an approval that no
  longer holds), **Write tests** (`/invar:test-write`) and **Refresh from PR**
  (`/invar:test-plan <TICKET> <link> --refresh`, the link built from the test
  plan's `Source-` values). Each is typed and not sent. The test plan preview,
  from `invar test-plan render --json`, shows the state, the problems, the
  table with retired and excluded rows, the file and line of each test case's
  title, the notes and the test plan as written. The new setting
  `invar.testResults` names the end-to-end reports, shown per test case as
  `invar test-plan results` reads them. Test plans need `invar` 1.2.0 or later;
  Plans keep working with an older one.

- **Review** asks "Review this working tree, or a pull request?" (#234). For a
  pull request it takes the link, refuses a number alone, a host other than
  github.com and a repository none of the folder's remotes is, and puts
  `/invar:review <TICKET> --pr <link>` in the prompt box, not sent.

## 1.1.0

For Invar 1.0.

### Added

- **Initialize Invar** (#224). In a folder with neither `.invar/` nor
  `invar.yaml`, the Plans view says "This folder doesn't use Invar yet" and
  offers **Initialize Invar**, which runs `invar init --no-acceptance` at once,
  and **Initialize with locked acceptance tests…**, which asks for the test
  command, prefilled with a suggestion for Pest, PHPUnit, pytest or Vitest from
  the project's files, and runs `invar init --acceptance-run -- <command>`, with
  no shell. Both need `invar` 1.0.0 or later and say so, without running
  anything, when the one found is older. The output is in the **Invar** output
  channel. The extension still writes no file itself; it runs `invar init` only
  when you click.

## 1.0.0

For Invar 1.0.0.

### Fixed

- The Plans view no longer has an **Archive** node. `/invar:done` deletes a Plan,
  and nothing creates `.invar/archive/`, so the node could never show a closed
  cycle.

## 0.4.1

For Invar 0.4.0. The first release under the publisher `invar`.

- **The Invar sidebar**: an Invar icon in the activity bar, with the views
  **Plans** (each Plan with its state and the files of its directory, and the
  archived ones), **Logs** (`.invar/decisions/`, newest first), **Outputs**
  (`.invar/out/`) and **Settings** (`AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`,
  `invar.yaml`, `.invar/approvers`). Plans moved there from the Explorer.
- **Review**: puts `/invar:review <TICKET>` in Claude Code's prompt box, not
  sent.
- **Comments on a Pull Request**: from a pull request's link or number, puts
  `/invar:comments <TICKET> <NUMBER>` in Claude Code's prompt box, not sent.
  A link to a repository the folder has no remote for is refused.
- The extension starts in any folder with `.invar/` or `invar.yaml`, not only
  one with a Plan.
- Published under the publisher `invar`, as `invar.invar`. Up to 0.4.0 it was
  `radomirbrkovic.invar`: uninstall that one, which gets no more updates.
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
