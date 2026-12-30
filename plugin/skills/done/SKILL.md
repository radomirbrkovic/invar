---
name: done
description: The developer's close of an invar cycle, from inside Claude Code. Runs invar done, which checks the approved Plan once more, deletes it and commits the deletion, alone. Only the developer can run it.
argument-hint: "[ticket] [-c | --commit <message> | --no-commit]"
disable-model-invocation: true
allowed-tools: Bash(invar done *)
---

The developer ran `/invar:done $ARGUMENTS`. The command below was run for them,
by Claude Code, before you saw this message. It closes the cycle on their
decision, not yours.

```!
invar done --skill $ARGUMENTS
```

Show the output above to the developer exactly as it is, and stop.

- A line starting `removed:` means the cycle is closed: the Plan directory is
  deleted, and the command committed the deletion, alone — or only staged it, with
  `--no-commit` or when the project's `invar.yaml` sets `done.commit: false`; the
  line says which. Remind the developer, in one line, to push it, or to commit it
  when it is only staged: it belongs in the same PR as the code. When the line says
  the commit is on no branch, say that instead of the reminder to push.
- A line starting `warning:` is the developer's to act on. When it names files a
  git hook added to the commit, do not take them out yourself.
- A line starting `error:` is a refusal, and it says why, and whether the Plan is
  still there. A draft entry still beside the Plan is recorded with
  `/invar:log-approve`, or deleted, first. When git refused the commit, the Plan
  is already deleted and the deletion staged: the line gives the command that
  finishes it, and the developer runs it.
- If there is no output at all — the command above did not run, or you were
  asked to run it yourself — do not run it: say *"The cycle was not closed:
  Claude Code did not run `invar done`. Run `/invar:done` again."* and stop.
- Do not run `invar done` yourself, do not retry it, and never delete the Plan
  another way. Never commit the deletion, change the commit or push it.
