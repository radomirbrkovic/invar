# Command reference

Every slash command of the plugin and every command of the `invar` CLI, one entry
each. Open it to look one up. For the cycle in order, read [`USAGE.md`](USAGE.md); for
why it works the way it does, [`DESIGN.md`](DESIGN.md).

Each entry has the same parts:

- **Usage**: the command as you type it.
- **Who runs it**: you, an agent, a hook or CI. **developer-only** marks a command
  that records a decision of yours: no agent can run it. A slash command is
  developer-only when the model cannot invoke it; a CLI command is when the
  `PreToolUse` hook (`invar plan guard`) denies it to an agent's shell.
- **When**: the moment in the cycle it is for.
- **Flags**: every long flag it takes. `--help` is left out: every command has it.
- **Reads** and **Writes**: what it reads and changes on disk. The exact formats are
  the contracts in [`contracts/formats/`](../contracts/formats/), linked where an entry
  needs one.

A command group such as `invar plan` only lists its commands, and has no entry of its
own. `<TICKET>` is a ticket id such as `SHOP-214`, or the path of a Plan: its `spec.md`
or its directory.

This page is written by hand and checked against the code by
`core/tests/commands_doc.rs`: a command or flag added, renamed or removed in the CLI or
the plugin, or a slash command that stops or starts being developer-only, fails the
build until this page says so.

- [Your slash commands](#your-slash-commands)
- [CLI commands you may run](#cli-commands-you-may-run)
- [Commands for a test repository](#commands-for-a-test-repository)
- [Commands for CI](#commands-for-ci)
- [Commands that hooks and agents run](#commands-that-hooks-and-agents-run)

---

## Your slash commands

You type these in Claude Code. Each runs one CLI command, or starts one agent, for you.
Claude Code runs a developer-only command's CLI call itself, before the model sees the
skill, and shows the result.

### `/invar:approve`

Approve a draft Plan: the gate. Runs `invar plan approve`, shows the criteria, the
invariants and the audit line, and starts the next phase once the approval is
recorded.

- **Usage**: `/invar:approve [ticket] [--acceptance | --no-acceptance] [--commit <message> | --no-commit] [--no-start]`
- **Who runs it**: you; developer-only.
- **When**: you have read the Plan and agree with it. Also after a `failed` or
  `revised` entry returned the Plan to draft and the planner revised it, and with
  `--reapprove` after you edited an approved Plan yourself.
- **Flags**: those of [`invar plan approve`](#invar-plan-approve), passed through.
  Without `--no-start`, the test-writer starts when the approval records
  `Acceptance: required`, and the coder otherwise.
- **Reads** and **Writes**: as [`invar plan approve`](#invar-plan-approve).

### `/invar:plan-audit`

Audit a draft Plan against the code before you approve it. Runs
`invar plan audit begin`, then the plan-auditor agent, then
`invar plan audit report`, and shows the report. Advisory: nothing waits for it. The
auditor looks for every way the Plan could fail, in three passes: blind spots, four
questions (description, delegation, discernment, diligence), then feasibility. A report
with no findings is a correct result. In VS Code, the **Audit** button on a draft with no
problems types this command without sending it.

- **Usage**: `/invar:plan-audit <ticket> [--restart]`
- **Who runs it**: you; developer-only.
- **When**: optional, on a draft, before `/invar:approve`.
- **Flags**: `--restart`, as for [`invar plan audit begin`](#invar-plan-audit-begin).
- **Reads**: the Plan, the code, `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md`; never the
  decision log.
- **Writes**: `.invar/out/<TICKET>-audit/` (`baseline.md`, `findings.md` by the
  auditor, `report.txt`), and corrections to the Plan's `## Implementation context` and
  `## Scope` only ([`plan-audit.md`](../contracts/formats/plan-audit.md)).

### `/invar:relock`

Unlock locked acceptance tests that you agree are wrong, then start the test-writer to
fix and lock them again. Runs `invar acceptance unlock`.

- **Usage**: `/invar:relock <ticket> <file>...`
- **Who runs it**: you; developer-only.
- **When**: the coder answered `BLOCKED-TEST`, and you agree the test asserts something
  its criterion does not say. At most two rounds per ticket.
- **Flags**: none.
- **Reads** and **Writes**: as [`invar acceptance unlock`](#invar-acceptance-unlock),
  then the test-writer changes and locks the files again.

### `/invar:review`

The advisory review. Starts the reviewer agent on the approved Plan and shows its report
as it is: of the code here, or, with `--pr`, of a pull request at its head commit.

- **Usage**: `/invar:review [ticket] [--pr <pull request link>]`
- **Who runs it**: you; developer-only.
- **When**: without `--pr`, optional, after `DONE` and, with acceptance tests,
  `acceptance: green`; before the PR. With `--pr`, after the PR is opened and before
  `/invar:done`, on your PR or a teammate's.
- **Flags**: `--pr <link>`: the pull request
  (`https://github.com/<owner>/<repo>/pull/<N>`). It is read with `gh api`, fetched,
  and reviewed in a worktree of its head made by
  [`invar review-pr worktree`](#invar-review-pr-worktree); your branch and working tree
  are not touched. The ticket is the one given, or the one Plan at the PR's head, never
  your own working tree's. The rules are read at the PR's base.
- **Reads**: what [`invar review-input`](#invar-review-input) prints, and the
  repository (with `--pr`, the worktree).
- **Writes**: nothing. With `--pr`, after the report, it asks once whether to post it on
  the PR as one review (`event: COMMENT`), and posts only on your yes, built by
  [`invar review-pr payload`](#invar-review-pr-payload); if the PR's head moved since
  the review, it asks again.

### `/invar:comments`

Gather a PR's review comments and set each one against the approved Plan, so that you
choose which enter the ticket. Reads them with `gh api`, or the GitHub MCP tools.

- **Usage**: `/invar:comments [ticket] [pull request number]`
- **Who runs it**: you; developer-only.
- **When**: the PR has review comments, before `/invar:done`.
- **Flags**: none. The PR number is needed only when the branch has several open PRs.
- **Reads**: the Plan through [`invar plan render`](#invar-plan-render), the PR's
  comments, reviews and conversation, and the code at `HEAD`.
- **Writes**: nothing. A reply to a comment is posted only after you approve its exact
  text.

### `/invar:log`

Draft a decision entry for the ticket, for you to read and edit before it is recorded.

- **Usage**: `/invar:log [ticket]`
- **Who runs it**: you; developer-only.
- **When**: optional at the end of a cycle; after a `BLOCKED`, as a `failed` entry;
  after you chose review comments, as a `revised` entry.
- **Flags**: none.
- **Reads**: the ticket, the Plan and what the cycle did.
- **Writes**: `.invar/plans/<TICKET>-<slug>/decision.md`, checked with
  [`invar decision validate`](#invar-decision-validate). Records nothing
  ([`decision-entry.md`](../contracts/formats/decision-entry.md)).

### `/invar:log-approve`

Record the draft entry as it is now, with your edits, and remove the draft. Runs
`invar decision approve`.

- **Usage**: `/invar:log-approve [ticket]`
- **Who runs it**: you; developer-only.
- **When**: after `/invar:log`, once you have read the draft.
- **Flags**: none.
- **Reads** and **Writes**: as [`invar decision approve`](#invar-decision-approve).

### `/invar:done`

Close the cycle: check the Plan and the locks once more, delete the Plan and commit the
deletion, alone, so that it leaves in the same PR as the code. Push it with the branch.
Runs `invar done`.

- **Usage**: `/invar:done [ticket] [-c | --commit <message> | --no-commit]`
- **Who runs it**: you; developer-only.
- **When**: the PR review is over.
- **Flags**: `-c`, `--commit` and `--no-commit`, as for [`invar done`](#invar-done). With
  none of them it commits, unless `invar.yaml` sets `done.commit: false`.
- **Reads** and **Writes**: as [`invar done`](#invar-done).

### `/invar:skip`

Sign a skip of the cycle for the branch's required changes, with your SSH key, and
commit it. Runs `invar cycle skip`.

- **Usage**: `/invar:skip <reason>`
- **Who runs it**: you; developer-only.
- **When**: with signed approvals on the base, a change to a path in
  `cycle.required_paths` that needs no Plan, once it is committed.
- **Flags**: none; the whole argument is the reason.
- **Reads** and **Writes**: as [`invar cycle skip`](#invar-cycle-skip).

### `/invar:config-accept`

Sign that the branch weakens what Invar checks in `invar.yaml` on purpose, and commit
it. Runs `invar config accept`.

- **Usage**: `/invar:config-accept <reason>`
- **Who runs it**: you; developer-only.
- **When**: with signed approvals on the base, after an edit of `invar.yaml` that
  `invar config check` reports as a weakening.
- **Flags**: none; the whole argument is the reason.
- **Reads** and **Writes**: as [`invar config accept`](#invar-config-accept).

### `/invar:test-plan`

In a test repository, plan a ticket's end-to-end tests: fetch the ticket's approved Plan
from the application's pull request with `gh api`, store it with
[`invar test-plan source`](#invar-test-plan-source), and start the test-designer agent,
which writes the draft test plan and runs
[`invar test-plan validate`](#invar-test-plan-validate) until it passes.

- **Usage**: `/invar:test-plan <ticket> <pull request link> [--refresh]`
- **Who runs it**: you, the tester.
- **When**: once the Plan is approved in the application's pull request, and before
  `/invar:done` removes it there. Again with the same link to restore the stored Plan.
  With `--refresh`, after the Plan was revised and approved again. For a ticket whose test
  plan was closed, it lists the tests that still carry the old ids and waits for you before
  the test-designer starts.
- **Flags**:
  - `--refresh`: fetch the Plan again from the pull request's current head. If it
    changed, [`invar test-plan source --refresh`](#invar-test-plan-source) stores it and
    returns the test plan to draft; the Plan the test plan was approved for is fetched at
    its old commit, [`invar test-plan diff`](#invar-test-plan-diff) says what changed, and
    the test-designer updates only the rows it touches. You approve the test plan again.
- **Reads**: the pull request's head commit and the Plan at it, through `gh api`; with
  `--refresh`, the Plan at the test plan's `Source-commit` too; the stored Plan,
  `AI_CONTEXT.md`, the `tests` section of `invar.yaml` and the existing tests (the agent).
- **Writes**: `.invar/tests/<TICKET>/source.md` and `source.ref` (the command), with
  `--refresh` the test plan's `Status` and approval values and `changes.txt`, and the
  draft `.invar/tests/<TICKET>/test-plan.md` (the agent). The fetched Plans go to a
  temporary directory outside the repository, removed afterwards.

### `/invar:test-approve`

Approve a test plan: the tester's gate. Runs `invar test-plan approve`, which shows the
table of test cases, what covers each id of the Plan and the open questions, then records
the approval. While an open question has no answer it records nothing, unless you accept
the assumptions with `--accept-open-questions`. Starts nothing.

- **Usage**: `/invar:test-approve <ticket> [--reapprove] [--accept-open-questions]`
- **Who runs it**: you, the tester; developer-only.
- **When**: you have read the draft test plan and agree with it; with `--reapprove`, after
  you edited an approved one.
- **Flags**: those of [`invar test-plan approve`](#invar-test-plan-approve), passed
  through.
- **Reads** and **Writes**: as [`invar test-plan approve`](#invar-test-plan-approve).

### `/invar:test-write`

In a test repository, write the tests of an approved test plan: runs
[`invar test-plan check`](#invar-test-plan-check), starts the e2e-writer agent, and checks
again after it. The agent has no shell, so it runs no test; its answer names the file of
each test case and how to run them in each `run` place, and it names
[`invar test-plan results`](#invar-test-plan-results) for after the run.

- **Usage**: `/invar:test-write <ticket>`
- **Who runs it**: you, the tester.
- **When**: after `/invar:test-approve`.
- **Flags**: none.
- **Reads**: the approved test plan, the stored Plan, `AI_CONTEXT.md` and the existing
  tests.
- **Writes**: the tests, under `tests.dir`, and the existing test files the test plan
  names. Never the test plan or the stored Plan.

### `/invar:test-done`

In a test repository, close a ticket's test plan: the last step. Runs
`invar test-plan done`, which checks the approved test plan once more, shows its table and
coverage, deletes Invar's files of the ticket and commits the deletion, alone. The tests
stay. Push the commit with the branch. For a ticket with no test plan, it removes the Plan
that `/invar:test-plan` stored, when one was left.

- **Usage**: `/invar:test-done <ticket> [--results <report>...] [--discard-uncommitted] [-c | --commit <message> | --no-commit]`
- **Who runs it**: you, the tester; developer-only.
- **When**: the tests are written, committed and reviewed, and you have read the last
  results: [`invar test-plan results`](#invar-test-plan-results) needs the test plan, and so
  does `/invar:test-plan --refresh`. Also when you stop `/invar:test-plan` before a test plan
  is written, at `earlier tests:` or `no test plan:`.
- **Flags**: those of [`invar test-plan done`](#invar-test-plan-done), passed through. With
  no commit flag it commits, unless `invar.yaml` sets `done.commit: false`.
- **Reads** and **Writes**: as [`invar test-plan done`](#invar-test-plan-done).

### `/invar:invar`

The protocol the main session follows: when to use or skip the cycle, which agent to
start with what, the gate, the checks after each agent, closing. You do not type it.

- **Usage**: `/invar:invar`
- **Who runs it**: Claude Code loads it on its own when a request touches business
  logic, data, permissions or money, or names a ticket or a Plan. You may invoke it
  too.
- **When**: every ticket that goes through the cycle.
- **Flags**: none.
- **Reads**: nothing itself; the main session it guides runs the commands below.
- **Writes**: nothing itself.

---

## CLI commands you may run

Useful in a terminal. Inside Claude Code the slash commands and the main session run
them for you.

### `invar init`

Scaffold the current directory, the project root inside a git repository, as an Invar
project.

- **Usage**: `invar init --acceptance-run [--acceptance-dir <DIR>] -- <program> <arg>...`
  or `invar init --no-acceptance`, for example
  `invar init --acceptance-run -- vendor/bin/pest --colors=never --log-junit '{report}' '{files}'`.
  Quote `'{report}'` and `'{files}'`: unquoted, fish and PowerShell change them.
- **Who runs it**: you, once per project, or Claude Code at your request after asking
  you for the test command ([`INSTALL.md`](INSTALL.md)).
- **When**: before the first ticket. Safe to run again: it says `unchanged` for every
  file that is already right.
- **Flags**: one of these is required when `invar.yaml` is created; without either, or
  with both, it refuses and writes nothing. When `invar.yaml` exists, they are ignored
  and it says so.
  - `--acceptance-run`: turn locked acceptance tests on. The test command follows `--`,
    program first, each argument as its own word, with `{report}` and `{files}` once
    each. Written as the `acceptance` section, `required: true`, after the same checks
    as [`invar-yaml.md`](../contracts/formats/invar-yaml.md) §3.6. Never run here.
  - `--acceptance-dir <DIR>`: with `--acceptance-run`, the acceptance tests'
    directory, relative to the project root. Default `tests/Acceptance`.
  - `--no-acceptance`: leave them off; the section is written commented out. Turning
    them on or off later: [Acceptance tests](INSTALL.md#acceptance-tests).
- **Reads**: the files below, if they exist.
- **Writes**: `invar.yaml`, `.invar/plans/`, `.invar/decisions/`, and `AI_CONTEXT.md` and
  `BUSINESS_CONTEXT.md` with the marker and the headings only; adds to
  `.gitattributes`, `.gitignore` (`.invar/out/`) and `.claude/settings.json` (a rule
  denying the Read tool `.invar/decisions/**`). Never touches `invar.yaml` or a context
  file once it exists ([`invar-yaml.md`](../contracts/formats/invar-yaml.md),
  [`business-context.md`](../contracts/formats/business-context.md)).

### `invar plan validate`

Check a Plan's form: location, directory name, header, required sections, the header
against the directory, case tables and state diagrams, and, for a Plan not yet
approved, the invariant ids of `BUSINESS_CONTEXT.md` and the facts tables. Every
problem is reported in one run as `path:line: what to change`.

- **Usage**: `invar plan validate <TICKET>`, or `invar plan validate --all-drafts`
- **Who runs it**: the planner, after it writes the Plan; the `SubagentStop` hook, as
  `--all-drafts --hook`, when the planner stops; you.
- **When**: on a draft, before the gate.
- **Flags**:
  - `--all-drafts`: every Plan under `.invar/plans/` whose `Status` is not `approved`.
  - `--hook`: with `--all-drafts`, answer the `SubagentStop` hook: read its JSON from
    stdin, and block the planner's stop once (exit 2) while a draft is invalid, with the
    problems as the reason.
- **Reads**: the Plan, `BUSINESS_CONTEXT.md` and `invar.yaml`
  ([`plan-header.md`](../contracts/formats/plan-header.md),
  [`business-context.md`](../contracts/formats/business-context.md)).
- **Writes**: nothing.

### `invar plan check`

The gate before any code is written: passes only an approved Plan that still matches
its `Approved-checksum`, and checks the locks of the ticket's acceptance tests.

- **Usage**: `invar plan check <TICKET>`
- **Who runs it**: the coder and the test-writer as their first step, the main session,
  `invar done` before it deletes; you.
- **When**: after approval, before and during Phase 2.
- **Flags**: none.
- **Reads**: the Plan's header and body, the locked tests under `acceptance.dir`, and
  `invar.yaml` ([`plan-header.md`](../contracts/formats/plan-header.md),
  [`acceptance-lock.md`](../contracts/formats/acceptance-lock.md)).
- **Writes**: nothing.

### `invar plan approve`

Approve a Plan: validate it, print its criteria, every `INV-<n>` named or `NOT NAMED`,
the case rows the facts tables do not have, the audit line and, after a `revised`
entry, what changed since the approval it cancelled; then record the approval in the
header. The body stays byte-identical.

- **Usage**: `invar plan approve [<TICKET>] [--acceptance | --no-acceptance] [--reapprove] [--commit <MESSAGE> | --no-commit]`
- **Who runs it**: you, through `/invar:approve` or a terminal; developer-only.
- **When**: on a draft you agree with; with `--reapprove`, on an approved Plan whose body
  or `Acceptance` changed.
- **Flags**:
  - `--acceptance`: record `Acceptance: required`. Refused without an `acceptance:`
    section in `invar.yaml`.
  - `--no-acceptance`: record `Acceptance: skipped`.
  - `--reapprove`: replace the approval of a Plan changed since, or one whose approval
    values are missing.
  - `--commit <MESSAGE>`: commit the Plan, and its `approval.sig`, alone.
  - `--no-commit`: commit nothing, even with `approval.commit: true`.
  - `--no-start`: for `/invar:approve`, which then starts no agent.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: the Plan, `invar.yaml` (`acceptance`, `approval`), `BUSINESS_CONTEXT.md`,
  the audit in `.invar/out/<TICKET>-audit/`, the decision log and git history after a
  `revised` entry, and `git config user.name`.
- **Writes**: the Plan header's `Status`, `Approved-by`, `Approved-at`,
  `Approved-checksum` and `Acceptance`; with `approval.signed: true`, `Approval-id` and
  `.invar/plans/<TICKET>-<slug>/approval.sig`; a commit with `--commit` or
  `approval.commit: true` ([`plan-header.md`](../contracts/formats/plan-header.md),
  [`approval-signature.md`](../contracts/formats/approval-signature.md)).

### `invar plan audit begin`

Begin an audit of a draft Plan: record it as the baseline the report compares with.

- **Usage**: `invar plan audit begin <TICKET> [--restart]`
- **Who runs it**: you, through `/invar:plan-audit`; developer-only.
- **When**: on a draft that passes `plan validate`, before approval.
- **Flags**:
  - `--restart`: take a new baseline, discarding an earlier audit's.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: the Plan.
- **Writes**: `.invar/out/<TICKET>-audit/baseline.md`, and removes an earlier audit's
  findings and report ([`plan-audit.md`](../contracts/formats/plan-audit.md)).

### `invar plan audit report`

The audit's report: the Plan's changes since `begin` with the auditor's reasons,
`plan validate`, the input combinations no case row covers, the findings, and `READY`
or `NOT READY`. Exits 0 either way: it is an assessment, not a check.

- **Usage**: `invar plan audit report <TICKET>`
- **Who runs it**: the main session, through `/invar:plan-audit`, after the auditor
  answers; you.
- **When**: after the plan-auditor.
- **Flags**: none.
- **Reads**: the Plan, `.invar/out/<TICKET>-audit/baseline.md` and `findings.md`, and
  `BUSINESS_CONTEXT.md`.
- **Writes**: `.invar/out/<TICKET>-audit/report.txt`, your copy; `plan approve` never
  reads it ([`plan-audit.md`](../contracts/formats/plan-audit.md)).

### `invar plan render`

A Plan as JSON, for a viewer: its state and checksums, sections, criteria with cases,
transitions and diagrams, invariants, the audit line, and the locked test files per id.
Decides nothing: the same files print the same bytes.

- **Usage**: `invar plan render <TICKET> --json [--results <REPORT>... [--report-root <DIR>]]`
- **Who runs it**: editor extensions, `/invar:comments`; you.
- **When**: whenever a Plan is shown outside the terminal.
- **Flags**:
  - `--json`: required; the only form.
  - `--results <REPORT>...`: JUnit reports, to show each id as `passed`, `not passed` or
    `not run`.
  - `--report-root <DIR>`: where the tests saw the project root, such as
    `/var/www/html` under Laravel Sail.
- **Reads**: the Plan, `BUSINESS_CONTEXT.md`, `invar.yaml`, the audit files, the locked
  tests, and the reports given.
- **Writes**: nothing ([`plan-render.md`](../contracts/formats/plan-render.md),
  [`test-results.md`](../contracts/formats/test-results.md)).

### `invar acceptance run`

Run the ticket's locked acceptance tests, only those, and say per criterion, case and
transition whether they pass. The last line is `acceptance: green <TICKET>`, or `red`
with a non-zero exit.

- **Usage**: `invar acceptance run <TICKET>`
- **Who runs it**: the coder before it answers `DONE`, the main session after it; you.
- **When**: after the code is written, on a ticket approved with
  `Acceptance: required`.
- **Flags**: none.
- **Reads**: the Plan, `invar.yaml` (`acceptance.run`), the locked tests, and the JUnit
  report the runner writes into a temporary directory outside the project.
- **Writes**: nothing in the project.

### `invar acceptance unlock`

Take the lock off named test files of a ticket, all or none, so that the test-writer
can fix them. The next `acceptance lock` skips the red check for those files.

- **Usage**: `invar acceptance unlock <TICKET> <file>...`
- **Who runs it**: you, through `/invar:relock`; developer-only.
- **When**: a locked test is wrong. Two rounds per ticket; a third is refused.
- **Flags**:
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: the Plan, `invar.yaml`, the files named.
- **Writes**: each file's lock line back to pending, and the unlock record
  `.invar/plans/<TICKET>-<slug>/unlocked`
  ([`acceptance-lock.md`](../contracts/formats/acceptance-lock.md) §11).

### `invar pr-body`

Render the approved Plan as a PR description, in a fixed section order, with the ticket
id and the approval line.

- **Usage**: `invar pr-body <TICKET> [--out <file>]`, `invar pr-body <TICKET> --as-configured`,
  or `invar pr-body <TICKET> --from-approval [--base <ref>]`
- **Who runs it**: the main session with `--as-configured`, before the PR; you; CI with
  `--from-approval`.
- **When**: while the Plan exists, before `invar done` deletes it. With
  `--from-approval`, also after.
- **Flags**:
  - `--with-ticket`: include the pasted `## Ticket` text.
  - `--out <OUT>`: write to this file instead of stdout, such as
    `.invar/out/SHOP-214-pr.md`.
  - `--as-configured`: do what `done.pr_body` in `invar.yaml` says. `file`, the default,
    writes `.invar/out/<TICKET>-pr.md` and prints its path; `print` prints the
    description, and refuses one longer than 25,000 characters, which a session would not
    show whole, naming the `--out` command to run instead; `off` renders nothing and
    prints one line saying so. Not with `--out` or `--from-approval`.
  - `--from-approval`: render the Plan as it was at its last signed approval on the
    branch, read from git, naming who signed it.
  - `--base <REF>`: with `--from-approval`, the branch the PR targets.
- **Reads**: the Plan; with `--as-configured`, `invar.yaml`; with `--from-approval`, git history, `approval.sig` and the base's
  `.invar/approvers`.
- **Writes**: the `--out` file, if given; with `--as-configured` and `file`,
  `.invar/out/<TICKET>-pr.md`.

### `invar decision record`

Write one decision entry by hand, for your own notes. An entry an agent proposes goes
through a draft and `/invar:log-approve` instead.

- **Usage**: `invar decision record --ticket <TICKET> --type <TYPE> [--module <MODULE>] [--acceptance <ACCEPTANCE>] [--message <MESSAGE>]`
- **Who runs it**: you, from a terminal; developer-only.
- **When**: any time you want something kept for the planner's next ticket.
- **Flags**:
  - `--ticket <TICKET>`: the ticket the entry belongs to.
  - `--type <TYPE>`: `confirmed`, `correction`, `failed`, `revised` or `note`. `failed`
    and `revised` return the Plan to draft; `revised` only from an approved one.
  - `--module <MODULE>`: the module, or `global`; read from the Plan when it has one.
  - `--acceptance <ACCEPTANCE>`: `required` or `skipped`.
  - `--message <MESSAGE>` (`-m`): the text; without it, read from stdin.
- **Reads**: the ticket's Plan, if any.
- **Writes**: `.invar/decisions/<date>-<time>-<module>-<slug>.md`, never modified after;
  with `failed` or `revised`, the Plan's header back to draft with its approval cleared
  ([`decision-entry.md`](../contracts/formats/decision-entry.md)).

### `invar decision approve`

Record the draft entry as it is now, with your edits, and delete the draft. A `failed`
or `revised` draft also returns the Plan to draft.

- **Usage**: `invar decision approve [<TICKET>]`
- **Who runs it**: you, through `/invar:log-approve`; developer-only.
- **When**: after `/invar:log`, once you have read the draft.
- **Flags**:
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: `.invar/plans/<TICKET>-<slug>/decision.md` and the Plan.
- **Writes**: `.invar/decisions/<date>-<time>-<module>-<slug>.md`, with a new `id` and
  `date`; deletes `decision.md`; with `failed` or `revised`, the Plan's header back to
  draft ([`decision-entry.md`](../contracts/formats/decision-entry.md)).

### `invar decision log`

Print the decision log, newest first.

- **Usage**: `invar decision log [--ticket <TICKET>] [--module <MODULE>]`
- **Who runs it**: you. Not the main session or any agent but the planner, which reads
  it through `invar context show`.
- **When**: whenever you want to read what earlier cycles decided.
- **Flags**:
  - `--ticket <TICKET>`: only entries for this ticket.
  - `--module <MODULE>`: only entries for this module, `global` for those tied to none.
- **Reads**: `.invar/decisions/`.
- **Writes**: nothing.

### `invar decision validate`

Check a draft entry: its front matter, its body, and that it sits next to its Plan and
names that Plan's ticket.

- **Usage**: `invar decision validate <TICKET>`
- **Who runs it**: the main session, through `/invar:log`, after it writes the draft;
  you.
- **When**: after the draft is written or edited.
- **Flags**: none.
- **Reads**: `.invar/plans/<TICKET>-<slug>/decision.md` and the Plan.
- **Writes**: nothing ([`decision-entry.md`](../contracts/formats/decision-entry.md)).

### `invar done`

Close a cycle: check the Plan, the locks and the draft entry, then delete the Plan
directory and stage the deletion, or commit it. The only command that deletes a Plan.

- **Usage**: `invar done [<TICKET>] [-c | --commit <MESSAGE> | --no-commit] [--results <REPORT>... [--report-root <DIR>]]`
- **Who runs it**: you, through `/invar:done`, a terminal, or a CI workflow;
  developer-only.
- **When**: the PR review is over. Without a ticket, the Plan whose ticket the branch's
  name contains.
- **Flags**:
  - `-c`: commit the deletion, alone, under `done.commit_message` (`Remove plan
    <TICKET>` by default), even with `done.commit: false`. It takes no value.
  - `--commit <MESSAGE>`: commit it, alone, under a message of your own.
  - `--no-commit`: only stage it, even with `done.commit: true`.
  - None of the three, which exclude each other: `done.commit` in `invar.yaml`
    decides; without it, `/invar:done` commits, and `invar done` in a terminal or CI
    only stages.
  - `--results <REPORT>...`: also refuse unless every locked test of the ticket passed
    in these JUnit reports.
  - `--report-root <DIR>`: where the tests saw the project root.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0, and
    committing is the default.
- **Reads**: the Plan, its directory (a `decision.md` left there refuses), the locked
  tests, `invar.yaml` (`done`, `acceptance`), git, and the reports given
  ([`test-results.md`](../contracts/formats/test-results.md)).
- **Writes**: deletes `.invar/plans/<TICKET>-<slug>/` and stages the deletion; the
  commit, when one is made. Your hooks and signing apply; nothing is pushed. No decision
  entry.
- **Refuses**, deleting nothing: to commit during a merge, rebase, cherry-pick or revert;
  and to commit outside a git repository, where `/invar:done` with no flag and no
  `done.commit` deletes the Plan and warns instead. On a detached `HEAD`, `/invar:done`
  with no flag and no `done.commit` is refused: check out the branch first. `-c`,
  `--commit` and `done.commit: true` commit there, and the output says that the commit is
  on no branch.
- **Warns** when a git hook added other files to the commit: it names them and says how to
  take them out.

### `invar cycle skip`

Sign a skip of the cycle for the branch's required changes, with the SSH key git signs
with, and commit it as `Invar-Skip:` and `Invar-Skip-Signature:` trailers on an empty
commit.

- **Usage**: `invar cycle skip --reason <REASON> [--base <REF>]`
- **Who runs it**: you, through `/invar:skip`; developer-only.
- **When**: with `approval.signed: true` on the base, once the change is committed.
- **Flags**:
  - `--reason <REASON>`: the value of `Invar-Skip:`, in one line.
  - `--base <REF>`: the branch the PR targets.
  - `--print`: print the two trailers instead of committing them.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: `invar.yaml` and `.invar/approvers` at the base, the required changes at
  the merge base and at `HEAD`.
- **Writes**: one empty commit with the trailers
  ([`approval-signature.md`](../contracts/formats/approval-signature.md) §6.5).

### `invar config accept`

Sign that the branch weakens what Invar checks in `invar.yaml` on purpose, and commit it
as `Invar-Config:` and `Invar-Config-Signature:` trailers on an empty commit.

- **Usage**: `invar config accept --reason <REASON> [--base <REF>]`
- **Who runs it**: you, through `/invar:config-accept`; developer-only.
- **When**: with `approval.signed: true` on the base, after an edit `invar config check`
  reports as a weakening.
- **Flags**:
  - `--reason <REASON>`: the value of `Invar-Config:`, in one line.
  - `--base <REF>`: the branch the PR targets.
  - `--print`: print the two trailers instead of committing them.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: `invar.yaml` at the base and at `HEAD`, and the base's `.invar/approvers`.
- **Writes**: one empty commit with the trailers
  ([`approval-signature.md`](../contracts/formats/approval-signature.md) §6.5,
  [`invar-yaml.md`](../contracts/formats/invar-yaml.md) §3.9).

### `invar hash`

Print the canonical digest of a whole file; with `--lock`, the lock digest of a test
file and what its lock line records. For debugging.

- **Usage**: `invar hash <PATH> [--lock [--ac <IDS>]]`
- **Who runs it**: you; the test-writer, with `--lock`.
- **When**: when a checksum or a lock does not match and you want to see why.
- **Flags**:
  - `--lock`: the file's lock digest: the whole file without its `invar-lock:` line.
  - `--ac <IDS>`: with `--lock`, the digest the line would record with this `ac=` list.
- **Reads**: the file.
- **Writes**: nothing ([`acceptance-lock.md`](../contracts/formats/acceptance-lock.md)).

### `invar context size`

Say how long the binding context and the conventions are, as `invar context show` prints
them, labels included, against `context.binding_limit`: each output's total, each context
file's share and state, and whether it is above 90% of the limit or over it. Counted by
the same function `context show` prints with. Never refused for being over the limit: it
exits 0, since it is the command to fix that with.

- **Usage**: `invar context size [--json | --hook]`
- **Who runs it**: you; the `SessionStart` hook (`--hook`); the VS Code extension
  (`--json`).
- **When**: while you write the context files, or when a session starts with a warning.
- **Flags**:
  - `--json`: the sizes as JSON, for a viewer.
  - `--hook`: the `SessionStart` hook's one line for you, as a `systemMessage`: the
    conventions above 90% or over the limit, the binding context above 90% and within
    it. Nothing otherwise, and nothing on an error, which `context show --binding`
    reports in the same session start.
- **Reads**: `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`, `invar.yaml`.
- **Writes**: nothing ([`context-size.md`](../contracts/formats/context-size.md)).

---

## Commands for a test repository

A test repository, such as `shop-e2e`, holds the tests a QA team writes against an
application's approved Plans. Each ticket has a test plan,
`.invar/tests/<TICKET>/test-plan.md`, beside the Plan it is written from. The tester
approves it; the tests are then written from it. Here `<TICKET>` is a ticket id only.
The format is [`test-plan.md`](../contracts/formats/test-plan.md), and the lists the
values come from are the `tests` section of `invar.yaml`
([`invar-yaml.md`](../contracts/formats/invar-yaml.md) §3.11).

### `invar test-plan source`

Store the approved Plan a test plan is written from, byte for byte, and where it was
read. The Plan must be approved and unchanged since, and be the ticket's. Under an
approved test plan only the pair its `Source-` lines name is written, which restores a
deleted or damaged one; any other is refused, naming both checksums, unless `--refresh`
is given. Prints `stored`, `unchanged`, `restored`, or `refreshed` or `replaced` with the
earlier checksum and the new one; then `previous: <repository>#<pr> at <commit>
(<checksum>)` when the test plan was written for another Plan than the stored one.

For a ticket with no test plan, it also lists the tests under `tests.dir` that already have
a test case id of the ticket, by file, line and title, after `earlier tests:`: a new test
plan starts at `T1` again, so an old test can be taken for a new test case. A title in a
describe block that names the ticket is listed too. With `--refresh`, a `no test plan:` line
names the command that starts one, and `/invar:test-done`, which removes the stored Plan.

- **Usage**: `invar test-plan source <TICKET> --plan <PATH> --repository <OWNER/REPO> --pr <N> --commit <SHA> [--refresh]`
- **Who runs it**: `/invar:test-plan`, which fetches the Plan from the application's
  pull request; you.
- **When**: before the test plan is written, when the Plan of a draft test plan
  changes, to restore the source files of an approved one, and with `--refresh` when the
  Plan of an approved one changed.
- **Flags**:
  - `--plan <PATH>`: the Plan as fetched from the pull request.
  - `--repository <OWNER/REPO>`: the application repository.
  - `--pr <N>`: the number of the pull request.
  - `--commit <SHA>`: the commit the Plan was read at, 40 or 64 hex digits.
  - `--refresh`: under an approved test plan, store a new Plan and return the test plan
    to draft: `Status: draft` and the approval values emptied, the `Source-` lines and the
    body kept. With the Plan the test plan already names, it prints `unchanged` and writes
    nothing. Under a draft or no test plan it changes nothing.
- **Reads**: the Plan at `--plan`, and `test-plan.md` for its `Status`; when there is none,
  `invar.yaml` and the files under `tests.dir`.
- **Writes**: `.invar/tests/<TICKET>/source.md` and `source.ref`, as a pair; with
  `--refresh`, first the header of `test-plan.md`
  ([`test-plan.md`](../contracts/formats/test-plan.md) §13).

### `invar test-plan validate`

Check a test plan: its form, its source files, its values against the `tests` lists, and
that every criterion, case and transition of the source Plan is covered by a test case
or excluded with a reason that starts with its kind (`lower-level: …`; see
[USAGE](USAGE.md#excluding-an-id)). Every problem is reported in one run as `path:line: what to
change`. A `test` path that names no file is a warning. `locked-acceptance` is refused
unless the stored Plan says `Acceptance: required`. On a test plan approved before
reasons had kinds, a reason without one is a warning: it stays approved, and only a new
approval refuses it.

- **Usage**: `invar test-plan validate <TICKET>`
- **Who runs it**: the test-designer agent, after `/invar:test-plan`; you.
- **When**: on a draft test plan, before approval.
- **Flags**: none.
- **Reads**: `test-plan.md`, `source.md`, `source.ref` and `invar.yaml`.
- **Writes**: nothing ([`test-plan.md`](../contracts/formats/test-plan.md) §7, §8).

### `invar test-plan approve`

Approve a test plan: validate it, print its table of test cases and, for each
criterion, case and transition of the source Plan, the test cases that cover it or why
it is excluded, a `Coverage:` line that counts the ids covered and excluded by kind
(`Coverage: 9 ids covered, 1 excluded (1 lower-level)`), and each open question,
answered or not, with its line; then record the approval in the header. A table with
no test case is a `warning:` before the result, and is approved. The body stays byte-identical. While a question under
`## Open questions` has no `A:` answer it records nothing and exits 1, unless
`--accept-open-questions` is given.
On an approved test plan that is unchanged it prints `already approved: …` and changes
nothing, as `invar plan approve` does.

- **Usage**: `invar test-plan approve <TICKET> [--reapprove] [--accept-open-questions] [--skill]`
- **Who runs it**: you, the tester, through `/invar:test-approve` or a terminal;
  developer-only.
- **When**: on a draft test plan you agree with; with `--reapprove`, on an approved one
  that changed.
- **Flags**:
  - `--reapprove`: replace the approval of a test plan changed since, or one whose
    approval values are missing.
  - `--accept-open-questions`: approve with the open questions that have no answer,
    on what the test plan assumed for each; the count is recorded as
    `Accepted-open-questions`. With nothing unanswered it prints a note and approves.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0.
- **Reads**: `test-plan.md`, `source.md`, `source.ref`, `invar.yaml` and
  `git config user.name`.
- **Writes**: the header's `Status`, `Approved-by`, `Approved-at`, `Approved-time`,
  `Approved-checksum`, and `Accepted-open-questions` when it accepted any (emptied when
  it accepted none). `Approved-time` is the same moment as `Approved-at`, in UTC
  (`2026-12-25T10:30:12Z`), from git's committer clock, and is printed; it is added
  after `Approved-at` when the header has no such key. No signature and no commit
  ([`test-plan.md`](../contracts/formats/test-plan.md) §5.3).

### `invar test-plan check`

The gate before any test is written: passes only an approved test plan that still
matches its `Approved-checksum`, with a source Plan that still holds. Prints `ok: …` and
the test plan's body.

- **Usage**: `invar test-plan check <TICKET>`
- **Who runs it**: `/invar:test-write`, before and after the e2e-writer agent; you.
- **When**: after the test plan is approved.
- **Flags**: none.
- **Reads**: `test-plan.md`, `source.md` and `source.ref`.
- **Writes**: nothing ([`test-plan.md`](../contracts/formats/test-plan.md) §5.4).

### `invar test-plan diff`

What changed in the Plan since the test plan was written for it: by id, the criteria,
case rows and transitions added, removed or changed, each with the test cases that cover
it or the `-` row that excludes it. The previous Plan is the one whose checksum is the
test plan's `Source-checksum`, and no other. Without `--previous`, it prints
`changes.txt` when that was written for the stored Plan, or looks for the previous Plan in
this repository's history; if neither has it, it says the previous Plan is not available
and that every row is to be reviewed.

- **Usage**: `invar test-plan diff <TICKET> [--previous <PATH>]`
- **Who runs it**: `/invar:test-plan --refresh`; the test-designer agent; you, before
  approving a refreshed test plan.
- **When**: after `invar test-plan source --refresh` stored a new Plan.
- **Flags**:
  - `--previous <PATH>`: the Plan the test plan was written for, as fetched at its
    `Source-commit`. Refused unless it is approved, unchanged since, and its checksum is
    the test plan's `Source-checksum`.
- **Exit code**: 0 whatever changed; a refusal is an `error: …` on stderr, and exits 1.
- **Reads**: `test-plan.md`, `source.md`, `source.ref`, `changes.txt`, the Plan at
  `--previous`, and with no other source this repository's git history.
- **Writes**: `.invar/tests/<TICKET>/changes.txt`, what it printed after comparing two
  Plans ([`test-plan.md`](../contracts/formats/test-plan.md) §16).

### `invar test-plan results`

Whether each test case of an approved test plan passed, in your own JUnit reports. First
everything `check` requires. A test is the test of row `T<n>` when its name names the
ticket, exactly one test case id, and the row's `covers` in its last bracket:
`SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]`. Prints a summary, the Plan the
test plan names (its `Source-commit`) with the time of its approval, each report with the
time it was made, then a line per test case: `passed`, `failed`, `not run (skipped)`,
`not run (no test)`, `not run (stale report)` or `several`.

A report made before the approval, or in its second, is a `stale report:`, with both
times: its tests are not counted. Its time is the earliest `timestamp` of its suites,
which Playwright writes in UTC. A report with no `timestamp`, or one with no time zone,
and a test plan approved before `Approved-time` existed, give a `warning:` that the age
cannot be checked, and are read as before.

- **Usage**: `invar test-plan results <TICKET> --results <REPORT>... [--report-root <DIR>]`
- **Who runs it**: you, after the tests have run. `/invar:test-write` names it; no agent
  runs it.
- **When**: after a run of the tests, from CI's report or your own.
- **Flags**:
  - `--results <REPORT>...`: one or more JUnit XML reports. Required. `file` need not be
    in them: Playwright writes it only with `addFileAttribute`, from 1.66.
  - `--report-root <DIR>`: the absolute path at which the tests saw this repository, when
    a report's `file` is absolute under another one, such as `/project` in a container.
- **No test case**: a test plan whose every id is excluded prints `results: SHOP-214 —
  no test case to check: every id of the Plan is excluded, …` and a `warning:` line,
  never `passed`, and exits 0. A script that reads only the exit code cannot tell it
  from a passing run: read the summary.
- **Exit code**: 0 when every test case passed and no report is stale; 1 otherwise,
  with the lines on stdout and no `error:`: a stale report exits 1 even when every test
  case passed in another. A refusal (the test plan does not pass `check`, a report cannot
  be read) is an `error: …` on stderr, and exits 1 as well. Tests of the ticket that no
  row counts, such as an id the table does not have, are `note:` lines on stderr, and an
  age that cannot be checked is a `warning:` line; neither changes the exit code.
- **Reads**: `test-plan.md`, `source.md`, `source.ref`, and the reports.
- **Writes**: nothing ([`test-plan.md`](../contracts/formats/test-plan.md) §15).

### `invar test-plan done`

Close a ticket's test plan: check it once more, print its table of test cases and what
covers each id of the Plan, then delete `test-plan.md`, `source.md`, `source.ref` and
`changes.txt` and stage the deletion, or commit it. The counterpart of
[`invar done`](#invar-done) in a test repository. No test is changed.

For a ticket with no test plan, it deletes `source.md`, `source.ref` and `changes.txt` when
any was left, by the same rules for the commit. It checks nothing, needs no
`--discard-uncommitted`, and says that there was no test plan.

- **Usage**: `invar test-plan done <TICKET> [--results <REPORT>... [--report-root <DIR>]] [--discard-uncommitted] [-c | --commit <MESSAGE> | --no-commit]`
- **Who runs it**: you, the tester, through `/invar:test-done`, a terminal, or a CI
  workflow; developer-only.
- **When**: the tests are written, committed and reviewed, and the results are read.
- **Flags**:
  - `--results <REPORT>...`: close only when every test case passed in these JUnit reports,
    as [`invar test-plan results`](#invar-test-plan-results) reads them; a stale report
    refuses. Without it, the output says that results were not checked.
  - `--report-root <DIR>`: the absolute path at which the tests saw this repository.
  - `--discard-uncommitted`: delete the test plan though the last commit does not hold it as
    it is now. That text is then lost.
  - `-c`: commit the deletion, alone, under `done.test_plan_commit_message` (`Remove test
    plan <TICKET>` by default), even with `done.commit: false`. It takes no value.
  - `--commit <MESSAGE>`: commit it, alone, under a message of your own.
  - `--no-commit`: only stage it, even with `done.commit: true`.
  - None of the three, which exclude each other: `done.commit` in `invar.yaml` decides;
    without it, `/invar:test-done` commits, and `invar test-plan done` in a terminal or CI
    only stages.
  - `--skill`: for the slash command: a refusal is printed on stdout and exits 0, and
    committing is the default.
- **Reads**: the ticket's test plan and source files, `invar.yaml` (`done`, `tests`), the
  files under `tests.dir`, git, and the reports given.
- **Writes**: deletes those four files, and `.invar/tests/<TICKET>/` when it is then empty;
  a file of yours in it is kept and named. Stages the deletion; the commit, when one is
  made. Your hooks and signing apply; nothing is pushed
  ([`test-plan.md`](../contracts/formats/test-plan.md) §17).
- **Refuses**, deleting nothing: without a ticket, listing the ones that have a test plan and
  the ones with only a stored Plan; `--results` for a ticket with no test plan;
  what [`invar test-plan check`](#invar-test-plan-check) refuses, and for a draft it gives
  the `git rm` command, and says when that loses text git holds no copy of; a test plan the last commit does not hold as it is now; and to commit
  where [`invar done`](#invar-done) refuses to: during a merge, rebase, cherry-pick or
  revert, and, for `/invar:test-done` with no flag and no `done.commit`, on a detached
  `HEAD`.
- **Warns** when a test that names the ticket has uncommitted changes, and when a git hook
  added other files to the commit.

### `invar test-plan list`

The test plans of a test repository as JSON, for a viewer such as the VS Code extension:
each with its ticket, path, state (as `check` classifies it) and number of problems, and
whether `invar.yaml` has a usable `tests` section (`test-plan-render.md` §8). Searches no
file and reads no report.

- **Usage**: `invar test-plan list --json`
- **Who runs it**: the VS Code extension; you, to script around test plans.
- **When**: whenever; it changes nothing.
- **Flags**: `--json`: required, the only form.
- **Exit code**: 0; non-zero only when there is no project root or `invar.yaml` cannot be
  read.
- **Reads**: `invar.yaml`, and each `.invar/tests/<TICKET>/` with its test plan and source
  pair.
- **Writes**: nothing.

### `invar test-plan render`

One test plan as JSON, for a viewer (`test-plan-render.md`): its state as `check`
classifies it and its `Status`, its approval and source values, `validate`'s problems and
warnings, its body, its rows, the file and line of each test case's title, found by a text
search under `tests.dir` and in the files rows extend, and with `--results` each test
case's result as `results` reads it, with each report's time and whether it is fresh,
stale or of unknown age.

- **Usage**: `invar test-plan render <TICKET> --json [--results <REPORT>... [--report-root <DIR>]]`
- **Who runs it**: the VS Code extension's Test plans; you, to script around a test plan.
- **When**: whenever; it changes nothing.
- **Flags**:
  - `--json`: required, the only form.
  - `--results <REPORT>...`: JUnit XML reports, read only for an approved test plan.
  - `--report-root <DIR>`: as for `results`; needs `--results`.
- **Exit code**: 0 whatever the state, the problems and the results. A refusal (a ticket
  that is not one, no test plan, a file that cannot be read, a report that cannot be read)
  is an `error: …` on stderr, with no JSON, and exits 1.
- **Reads**: `invar.yaml`, `test-plan.md`, `source.md`, `source.ref`, the files under
  `tests.dir` and those rows extend (each up to 1 MiB), and the reports.
- **Writes**: nothing ([`test-plan-render.md`](../contracts/formats/test-plan-render.md)).

---

## Commands for CI

Optional checks a team runs on a binary the agent cannot change, against the pull
request's target as `--base`. Setting them up is in
[`INSTALL.md`](INSTALL.md#optional-ci-checks-early). `invar done --results` and
`invar pr-body --from-approval` can run in CI too.

### `invar acceptance verify`

Check that the acceptance locks hold, and with `--results` that the locked tests
passed. Runs no test.

- **Usage**: `invar acceptance verify [<TICKET>] [--base <REF>] [--results <REPORT>... [--report-root <DIR>]]`
- **Who runs it**: CI on every push, without a ticket; the main session after the
  test-writer's `LOCKED`, with one; you.
- **When**: without a ticket, any time, even after the Plan is gone; with a ticket,
  before `invar done`.
- **Flags**:
  - `--base <REF>`: with a ticket, the branch the branch rule compares with.
  - `--results <REPORT>...`: JUnit reports from your own test run: every locked test
    must be in them and have passed.
  - `--report-root <DIR>`: where the tests saw the project root.
- **Reads**: every locked file under `acceptance.dir`, `invar.yaml`; with a ticket, the
  Plan, its unlock record and git; the reports given.
- **Writes**: nothing ([`acceptance-lock.md`](../contracts/formats/acceptance-lock.md)
  §10, [`test-results.md`](../contracts/formats/test-results.md)).

### `invar approval verify`

With `approval.signed: true` at the base, check that every approval on the branch is
signed by a key in the base's `.invar/approvers`, matches its Plan, and is not a replay.

- **Usage**: `invar approval verify [--base <REF>]`
- **Who runs it**: CI.
- **When**: on every pull request. Needs the whole history and the branch's own head.
- **Flags**:
  - `--base <REF>`: the pull request's target, such as `origin/main`.
- **Reads**: git history from the merge base to `HEAD`, every Plan and `approval.sig`
  along it, `invar.yaml` and `.invar/approvers` at the base; runs `ssh-keygen`.
- **Writes**: nothing ([`approval-signature.md`](../contracts/formats/approval-signature.md)).

### `invar config check`

Check that the branch does not weaken what Invar checks in `invar.yaml`, by a closed
list of keys. A weakening passes with an `Invar-Config:` trailer, signed when the base
has `approval.signed: true`.

- **Usage**: `invar config check [--base <REF>]`
- **Who runs it**: CI.
- **When**: on every pull request. Needs `fetch-depth: 0`.
- **Flags**:
  - `--base <REF>`: the pull request's target.
- **Reads**: `invar.yaml` at the base and at `HEAD`, the branch's commit trailers, and
  the base's `.invar/approvers` for a signed trailer.
- **Writes**: nothing ([`invar-yaml.md`](../contracts/formats/invar-yaml.md) §3.9).

### `invar cycle check`

Check that every change to a path in `cycle.required_paths`, read from the base, was
made while a cycle closed on the branch had its Plan approved. A skip passes with an
`Invar-Skip:` trailer, signed when the base has `approval.signed: true`.

- **Usage**: `invar cycle check [--base <REF>]`
- **Who runs it**: CI.
- **When**: on every pull request. Needs `fetch-depth: 0`.
- **Flags**:
  - `--base <REF>`: the pull request's target.
- **Reads**: `invar.yaml` at the base, every commit from the merge base to `HEAD` and
  the Plans at their parents, the trailers, and the base's `.invar/approvers`.
- **Writes**: nothing ([`invar-yaml.md`](../contracts/formats/invar-yaml.md)).

---

## Commands that hooks and agents run

You never need these. They are listed so that every command has an entry, and so that
you can see what a hook or an agent is doing.

### `invar plan guard`

Deny an agent's `Write` or `Edit` of an approved Plan, a locked test, approval values in
a draft, a weakening of `invar.yaml`, the deny rule in `.claude/settings.json` or an
audit's baseline and report, a test plan's source files, an approved test plan, or
approval values in a draft one; and deny a `Bash` call that runs one of the developer's
commands or writes an `Invar-Skip:` or `Invar-Config:` trailer. A convenience: the
checksum and the digests are the boundary.

- **Usage**: `invar plan guard`
- **Who runs it**: the `PreToolUse` hook on `Write`, `Edit` and `Bash`.
- **When**: before every such tool call of the main session and of every agent.
- **Flags**: none.
- **Reads**: the hook's JSON on stdin, the file the call would write, `invar.yaml`.
- **Writes**: nothing. Exit 2 denies the call, with the reason.

### `invar context show`

Print the context an agent reads, each source labelled with its origin. Refused above
`context.binding_limit`.

- **Usage**: `invar context show [--binding | --conventions [--hook]]`
- **Who runs it**: the `SessionStart` hook (`--binding`); the `SubagentStart` hook of the
  coder, the test-writer, the test-designer and the e2e-writer (`--conventions --hook`);
  the planner (no flag).
- **When**: at the start of a session or an agent.
- **Flags**:
  - `--binding`: `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md`, nothing from the decision
    log: the main session's context.
  - `--conventions`: `AI_CONTEXT.md` only: what the coder and the test-writer read.
  - `--hook`: with `--conventions`, as a `SubagentStart` hook's JSON.
  Without a flag, the planner's context: both files and the whole decision log.
- **Reads**: `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`, `invar.yaml`; without a flag,
  `.invar/decisions/`.
- **Writes**: nothing.

### `invar plan audit input`

Print what the plan-auditor reads: the Plan, the binding context, the invariant ids, the
uncovered combinations, what it may change, and the form of its findings. Nothing from
the decision log. The binding context is printed whole: `context.binding_limit` is a
ceiling for hook output, and does not apply here.

- **Usage**: `invar plan audit input <TICKET>`
- **Who runs it**: the plan-auditor agent.
- **When**: after `invar plan audit begin`.
- **Flags**: none.
- **Reads**: the Plan, `.invar/out/<TICKET>-audit/baseline.md`, `AI_CONTEXT.md`,
  `BUSINESS_CONTEXT.md`.
- **Writes**: nothing ([`plan-audit.md`](../contracts/formats/plan-audit.md)).

### `invar acceptance spec`

Print everything the test-writer needs: the style, `acceptance.dir`, the `run` command,
`fakes_allowed`, every criterion with its ids, the Plan's Scope and Implementation
context, and any files you unlocked or the Plan's `## Acceptance tests to change`.

- **Usage**: `invar acceptance spec <TICKET>`
- **Who runs it**: the test-writer, right after `invar plan check`.
- **When**: on a ticket approved with `Acceptance: required`.
- **Flags**: none.
- **Reads**: the Plan, `invar.yaml`, the unlock record.
- **Writes**: nothing.

### `invar acceptance lock`

Run the ticket's pending acceptance tests, and lock them only if every criterion, case
and transition has a test and every new test fails on an assertion.

- **Usage**: `invar acceptance lock <TICKET>`
- **Who runs it**: the test-writer, once its tests are written.
- **When**: before the code exists.
- **Flags**: none.
- **Reads**: the Plan, `invar.yaml` (`acceptance`), the files under `acceptance.dir`
  with the ticket's lock line, the unlock record, and the JUnit report the runner
  writes into a temporary directory outside the project.
- **Writes**: the digest and the `ac=` list into each file's `invar-lock:` line; clears
  the unlock record's open entries. A refusal writes nothing
  ([`acceptance-lock.md`](../contracts/formats/acceptance-lock.md) §9).

### `invar review-input`

Print what the reviewer reads: the approved Plan, the binding context, and the diff of
the branch since it left the base, with `.invar/` left out. Never the decision log.

- **Usage**: `invar review-input <TICKET> [--base <rev>]`
- **Who runs it**: the reviewer agent, through `/invar:review`.
- **When**: after the code is committed, before the PR; with `--base`, in a pull
  request's review worktree.
- **Flags**: `--base <rev>`: the diff starts where the branch left `<rev>`, and
  `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md` and `invar.yaml` are read as they are at
  `<rev>`, so a pull request does not choose the rules it is judged by; a `Note:` line
  names each of them the branch changes. Without it, `git.base_branch`, else
  `origin/HEAD`, else `main`, and the files on disk.
- **Reads**: the Plan, `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md`, `invar.yaml` (`git`,
  `review`), and git. Prints the commit reviewed and the Plan's checksum after its
  first lines.
- **Writes**: nothing.

### `invar review-pr remote`

Print the name of the remote whose URL is a pull request's repository.

- **Usage**: `invar review-pr remote <owner>/<repo>`
- **Who runs it**: `/invar:review --pr`, before it fetches.
- **When**: at the start of a pull request's review.
- **Flags**: none.
- **Reads**: the git configuration: https, ssh and `git@host:owner/repo` URLs, compared
  without case. Refuses with none or several.
- **Writes**: nothing.

### `invar review-pr worktree`

Make a worktree of a pull request's head for the reviewer: detached, under
`<git dir>/invar/review/`, with no hook and no Git LFS filter run, and without
`.invar/decisions/`.

- **Usage**: `invar review-pr worktree --pr <N> --head <sha> --base <sha> [--ticket <TICKET>]`
- **Who runs it**: `/invar:review --pr`, after it fetched the PR.
- **When**: before the reviewer starts.
- **Flags**: `--pr`, `--head` and `--base`: the number and the two commits `gh api`
  reported; `refs/invar/review/<N>/head` and `…/base` must be those commits, and one
  that moved is refused, saying whether the head or the base moved. `--ticket`: the
  ticket to review; without it, the one Plan at the head, and with none or several it
  refuses, removing the worktree.
- **Reads**: the fetched refs, and the head's `.invar/plans/`.
- **Writes**: the worktree, after removing what an earlier review of the same PR left.
  Prints `Worktree:`, `Ticket:`, `Head:` and `Base:` lines.

### `invar review-pr payload`

Print the one review a reviewer's report is posted as, as JSON for
`gh api … --input -`.

- **Usage**: `invar review-pr payload --report <file> --commit <sha> --base <sha>`
- **Who runs it**: `/invar:review --pr`, after your yes.
- **When**: before the review is posted.
- **Flags**: `--report`: the file holding the report, exactly as the reviewer returned
  it; a file, never stdin, so that the report, which quotes the PR's code, never passes
  through a shell. `--commit`: the commit reviewed, which the report's first line must
  name; `--base`: the PR's base. A commit no longer in the repository is refused: review
  the PR again.
- **Reads**: the report and git. `event` is always `COMMENT`; the body starts with a line
  saying it is invar's advisory, automated reviewer, with the Plan's checksum, the
  commit and the base. A finding whose first `file:line` is a line of the PR's diff is
  an inline comment there; every other finding is in the body.
- **Writes**: nothing.

### `invar review-pr remove`

Remove a review worktree and the refs its pull request was fetched to.

- **Usage**: `invar review-pr remove <path> [--keep-refs]`, `invar review-pr remove --pr <N>`,
  or `invar review-pr remove --all`
- **Who runs it**: `/invar:review --pr`, whatever happened; you, for what a run left.
- **When**: the worktree after the reviewer answered, with `--keep-refs`; the PR's refs
  once the review is posted or declined, with `--pr`.
- **Flags**: `--keep-refs`: keep `refs/invar/review/<N>/*`, so that `payload` can still
  read the PR's diff. `--pr <N>`: every review worktree of that PR, and its refs.
  `--all`: every review worktree and every ref under `refs/invar/review/`.
- **Reads**: git.
- **Writes**: removes the worktree (only a path under `<git dir>/invar/review/`), its
  refs, and runs `git worktree prune`.

### `invar cycle required`

Say which of the given paths `cycle.required_paths` requires a cycle for. Exits 0 either
way.

- **Usage**: `invar cycle required <path>...`
- **Who runs it**: the main session, after it skipped the cycle, on the files it
  changed.
- **When**: after a change made without a Plan.
- **Flags**: none.
- **Reads**: `invar.yaml` in the working tree.
- **Writes**: nothing.
