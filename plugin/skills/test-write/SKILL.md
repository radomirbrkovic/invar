---
name: test-write
description: In a test repository, writes the end-to-end tests of a ticket's approved test plan. Runs invar test-plan check, then the e2e-writer agent, and shows which file holds each test case and how to run them. Runs no test.
argument-hint: "<ticket>"
---

The tester ran `/invar:test-write $ARGUMENTS` in a **test repository**. The tests are
written from the approved test plan alone; whether there is one is `invar`'s to say, not
yours.

## 1. Check the test plan

Run `invar test-plan check <TICKET>`. Show its first line to the tester.

**If its first line starts with `ok:`**, go on. **Otherwise stop**: the output says why
(a draft, a test plan changed after its approval, a stored Plan that does not hold). That
is for the tester: a draft is approved with `/invar:test-approve <TICKET>`. Start no agent
and write no test.

## 2. Write the tests

Delegate to the **e2e-writer** agent (`e2e-writer`; `invar:e2e-writer` if your agent list
shows it namespaced). **Give it the line `Ticket: <TICKET>` and nothing else**: not what
the test plan says, not how you would write the tests. It reads the test plan and this
repository's conventions itself.

When it answers:

- **`WRITTEN`** — run `invar test-plan check <TICKET>` again.
  - If its first line starts with `ok:`, show the e2e-writer's answer as it is: the file
    of each test case, and under `Run:` how to run them in each place. Then say: *"Once
    they have run, `invar test-plan results <TICKET> --results <the JUnit report of the
    run>` says which test cases passed."* Then name the last step: *"When the tests are
    committed and reviewed, and you have read the results, `/invar:test-done <TICKET>`
    closes the test plan."* Do not start it: closing is the tester's.
  - Otherwise, show the check's output and say the test plan changed while the tests were
    written: the tests may not be the approved ones.

  Then stop.
- **`BLOCKED <reason>`** — show its answer as it is, and stop.

- **Run no test**, and do not run `invar test-plan results` yourself. The tester runs the
  tests, with the commands the answer gives, and reads their results.
- Do not write or change a test yourself, and never edit the test plan, `source.md` or
  `source.ref`.
- Do not start the e2e-writer again on your own; the tester asks for it.
