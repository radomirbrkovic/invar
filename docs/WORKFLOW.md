# The whole flow: one engineer, two repositories

A ticket can meet two roles in two repositories. The **developer** takes it through
the cycle in the application's repository, `example/shop`: Plan, approval, code, pull
request, close. The **tester** plans and writes its end-to-end tests in a repository of
their own, `shop-e2e`, from the Plan the developer approved. One person can play both
roles; Invar keeps them apart all the same. A decision is made by a person: the slash
commands that [`COMMANDS.md`](COMMANDS.md) marks **developer-only**, such as
[`/invar:approve`](COMMANDS.md#invarapprove),
[`/invar:log-approve`](COMMANDS.md#invarlog-approve),
[`/invar:done`](COMMANDS.md#invardone),
[`/invar:test-approve`](COMMANDS.md#invartest-approve) and
[`/invar:test-done`](COMMANDS.md#invartest-done), cannot be run by an agent.

**Development and end-to-end tests are independent.** Nothing in the application's
cycle waits for the tester: no step there reads the test plan, the end-to-end tests or
their results, and the pull request merges without them. The only thing the two
repositories share is the approved Plan, read from the application's pull request.
The one thing to agree on is timing: the tester reads that Plan from the open pull
request, and once the developer closes the cycle it is no longer there
([before `/invar:done`](#before-invardone)).

This page is the map. Each step is described in [`USAGE.md`](USAGE.md), and each
command in [`COMMANDS.md`](COMMANDS.md).

## The flow

Two diagrams, one per repository, numbered like [the steps](#the-steps). The thick
arrows are the hand-offs between them.

**In the application repository**, `example/shop`:

```mermaid
flowchart TB
    A1(["1 · developer<br/>gives Claude Code the ticket"]) --> A2["2 · planner agent<br/>drafts the Plan"]
    A2 -. optional .-> A2a["2a · /invar:plan-audit<br/>plan-auditor agent"]
    A2a -.-> A3
    A2 --> A3{{"3 · developer<br/>/invar:approve"}}
    A3 --> A4["4 · test-writer agent<br/>locks the tests, if required"]
    A4 --> A5["5 · coder agent<br/>DONE"]
    A5 --> A6["6 · developer<br/>invar pr-body · push"]
    A6 ==> OUT1(["to shop-e2e:<br/>PR link · approved Plan<br/>(read before /invar:done)"])
    A6 -. optional .-> A7["7 · /invar:review --pr<br/>reviewer agent"]
    A6 --> A8{{"8 · PR reviewer<br/>reviews the PR"}}
    A7 -.-> A8
    A8 -- "comments that<br/>change the Plan" --> A9{{"9 · developer<br/>/invar:comments<br/>/invar:log<br/>/invar:log-approve"}}
    A9 -- "Plan back to draft" --> A10["10 · planner agent<br/>revises the Plan"]
    A10 --> A3
    A3 ==> OUT2(["to shop-e2e:<br/>Plan approved again<br/>(read before /invar:done)"])
    A8 -- "review over" --> A11{{"11 · developer<br/>/invar:done"}}

    classDef developer fill:#fde2b8,stroke:#b26a00,color:#1a1a1a
    classDef agent fill:#cfe3ff,stroke:#2f6db5,color:#1a1a1a
    classDef handoff fill:#ffffff,stroke:#555555,stroke-dasharray:4 3,color:#1a1a1a
    class A1,A3,A6,A8,A9,A11 developer
    class A2,A2a,A4,A5,A7,A10 agent
    class OUT1,OUT2 handoff
```

**In the test repository**, `shop-e2e`:

```mermaid
flowchart TB
    IN1(["from example/shop:<br/>PR link · approved Plan<br/>(read before /invar:done)"]) ==> B12["12 · /invar:test-plan<br/>invar test-plan source<br/>test-designer agent"]
    B12 --> B13{{"13 · tester<br/>reads the draft"}}
    B13 --> B14{{"14 · tester<br/>/invar:test-approve"}}
    B14 --> B15["15 · /invar:test-write<br/>e2e-writer agent"]
    B15 --> B16{{"16 · tester or CI<br/>runs the tests"}}
    B16 --> B17["17 · invar test-plan results"]
    B17 -- "tests reviewed" --> B19{{"19 · tester<br/>/invar:test-done"}}
    IN2(["from example/shop:<br/>Plan approved again<br/>(read before /invar:done)"]) ==> B18["18 · /invar:test-plan … --refresh<br/>invar test-plan diff<br/>test-designer agent"]
    B18 --> B13

    classDef tester fill:#ecdcf7,stroke:#7a3fa8,color:#1a1a1a
    classDef agent fill:#cfe3ff,stroke:#2f6db5,color:#1a1a1a
    classDef cli fill:#d8f0d2,stroke:#3d8a2f,color:#1a1a1a
    classDef handoff fill:#ffffff,stroke:#555555,stroke-dasharray:4 3,color:#1a1a1a
    class B13,B14,B16,B19 tester
    class B12,B15,B18 agent
    class B17 cli
    class IN1,IN2 handoff
```

Orange: the developer, or the person reviewing the pull request. Purple: the tester.
Blue: an agent, started by a command, with the CLI checking its work. Green: the `invar`
CLI alone. A hexagon is a person's decision; a dotted arrow, an optional step; a dashed
outline, a hand-off between the repositories.

## The steps

| # | Who | Command | What comes out |
|---|---|---|---|
| 1 | developer | the ticket, given to Claude Code ([`/invar:invar`](COMMANDS.md#invarinvar)) | the cycle starts, or a one-line reason to skip it ([USAGE](USAGE.md#is-a-ticket-a-job-for-the-cycle)) |
| 2 | planner agent | [`invar plan validate`](COMMANDS.md#invar-plan-validate) | a draft Plan, questions, or `SPLIT` ([USAGE](USAGE.md#1-plan)) |
| 2a | developer, then the plan-auditor agent | [`/invar:plan-audit`](COMMANDS.md#invarplan-audit), optional | corrections and findings in the draft ([USAGE](USAGE.md#optional-audit-the-plan-against-the-code)) |
| 3 | developer | [`/invar:approve`](COMMANDS.md#invarapprove) | the approved Plan, its checksum recorded ([USAGE](USAGE.md#2-approve)) |
| 4 | test-writer agent | [`invar acceptance lock`](COMMANDS.md#invar-acceptance-lock) | locked acceptance tests, when the approval requires them ([USAGE](USAGE.md#3-the-acceptance-tests-are-locked)) |
| 5 | coder agent | [`invar acceptance run`](COMMANDS.md#invar-acceptance-run) | the code, and `DONE` or `BLOCKED` ([USAGE](USAGE.md#4-code)) |
| 6 | developer | [`invar pr-body`](COMMANDS.md#invar-pr-body), then push | the PR description in `.invar/out/`, printed, or none, as `done.pr_body` says ([INSTALL](INSTALL.md#the-pr-description)); the pull request, with the approved Plan on its branch ([USAGE](USAGE.md#5-review-pr-decision-entry-close)) |
| 7 | developer or PR reviewer, then the reviewer agent | [`/invar:review`](COMMANDS.md#invarreview) with `--pr`, optional | an advisory report, posted on the pull request only if you say so ([USAGE](USAGE.md#reviewing-a-pull-request)) |
| 8 | PR reviewer | the pull request, as always | approval, or comments |
| 9 | developer | [`/invar:comments`](COMMANDS.md#invarcomments), [`/invar:log`](COMMANDS.md#invarlog), [`/invar:log-approve`](COMMANDS.md#invarlog-approve) | the comments you chose, in a `revised` decision entry; the Plan back in draft ([USAGE](USAGE.md#review-comments-on-the-pull-request)) |
| 10 | planner agent | [`invar plan validate`](COMMANDS.md#invar-plan-validate) | the revised Plan, for step 3 again |
| 11 | developer | [`/invar:done`](COMMANDS.md#invardone) | the Plan deleted, in a commit of its own that you push to the same pull request; the cycle closed ([USAGE](USAGE.md#5-review-pr-decision-entry-close)) |
| 12 | tester, then the test-designer agent | [`/invar:test-plan`](COMMANDS.md#invartest-plan), [`invar test-plan source`](COMMANDS.md#invar-test-plan-source) | the Plan stored, and a draft test plan ([USAGE](USAGE.md#the-flow)) |
| 13 | tester | the draft, read and edited | the test plan you agree with |
| 14 | tester | [`/invar:test-approve`](COMMANDS.md#invartest-approve) | the approved test plan; refused while an open question has no answer, unless you accept them with `--accept-open-questions` ([USAGE](USAGE.md#the-flow)) |
| 15 | tester, then the e2e-writer agent | [`/invar:test-write`](COMMANDS.md#invartest-write), [`invar test-plan check`](COMMANDS.md#invar-test-plan-check) | the tests, and how to run them in each run place |
| 16 | tester or CI | the project's own test command | a JUnit report |
| 17 | tester | [`invar test-plan results`](COMMANDS.md#invar-test-plan-results) | a line per test case: passed, failed, not run; a report from before the approval is stale, and not counted |
| 18 | tester, then the test-designer agent | [`/invar:test-plan`](COMMANDS.md#invartest-plan) with `--refresh`, [`invar test-plan diff`](COMMANDS.md#invar-test-plan-diff) | the test plan back in draft, with what changed, for step 13 again ([USAGE](USAGE.md#the-flow)) |
| 19 | tester | [`/invar:test-done`](COMMANDS.md#invartest-done) | the test plan and the stored Plan deleted, in a commit of its own that you push with the tests; the tests stay ([USAGE](USAGE.md#the-flow)) |

Steps 12 to 19 start any time after step 6, and the application's cycle goes on
without them. Step 18 is only for a Plan that changed, and comes before step 19: a closed
test plan cannot be refreshed. A local [`/invar:review`](COMMANDS.md#invarreview) before the push, and a
decision entry with [`/invar:log`](COMMANDS.md#invarlog) before closing, are optional as
always ([USAGE](USAGE.md#5-review-pr-decision-entry-close)).

## Before `/invar:done`

`/invar:done` waits for nothing. It deletes the Plan in the same pull request as the
code, and after it the pull request's head commit has no Plan, so the three steps that
read the Plan from the pull request stop:

- **`/invar:test-plan SHOP-214 <PR link>`** (step 12) says:

  > No Plan of SHOP-214 at 9d2e5f04. `/invar:done` removes the Plan in the same pull
  > request, so after it the head commit has none; plan the tests before the cycle is
  > closed.

- **`/invar:test-plan SHOP-214 <PR link> --refresh`** (step 18) stops with the same
  message.
- **`/invar:review SHOP-214 --pr <PR link>`** (step 7) shows the refusal of
  `invar review-pr worktree`, which starts:

  ```
  error: no Plan of SHOP-214 at 9d2e5f04…; `invar done` removes the Plan in the same pull request, so a review of the pull request belongs before it
  ```

  or, when no ticket was given, `there is no Plan in .invar/plans/ at 9d2e5f04…`
  followed by the same reason. The review of the pull request is your own choice:
  review it before you close.

If the tester has not planned or refreshed yet, tell them before you close the cycle:
after it, `/invar:test-plan` cannot fetch the Plan. You may close it anyway; then the
tests wait, not the cycle: a test plan made after the cycle is closed needs the Plan
read at a given commit, which is planned in an issue of its own.

## A test repository in five minutes

The full description is in [USAGE](USAGE.md#setting-up-the-test-repository); this is
the short path, with Playwright.

**1. Install the plugin** in `shop-e2e` as in any project ([`INSTALL.md`](INSTALL.md)),
and log in to GitHub with `gh auth login`: `/invar:test-plan` reads the application's
pull request through `gh api`.

**2. Initialize**, in the repository's root:

```bash
invar init --no-acceptance
```

It writes `invar.yaml`, `.invar/`, `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md` (headings
only), and the lines Invar needs in `.gitattributes`, `.gitignore` and
`.claude/settings.json`. `--no-acceptance` leaves locked acceptance tests off: they
belong to the application's cycle, not to this repository.

**3. Add the `tests` section** to `invar.yaml`. It says where new tests go and lists the
values a test case may take; every key is required:

```yaml
tests:
  dir: tests
  types: [ui, api]
  areas: [orders, checkout, account]
  levels: [smoke, regression]
  run: [ci, nightly]
```

`invar test-plan list --json` then shows `"state": "ok"` under `tests_section`.

**4. Have the tests write a JUnit report.** In `playwright.config.ts`:

```ts
reporter: [['junit', { outputFile: 'results/junit.xml', addFileAttribute: true }]],
```

or, without changing the config,
`PLAYWRIGHT_JUNIT_OUTPUT_NAME=results/junit.xml npx playwright test --reporter=junit`.
`addFileAttribute` (or `PLAYWRIGHT_JUNIT_ADD_FILE_ATTRIBUTE=1`) needs Playwright 1.66 or
later, and is recommended: the report then names each test's file, as the test plan
does.

**5. Say in `AI_CONTEXT.md` how this repository tests.** The test-designer and the
e2e-writer read it and nothing else about your conventions. `invar init` gave it
headings for an application; replace them with your own. An example for `shop-e2e`,
yours to rewrite:

```markdown
## Framework and where tests go

Playwright with TypeScript. A test goes under `tests/<area>/`, one file per feature:
`tests/orders/cancel.spec.ts`. API tests use Playwright's `request` fixture, in the
same folders as the UI tests.

## How a test is titled

`<TICKET> T<n>: <what it shows> [<covers>]`, exactly as the test plan's row says, with
the ids in brackets in the row's order:
`SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3]`.
A `test.describe` may group a ticket's tests; it never replaces the title.

## How a test is tagged

With Playwright's `tag` option, one tag per value of the row, in this order:
type, area, level, then each run place.
`test('SHOP-214 T3: …', { tag: ['@ui', '@orders', '@regression', '@nightly'] }, …)`.

## Helpers, fixtures and test data

Page objects are in `tests/pages/`, one per page; use them rather than selectors in a
test. Fixtures are in `tests/fixtures.ts`. Create test data through the API helpers in
`tests/support/api.ts`, never through the UI, and give every record a unique name.

## How each run place is run

- ci: `npx playwright test --grep @ci`
- nightly: `npx playwright test --grep @nightly --project=chromium --project=mobile`

## Other rules

None yet.
```

The titling and the run commands matter most: `invar test-plan results` finds a test
case by its title ([USAGE](USAGE.md#the-flow)), and the e2e-writer copies the run
commands into its answer, writing "not stated in AI_CONTEXT.md" for a place you did not
describe.

## When the Plan changes

A review comment can change the Plan after the tester planned from it. In the
application, steps 9 and 10 return the Plan to draft and revise it, and the developer
approves it again at step 3. In the test repository:

1. [`/invar:test-plan`](COMMANDS.md#invartest-plan) with `--refresh` and the same pull
   request link fetches the Plan again. If it did not change, it says so and stops.
   Otherwise it returns the approved test plan to draft and
   [`invar test-plan diff`](COMMANDS.md#invar-test-plan-diff) lists, by id, what was
   added, removed or changed, with the test cases that cover each.
2. The test-designer changes only the rows those ids touch. A test case that covers
   nothing any more is retired, not deleted, so no other id moves.
3. You read the draft and approve it again with
   [`/invar:test-approve`](COMMANDS.md#invartest-approve), then run
   [`/invar:test-write`](COMMANDS.md#invartest-write): the e2e-writer updates the tests
   already written and lists the ones no row needs as `Stale:`, for you to remove or
   keep.

Until you approve again, `invar test-plan check` and `results` refuse the test plan.
Once you have, a report from before the new approval is a `stale report:` for `results`:
run the tests again. After `/invar:done` the Plan can no longer be fetched from the pull request: see
[above](#before-invardone). The details are in
[USAGE](USAGE.md#the-flow), under "When the Plan changes".

## When there are no end-to-end tests

Then steps 12 to 19 do not happen, and nothing else changes: the application's cycle
is the same with or without a test repository, and its `invar.yaml` needs no `tests`
section. A team can add the test repository later, for the next ticket whose pull
request is still open.

## In VS Code

The [Invar extension](../editors/vscode/README.md) shows both sides, in the Plans view
of each repository's window. In the application, each Plan with its state
([USAGE](USAGE.md#viewing-a-plan)). In the test repository, a **Test plans** group: each
ticket's test plan with its state, its table, the file and line of each test case's
test, and, with `invar.testResults` set to your JUnit reports, whether each test case
passed. Its buttons, **Plan Tests for a PR…**, **Approve**, **Write tests**,
**Refresh from PR** and **Close**, type steps 12, 14, 15, 18 and 19 into Claude Code, and you press Enter
([USAGE](USAGE.md#in-vs-code)). The extension decides nothing, and needs `invar` 1.2.0
or later for test plans.

## What is not exercised yet

The end-to-end flow (steps 12 to 19) and the review of a pull request (step 7) are
built and tested, but neither has been run on a real ticket yet. The walkthroughs that
will do it, step by step with what each should show, are in
[`plugin/NOTES.md`](../plugin/NOTES.md) §31, §32 and §38, with every result still "not
exercised". Not yet seen in a real run: whether the test-designer picks the main
behavior and not every edge case, whether the e2e-writer follows `AI_CONTEXT.md` to the
letter, how `gh api` behaves on a private repository and on a fork, and posting a review
on a pull request, a fork's included.
