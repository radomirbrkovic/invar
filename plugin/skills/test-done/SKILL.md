---
name: test-done
description: The tester's close of a ticket's test plan, in a test repository, from inside Claude Code. Runs invar test-plan done, which checks the approved test plan once more, deletes the ticket's Invar files and commits the deletion, alone. The tests stay. Only the tester can run it.
argument-hint: "<ticket> [--results <report>...] [--discard-uncommitted] [-c | --commit <message> | --no-commit]"
disable-model-invocation: true
allowed-tools: Bash(invar test-plan done *)
---

The tester ran `/invar:test-done $ARGUMENTS`. The command below was run for them, by
Claude Code, before you saw this message. It closes the ticket's test plan on their
decision, not yours.

```!
invar test-plan done --skill $ARGUMENTS
```

Show the output above to the tester **as it is**: the table of test cases, the coverage of
each id of the Plan, whether results were checked, the warnings, and the result. They can
copy the table into the pull request. Then stop.

- A line starting `removed:` means the test plan is closed: Invar's files of the ticket are
  deleted, and the command committed the deletion, alone — or only staged it, with
  `--no-commit` or when `invar.yaml` sets `done.commit: false`; the line says which. Remind
  the tester, in one line, to push it, or to commit it when it is only staged. When the line
  says the commit is on no branch, say that instead of the reminder to push. When it says
  there was no test plan, only the stored Plan was removed, and there is no table: do not
  call it a closed test plan.
- A line starting `kept:` names files in the ticket's directory that are not Invar's. They
  are the tester's: do not delete them.
- A line starting `warning:` is the tester's to act on. When it names tests with uncommitted
  changes, or files a git hook added to the commit, do not commit, change or remove them
  yourself.
- A line starting `error:` is a refusal, and it says why, and whether anything was deleted.
  What it suggests, such as `--discard-uncommitted` or `git rm`, is the tester's to choose
  and to run. When git refused the commit, the files are already deleted and the deletion
  staged: the line gives the command that finishes it, and the tester runs it.

**If there is no output at all** — the command above did not run, or you were asked to run
it yourself — do not run it: say *"The test plan was not closed: Claude Code did not run
`invar test-plan done`. Run `/invar:test-done` again."* and stop.

- Do not run `invar test-plan done` yourself, with any flag, and do not retry it. A hook
  denies it to you: closing a test plan is the tester's decision.
- Never delete the ticket's files another way, never commit the deletion, change the commit
  or push it, and never delete, rename or edit a test.
