# Invar compared

How Invar relates to five things a team weighs it against: GitHub Spec Kit, Kiro,
Traycer, an agent's plan mode, and rules in `CLAUDE.md`. For each, four questions:

- **What it does.**
- **What it checks**, and whether a program or a model does the checking.
- **Who decides**: who approves the specification, and who can change it after.
- **What stays in the repository** after the work.

Every fact about another tool comes from that tool's own documentation or repository,
linked, as read in December 2026 (**as of 2026-12**). Tools change: follow the links
for what holds today. Where a tool's documentation does not say something, the entry
says **not documented**, which means only that: not that the tool lacks it. Invar's
own entry says what the code does today, linked into this repository.

## At a glance

| | Checks done by | Approval of the specification | Specification after the work |
|---|---|---|---|
| [GitHub Spec Kit](#github-spec-kit) | a model, through the agent's commands | review between steps; a recorded approval not documented | in the repository; removal not documented |
| [Kiro](#kiro) | a program runs optional property-based tests (IDE only) | approval gates between phases, in Feature Specs | in the repository; removal not documented |
| [Traycer](#traycer) | a review skill an agent runs | you approve the tickets | outside the repository, optionally synced |
| [Plan mode](#an-agents-plan-mode) | not documented | you approve the plan at a prompt | a plan file, where `plansDirectory` says; its default not quoted here |
| [`CLAUDE.md`](#rules-in-claudemd) | nothing: context, not enforcement | the team, through version control | the file, in the repository |
| [Invar](#invar) | a program, the `invar` CLI; the review and the audit are a model, and advisory | you, recorded with a checksum | deleted on purpose; locked tests, decision log and PR description stay |

The details, with their sources, follow.

## GitHub Spec Kit

Sources: [repository](https://github.com/github/spec-kit),
[documentation](https://github.github.io/spec-kit/),
[command reference](https://github.github.io/spec-kit/reference/agentic-sdd.html),
[quickstart](https://github.github.io/spec-kit/quickstart.html),
[`spec-driven.md`](https://github.com/github/spec-kit/blob/main/spec-driven.md).
As of 2026-12.

- **What it does.** A toolkit of commands that run inside your coding agent:
  `/speckit.constitution`, `/speckit.specify`, `/speckit.clarify`, `/speckit.plan`,
  `/speckit.checklist`, `/speckit.tasks`, `/speckit.analyze`, `/speckit.implement` and
  `/speckit.converge`. The exact slash form depends on the agent. Only
  `/speckit.specify` is required before `/speckit.plan`; the documentation lists 41
  coding-agent integrations, Claude among them. MIT licensed.
- **What it checks.** `/speckit.analyze` is "a read-only cross-artifact consistency and
  quality analysis" of `spec.md`, `plan.md` and `tasks.md`. `/speckit.converge`
  "assesses the codebase against the feature's spec, plan, and tasks", and its only
  write is appending to `tasks.md`. `spec-driven.md` describes "consistency checking
  through AI analysis", with templates that act as "sophisticated prompts": the agent's
  model does the checking. `/speckit.implement` counts unchecked checklist items and
  asks before it proceeds.
- **Who decides.** You "review the result before moving to the next step". A recorded
  approval of the spec: not documented. The spec is changed by running
  `/speckit.specify` or `/speckit.clarify` again, or by hand. Anything that stops an
  agent from editing it: not documented.
- **What stays.** `specs/<feature>/` (`spec.md`, `plan.md`, `tasks.md` and others), the
  constitution in `memory/constitution.md`, and `.specify/feature.json`. Removing or
  checking them after the work: not documented.

## Kiro

Sources: [documentation](https://kiro.dev/docs/),
[specs](https://kiro.dev/docs/specs/),
[feature specs](https://kiro.dev/docs/specs/feature-specs/),
[correctness](https://kiro.dev/docs/specs/correctness/),
[best practices](https://kiro.dev/docs/specs/best-practices/),
[steering](https://kiro.dev/docs/steering/), [hooks](https://kiro.dev/docs/hooks/),
[how Kiro works](https://kiro.dev/docs/how-kiro-works/). As of 2026-12.

- **What it does.** An AI development environment: an IDE, a VS Code extension, a CLI
  and a web app. A spec is three files: `requirements.md` in EARS notation ("WHEN …
  THE SYSTEM SHALL …"), `design.md` and `tasks.md`. Steering files give the agent
  persistent project knowledge, and hooks "run shell commands or agent prompts" on
  events.
- **What it checks.** In the IDE, Kiro "extracts properties from your EARS-formatted
  requirements" and a program runs the generated property-based tests against the
  implementation. They are "optional by default", and "evidence of correctness, not a
  proof". How the properties are extracted: not documented. Hooks can run your tests
  after a task. Detecting that a spec changed: not documented.
- **Who decides.** Feature Specs have "approval gates between phases"; Quick Spec runs
  all phases "without approval gates". After work starts, you "modify the
  `requirements.md` file directly or … instruct Kiro to add new requirements". A lock
  or checksum on spec files: not documented.
- **What stays.** `.kiro/specs/<name>/`, `.kiro/steering/` and `.kiro/hooks/`. "Specs
  are designed to be version-controlled." Removing or checking them after the work:
  not documented.

## Traycer

Sources: [documentation](https://docs.traycer.ai/), [site](https://traycer.ai),
[artifact workflow](https://docs.traycer.ai/concepts/artifact-workflow.md),
[plan a feature](https://docs.traycer.ai/guides/plan-a-feature.md),
[artifacts](https://docs.traycer.ai/panels/artifacts.md),
[version history](https://docs.traycer.ai/panels/artifacts/version-history.md).
As of 2026-12. This is the current Desktop app: the Traycer IDE extension
[was retired on October 31, 2026](https://docs.traycer.ai/extension/index.md).

- **What it does.** "An open-source desktop app for running Claude Code, Codex, Cursor
  and other AI coding agents in parallel." Skills plan through artifacts (an epic brief,
  a tech plan, a ticket breakdown), and `traycer-execute` "starts one child agent per
  ticket".
- **What it checks.** `traycer-review` is a skill an agent runs: it "reviews a code
  change for correctness and quality" and "writes a review artifact with prioritized
  findings". Version history records whether an edit came from you, an agent or the
  file on disk. A check that refuses a changed plan: not documented.
- **Who decides.** "You review and comment on them, the agents revise them, and the
  approved tickets drive the build"; the ticket skill "iterates until you approve the
  set". After that, you and agents can both edit an artifact.
- **What stays.** Artifacts are kept outside the repository, under
  `~/.traycer/epics/<task-id>/artifacts/`, and can be synced to the cloud; each can be
  exported as Markdown or PDF. In the repository: `.traycer/environment.json`.

## An agent's plan mode

Claude Code's plan mode. Sources:
[permission modes](https://code.claude.com/docs/en/permission-modes),
[common workflows](https://code.claude.com/docs/en/common-workflows),
[settings reference](https://code.claude.com/docs/en/settings-reference).
As of 2026-12.

- **What it does.** Claude will "research and propose changes before starting the
  work". Edits through its file tools are "usually blocked until you approve", but "a
  shell command that runs during planning can change your files". Entered with
  `Shift+Tab`, `/plan`, or `claude --permission-mode plan`.
- **What it checks.** Checking the implementation against the approved plan: not
  documented.
- **Who decides.** You, at a prompt: "Yes, and use auto mode", "Yes, manually approve
  edits" or "No, keep planning"; `Ctrl+G` opens the plan in your editor first.
  Changing the plan after approval: not documented.
- **What stays.** A plan file: the `plansDirectory` setting chooses "where plan mode
  writes plan files". Its default location: not quoted here.

## Rules in `CLAUDE.md`

Source: [memory](https://code.claude.com/docs/en/memory). As of 2026-12.

- **What it does.** "Persistent instructions" that "Claude reads … at the start of
  every session", from `./CLAUDE.md` or `./.claude/CLAUDE.md`, with imports by
  `@path`.
- **What it checks.** Nothing. "Claude treats CLAUDE.md files … as context. They
  aren't enforced configuration. To block an action regardless of what Claude decides,
  use a PreToolUse hook instead." There is "no guarantee of strict compliance".
- **Who decides.** The team: the instructions "are shared through version control".
  Claude can also edit the file when asked.
- **What stays.** The file, in the repository.

## Invar

What the code does today.

- **What it does.** A Claude Code plugin around a CLI. A planner drafts a Plan with
  numbered acceptance criteria, you approve it, a test-writer locks its acceptance
  tests, a coder implements it, and you close the cycle
  ([`USAGE.md`](USAGE.md)). Locked tests are on in a new project, from the test command
  you give `invar init`; you can turn them off for the project or for one ticket
  ([`INSTALL.md`](INSTALL.md#turning-acceptance-tests-off)).
- **What it checks.** A program, the `invar` CLI, with no model inside: the Plan's
  checksum (`invar plan check`, `invar done`), the digests of locked tests, that every
  test failed on an assertion before it was locked (`invar acceptance lock`), and, with
  your JUnit report, that every locked test passed (`invar done --results`). The
  reviewer and the plan audit are a model's judgement, and advisory: they refuse
  nothing ([`DESIGN.md` §11](DESIGN.md#11-what-is-guaranteed-and-how-strongly),
  [command reference](COMMANDS.md)).
- **Who decides.** You alone approve a Plan, unlock a test, record a decision entry
  and close the cycle; the hook denies those commands to an agent. A change to an
  approved Plan or a locked test is refused until you approve again
  ([`plan-header.md`](../contracts/formats/plan-header.md),
  [`acceptance-lock.md`](../contracts/formats/acceptance-lock.md)).
- **For a tester.** In a repository of end-to-end tests, a tester plans a ticket's
  tests from the Plan approved in the application's pull request, and approves the
  test plan; an agent writes the tests from it, and `invar test-plan results` reports
  each test case from the JUnit report. An agent is denied the approval
  ([`WORKFLOW.md`](WORKFLOW.md)).
- **What stays.** The locked acceptance tests, the decision log in
  `.invar/decisions/`, and the PR description, which keeps the approved Plan as
  history. The Plan file itself is deleted by `/invar:done`, on purpose.

**Why the Plan is deleted.** After a ticket, the sources of truth are the code, with
its locked acceptance tests as the executable form of the criteria, and
`BUSINESS_CONTEXT.md`; the decision log keeps the reasons. A Plan kept on `main` would
be a second, aging account of what the code should do, and an agent reading it later
could not tell a current rule from an old intention. So the Plan leaves in the same PR
as the code ([`DESIGN.md` §7](DESIGN.md#7-the-plan), "Deleted when it has done its
job"). The documentation of the other tools does not describe removing or checking
their specifications after the work; that is all this page says about them.

## Which fits when

- **Spec Kit** fits when you want a structured way to write a specification, a plan
  and tasks with almost any coding agent, and a model's consistency checks are enough.
- **Kiro** fits when you want specs, steering and hooks in one environment, and
  property-based tests generated from requirements.
- **Traycer** fits when you run several coding agents in parallel and want plans and
  reviews kept as shared artifacts outside the repository.
- **Plan mode** fits a change you want to see planned before it starts, with nothing
  to keep afterwards.
- **`CLAUDE.md`** fits conventions and context that every session should read.
- **Invar** fits when "done" has to be agreed by a person before the work starts, and
  held there by checks that run without a model, on your machine and in CI.

These are not exclusive. Invar can sit on top of a spec tool: write and explore the
specification with it, then let the approved Plan, the locked tests and the checks
hold the agent to it. Where two tools would run the same step on one ticket (two
planners, two reviews), pick one; see
[Using Invar with other skill sets](USAGE.md#using-invar-with-other-skill-sets).
