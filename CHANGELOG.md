# Changelog

## Unreleased

One engineer, two repositories. A tester plans a ticket's end-to-end tests in a
repository of their own, from the Plan approved in the application's pull
request: a test plan they approve, tests an agent writes from it, and a result
per test case from the JUnit report. When review changes the Plan, the test
plan is refreshed and shows what changed. A pull request can be reviewed at its
head commit, and the report posted on it. The VS Code extension shows test
plans and their results. The whole flow, who acts at each step, is in
[`docs/WORKFLOW.md`](docs/WORKFLOW.md). There is no 1.1.0 of the CLI: this
release follows 1.0.0 as 1.2.0, the version the VS Code extension's test plans
need.

### Upgrading from 1.0.0

Update the plugin as usual (`claude plugin marketplace update invar`, then
`claude plugin update invar@invar`). `/invar:done` now commits the deletion of the
Plan; set `done.commit: false` in `invar.yaml` to only stage it, as before (see
"Changed"). Every Plan, lock line, decision entry and
`invar.yaml` written by 1.0.0 reads as before; nothing has to be migrated, and
an application repository needs no new key. A test repository needs a `tests`
section in its `invar.yaml`
([setting it up](docs/WORKFLOW.md#a-test-repository-in-five-minutes)).
`/invar:test-plan` and `/invar:review --pr` read the pull request with `gh api`:
log in with `gh auth login` first. The VS Code extension shows test plans only
with `invar` 1.2.0 or later.

### Added

- **`/invar:test-done` closes a ticket's test plan** (#281), the counterpart of
  `/invar:done` in a test repository. It checks the approved test plan once more, shows
  its table and coverage, deletes `test-plan.md`, `source.md`, `source.ref` and
  `changes.txt` of the ticket and commits that deletion, alone, as
  `Remove test plan <TICKET>` or your new `done.test_plan_commit_message`. The tests stay,
  and so does any other file in the ticket's directory. It refuses a draft, a test plan
  changed after its approval, and one the last commit does not hold as it is now
  (`--discard-uncommitted` deletes it anyway); with `--results <REPORT>...`, also unless
  every test case passed. `-c`, `--commit`, `--no-commit` and `done.commit` work as for
  `/invar:done`, and `invar test-plan done` in a terminal or CI only stages. No agent can
  run it. **Planning a closed ticket again:** `invar test-plan source` lists the tests
  that still carry the old test case ids, those in a describe block of the ticket included,
  and `/invar:test-plan` waits for the tester before the test-designer starts; `results` and
  `--refresh` on a closed ticket name the command that starts a new test plan. If you do not
  go on, `/invar:test-done` removes the stored Plan of a ticket with no test plan. In VS Code, an approved test plan has a **Close**
  button (`test-plan.md` 1.7.0, `invar-yaml.md` 2.16.0).

- **The kind of an exclusion, and a test plan with no test case** (#268). A `-` row's
  reason starts with its kind: `locked-acceptance`, `lower-level`, `not-reachable`,
  `no-environment` or `accepted-risk`, then why, such as `lower-level: the 404 is
  covered by the application's request tests`. `validate` refuses, in a draft, a reason
  with no kind or nothing after it, and `locked-acceptance` unless the stored Plan says
  `Acceptance: required`. `approve` prints `Coverage: 9 ids covered, 1 excluded
  (1 lower-level)`, and warns of a table with no test case; `results` then says
  `no test case to check` instead of `0 of 0 test cases passed`, and still exits 0. Only
  the tester writes `accepted-risk`: the guard denies it to an agent, and the
  test-designer asks instead. **A draft written before** whose reason has no kind is
  refused until it has one; a test plan approved before stays approved: `check` and
  `results` are unchanged, `validate` warns, and only `--reapprove` asks for the kinds
  (`test-plan.md` 1.6.0, `test-plan-render.md` 1.3.0).

- **Open questions of a test plan, answered or accepted before approval** (#267).
  `invar test-plan approve` shows each question of the test plan's
  `## Open questions` with its line, answered or not, and records nothing while one
  has no answer: the tester answers it in the file after `A:`, or approves with
  `--accept-open-questions`, recorded in the header as `Accepted-open-questions`.
  `validate` warns for each unanswered question. The test-designer writes each
  question as `- Q: … Assumed: …` and never an answer, which the guard denies to
  an agent; the e2e-writer follows the answers and names the accepted assumptions
  its tests rely on. A test plan with no questions, or `- None.`, is approved as
  before, and every approved test plan stays approved (`test-plan.md` 1.5.0,
  `test-plan-render.md` 1.2.0). The VS Code preview lists the questions, and
  offers **Approve, accepting N unanswered questions…** while one has no answer.

- **VS Code: an Audit button** (#261). On a draft Plan with no problems, in the Plans
  view and in its preview, **Audit** types `/invar:plan-audit <TICKET>` into Claude
  Code without sending it, the way Approve does. An approved Plan, one changed after
  approval and a draft `plan validate` refuses have none: the audit would refuse them.

- **VS Code: invar from any installation of the plugin** (#247). The extension falls
  back to the plugin installed for any other project on this machine, `invar@invar`
  first and the newest version first, and says which one it uses, so Initialize
  Invar works in a folder that does not use Invar yet. When none is found it names
  both ways to install it, for the project or for every folder, and copies the
  commands. `docs/INSTALL.md` says what the two scopes mean for a new folder.

- **The PR description: a file, printed, or off** (#246). `done.pr_body` in
  `invar.yaml` is `file`, the default and the behavior so far, `print` or `off`.
  Closing runs `invar pr-body <TICKET> --as-configured`, which writes
  `.invar/out/<TICKET>-pr.md`, prints the description for you to copy (one over
  25,000 characters is refused, with the `--out` command to run instead), or
  renders none and says so. In `print` the agent does not repeat the description.
  `invar config check` treats a change to `off` as a weakening: the PR
  description is the one place the approved Plan stays after `/invar:done`. Any
  other value is read as `file`, with a warning. Contract `invar-yaml.md` 2.14.0.

- **Warn early when the context nears its limit** (#245). `invar context size
  [--json | --hook]` says how long the binding context and the conventions are as the
  agents receive them, labels included, each file's share and state, and whether each
  is above 90% of `context.binding_limit` or over it; it never refuses, and counts with
  the function `context show` prints with. A second `SessionStart` hook,
  `context size --hook`, shows the developer one line when the conventions are above
  90% or over the limit, or the binding context above 90%; the binding context itself
  is delivered exactly as before. The VS Code extension's Settings view shows each
  context file's size and the binding context against the limit. `docs/INSTALL.md`
  says what belongs in the context and what does not. Contract `context-size.md` 1.0.0.

- **The whole flow, one engineer, two repositories** (#236). `docs/WORKFLOW.md`:
  who acts at each step, the developer, the tester, the person reviewing the
  pull request, each agent and the CLI, in two diagrams and a table with every
  command linked to its entry in `docs/COMMANDS.md`; the one thing to agree
  on, that the Plan cannot be read from the pull request after `/invar:done`; a test repository in five minutes, with Playwright; and
  what has not been run on a real ticket yet. A test checks that every command
  the page names exists and that every link into `COMMANDS.md` resolves.
- **Test plans in VS Code** (#235). `invar test-plan list --json` lists a test
  repository's test plans, each with its state, and says whether `invar.yaml`
  has a usable `tests` section; `invar test-plan render <TICKET> --json
  [--results <REPORT>...]` describes one test plan for a viewer: its state as
  `check` classifies it, its source, `validate`'s problems, its rows, the file
  and line where each test case's title is written (a text search of
  `tests.dir` and of the files rows extend, by `results`' own matching rule,
  files over 1 MiB skipped), and its results as `results` reads them. New
  contract `test-plan-render.md` 1.0.0. The VS Code extension shows a Test
  plans group with Plan Tests for a PR…, Approve, Write tests and Refresh from
  PR, a test plan preview, and the setting `invar.testResults`.
- **Review a pull request, and post the report on it** (#234).
  `/invar:review <TICKET> --pr <link>` reviews a pull request at its head
  commit, yours or a teammate's, in a worktree under `.git/invar/review/` that
  leaves your branch and working tree alone, runs no git hook and no Git LFS
  filter, and has no `.invar/decisions/`; it is removed whatever happens. The
  ticket is the one given or the one Plan at the head. The diff starts from
  the PR's own base, and `invar review-input --base <rev>` reads
  `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md` and `invar.yaml` at the base, noting
  each one the PR changes. The report is shown first and posted only on your
  yes, as one review with `event: COMMENT`, its first line saying it is invar's
  advisory reviewer with the Plan's checksum and the commit, and an inline
  comment per finding on a line of the diff; if the head moved, you are asked
  again. The report never passes through a shell: it is written to a temporary
  file and `payload` reads only a file. New CLI: `invar review-pr remote`, `worktree`, `payload` and
  `remove`. `/invar:comments` sets each posted finding against the Plan like a
  person's comment. Every review input now names the commit reviewed and the
  Plan's checksum, and the reviewer's report starts with them. The VS Code
  Review button asks for this working tree or a pull request.

- **Invar for VS Code: Initialize Invar** (#224). In a folder that does not use
  Invar yet, the Plans view offers **Initialize Invar**, which runs
  `invar init --no-acceptance`, and **Initialize with locked acceptance
  tests…**, which asks for the test command, prefilled with a suggestion for
  Pest, PHPUnit, pytest or Vitest, and runs
  `invar init --acceptance-run -- <command>`. Both need `invar` 1.0.0 or later
  (`editors/vscode/CHANGELOG.md`).

- **The test plan format, and the `tests` section of `invar.yaml`** (#229). A
  test plan, `.invar/tests/<TICKET>/test-plan.md` in a separate end-to-end test
  repository, records the Plan it was written from (`Source-repository`,
  `Source-pr`, `Source-commit`, `Source-checksum`) and holds one table: a row
  per test case, naming the criterion, case and transition ids it covers, and
  a `-` row for each id deliberately left out, with the reason. An approval
  checksum freezes it. The `tests` section lists `dir` and the closed lists
  `types`, `areas`, `levels` and `run` that a test plan's values come from;
  `invar` now reads and validates it. A section that breaks its rules never
  makes `invar.yaml` invalid: every command warns, naming each problem, and only
  the test-plan commands will refuse on it. The commands that use both come
  next (#230). New contract `test-plan.md` 1.0.0; contract `invar-yaml.md` 2.13.0.

- **`invar test-plan source`, `validate`, `approve` and `check`** (#230). In a
  test repository, `source` stores the approved Plan of the application's pull
  request beside the test plan, byte for byte, with where it was read
  (`source.md` and `source.ref`); it refuses a draft or changed Plan, and a
  different Plan under an approved test plan, naming both checksums, while the
  pair the approved test plan names can always be restored.
  `validate` checks a test plan's form, its source files and its values
  against the `tests` lists, and that every criterion, case and transition of
  the Plan is covered or excluded; a `test` path that names no file is a
  warning; with no usable `tests` section it shows the minimal one to add.
  `approve`, the tester's and denied to an agent, prints the table and
  the coverage of each id, then records the approval; it writes no signature
  and commits nothing. `check` passes only an approved, unchanged test plan and
  prints its body. `invar plan guard` denies an agent's edit of the source
  files, of an approved test plan or one whose `Status` cannot be read, and
  approval values written into a draft one. Contract `test-plan.md` 1.1.0.

- **`/invar:test-plan`, `/invar:test-approve` and `/invar:test-write`** (#231).
  In a test repository, `/invar:test-plan <TICKET> <PR link>` reads the
  ticket's approved Plan at the pull request's head commit with `gh api`,
  stores it, and has the new **test-designer** agent draft the test plan until
  `validate` passes. `/invar:test-approve`, the tester's alone, records the
  approval. `/invar:test-write` checks the approved test plan and has the new
  **e2e-writer** agent, which has no shell, write the tests as `AI_CONTEXT.md`
  says, each titled `<TICKET> T<n>: <what it shows> [<the row's covers>]`; it answers
  with the file of each test case and how to run them, and runs nothing.
  `invar test-plan approve` takes `--skill`. The guard's reasons point at
  `/invar:test-approve`. Both agents get `AI_CONTEXT.md` through a
  `SubagentStart` hook. Plan the tests before `/invar:done`, which removes the
  Plan from the pull request.

- **`invar test-plan results`** (#232). Says, for each test case of an approved
  test plan, whether its test passed in your own JUnit reports: `passed`,
  `failed` (with the failure, the runs and the projects), `not run (skipped)`,
  `not run (no test)`, or `several` when two tests claim one test case, which
  is never guessed between. A test belongs to a row when its name names the
  ticket, exactly one test case id, and the row's covers in its last bracket.
  A test skipped on some projects and passed on the others passes; a test that
  passed on a retry passes. Exits 0 when every test case passed, 1 otherwise.
  Reads Playwright's report with or without `file` (written with
  `addFileAttribute`, from Playwright 1.66). The e2e-writer's titles start
  with the ticket, `SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]`,
  since every test plan counts from `T1`. `/invar:test-write` names
  the command for after the run. Contracts `test-results.md` 1.4.0 and
  `test-plan.md` 1.2.0; real Playwright 1.66.1 reports in the JUnit fixtures.

- **Results from a report made before the approval are stale** (#265). After
  `/invar:test-plan --refresh` and a new approval, `invar test-plan results` no
  longer reads a report from before the approval as passed. `invar test-plan
  approve` records the moment of the approval in a new optional header key,
  `Approved-time` (UTC, whole seconds, from git's committer clock, as
  `Approved-at`), and prints it. `results` prints the Plan the test plan names
  (`Source-commit`) and each report with its time, the earliest `timestamp` of
  its suites. A report made at the approval's second or before it is a
  `stale report:`, with both times: its tests are not counted, a row whose only
  test is in it is `not run (stale report)`, and the command exits 1. When the
  gap is under 10 minutes the line suggests checking both machines' clocks. A
  report with no `timestamp` (PHPUnit, Pest), one with a local time and no zone,
  and a test plan approved before this change give a `warning:` that the age
  cannot be checked, and exit as before; `--reapprove` records the time.
  `invar test-plan render --json` carries `approved_time`, each report with its
  time and age, and the warnings. Contracts `test-plan.md` 1.4.0,
  `test-results.md` 1.5.0 and `test-plan-render.md` 1.1.0.

- **A Plan that changed after the test plan was made** (#233).
  `/invar:test-plan <TICKET> <PR link> --refresh` fetches the Plan from the pull
  request's current head; if it changed, `invar test-plan source --refresh`
  stores it and returns the approved test plan to draft, keeping its `Source-`
  lines and body. The skill fetches the Plan the test plan was approved for at
  its old commit, and the new `invar test-plan diff` lists by id the criteria,
  case rows and transitions added, removed or changed, with the test cases that
  cover them; the previous Plan is used only when its checksum is the approved
  one, and when the old commit is gone it is looked for in the test
  repository's own history. What changed is kept in
  `.invar/tests/<TICKET>/changes.txt`. The test-designer updates only the rows
  and notes it touches, and the tester approves again. `invar test-plan check`
  names a stale source. A test case left covering nothing is retired, not
  deleted: `| T4 | - |  |  |  | <reason> |  |` keeps its id, so no other id
  moves and a new row takes the next one; it covers nothing, `results` does not
  list it, and deleting it is refused as a gap. The e2e-writer updates a test
  already written for a row instead of adding a second one, and lists tests of
  retired or removed rows as `Stale:`. Without `--refresh`, a different Plan under an approved test plan
  is still refused. Contract `test-plan.md` 1.3.0.

### Changed

- **`/invar:done` commits the deletion of the Plan** (#280), alone, as
  `Remove plan <TICKET>` or your `done.commit_message`, with no flag and no
  configuration. It prints the commit's short hash and reminds you to push; it
  never pushes itself. **To keep the old behavior**, set `done.commit: false` in
  `invar.yaml`, or pass `--no-commit` once. `invar done` in a terminal or CI
  still only stages, unless a flag or `done.commit` says otherwise. The new flag
  `-c` commits under the configured message and takes no value, so
  `-c SHOP-214` names the ticket; `--commit <MESSAGE>` works as before. A run
  that would commit is now refused, before anything is deleted, during a merge,
  rebase, cherry-pick or revert. On a detached `HEAD`, `/invar:done` with no flag
  and no `done.commit` is refused too, because the commit would be on no branch;
  `-c`, `--commit` and `done.commit: true` still commit there, as CI needs, and
  the output says so. When a git hook adds other files to the commit,
  a warning names them and says how to take them out. A mistyped flag of
  `/invar:done` is now shown in the session. Contract `invar-yaml.md` 2.15.0,
  with the exception to "an absent key means the previous behavior" in D-34.

- **Betas, without touching the stable version** (#273). A tag with a
  pre-release part, such as `v1.2.0-beta.1`, publishes on the branch
  `dist-beta`, as the marketplace `invar-beta`, and its GitHub release is a
  pre-release, never the latest. With the new workflow only a stable tag
  changes `dist`, which every user installs from. The release fails before it
  builds when the tag, `plugin.json` and `Cargo.toml` do not name the same
  version, and a manual run of the new workflow publishes nothing; a run from
  a ref older than this change still uses the old workflow, which force-pushes
  `dist` ([For maintainers](docs/INSTALL.md#for-maintainers-publishing-a-release)).
  Testers install a beta in one project:
  [Installing a beta](docs/INSTALL.md#installing-a-beta).

- **The planner assumes nothing** (#262). A point is settled only when the ticket,
  a context file, the decision log or the code says it; anything else is asked,
  and what the code answers is still never asked. A question lists the options
  the planner sees with none marked as recommended; no default stands in for the
  answer. Questions come in rounds of at most five, until none is left, and no
  Plan is written while one is open; the main session passes every earlier
  round's questions and answers to the planner, verbatim. `## Open questions /
  answers` also lists the points settled without asking, each answer starting with
  its source (`A: settled by the code (<file>:<line>): …`), and a choice you leave
  to the planner as `A: left to the planner: …`. The summary's `Questions:` line
  replaces its list of assumptions. Beside a question that would come back on other
  tickets, the planner proposes the line that would settle it for
  `BUSINESS_CONTEXT.md` or `AI_CONTEXT.md`, or `/invar:log`; it writes neither file.
- **The Plan audit looks for how the Plan could fail** (#261). The plan-auditor no
  longer sets out to confirm the Plan: it looks for every way it could fail the agent
  that implements it or the people who rely on it. A new second pass, between blind
  spots and feasibility, asks four questions (description, delegation, discernment,
  diligence), each with named notes: `criterion-vague`, `needs-human`,
  `criterion-not-verifiable`, `failure-unseen`, `privacy-risk`,
  `authorization-unclear`, `destructive-operation` and `security-risk`. The last
  three apply only to what the Plan introduces or changes. At most three notes per
  question, and a report with no findings is a correct result. The blocking kinds and
  the verdict are unchanged. Contract `plan-audit.md` 1.2.0.
- **The plan-auditor runs on `opus`** (#261), as the planner does. Its independence
  is its own context: it never sees the planner's session or the decision log.
- **The audit reads the binding context whole** (#261). `invar plan audit input` no
  longer refuses a binding context above `context.binding_limit`: that limit is for
  Claude Code's cap on hook output, and the auditor reads its input through a command.

## 1.0.0 — 2026-12-13

Invar 1.0. The on-disk formats are frozen: from now on a contract only adds,
under "an absent key means the previous behavior", and anything that would
change the meaning of a valid file needs a new major version. The cycle is the
one the documentation describes, from `invar init` to `/invar:done`, and the
commands and flags in `docs/COMMANDS.md` change only with an entry here.

### Added

- **A documentation site**, [radomirbrkovic.github.io/invar](https://radomirbrkovic.github.io/invar/)
  (#205). Built with Zensical from `docs/` on every push to `main`, with search, a
  light and a dark scheme, the changelog as a page, and a home page that shows
  the ticket cycle and the comparison. A pull request that changes the
  documentation builds it, and fails on a broken link, a page missing from the
  navigation or a Mermaid diagram that does not parse. `docs/` stays plain
  Markdown that reads on GitHub; the site's configuration lives in `docs-site/`.

- **A quickstart, a comparison and an FAQ** (#203).
  [`docs/QUICKSTART.md`](docs/QUICKSTART.md) takes one ticket from install to
  `/invar:done` with nothing optional; [`docs/COMPARISON.md`](docs/COMPARISON.md)
  sets Invar beside GitHub Spec Kit, Kiro, Traycer, an agent's plan mode and rules
  in `CLAUDE.md`, from each tool's own documentation, dated; and
  [`docs/FAQ.md`](docs/FAQ.md) answers why not a prompt, whether better models make
  Invar unnecessary, whether the reviewer can be another model, and what works
  outside Claude Code. The README now opens with what Invar is and how it differs.

- **A command reference, and diagrams of the cycle** (#204).
  [`docs/COMMANDS.md`](docs/COMMANDS.md) has one entry per slash command and per
  CLI command, including those only hooks, agents and CI run: what it does, when
  to use it, its flags, what it reads and writes, and whether it is
  developer-only. `core/tests/commands_doc.rs` checks it against the CLI's own
  `--help`, the plugin's skills and the guard, so it cannot drift silently.
  `docs/USAGE.md` links to it instead of listing the commands, and gains three
  Mermaid diagrams: the ticket cycle with who acts at each step, the Plan's
  states, and a review comment's path. `docs/DESIGN.md` §11 shows where each
  guarantee is checked.

- **Invar for VS Code: a sidebar, Review and Comments.** The extension gets its
  own icon in the activity bar, with the views Plans, Logs (the decision log),
  Outputs (`.invar/out/`) and Settings (`AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`,
  `invar.yaml`, `.invar/approvers`). **Review** and **Comments on a Pull
  Request** put `/invar:review <TICKET>` and `/invar:comments <TICKET>
  <NUMBER>` (from the pull request's link) in Claude Code's prompt box, not
  sent. The extension is now published as `invar.invar`; uninstall
  `radomirbrkovic.invar` (`editors/vscode/CHANGELOG.md`).

### Changed

- **Locked acceptance tests are on in a new project** (#219). `invar init` now
  asks for the developer's choice before it creates `invar.yaml`:
  `invar init --acceptance-run -- vendor/bin/pest --colors=never --log-junit '{report}' '{files}'`
  writes the `acceptance` section active, `required: true`, after the same checks
  as `invar.yaml` itself (`--acceptance-dir <dir>` changes `tests/Acceptance`);
  `invar init --no-acceptance` writes it commented out, as before. Neither is
  refused, with nothing written, and the message names both, so Claude Code asks
  you, proposing a command from the project's own files. `invar init` never runs
  the command. Turning them off, at init, per ticket or for the project:
  [`docs/INSTALL.md`](docs/INSTALL.md#turning-acceptance-tests-off).
  `invar-yaml.md` 2.12.0 (D-27, superseding D-12).

  **Upgrading:** existing projects are unchanged: `invar init` never rewrites an
  existing `invar.yaml`, and says which flags it ignored. A script that runs
  `invar init` in a new project must now pass `--acceptance-run …` or
  `--no-acceptance`.

### Removed

- **The `.feature` workflow, which was never built** (#202). Acceptance tests are
  written by the test-writer, in the project's own language and framework, linked
  to the criteria and locked; nothing reads `.feature` files, and nothing will.
  What remained of them is gone: the `feature-metadata.md` contract, the
  `scenarios: true` Plan shape (`## Scenarios to write` and `## Scenarios to
  delete` as required sections), the `scenario` key of decision entries, and the
  reserved `acceptance.style: gherkin`. There is one Plan shape, the one called
  light mode until now. Contracts: plan-header 1.15.0, invar-yaml 2.11.0,
  decision-entry 1.7.0; the digest fixtures replace their `.feature` group with a
  Plan body (1.1.0).

  Nothing to migrate. `scenarios` in `invar.yaml` is now ignored silently, so the
  `scenarios: false` every `invar init` wrote stays valid and you may delete it;
  `invar init` no longer writes it. A Plan with the scenario sections and a
  decision entry with `scenario` read as before.

## 0.4.0 — 2026-12-11

A Plan you can see: case tables and state diagrams in acceptance criteria, a
Plan audit that looks for what the Plan leaves out, `invar plan render --json`,
and the VS Code extension built on it. Review comments on the pull request now
enter the ticket through the Plan. The repository moved to
`radomirbrkovic/invar`.

### Upgrading from 0.3.0

Add the marketplace from its new address, then update the plugin:

```bash
claude plugin marketplace remove invar
claude plugin marketplace add radomirbrkovic/invar#dist
claude plugin update invar@invar
```

The old address still redirects, but only for as long as GitHub keeps the
redirect. Every Plan, lock line, decision entry and `invar.yaml` written by
0.3.0 reads as before; nothing has to be migrated. What changes for work
already in progress:

- **Approved Plans stay approved.** An indented `|` line or a ```` ```mermaid ````
  block under a criterion is now read as a case table or a diagram and held to
  their rules, but only in a draft: a Plan approved before is never refused for
  one. A re-approval is held to them.
- **Locked test files keep their meaning.** A name such as `test_ac2_r3` now
  names the case `AC2.R3`; a file locked before still counts for `AC2`, with a
  note, until it is locked again.
- **A malformed table under `## Regional / parameterized facts` in
  `BUSINESS_CONTEXT.md` now refuses every draft.** Before, the section was not
  read. Fix the table (one number of cells per row, a `|---|` row, unique
  column names) before planning the next ticket.
- **The plan-auditor reports blind spots first**, and three of the new kinds
  block approval: `error-path-missing`, `transition-missing` and
  `row-contradicts-invariant`. Expect more findings on a Plan that would have
  passed 0.3.0's audit.
- **The VS Code extension** is new: install *Invar* from the Marketplace or Open
  VSX. It needs this release's `invar`.

Releases from this one on are attested under `radomirbrkovic/invar`: verify
them with `gh attestation verify <file> --repo radomirbrkovic/invar`.

### Added

- **A logo.** Two hexagons, an outer frame held to a core that does not move,
  with the frame's six corners drawn as nodes of a graph joined to the core.
  The sources are in `assets/logo/`: the logo with the name and the mark alone,
  each for light and dark backgrounds, a social preview image,
  the icon on its tile, one-color icons at 24 and 16 px, and a plain-text
  version for a terminal. The VS Code extension uses it as its icon, and for
  the **Invar Plans** view in place of a generic checklist icon (#201).

- **PR review comments through the Plan** (#186). `/invar:comments <TICKET>` reads
  a pull request's review comments, reviews and conversation comments with `gh api`
  (never `gh pr`), leaves resolved threads out and counts them, and sets each comment
  against the approved Plan: its author and link, the code at `HEAD` it is about, one
  of six classes (already addressed, not accurate about the code, a fix within the
  Plan, a change of a criterion or case, new behavior within the ticket, beyond the
  ticket), and whether it carries a business fact. It changes nothing and asks which
  comments enter the ticket; a reply is posted only after the developer approves its
  exact text. The chosen comments go through a new decision type, `revised`
  (decision-entry 1.6.0), written by the developer like `failed`: it returns the Plan
  to draft, records the cancelled `approval-id` and, new, its `approved-checksum`, and
  refuses a Plan that is not approved. The planner revises the draft from those
  comments; a fix no criterion covers goes into the new optional section
  `## Changes from review`, `- RC<n> (<https link>): <what changes>`, checked by `plan
  validate` (plan-header 1.14.0). `plan approve` prints the section after the
  criteria, and on a Plan a `revised` entry reset, first what changed since the
  cancelled approval, by criterion, case, transition, `RC` item and section, read from
  the commit that holds its checksum. `review-input` and `pr-body` show the section
  after the criteria, and the reviewer judges each item like a criterion.
  `approval verify` refuses an approval a `revised` entry cancelled, as it does for
  `failed` (approval-signature 1.1.0).
- **Case tables and state diagrams in acceptance criteria** (#178). A criterion
  may carry, indented under it, a markdown table whose first column is `case`,
  with rows `R1`, `R2`, …, input columns and result columns marked `→ <name>`,
  and a mermaid `stateDiagram-v2`, `flowchart` or `graph` whose transitions are
  labelled `T1`, `T2`, … (`pending --> cancelled: T1 cancel`, or
  `pending -->|T1 cancel| cancelled`). Cases and transitions are referred to as
  `AC2.R3` and `AC3.T1`. `plan validate` refuses, at its line, a duplicate,
  out-of-order or missing id, a row with the wrong number of cells, a table
  without `case` first, an input column or a result column, a header starting
  with `→` and no space (`→response`), two columns of one name compared
  without the `→ `, trimmed and case-insensitively (`provider` and
  `→ provider`), a malformed delimiter row, a transition label without an id, a mermaid block of another type or never
  closed, a state-diagram arrow with no label that neither starts nor ends at
  `[*]`, a line of either diagram type labelled `T<n>` that is not a transition
  line (a state that is not an id, such as `"Pending order"`; in a flowchart
  `-.->`, `-- T1 … -->`, a trailing `;`, two edges on a line), and a table or
  diagram not under a criterion. A `T<n>` label is never ignored; a flowchart's
  unlabelled edges are, since a flowchart may draw a process. A flowchart node
  may carry a shape (`A[Pending]`, `A(…)`, `A{…}`, `A([…])`, `A((…))`), read by
  its id. Other mermaid lines are ignored. `plan approve` prints one line per case
  and per transition in their place, a flowchart node with its shape text, and
  after a diagram's transitions its other lines verbatim, so nothing approved is
  hidden; `pr-body` keeps them as written. The planner writes a table when a
  criterion has several combinations of inputs and a diagram when the ticket
  changes a status. Plan contract 1.11.0.
- **Invariants cited by case rows** (#179). A case table may carry one column
  headed `inv`, whose cell cites the invariants the row protects (`INV-3`, or
  `INV-1, INV-3`). The row counts as citing them: `plan validate` holds it to
  the rules a criterion's citation follows (the id defined in
  `BUSINESS_CONTEXT.md`, named in Implementation context), and an invariant
  cited only by a row is covered. `plan approve` lists what cites each
  invariant, criteria and rows in order: `INV-3  named, covered by AC1,
  AC2.R3`. A second `inv` column, a header `INV` or `Inv`, or a cell in
  another form (`INV-01`, `inv-3`, `INV-1,INV-3`), is refused at its line.
  Plan contract 1.12.0.
- **Case rows checked against the facts tables** (#179). A markdown table under
  `## Regional / parameterized facts` in `BUSINESS_CONTEXT.md` lists the
  combinations that hold, with `*` for any value. Each case row of a draft or a
  new approval is compared with every facts table it shares a column with, by
  name, inputs and results alike (`→ provider` meets `provider`), ignoring case
  and surrounding spaces. An empty cell in a case row means the value does not
  matter and is not compared, and a row whose shared cells are all empty is not
  compared at all. A row whose values form no combination of the table
  is a warning in `plan validate`, which still passes, and at the gate after
  the invariants, naming the case and the table's line. An approved Plan is
  never warned about. `invar init` shows the form of a table in a comment.
  BUSINESS_CONTEXT contract 1.1.0.
- **The Plan audit lists the input combinations no case row covers** (#180).
  `invar plan audit input` and `invar plan audit report` print, per case table
  with two input columns or more, the combinations of the values its input
  columns already have that no row covers. The list is in nested column order,
  `AC2, table at line 31 (status, paid, actor):` and then one
  `status: shipped, paid: yes, actor: owner` line per combination. An empty cell
  covers every value of its column. Combinations the facts tables of
  `BUSINESS_CONTEXT.md` rule out on input columns are left out; if a facts table
  cannot be read, nothing is left out and the list says so. At most 50 are listed
  per table, then `… and <n> more (<total> uncovered)`. A table with more than
  1,000,000 combinations is not enumerated: one line gives the number, `AC4, table
  at line 54 (c0, c1, …): <n> combinations, too many to list`. The report prints the list
  before the findings, and a Plan without such a table prints nothing new. The
  list is computed, never judged: it does not change the verdict. Plan audit
  contract 1.1.0.
- **Acceptance tests per case and transition** (#183). A test name may carry a
  case or transition id as one whole token, `AC2.R3` or `AC4.T1`
  (`test_ac2_r3_rejects`, `it AC-2-R3: …`), and the longest token wins:
  `test_ac2_r3` names `AC2.R3`, not `AC2`. On a criterion with cases or
  transitions, `invar acceptance lock` asks for a test of every case and every
  transition, and refuses, naming the test and the id: a test that names only
  the criterion, one that names a case or transition the Plan does not have, and
  one that names a case of a criterion without cases. The lock line records the
  finest ids, `ac=AC1,AC2.R1,AC2.R2,AC3.T1`. `verify --results`, `done --results`
  and `acceptance run` check and report per id, and `acceptance run` prints one
  line per case and transition (`AC2.R3: not passed`). `acceptance spec` lists
  each criterion's cases and transitions with their ids and states the token
  rule, and `review-input` lists the locked files per case and transition and the
  ones no file names. A criterion with neither is handled as before.
  Test-results contract 1.3.0, acceptance-lock contract 1.7.0.

- **`invar plan render <TICKET> --json`: a Plan described for viewers** (#181). One
  JSON document, the same bytes for the same files, built only from what the other
  commands compute:
  - the state (`draft`, `approved`, `changed after approval` or `approved without its
    values`), with the recorded and the current checksum, and who approved and when;
  - the sections as written and `plan validate`'s problems, each with its line. A draft
    with problems is rendered, not refused;
  - the criteria with their cases (inputs, results, `inv`, line) and transitions (from,
    to, text, line), and each mermaid block as source;
  - the invariants named or not, with what cites each, and the audit lines as
    `/invar:approve` prints them;
  - the locked test files per criterion, case and transition. A file locked before
    cases were recorded is shown under its criterion.
  - With `--results <report>…`, each criterion, case and transition is `passed`,
    `not passed` or `not run`, by the rule of `invar acceptance run`.

  A ticket is resolved and refused as `plan check` does. No decision draft, and no
  HTML: viewers render. New contract `plan-render.md` 1.0.0.
- **Invar for VS Code: a Plan preview that decides nothing** (#182). A new extension
  in `editors/vscode/`, for VS Code and, through Open VSX, Cursor and other forks.
  Every value it shows comes from `invar plan render --json`, and it never writes a
  file in the workspace.
  - **Invar Plans** in the Explorer: every Plan under `.invar/plans/`, with its state.
  - **A preview beside the editor**: the state banner, the problems at their lines,
    the Plan as written with its tables and mermaid diagrams drawn (every byte the
    checksum covers), each criterion, case and transition with its locked test files
    as links, the invariants named or `NOT NAMED`, and the audit lines. With the
    setting `invar.results`, each is `passed`, `not passed` or `not run`.
  - **Approve** types `/invar:approve <TICKET>`, with the flags ticked in the
    preview, into Claude Code's prompt box and does not send it: the developer
    presses Enter. Without Claude Code's extension, into a terminal the developer
    picks, or `invar plan approve <TICKET>` into a new terminal.
  - Refreshes when a Plan, a locked test or a report changes.
  - Finds `invar` from the setting `invar.path`, on `PATH`, or in the installed
    Claude Code plugin.
- **The review judges every changed test, and locked tests per case** (#185).
  - `review.test_paths` in `invar.yaml` (contract 2.10.0): globs, with the rules of
    `cycle.required_paths`, naming which files are tests. No default.
  - `invar review-input` ends with `=== Tests changed on the branch ===`: every file
    the branch added, changed, deleted or renamed that the globs match, with its
    status, then their diffs, under a budget of their own so a large change of code
    never pushes the tests out. A file locked for the ticket is listed and marked, and
    left to the locked tests; another ticket's locked file is marked with its ticket.
    Without `test_paths`, the section says so.
  - The reviewer judges each of those tests `strengthened`, `neutral`, `weakened` or
    `removed`, with `file:line` and whether the change fits the Plan, under a new
    heading `## Tests changed on the branch`. Without `test_paths` it picks the test
    files from the diff and names them.
  - The locked tests' verdicts (`asserts`, `weaker`, `unrelated`, `no locked test`)
    are given per case and transition, `AC2.R3`, as `review-input` lists them.
  - Still advisory: nothing blocks `invar done`.
- **Locked tests reach the behavior through a public boundary** (#184).
  - `invar acceptance spec` states the rule for `style: integration`: a locked test
    goes through an HTTP route, a console command, a queued job or event entry point,
    or a public application service the Plan names. Which framework, and whether it
    is a feature or an integration test, stays the test-writer's choice. Unit tests
    are the coder's own and never locked.
  - A Plan may name such a service in `## Implementation context` as
    `- Boundary: <text>`, one per item (`plan-header.md` 1.13.0). `acceptance spec`
    prints those texts right under the rule.
  - In a draft, `plan validate` refuses an item meant as a boundary and malformed
    (`- boundary: …`, `- Boundary` without a colon, or with nothing after it). An
    approved Plan is not held to it.
  - The planner names a boundary only when the behavior has no route, command, job or
    event entry point.
  - The review reports a locked test that calls a class or method directly, under
    the new heading `## Locked tests below the boundary`, with its `file:line`.
  - Invar never reads test code, so this is a convention the review checks, not a
    check on disk. Red before green still refuses the common case: a test of a class
    that does not exist yet.

### Changed

- **Invar moved to `radomirbrkovic/invar`**, its author's own account. GitHub
  redirects the old address, but add the marketplace again from the new one:
  `claude plugin marketplace add radomirbrkovic/invar#dist`. Binaries released
  up to 0.3.0 keep their attestations under the `webzards-org` organization;
  verify them with `--owner webzards-org` (`docs/INSTALL.md`). The VS Code extension, not
  yet published, will be published as `radomirbrkovic.invar`. The licenses name
  Radomir Brkovic as the copyright holder.

- **A test name holding a case token reads as the case** (#183). Under the new
  token rule, a name such as `test_ac2_r3` names `AC2.R3`, where it named `AC2`
  before. A file locked before keeps its meaning: its listed `AC2` is counted
  from the tests that name its cases, with a note, until the file is locked
  again. No file locked before fails because of it.

- **The plan-auditor looks for blind spots first, then checks feasibility**
  (#180). Its first pass reports what the Plan does not say and should. Three new
  kinds are blocking: `error-path-missing` (no criterion or case for a validation
  error, not found, a conflict, a double submit or idempotency the ticket
  implies), `transition-missing` (a state with no way out, or a refused transition
  not stated) and `row-contradicts-invariant`. Four are notes:
  `combination-uncovered` (taken from the list above, with why it matters),
  `actor-uncovered`, `existing-data-unhandled` and `term-misused`. A blind-spot
  finding starts with the id it concerns (`AC2.R3`) and may end with a proposed row
  or criterion after `propose:`; the auditor never adds it to the Plan. Its second
  pass is the audit as before. The form of `findings.md` is unchanged, and the
  verdict and the gate line are computed as before. A blocking blind spot counts
  like any blocking finding. Plan audit contract 1.1.0.

- **An indented `|` line or ```` ```mermaid ```` block under a criterion is no
  longer prose** in a draft: it is read as a case table or a diagram and held to
  the rules above. An approved Plan is never refused for one, so every approval
  stays valid; a re-approval is held to them.
- **A malformed table under `## Regional / parameterized facts` refuses every
  draft** (#179): a row with another number of cells, a missing `|---|` row,
  an empty or repeated column name. Before, the section was not read. Fix the
  table in `BUSINESS_CONTEXT.md`; prose in the section is still not read.

## 0.3.0 — 2026-11-26

Invar is used on the developer's machine: the gate, locked tests, the guard and
the Plan audit. The CI commands are optional and early; running the cycle in
CI/CD is a later phase.

### Upgrading from 0.2.0

Update the plugin as usual (`claude plugin marketplace update invar`, then
`claude plugin update invar@invar`). Every Plan, lock line, decision entry and
`invar.yaml` written by 0.2.0 reads as before; nothing has to be migrated.

On your machine:

- **Locked tests from before `ac=` keep the weaker check.** A lock line written
  by 0.2.0 has no `ac=` list. It still verifies, and `--results` checks only
  that some test of the file ran and every one that ran passed, with a note on
  stderr, so a file whose tests ran only in part is not caught. Relocking
  records the list: `/invar:relock <TICKET> <file>…` while the ticket's Plan is
  approved, or a later ticket's Plan that lists the file under `## Acceptance
  tests to change`.
- **`INV-<n>` ids are optional.** Add them to the items under `## Invariants`
  in `BUSINESS_CONTEXT.md` (`- INV-1: …`) and the gate lists which ones a Plan
  leaves out. Number all of them or none: a file where only some invariants
  have ids is an error. Without ids, everything works as before, with one
  warning at the gate.
- **The Plan audit is optional.** `/invar:plan-audit <TICKET>` before
  `/invar:approve`; nothing waits for it.

For teams that run the CI checks:

- **The steps**: install the attested release (pin `INVAR_VERSION: v0.3.0`),
  then `invar acceptance verify [--results <report>]`, `invar config check`,
  `invar cycle check` and `invar approval verify`, as in `docs/INSTALL.md`
  under "Optional: CI checks (early)".
- **`--base origin/${{ github.base_ref }}`** on every step that compares with
  the base, and **`fetch-depth: 0`** with `ref:` set to the pull request's head
  for those that read history. Without `--base` they use `origin/HEAD`, else
  `main`, and never `git.base_branch`.
- **Signing**, if you turn `approval.signed` on: list who may sign in
  `.invar/approvers` on the base branch, with `namespaces=` saying what each
  key may sign (`invar-approval`, `invar-skip`, `invar-config`; a line without
  it accepts all). With it on at the base, `Invar-Skip:` and `Invar-Config:`
  count only signed (`/invar:skip`, `/invar:config-accept`).
- **A value added to `acceptance.fakes_allowed` is now a weakening**, so a
  branch that adds one needs an `Invar-Config:` trailer.
- **Protect the workflow**: required status checks for the steps, and
  `CODEOWNERS` for `.github/workflows/` and `.invar/approvers`.

### Added

- **`/invar:plan-audit <TICKET>`: an optional audit of a draft Plan against the
  code**, before approval. The new `plan-auditor` agent corrects facts that have
  one right answer in the code (a name, a path, a column, an `INV-<n>`), in
  *Implementation context* and *Scope* only, each cited `file:line`, and reports
  the rest as findings: a criterion that cannot pass, criteria that contradict, a
  ticket sentence no criterion covers, an unnamed invariant the ticket touches.
  `invar plan audit report` computes the report: the changes as a diff against the
  Plan as the audit began, each with the auditor's reason, `plan validate`, the
  findings, and `READY` or `NOT READY — <n> blocking finding(s)`, followed by
  "this is an agent's assessment of the Plan, not a check; approving is yours."
  It refuses, naming each, an audit that changed any other section or the header,
  and restores nothing. `/invar:approve` shows one line from it (`READY`, `NOT
  READY (<n> blocking)`, for this version of the Plan or changed after it, or `not
  run`, or `findings unreadable`), computed again from the audit's baseline and
  findings, never read from `report.txt`, plus a line for each section the auditor
  may not edit that changed since the audit began; it refuses nothing new.
  `invar plan audit begin` is the developer's: the guard denies it to an agent, and
  denies an agent's `Write` or `Edit` of the audit's `baseline.md` and `report.txt`
  (#167). New contract `plan-audit.md` 1.0.0.
- **Signed `Invar-Skip` and `Invar-Config`.** With `approval.signed: true` on
  the base, `invar cycle check` counts an `Invar-Skip:` trailer, and `invar
  config check` an `Invar-Config:` trailer, only when an approver in the base's
  `.invar/approvers` signed it, over exactly what it covers: the branch's
  required changes with their content, or `invar.yaml` on the base and on the
  branch. Sign one with `/invar:skip <reason>` or `/invar:config-accept
  <reason>` (`invar cycle skip --reason`, `invar config accept --reason`), which
  make an empty commit with the reason and a signature trailer, or print them
  with `--print`. A later change to what it covers needs a new signature; a
  `git rebase --signoff` keeps it. Both commands are the developer's: the guard
  denies an agent running them. A key needs `invar-skip` or `invar-config` in
  its `namespaces=`, or none (#168). Contracts `approval-signature.md` 1.0.0
  (changed before release), `invar-yaml.md` 2.8.0.
- **`invar pr-body <TICKET> --from-approval`** renders the PR description from
  the Plan as it was at its last approval on the branch that `approval verify`
  accepts, read from git, with a line naming who signed it (principal and key
  fingerprint). It works after `invar done` has deleted the Plan, and is
  refused, saying why, when there is no such approval (#168).

- **`invar approval verify [--base <ref>]`: signed approvals checked in CI.**
  When `invar.yaml` on the base has `approval.signed: true`, it follows every
  Plan through each commit of the branch and refuses an approval with no
  `approval.sig`, one signed by a key that is not in the base's
  `.invar/approvers` (a key the branch adds to the list does not count until it
  is on the base), a signature over another approval, a Plan changed while
  approved with no signed approval, reset or deletion after it, a Plan deleted
  with no signed approval before it, and an approval replayed: from earlier on
  the branch, from any commit another branch, tag or the base reaches, or one a
  `failed` entry on the base cancelled. A `failed` entry now records the
  `approval-id` it cancels, and `plan approve` prints the `Approval-id`. It names who signed each approval, the principal and the key's
  fingerprint, and notes when `Approved-by` says otherwise. A branch that turns
  `approval.signed` off is checked all the same. Every problem is listed in one
  run; the last line is `approval verify: off | passed | failed`. It needs the
  pull request's own head with full history: a shallow clone, and the merge
  commit `actions/checkout` makes by default, are refused. `docs/INSTALL.md` has
  the CI step (#168). Contracts `approval-signature.md` 1.0.0 (changed before
  release), `invar-yaml.md` 2.7.0, `decision-entry.md` 1.5.0.

- **Invariant ids: the gate shows which invariants a Plan leaves out.** Start
  each item under `## Invariants` in `BUSINESS_CONTEXT.md` with an id,
  `- INV-1: …`. A Plan then names an invariant in Implementation context as
  `- BUSINESS_CONTEXT INV-2: …`, and a criterion that covers it cites it,
  `- AC3 (INV-2): Given …`. `invar plan approve` lists every invariant of the file
  after the criteria, marked named (with the criteria that cite it) or
  `NOT NAMED`, so approving says the unnamed ones do not apply. `invar plan
  validate` refuses an id the file does not define, a named invariant no
  criterion cites, a criterion citing one the Plan does not name, an invariant named in the old
  form (`- BUSINESS_CONTEXT invariant: …`) once the file has ids, and duplicate,
  malformed or partial ids in the file. `invar review-input` marks each invariant
  named or not named in the Plan, and `invar pr-body` lists the ids the Plan names.
  `invar init` shows the form in a comment under the heading. A file without ids
  behaves as before, with one warning at the gate (#158). New contract
  `business-context.md` 1.0.0; `plan-header.md` 1.9.0.
- **Signed approvals, opt-in.** With `approval.signed: true` in `invar.yaml`,
  `invar plan approve` (and `/invar:approve`) signs the approval with your SSH
  signing key, the one git uses for signed commits, and writes the signature
  next to the Plan as `approval.sig`. It refuses an approval it cannot sign,
  and writes nothing, when git has no SSH signing key, when the key does not
  sign, or when signing takes more than 90 seconds. Who may approve is listed
  in `.invar/approvers`, in git's allowed-signers format, read from the base
  branch. A signature is worth more than the checksum only with a key that
  asks you on each use; `docs/INSTALL.md` says how to set one up, and why
  (#154). New contract `approval-signature.md` 1.0.0; `plan-header.md` 1.8.0;
  `invar-yaml.md` 2.3.0.
- **`plan approve --commit <MESSAGE>`** commits the approval, alone: the Plan,
  and its signature when there is one. `approval.commit: true` does it every
  time, as `Approve plan <TICKET>`; `--no-commit` skips it once. Your hooks
  and commit signing apply, and nothing is pushed (#154).
- **Locked acceptance tests have to pass, not only stay unchanged.**
  `invar acceptance verify --results junit.xml` reads the JUnit report of your
  own test run, for CI: every locked file must have a test case in it, and every
  one must have passed. It fails, naming file, test and criterion, on a locked
  file your suite did not run, on `failure`, `error` and `skipped`, and on a test
  that passed only on a retry. `--report-root /var/www/html` maps the paths of a
  runner in a container, such as PHPUnit under Laravel Sail. `invar done
  --results` makes the same check for the ticket before it deletes anything.
  Without `--results`, nothing changes. Invar still never runs your suite (#156).
- **`invar acceptance run <TICKET>`** runs the ticket's locked tests, and only
  them, and says per criterion whether they pass, ending with `acceptance:
  green <TICKET>` or `acceptance: red <TICKET>`. The coder runs it before it
  answers `DONE`, and the main session after: on red it shows what failed,
  offers the coder again, and offers no commit, review or `/invar:done` (#156).
  Contracts `acceptance-lock.md` 1.4.0 and `test-results.md` 1.2.0.
- **A lock line records the criteria its file covers.** `invar acceptance lock`
  writes `ac=AC1,AC2` after the digest, from the run that locked the file, and
  the digest covers the list. `verify --results`, `done --results` and
  `acceptance run` refuse a file whose tests ran only in part, naming the
  criterion: `<file>: AC2: no test of this criterion from this file is in the
  results`. Files locked before keep their digest and the weaker check, with a
  note on stderr, until they are locked again. `invar hash --lock` shows the
  list, and `--ac AC1,AC2` gives the digest a list would get. `plan guard`
  denies writing `ac=` into a lock line by hand (#156). Contract
  `acceptance-lock.md` 1.5.0.
- **`--results` with no `acceptance:` section is an error**, for `verify` and
  `done`: the check was asked for and cannot run. Without `--results`, a missing
  section still only warns (#156).

- **A CI check that changes to declared paths went through a cycle, opt-in.**
  List them in `invar.yaml` as `cycle.required_paths` (globs: `*`, `**`, a
  trailing `/`). `invar cycle check --base <ref>` passes a branch that changes
  one only when every commit that touched it was made while the Plan of a
  cycle closed on the branch was approved (read from the history: approved
  before, deleted by `/invar:done` after), or with an `Invar-Skip: <reason>`
  commit trailer the developer writes. It fails naming each uncovered path, its
  pattern and the commits that touched it.
  The list is read from the base branch, so a branch cannot switch off its own
  check. It needs the history from the merge base: `fetch-depth: 0` in CI. With
  no list on the base, it is off and exits 0 (#155). Contract `invar-yaml.md`
  2.4.0.
- **`invar cycle required <path>...`** says which paths need a cycle. After a
  change made with the cycle skipped, the main session runs it and tells you
  when the pull request will need a cycle or your `Invar-Skip:` trailer. It
  never writes the trailer: `plan guard` denies an agent's `git commit` that
  does (#155).

- **`invar config check --base <ref>`** fails a branch that weakens what invar
  checks, comparing `invar.yaml` with the base branch's: the `acceptance:`
  section removed, `acceptance.dir` or `acceptance.run` changed,
  `acceptance.required`, `approval.signed` or `review.offer` turned off, or a
  pattern removed from `cycle.required_paths`. It names each one with both
  values, and passes a weakening with an `Invar-Config: <reason>` trailer the
  developer writes. With no `invar.yaml` on the base it is off (#157). Contracts
  `invar-yaml.md` 2.5.0 and `acceptance-lock.md` 1.6.0.
- **`plan guard` protects the configuration.** It denies an agent's `Write` or
  `Edit` that weakens `invar.yaml` by the same list, or that takes the
  `.invar/decisions/**` deny rule out of `.claude/settings.json`, and a
  `git commit` that writes the `Invar-Config` key (#157).
- **The CI example installs the released CLI and checks its attestation**, and
  runs `acceptance verify`, `config check` and `cycle check` (#157).

- **`invar acceptance verify <TICKET> --base <ref>`** sets what the branch rule
  compares with (#165).

### Changed

- **A value added to `acceptance.fakes_allowed` weakens the checks.** The tests
  may then fake one more thing, and check less of the real code. `plan guard`
  denies an agent's `Write` or `Edit` of `invar.yaml` that adds one, and `invar
  config check` fails a branch that does without an `Invar-Config:` trailer.
  Removing or reordering values is not a weakening (#172). Contract
  `invar-yaml.md` 2.9.0.
- **The documentation leads with the local cycle.** The README says what the
  gate, locked tests, the guard and the Plan audit protect on your machine, and
  where that stops: checks on disk catch an accidental change, not an agent
  that deliberately rewrites a digest, a baseline or the plugin through its
  shell. Every CI command is under "Optional: CI checks (early)" in the README,
  `docs/INSTALL.md` and `docs/USAGE.md`. `docs/INSTALL.md` pins `v0.3.0` and
  says how to protect the workflow file, and `docs/DESIGN.md` describes 0.3.0
  (#172).
- **`approval-signature.md` 1.0.0 and `plan-audit.md` 1.0.0 are released**, with
  the changes made in place before this release; any later change bumps their
  version (#172).
- **With `approval.signed` on at the base, a bare `Invar-Skip:` or
  `Invar-Config:` trailer no longer counts** in CI; sign it instead (#168).
- **The README says what signed approvals guarantee, and what they do not**: a
  key the agent can use proves no more than the checksum (#168).

- **A signed approval has an id of its own.** `invar plan approve` with
  `approval.signed` writes `Approval-id`, 128 random bits, new on every
  approval, into the header, and signs it with the ticket and the checksum: the
  statement is four lines. Two approvals of the same Plan no longer have the
  same signature, so one undone by a `failed` entry cannot be put back from
  history. `invar plan guard` denies an agent writing the key, as for the other
  approval values. A Plan signed by an earlier build of this release has no id,
  and has to be approved again (#168). Contracts `plan-header.md` 1.10.0,
  `approval-signature.md` 1.0.0 (changed before release).
- **A `failed` entry removes the Plan's `approval.sig`**, and clears
  `Approval-id` with the other approval values (#168). Contract
  `decision-entry.md` 1.4.1.

- **The CI commands no longer take their base from the branch.**
  `config check`, `cycle check` and `acceptance verify <TICKET>` use `--base`,
  else `origin/HEAD`, else `main`, and never `git.base_branch`: a branch that set
  it to itself was compared with itself and passed. They print a note when the
  branch's `git.base_branch` names another branch, and `config check` notes a
  change of the key. `plan check`, `done` and `review-input` keep using it.
  Give `--base` in CI (#165). Contract `invar-yaml.md` 2.6.0.

- **The README no longer says the agent cannot move its target.** It says
  what holds: a change after approval is detected, and an approval written by
  an agent with a shell is not caught by the checksum. A signed approval, with
  a key that asks you on each use, shows who approved (#154).

### Fixed

- **`plan approve --commit` that fails says what to do next.** The approval is
  written; approving again would only say it is current. The error now names
  the files to commit yourself, the Plan and its `approval.sig`, and tells you
  to ask the session to start Phase 2 (#168).

- **An agent can no longer approve a draft Plan by editing it.** `invar plan
  guard` now also judges the header a `Write` or `Edit` would leave in a
  draft or a new `spec.md`, and denies one that sets `Status: approved` or
  fills `Approved-by`, `Approved-at`, `Approved-checksum`,
  `Lockfile-checksum` or `Acceptance` with a value the file did not have.
  Only `invar plan approve` writes them. A shell write still gets past the
  guard, as for locked tests. `docs/USAGE.md` now gives the two routes that
  work for changing an approved Plan: a `failed` entry, a revision by the
  planner and a plain `/invar:approve`, or an edit by the developer and
  `--reapprove` (#153).
  An `Edit` with an empty `old_string`, which creates a file or fills an
  empty one, is judged like a `Write`, and an edit whose result the guard
  cannot work out is judged by the text it writes (#153).

## 0.2.0 — 2026-11-18

The first beta release. Everything here is new; nothing changes how an
existing project behaves.

### Added

- **Issue forms for the beta**: Bug (where in the cycle it happened, with the
  invar, Claude Code and OS versions), Beta feedback (what helped, what got in
  the way, the one change that matters most) and Idea. Blank issues are off;
  security problems go to the Security tab (#140).
- **The README says what the beta means.** Its Status section now says what
  is stable (the versioned formats in `contracts/`), what may still change
  (prompts, commands, flags, output), and the known limitations: Claude Code
  only, Linux x86_64 and macOS, a working test setup for locked tests, and the
  binding limit on the two context files (#146).
- **`docs/USAGE.md` answers whether Invar works with other skill sets**: which
  kinds of skills complement it, which overlap with the cycle and should give
  way to Invar's agents inside one, and which contradict its approval steps
  (#146).
- **`BUSINESS_CONTEXT.md` has a `## Terms` heading.** `invar init` scaffolds
  it before the invariants, empty, for the business's own words, one line
  each. The planner uses those terms, with their meanings, in every Plan, when
  the section has content. A
  file with only headings is still treated as absent. An existing
  `BUSINESS_CONTEXT.md` is left as it is: add the heading by hand if you want
  it (#142).
- **The review reports broken conventions from `AI_CONTEXT.md`.** The
  reviewer's report has a new section, "Conventions in AI_CONTEXT.md the change
  appears to break", after the invariants: each finding quotes the convention as
  the file states it, with `file:line`. Only conventions the file states; style
  it does not state stays out. The reviewer also reads the invariants with the
  meanings `## Terms` gives. Still advisory: nothing blocks `done` (#144).
- **A proposed split says how it is cut.** After the tasks, the planner adds a
  `Strategy:` line: by layer, or vertical slices that each deliver a behavior a
  user can see, and why. When both fit the ticket, it sketches the other in two
  or three lines and asks which you prefer; when only one does, it says so and
  asks nothing. A split preference stated in `AI_CONTEXT.md` is followed
  without offering the other (#143).

## 0.1.4 — 2026-11-08

Tagged and published on `dist` without a version bump: its `plugin.json` and
`invar --version` say 0.1.3, so `claude plugin update` did not offer it. 0.2.0
carries the same change with the right version.

### Added

- **The plugin has a listing icon on `dist`.** `.claude-plugin/icon.png` is
  moved from the repository root into `plugin/`, unchanged, so the release
  copies it to `invar/.claude-plugin/icon.png`, where the plugin directory reads
  it. A test checks that it is a square PNG of 512 to 2048 px under 2 MiB, and
  `plugin/` accepts that one path and no other image or binary (#135).

## 0.1.3 — 2026-11-08

Answers the plugin directory's review. No change to what the CLI decides.

### Changed

- **Hooks name their interpreter.** Each hook now runs `sh` with the launcher
  `${CLAUDE_PLUGIN_ROOT}/bin/invar` as its first argument, instead of running
  the launcher directly, as the plugin directory's review asks. Each hook is
  still one `invar` call with the same arguments, exit codes pass through
  unchanged, and the hooks no longer depend on the launcher's executable bit
  (#133).

### Fixed

- **The `argument-hint` of the six slash commands is quoted.** Unquoted,
  `[ticket] [--acceptance | --no-acceptance] [--no-start]` and
  `[ticket] [--commit <message> | --no-commit]` were not valid YAML, and
  `[ticket]` alone read as a list, not as text. CI now reads the front matter
  of every agent and skill with a real YAML parser (#133).

## 0.1.2 — 2026-11-08

Tagged and published on `dist` without a version bump: its `plugin.json` and
`invar --version` say 0.1.1, so `claude plugin update` did not offer it. 0.1.3
carries the same changes with the right version. The release workflow builds the
macOS binaries on `macos-15`, since GitHub retired the macOS 14 runners (#131).

### Added

- **The planner recommends splitting a ticket too complex for one cycle.**
  Before it asks or writes anything, it analyses what the ticket changes:
  behaviors, modules and layers, invariants, unknowns. A ticket that holds
  several things that could each be built and reviewed on their own gets a new
  answer, `SPLIT`, with the reason, and no Plan. If the developer asks, the
  planner proposes the tasks, in dependency order, each with a title and a
  ticket description to paste into a tracker; if the developer says to plan it
  as one, it does. Invar never creates a ticket or gives one an id. The main
  session relays the answer and leaves the decision to the developer. No CLI or
  contract change. See `docs/USAGE.md`, "A ticket too large for one cycle" (#124).
- **The plugin on `dist` has a README for its users**, `invar/README.md`, for
  Anthropic's plugin directory, which shows it as the listing's description. It
  says what Invar is, how to install it, and plainly what the plugin runs and
  changes in a project: each hook and the command it runs, the agents and
  skills, every file `invar init` and the cycle write (including the Read deny
  rule for `.invar/decisions/` in `.claude/settings.json`), the git commands,
  the project's own test command, and that the CLI makes no network requests,
  calls no model and sends no telemetry; and how the binaries are built and
  verified. Its source is `plugin/README.dist.md`, which the release copies;
  `plugin/README.md` stays the contributor README. The manifest's
  `description` now names the locked tests, the decision log and the
  developer-only commands (#129).

## 0.1.1 — 2026-11-02

The first public release. No change to how Invar behaves: what is new is how
it is published, licensed and verified. Dependencies updated: `sha2` 0.11,
`serde-saphyr` 2.0, `serde_json` 1.0.154, and the CI actions.

### Changed

- **The repository is prepared for public release.** Invar is dual-licensed
  under MIT or Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`), and both licenses
  ship with the plugin on `dist`. `SECURITY.md` says how to report a
  vulnerability privately; `CONTRIBUTING.md` asks for a DCO sign-off on every
  commit and points new work to GitHub issues.
- **Every released binary can be verified.** The release workflow attaches a
  build provenance attestation to each binary, checks it before publishing, and
  attaches the binaries with `SHA256SUMS` to a GitHub release for the tag.
  `docs/INSTALL.md` shows how to check a downloaded or installed binary, and
  takes the terminal CLI from the release instead of a clone of `dist`.
- **CI's supply chain is pinned.** Every action is pinned to a commit, kept
  current by Dependabot; CI's token is read-only, and the release builds with
  no cache.
- **No private repository access is needed any more**, and `docs/INSTALL.md`
  no longer describes it.
- Notes and test comments no longer name the pilot project or its tickets.
- `CODE_OF_CONDUCT.md`: the Contributor Covenant 2.1.

## 0.1.0 — 2026-11-02

The first release. It was beta-tested on one project, and the entries under
"Changes during the beta" below record what changed for its users on the way.
A new user can start from this summary, [`docs/INSTALL.md`](docs/INSTALL.md)
and [`docs/USAGE.md`](docs/USAGE.md).

### What is in it

- **The Plan gate.** A planner agent writes a Plan with numbered acceptance
  criteria; the developer approves it with `/invar:approve`; a checksum freezes
  it; `invar plan check` refuses an unapproved or changed Plan before any agent
  writes code; a hook keeps `Write` and `Edit` off an approved Plan.
- **Context.** `AI_CONTEXT.md` (conventions) and `BUSINESS_CONTEXT.md`
  (invariants, regional facts), delivered to the right agents by hooks:
  business rules reach the coder only through the approved Plan.
- **Phase 2 in sub-agents.** The main session dispatches; the coder implements
  with the ticket line only, and answers `DONE`, `BLOCKED` or `BLOCKED-TEST`.
- **Locked acceptance tests** (optional, per project and per ticket). A
  test-writer agent turns each criterion into a test; `invar acceptance lock`
  locks it only if every criterion is covered and every test fails on an
  assertion before the code exists; `plan check`, `done` and
  `invar acceptance verify` (for CI) catch any change. `/invar:relock` lets the
  developer unlock a test the coder showed to be wrong, at most twice per
  ticket.
- **Review.** `/invar:review`, advisory: per criterion, per locked test
  (`asserts`, `weaker`, `unrelated`), shared test code, every invariant, Scope.
- **Decision log.** `/invar:log` drafts an entry, `/invar:log-approve` records
  it; the planner reads the log on later tickets. Entries record whether the
  ticket had acceptance tests.
- **Closing.** `invar pr-body` renders the Plan as the PR description;
  `/invar:done` deletes the Plan in the same PR, after checking it and the locks
  once more.
- **`invar init`**, and the plugin with static binaries for Linux x86_64 and
  macOS (Apple silicon and Intel).

### Changes during the beta

#### Removed

- **`invar clean-spec` is gone**, with its flags `--dry-run`, `--force` and
  `--merged`, and the merged-branch detection behind `--merged`.

  **What replaces it:** `invar done` is now the only way a Plan is deleted. It
  closes a cycle by deleting `.invar/plans/<TICKET>-<slug>/` and staging the
  deletion, inside the PR. A Plan that reached the main branch without `done`
  is removed by hand, in a commit of its own:

  ```bash
  git rm -r .invar/plans/<TICKET>-<slug>
  ```

  Scripts or CI jobs that call `invar clean-spec` fail with an unknown-command
  error; drop the call, or replace it with `invar done <TICKET>` on the PR
  branch. `git.base_branch` in `invar.yaml` stays: it sets the base branch of the
  review diff.

#### Added

- **`Acceptance: required | skipped`**, a new Plan header field (Plan contract
  1.7.0) that records whether a ticket needs acceptance tests. `plan approve`
  writes it: `--acceptance` or `--no-acceptance` if given, otherwise
  `acceptance.required` from `invar.yaml`, otherwise `skipped`. The value is
  printed with the criteria. `--reapprove` keeps the value in the header unless a
  flag names another, and labels it by what the checksum shows: if the body is
  unchanged and the value is not the approved one, it refuses until a flag chooses,
  and if the body changed too, it prints that the earlier approval cannot confirm
  the value. On a Plan already approved and unchanged, a flag changes
  nothing unless `--reapprove` is given too. The planner does not write the field,
  and a `failed` entry clears it. The main session acts on the value in Phase 2.

- **The `acceptance:` section in `invar.yaml`** (contract 2.2.0): `dir` and `run`
  are required, `required` defaults to `true` and is the default for `plan approve`,
  `style` is `integration` (`gherkin` is reserved), and `fakes_allowed` is passed on
  as it is. `run` is a list run without a shell, with `{report}` and `{files}` each
  exactly once as a whole element. **Configs without the section
  behave as before.** `plan approve --acceptance` needs the section and is refused
  without it, and a recorded `required` kept by `--reapprove` with no section prints a
  warning. `invar init` writes the section commented out, because its values depend
  on the project.

- **The `invar-lock:` line** (new contract `acceptance-lock.md` 1.0.0, with fixtures
  in `contracts/fixtures/acceptance/`): one line near the top of an acceptance test,
  with any comment prefix, naming its ticket and, once locked, the digest of the file
  without that line. `invar hash --lock <file>` prints that digest and says what the
  line records. `invar acceptance lock` writes the digest, and `plan check`, `done` and
  `invar acceptance verify` check it.

- **A reader for JUnit XML test results** (new contract `test-results.md` 1.0.0, with
  real Pest and PHPUnit reports in `contracts/fixtures/junit/`): each test case's
  outcome (`passed`, `failure`, `error`, `skipped`), its file relative to the project
  root, and the `AC<n>` token in its name. The exit code of a run is never read, and
  the ticket comes from the file's lock line, never from a name. A failure's type
  and the start of its message are kept, for showing only (contract 1.1.0).

- **`invar acceptance spec <TICKET>`** prints everything the test-writer needs: the
  style, `acceptance.dir`, the `run` command, `fakes_allowed`, the conventions of the
  style, every criterion with its id, and the Plan's Scope and Implementation context.
  The same Plan and config print the same bytes, and nothing is cut for size. It
  refuses what `plan check` refuses, a ticket approved as `skipped`, an `invar.yaml`
  with no `acceptance:` section, and criteria with no ids. Never the decision log, or
  `BUSINESS_CONTEXT.md` beyond what the Plan quotes. No agent uses it yet.

- **`invar acceptance lock <TICKET>`** turns a ticket's pending acceptance tests into
  locked ones, and is the first command that runs anything (`acceptance-lock.md` 1.1.0
  §9). It runs `acceptance.run` on the ticket's files and reads the JUnit report, never
  the exit code. It writes the digests only if every criterion has a test, every test
  has exactly one `AC<n>` token of this Plan, and every new test fails on an assertion.
  A test that passes, errors or is skipped is refused, and a test that passes has no
  override: the test-writer answers `BLOCKED` and the developer decides. An empty or
  missing report is refused as "the tests did not run", with the runner's own output.
  All the problems are listed at once, and a refusal writes nothing. A run that takes
  over 10 minutes is killed and refused. On success the last line is
  `locked <TICKET> <N> file(s)`. No agent uses it yet.

- **The test-writer sub-agent** (`plugin/agents/test-writer.md`, `model: opus`) turns a
  ticket's criteria into acceptance tests between the gate and the coder, following
  `invar acceptance spec`, and locks them with `invar acceptance lock`. It answers
  `LOCKED` only after the command's `locked <TICKET> <N> file(s)` line, or `BLOCKED` with
  the reason. It never changes application code, factories, seeders or the Plan, and reads
  neither `BUSINESS_CONTEXT.md` nor the decision log. `AI_CONTEXT.md` reaches it through a
  second `SubagentStart` hook.

- **`/invar:approve` takes `--acceptance` and `--no-acceptance`, and Phase 2 starts the
  test-writer for a required ticket.** After a recorded approval the main session reads the
  `acceptance:` line of `invar plan check`, never the conversation. With `skipped` it starts
  the coder. With `required` it starts the test-writer, and the coder only after `LOCKED`
  and a passing `invar acceptance verify`. A test-writer's `BLOCKED` goes to the developer
  and starts no coder. Approval is still the developer's only manual step.

- **`BLOCKED-TEST` and `/invar:relock`: a locked test can be wrong, and only the developer
  can say so** (`acceptance-lock.md` 1.3.0 §11). The coder answers `BLOCKED-TEST <file> <AC>
  <reason>` and changes no test, and the main session puts it to the developer and stops.
  `/invar:relock <TICKET> <file>...` runs `invar acceptance unlock`, which agents are denied. It
  takes each file back to pending, all or nothing, and notes it in an `unlocked` record beside the
  Plan. The main session then starts the test-writer, runs `invar acceptance verify`, and starts
  the coder again. A ticket has two rounds; a third is refused and says to end the cycle as
  `failed`.

- **`invar acceptance lock` skips the red check for a file the developer unlocked**, and only for
  that file, once per unlock. It may pass or fail on an assertion. An error or a skipped test is
  still refused, tokens and coverage apply as always, and the output names each file that skipped
  the check. `invar acceptance verify <TICKET>` (on stderr) and `invar done` (on stdout) list what
  was unlocked. `plan guard` denies `Write` and `Edit` of the record; a shell can still write it,
  and a skip is never quiet (D-30).

- **`invar acceptance spec` prints more, when there is more.** The unlocked files, and a Plan's
  `## Acceptance tests to change`, each with what to do: a `delete` is removed, and a `change` is
  answered with `BLOCKED` for now (OQ-4). A ticket with neither prints the same bytes as before.

- **The coder knows who writes the criteria's tests.** With `acceptance: required` it makes the
  locked tests pass and never writes an `invar-lock:` line; with `skipped` it writes its own, with
  no such line. Its unit tests are its own either way.

- **`plan approve --skill` reports argument errors as `error: …` with exit 0**, including
  `--acceptance --no-acceptance` and an unknown flag, so `/invar:approve` shows the reason
  instead of "no output at all". Without `--skill` they still exit 1 on stderr, and other
  commands are unchanged, except `acceptance unlock --skill`, which does the same. The text for
  the two flags together changed: it now names them in invar's words, not clap's.

- **`--colors=never` in the Pest examples** of `invar init`, the messages and the contract
  (`invar-yaml.md` 2.2.2), because Pest's colour codes reached the "tests did not run"
  messages. An existing `run` keeps working, and adding the flag to it is your choice.

- **`invar plan guard` keeps `Write` and `Edit` off locked acceptance tests.** Under
  `acceptance.dir` it denies a call on a file with a locked line, naming the ticket and
  what to do instead (`BLOCKED-TEST`, or declaring the change in the Plan), and a call
  that would write a digest into a lock line, since only `invar acceptance lock` writes
  one. Pending files, new files and everything outside `acceptance.dir` pass, as does
  everything with no `acceptance:` section. A malformed line or an unreadable
  `invar.yaml` passes with the problem reported. This is a convenience and not a boundary:
  `sed -i` gets past it, and `plan check`, `done` and `invar acceptance verify` catch that.

- **`invar acceptance verify [<TICKET>]`, and the same check in `plan check` and `invar
  done`** (`acceptance-lock.md` 1.2.0 §10). None of them runs a test.
  - Every locked file under `acceptance.dir` has the digest its line records, and no
    line is malformed.
  - A test that another ticket locked at the merge base may change on this branch, in
    the working tree, the index or `HEAD`, only if the approved Plan lists it in
    `## Acceptance tests to change` with `change`, and be deleted only with `delete`. A
    rename is a delete. A declared path that is not a locked test, or did not change, is
    a warning (Plan contract 1.7.1).
  - `done`, and `verify` with a ticket, also ask for a locked test for a `required`
    ticket, and refuse a pending line left for it.
  - `verify` with no ticket is for CI: it needs no Plan and no git, works in a shallow
    clone, and refuses a pending line of any ticket.

  **Upgrading:** nothing changes without an `acceptance:` section, except that `plan
  check` and `done` print one warning on stderr when the Plan says `required`. With one, `plan check` and `done` refuse inside a
  repository whose base branch or merge base cannot be found: fetch it, or set
  `git.base_branch`. Outside git they warn and skip the branch rule. A digest is not a
  signature: for a ticket's own new files, review and the PR diff catch a digest written
  by hand. See `docs/INSTALL.md` for the CI step.

- **`plan check` prints one more line** on success: `acceptance: required` or
  `acceptance: skipped`. Every existing line stays as it was.

- **`## Acceptance tests to change`**, an optional Plan section right after
  `## Acceptance criteria` (Plan contract 1.6.0): `- <path> — change — <reason>`
  or `- <path> — delete — <reason>`. `plan validate` checks its form. It is how a
  later ticket will be allowed to change another ticket's locked acceptance tests;
  nothing reads the paths yet. The section reaches the PR description and the
  review when present.

- **`/invar:approve` starts Phase 2.** When `invar plan approve` records an
  approval it now ends with one fixed line, `approved <TICKET> checksum
  sha256:<hex>`, and on that line the session begins Phase 2 at once — no second
  prompt. `/invar:approve <ticket> --no-start` approves without starting it. A
  refusal, or a Plan that was already approved, starts nothing.

- **`invar done --commit <MESSAGE>`** commits the Plan's deletion, alone, under
  the given message (`git commit --only`): anything else that is staged stays
  out of it. Hooks, signing and identity apply and are never bypassed; nothing is
  pushed. For CI: `invar done <TICKET> --commit "chore: remove the Plan of
  <TICKET>" && git push`. With an `acceptance:` section this needs history, while
  `invar acceptance verify` does not: a shallow checkout such as the `fetch-depth: 1` of
  GitHub Actions is refused, and the refusal and `docs/INSTALL.md` say how to fetch the
  base branch.

- **`done.commit` in `invar.yaml`** (contract 2.1.0) makes `invar done` and
  `/invar:done` commit the deletion without `--commit`, under
  `done.commit_message` — default `Remove plan {ticket}`, the ticket id put in;
  set it to a message your commit-message hook accepts:

  ```yaml
  done:
    commit: true
    commit_message: "chore: remove the Plan of {ticket}"
  ```

  `--commit <MESSAGE>` still wins, and the new `--no-commit` only stages. Absent,
  nothing is committed unless asked, as before.

- **`acceptance: required | skipped` in decision entries** (decision-entry contract
  1.4.0): how the ticket's approved Plan decided about acceptance tests, kept after
  the Plan is deleted, as a header key that can be counted. `/invar:log` copies it
  into the draft from the `acceptance:` line of `invar plan check`. `invar decision
  approve` checks it against the Plan, read before a `failed` reset: the same value is
  recorded, another value or one a draft-status Plan cannot confirm is refused, and a
  draft without the key gets the Plan's value, which the output says in an
  `acceptance: …` line. A Plan approved before the field counts as `skipped`.
  `invar decision record --acceptance required|skipped` gives it by hand.
  **An entry without the key means unknown, not `skipped`**: every existing entry
  stays valid and is counted neither way.

- **The PR description says how acceptance was decided**, right after the
  "Approved by" line. For `skipped`: *No acceptance tests: this ticket was approved
  without them.* For `required`: each file locked for the ticket under
  `acceptance.dir` with the criterion ids its text names (read by the criterion token
  rule, not a coverage proof), any criterion no locked file names, and, while the
  unlock record is there, `unlocked by the developer: <file> (round <R>)` — `done`
  deletes the record with the Plan, so the PR is where it survives. With no
  `acceptance:` section, `required` and the warning `done` prints. `pr-body` still runs
  no test and needs no git.

- **The review checks the locked acceptance tests.** `invar review-input` prints
  `=== Acceptance tests ===` after the criteria: the Plan's `Acceptance`, and for
  `required`, per criterion the locked files whose text names it, the criteria none
  names, and the files the developer unlocked, with their rounds. It gives files, not
  test names, which only a run would know. The reviewer reads those tests and reports
  each as `asserts`, `weaker` or `unrelated`, with `file:line` for the last two, reads
  unlocked files with extra care, and reports factories, seeders and helpers a locked
  test uses that the branch changed. With `skipped` it lists the criteria no test
  covers, as information. A change the Plan declares in `## Acceptance tests to
  change` is not reported as outside Scope. The report gains three headings after
  Acceptance criteria; the existing ones are unchanged. Still advisory: `done` does
  not depend on it.

- **The planner finds every caller before it changes a signature**, and reads
  the source of the framework or library functions the Plan relies on, instead
  of assuming their defaults. What it found goes into Scope.

#### Changed

- **Every PR description has one more paragraph** after the "Approved by" line, the
  acceptance decision above. For a Plan approved before the `Acceptance` field it reads
  *No acceptance tests: this ticket was approved before invar recorded that
  decision, which counts as without them.* Nothing else in the description moves.

- **`Approved-checksum` covers the `Acceptance` value too** (Plan contract 1.7.0):
  it is the digest of the line `Acceptance: <value>` and the body, so changing,
  removing or clearing the value after approval makes `plan check` and `done`
  refuse. `plan approve` always writes a value, so a new approval's checksum is no
  longer what `invar hash` gives for the body alone. **Plans already approved keep
  working:** with no value, the checksum stays that of the body, and the field
  reads as `skipped`. Adding a value to one by hand makes it stale. `plan validate`
  now refuses any other value under an `Acceptance` key, and a body whose first
  line is an `Acceptance` line.

- **Acceptance criteria are numbered** (Plan contract 1.6.0). Each criterion is a
  list item that starts with its id, `- AC1: Given …, when …, then ….`; ids are
  unique, contiguous from `AC1` and in order. `plan validate` and `plan approve`
  refuse anything else, naming the line, and `/invar:review` reports by id.

  **What a team has to do:** new Plans need ids, and the planner now writes them.
  A draft written before this version needs ids added by hand, or by the planner,
  before it can be approved. **Plans already approved keep working:** one whose
  criteria have no ids passes `plan check` and `done` unchanged. Do not add ids to
  it, because that changes the approved text. If it has to be approved again, with
  `--reapprove` or after a `failed` entry, it needs ids first.

- **`invar done [TICKET]` only deletes the Plan.** It checks that the Plan is
  approved and unchanged, deletes its directory and stages the deletion. It no
  longer writes a decision entry or renders the PR description, and `-m` and
  `--with-ticket` are gone. Without a ticket it closes the Plan whose ticket the
  current branch's name contains. It refuses while an unapproved draft entry
  (`decision.md`) is in the Plan directory. Render the PR description with
  `invar pr-body <TICKET> --out .invar/out/<TICKET>-pr.md` before running it.
- **Decision entries are approved by the developer.** The agent drafts one with
  `/invar:log`; the developer records it with `/invar:log-approve`
  (`invar decision approve <TICKET>`). `invar decision record` stays for entries
  the developer writes by hand.
- **`plan guard` denies the agent** `invar done`, `invar decision approve` and
  `invar decision record`, as it already denied `invar plan approve`.
