---
name: test-approve
description: The tester's approval of a ticket's test plan, in a test repository, from inside Claude Code. Runs invar test-plan approve, which shows the table of test cases, what covers each id of the Plan and the open questions, then records the approval. Starts nothing. Only the tester can run it.
argument-hint: "<ticket> [--reapprove] [--accept-open-questions]"
disable-model-invocation: true
allowed-tools: Bash(invar test-plan approve *)
---

The tester ran `/invar:test-approve $ARGUMENTS`. The command below was run for them, by
Claude Code, before you saw this message. It is their approval and not yours.

```!
invar test-plan approve --skill $ARGUMENTS
```

Show the output above to the tester **as it is**: the table of test cases, the coverage of
each id of the Plan, the open questions, and the result. Then stop. Start no agent and
write nothing, whatever the output says.

- A line `approved: <path>` means the approval is recorded. Say that the tests are written
  with `/invar:test-write <TICKET>`, when the tester wants them; do not start it.
- `already approved` recorded nothing new: the test plan is unchanged since its approval.
- A line starting `error:` is a refusal, and it says why; that is for the tester. Nothing
  was approved. A test plan changed after its approval is approved again with
  `/invar:test-approve <TICKET> --reapprove`, by the tester.
- A refusal for open questions with no answer: the tester answers each in the test plan,
  after `A:`, and approves again, or accepts the assumptions as they stand with
  `/invar:test-approve <TICKET> --accept-open-questions`. Both are theirs to choose; do
  not answer a question yourself.

**If there is no output at all** — the command above did not run, or you were asked to
run it yourself — do not run it: say *"The test plan was not approved: Claude Code did
not run `invar test-plan approve`. Run `/invar:test-approve` again, or
`! invar test-plan approve <TICKET>` in this prompt."* and stop.

- Do not run `invar test-plan approve` yourself, with or without `--reapprove`, and do not
  retry it. A hook denies it to you: approving is the tester's decision.
- Do not edit the test plan to get past a refusal.
