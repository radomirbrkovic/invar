---
name: test-plan
description: In a test repository, plans the end-to-end tests of a ticket from the application's approved Plan. Fetches the Plan from the pull request with gh, stores it with invar test-plan source, and runs the test-designer agent to write the draft test plan for the tester to read and approve. With --refresh, after the Plan was revised and approved again, it stores the new Plan, says what changed with invar test-plan diff, and has the test-designer update the rows it touches.
argument-hint: "<ticket> <pull request link> [--refresh]"
---

The tester ran `/invar:test-plan $ARGUMENTS` in a **test repository**. Three steps: fetch
the ticket's Plan from the application's pull request, store it with `invar`, and have the
test-designer write the draft test plan. With `--refresh`, a fourth between the last two:
fetch the Plan the test plan was written for, and have `invar` say what changed. Every check and refusal is `invar`'s; you fetch,
pass on and show, and decide nothing from your own reading.

## 1. The arguments

They are a ticket id and a pull request link, and perhaps `--refresh` after them:
`SHOP-214 https://github.com/example/shop/pull/88 --refresh`. From the link take
`<owner>`, `<repo>` and the number `<N>`, and nothing else. If there are not exactly these
two arguments, with or without a third that is exactly `--refresh`, or the link is not
`https://github.com/<owner>/<repo>/pull/<N>`, say *"Usage: `/invar:test-plan <TICKET>
https://github.com/<owner>/<repo>/pull/<N> [--refresh]`"* and stop.

## 2. Fetch the Plan

Read GitHub with `gh api` only, never `gh pr` (it can fail with GitHub's Projects (classic)
deprecation error), never a web fetch and never a clone. Run each command as it is written,
with the values filled in.

1. **The pull request's head commit:**

   ```
   gh api repos/<owner>/<repo>/pulls/<N> --jq .head.sha
   ```

   Its output is `<SHA>`.
2. **The Plan of the ticket at that commit.** The command selects it, not you:

   ```
   gh api "repos/<owner>/<repo>/contents/.invar/plans?ref=<SHA>" --jq '.[] | select(.name | startswith("<TICKET>-")) | .name'
   ```

   - **One line**: the Plan's directory, `<DIR>`. Go on.
   - **No line**, or `gh` answers `HTTP 404` here: say *"No Plan of <TICKET> at <SHA>.
     `/invar:done` removes the Plan in the same pull request, so after it the head commit
     has none; plan the tests before the cycle is closed."* and stop.
   - **Several lines**: list them, say *"Several Plans of <TICKET> at <SHA>; nothing was
     stored."* and stop. Never choose one.
3. **The Plan's bytes**, into a new directory outside this repository:

   ```
   tmp=$(mktemp -d) && { gh api "repos/<owner>/<repo>/contents/.invar/plans/<DIR>/spec.md?ref=<SHA>" -H "Accept: application/vnd.github.raw" > "$tmp/spec.md" && echo "$tmp/spec.md" || { rm -rf "$tmp"; false; }; }
   ```

   Never put it inside this repository, and never under `.invar/`. If `gh` fails, the
   command removes the directory `mktemp` made; run it as it is written.

**If `gh` fails in step 1, or in any step for a reason other than the 404 of step 2**
(not logged in, no access to the repository, a pull request that does not exist), show
`gh`'s message as it is, say *"`gh` could not read the pull request: check `gh auth
status`, and that you can read `<owner>/<repo>`."* and stop.

## 3. Store it

**Without `--refresh`:**

```
invar test-plan source <TICKET> --plan <tmp>/spec.md --repository <owner>/<repo> --pr <N> --commit <SHA>
```

Then remove the directory `mktemp` made, whatever the command answered.

Show its output to the tester as it is. **If its first line starts with `stored:`,
`unchanged:`, `replaced:` or `restored:`**, go on. **Otherwise stop**: a line starting
`error:` is a refusal (a draft Plan, a Plan changed after approval, a different Plan under
an approved test plan), and it says why. That is for the tester; do not look for another
way to store the Plan.

**If a line starts with `earlier tests:`**, stop for the tester here, before the
test-designer runs. The ticket had a test plan that was closed, and the tests written from
it still carry its test case ids. After the output, say: *"These tests are from an earlier
test plan of <TICKET>. A new one starts at `T1` again, so an old title can be counted as the
result of a new test case, and the e2e-writer can overwrite an old test that is still
needed. Retitle or remove the ones that would be taken for new test cases, or leave them as
they are; then tell me to go on. If you do not go on, `/invar:test-done <TICKET>` removes the
stored Plan."* Go on with this skill, in this session, **only when the
tester says so**: with the `check` at the end of step 3, then step 4. Never retitle, edit or
delete a test yourself.

**With `--refresh`**, the same command with the flag:

```
invar test-plan source <TICKET> --plan <tmp>/spec.md --repository <owner>/<repo> --pr <N> --commit <SHA> --refresh
```

Keep the directory `mktemp` made for now: step 3a removes it. Show the output as it is.

- **A line starts with `no test plan:`**: the ticket has nothing to refresh; its test plan
  was closed, or never written. Remove the directory and stop: the line names the command
  that starts one, and `/invar:test-done <TICKET>`, which removes the stored Plan if the
  tester does not go on. The tester runs either.
- **A line starts with `previous:`**: the test plan was written for another Plan than the
  one now stored. Go on with step 3a.
- **Otherwise, the first line starts with `unchanged:`**: remove the directory, say *"The
  Plan of <TICKET> has not changed since the test plan was written for it; nothing to
  refresh."* and stop.
- **Otherwise, the first line starts with `stored:`, `replaced:`, `refreshed:` or
  `restored:`**: remove the directory and go on after step 3a.
- **Otherwise** it is a refusal: remove the directory and stop.

### 3a. What changed (`--refresh` only)

The `previous:` line is `previous: <owner>/<repo>#<N> at <OLD> (<checksum>)`. Take the
commit `<OLD>` from it, and nothing else. Never read the test plan's header for it.

1. **The Plan's directory at `<OLD>`**, as in step 2:

   ```
   gh api "repos/<owner>/<repo>/contents/.invar/plans?ref=<OLD>" --jq '.[] | select(.name | startswith("<TICKET>-")) | .name'
   ```

2. **On one line, `<OLDDIR>`**, its bytes beside the new Plan, in the same directory:

   ```
   gh api "repos/<owner>/<repo>/contents/.invar/plans/<OLDDIR>/spec.md?ref=<OLD>" -H "Accept: application/vnd.github.raw" > <tmp>/previous.md
   ```

3. **If both succeeded**:

   ```
   invar test-plan diff <TICKET> --previous <tmp>/previous.md
   ```

   **If either failed, or step 1 printed no line or several** (the commit was rebased away,
   or the branch deleted), say *"The Plan at <OLD> could not be fetched; `invar` looks for
   it in this repository's history."* and run `invar test-plan diff <TICKET>`.

Then remove the directory `mktemp` made, whatever happened. Show the output of `diff` as it
is. `invar` checked the previous Plan against the test plan's `Source-checksum`: never pass
another one. If its first line starts with `error:`, stop. Otherwise go on; if it says the
previous Plan is not available, the test-designer reviews every row.

Then, with or without `--refresh`, run `invar test-plan check <TICKET>`. **If its first
line starts with `ok:`**, the
test plan is already approved: say *"The test plan of <TICKET> is already approved. To
change it, edit it and approve it again with `/invar:test-approve <TICKET>
--reapprove`; the tests are written with `/invar:test-write <TICKET>`."* and stop. Any
other answer (no test plan yet, a draft) means the draft is to be written: go on.

## 4. The draft test plan

Delegate to the **test-designer** agent (`test-designer`; `invar:test-designer` if your
agent list shows it namespaced). **Give it the line `Ticket: <TICKET>` and nothing else**:
not what the Plan says, not which tests you would write. It reads the stored Plan and this
repository itself.

When it answers:

- **`DRAFTED <path>`** — show its answer as it is, then say: *"Read the test plan at
  `<path>`. When it is what you want tested, approve it with `/invar:test-approve
  <TICKET>`; to change it, edit it or ask me to."* After a refresh, add: *"`invar test-plan
  diff <TICKET>` shows again what changed in the Plan."* Then stop.
- **`BLOCKED <reason>`** — show its answer as it is, and stop.

- Never approve the test plan, and never run `invar test-plan approve`: it is the
  tester's, with `/invar:test-approve`.
- Never edit `source.md`, `source.ref` or `changes.txt`, never run `invar test-plan
  source` with anything but what step 2 fetched, and never pass `--previous` anything but
  what step 3a fetched.
- Start no other agent. The tests are written with `/invar:test-write`, after the
  approval.
