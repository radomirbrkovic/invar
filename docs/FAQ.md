# FAQ

Short answers to the questions that keep coming back, each with where to read more.

## Why not a prompt?

A prompt asks an agent to behave; it does not check that it did. Claude Code's own
documentation says so of `CLAUDE.md`: Claude treats it "as context. They aren't
enforced configuration"
([memory](https://code.claude.com/docs/en/memory), as of 2026-12). An agent under
pressure (a long session, a test that will not pass) is exactly when an instruction
gives way, and a criterion relaxed until the code satisfies it still looks correct.

Invar puts the rules that matter on disk, where a program checks them: a checksum on
the approved Plan, a digest on each locked test, and a test that must fail before it
is locked. The agents' prompts make the cycle run smoothly; no verdict depends on
them. See [`DESIGN.md` §1](DESIGN.md#1-why-invar-exists) and
[§11](DESIGN.md#11-what-is-guaranteed-and-how-strongly).

## Won't better models make this unnecessary?

Invar does not make up for a weak model. It decides who agrees what "done" means, and
keeps that from moving while the code is written. Those are practices that predate AI
agents: acceptance criteria agreed before the work, separation of duties between the
agent that writes the code and the tests that judge it, test-first, decision records
([`DESIGN.md` §2](DESIGN.md#2-a-method-not-a-skill-set)). A better model writes better
code; it still cannot know your regional cutoffs or which invariant a ticket touches
unless someone wrote them down ([`DESIGN.md` §6](DESIGN.md#6-context-what-no-model-knows-from-training)),
and it is still the one being measured. The checks contain no model, so the same files
give the same verdict whichever model ran.

## Can the reviewer be another model?

Each agent's file sets a model as an alias: the reviewer `opus`, the planner `opus`,
the test-writer `opus`, the coder `sonnet`, and the plan-auditor `opus`. The
plan-auditor's independence from the planner comes from its own context, not its
model: it never sees the planner's session or the decision log. A test in `core/tests/plugin_prompts.rs` allows
only `opus`, `sonnet`, `haiku`, `fable` or `inherit` there. For one call, the main
session can run any agent on another of those with the `Agent` tool's `model`
parameter, and it says so aloud when the planner or the test-writer ran on anything
but its default ([`DESIGN.md` §5](DESIGN.md#5-agents-with-separate-scopes),
[`plugin/NOTES.md`](../plugin/NOTES.md), D-17.4).

What the agent files do not allow: any other value, such as a full model id or a
model name from another vendor; the test refuses it. Invar itself never calls a model. A
reviewer outside Claude Code, a person or another AI review tool on the pull request,
reads the Plan in the PR description that `invar pr-body` renders. The review is
advisory either way: no verdict depends on which model ran.

## Do I have to use locked acceptance tests?

No, though a new project has them on: `invar init` asks for the command that runs your
tests, and the test-writer then locks a test per criterion before the coder starts.
Answer no at `invar init`, skip them for one ticket at approval, or make skipping the
project's default
([turning them off](INSTALL.md#turning-acceptance-tests-off)). Without them, the coder
writes its own tests, and nothing locks them.

## Does it work outside Claude Code?

The CLI does. Every check and verdict is an `invar` command, and it runs the same in a
shell or in CI, with no agent: approving and checking a Plan, verifying the locks,
running the locked tests, closing a cycle, and the optional CI checks
([`INSTALL.md`](INSTALL.md#optional-the-cli-in-your-terminal),
[`DESIGN.md` §12](DESIGN.md#12-the-optional-ci-part),
[command reference](COMMANDS.md)).

The agents (planner, test-writer, coder, reviewer, plan-auditor), the hooks and the
slash commands are the plugin's, and need Claude Code.

The VS Code extension shows a Plan as Invar computes it, from
`invar plan render --json`, with a sidebar of Plans, the decision log, outputs and
settings. Its Review and Comments buttons type `/invar:review` or `/invar:comments`
into Claude Code's prompt box; it decides nothing itself
([`editors/vscode/README.md`](../editors/vscode/README.md)).
