# Contract: the Plan audit

**Version:** 1.2.0 — a second pass, how the Plan could fail, with eight named notes; the binding context printed in full; see §10
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** #167 (an agent corrects a draft Plan's facts against the code, and reports
what it cannot correct); #180 (the audit looks first for what the Plan does not say, and
the core lists the input combinations no case row covers); #261 (the audit asks how the
Plan could fail the agent that implements it and the people who rely on it); builds on `plan-header.md`
(sections, criterion and invariant ids, case tables §6.7) and `business-context.md`
(invariant ids, facts tables §6)
**Read by:** the core (`invar plan audit begin | input | report`; `invar plan approve`,
which computes the audit line; `invar plan guard`, which keeps an agent's `Write` and `Edit`
off the files only commands write); the plan-auditor agent (as prose); any later
reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made deliberately, in
> its own PR, with the reason recorded, the version bumped, and every reader updated in the
> same PR. An absent key or file means the previous behavior.

---

## 1. Scope

`plan validate` checks a Plan's form, and the checksum freezes it. Neither says whether its
facts are right: a column that does not exist, a path with a typo, a criterion that cannot
pass. An audit is an agent's reading of a **draft** Plan against the code, before the
developer approves it. The agent corrects facts that have one right answer in the code, and
reports everything else as findings. The core computes the rest: what changed, whether the
changes stayed where they may, and one line from the findings.

**Validity is mechanical; quality is a judgement** (D-1). The audit helps with the second.
It is advisory: no hook runs it, and `plan approve` and `done` neither wait for it nor
refuse because of it.

*New in 1.1.0.* The audit asks two questions, in a fixed order (§4.2, D-5): first **what
the Plan does not say and should** (its blind spots), then **whether what it says is right
about the code** (its feasibility). *New in 1.2.0.* Between them it asks **how the Plan
could fail** the agent that implements it or the people who rely on it (§4.2, D-9). An
audit that finds nothing is a correct result. For a case table the core computes one part of the
first question itself: the combinations of input values no row covers (§5.3, D-6).

This contract defines the files (§2), the findings the agent writes (§3, §4), the commands
(§5 to §7), and the line `plan approve` prints (§8).

## 2. Files

Under `.invar/out/<TICKET>-audit/`, which `invar init` already ignores (`.invar/out/`):

| File | Written by | Holds |
|---|---|---|
| `baseline.md` | `plan audit begin` | the Plan's `spec.md` exactly as it was when the audit began, header included (D-3) |
| `findings.md` | the auditor | its edits and findings (§3) |
| `report.txt` | `plan audit report` | what the report printed, byte for byte (§7); the developer's copy, which nothing reads back (§8, D-4) |

`<TICKET>` is the Plan header's `Ticket`.

`findings.md` is the only one of the three the auditor writes. `plan guard` denies an
agent's `Write` and `Edit` of `baseline.md` and `report.txt`, and allows `findings.md`
(§7.2, D-3).

## 3. `findings.md`

UTF-8, one entry per line, LF or CRLF. Read line by line; it is not Markdown.

```
line     = blank | comment | edit | finding
blank    = only whitespace
comment  = "#" anything
edit     = "edit: " section " | " evidence " | " reason
finding  = "finding: " kind " | " severity " | " section " | " evidence " | " text
```

- Fields are separated by ` | ` (space, bar, space) and trimmed. The last field, `reason`
  or `text`, is the rest of the line, and may itself hold ` | `.
- **`section`** is the heading of a Plan section, exactly as after `## `: `Ticket`,
  `Intent`, `Scope`, `Open questions / answers`, `Rejected alternatives`,
  `Acceptance criteria`, `Implementation context`. For an `edit`, only `Implementation
  context` or `Scope` (§5.2).
- **`evidence`** is `<path>:<line>` or `<path>:<line>-<line>`, a file of the repository
  relative to the project root and a 1-based line, or the word `ticket`, for a sentence of
  the Plan's `## Ticket`. A path holds no whitespace.
- **`kind`** is lowercase letters and digits in words joined by single `-`:
  `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`.
- **`severity`** is `blocking` or `note`. `blocking` is allowed only for a kind of §4.
- **`reason`** and **`text`** are not empty.

Each **edit** gives the reason for one change the auditor made, and the line it read the
right answer from. The edits of one section are listed in the order of the changes in that
section, top to bottom: the report pairs them in that order (§7.2).

Every line that is none of the forms above is an error naming its line: an unknown entry,
a wrong number of fields, an unknown section, an `edit` of a section other than the two,
malformed evidence, a malformed kind, an unknown severity, `blocking` on a kind outside §4,
an empty reason or text. Every error is reported in one run. A file with no entry is valid.

### 3.1 Example

```
# SHOP-214, audited against the code at 3f1c2a9
edit: Implementation context | app/Models/Order.php:41 | the column is `cancelled_at`, not `canceled_at`
edit: Scope | app/Http/Controllers/OrderController.php:1 | the controller is OrderController.php, not OrdersController.php
finding: criterion-cannot-pass | blocking | Acceptance criteria | app/Models/Order.php:12 | AC3 asks for a refund e-mail, and orders have no customer e-mail to send it to
finding: invariant-not-named | blocking | Implementation context | BUSINESS_CONTEXT.md:9 | INV-2: cancelling releases reserved stock, and the Plan does not name it
finding: wording | note | Intent | ticket | "own orders" could also mean the team's orders
```

### 3.2 The text of a blind-spot finding

*New in 1.1.0.* The grammar above does not change (D-8). A finding of the first pass (§4.2)
writes its text in a conventional form, which the auditor is asked for and **the core
does not parse**:

- it **starts with the id it concerns**, when there is one: a criterion `AC2`, a case
  `AC2.R3`, a transition `AC3.T1` (`plan-header.md` §6.4, §6.7);
- it **may end with a proposal**, after `propose:`: a case row or a criterion the developer
  may pass to the planner. The auditor never adds it to the Plan itself (§5.2).

```
finding: error-path-missing | blocking | Acceptance criteria | ticket | AC1: the ticket says "cancel", and no criterion says what a second cancel of the same order returns; propose: - AC4: Given a cancelled order, when its customer cancels it again, then the request is refused and the order is unchanged.
finding: transition-missing | blocking | Acceptance criteria | app/Models/Order.php:12 | AC3: the status `paid` is in the code and the diagram has no transition from it, so a refused cancel of a paid order is not stated; propose: paid --> paid: T3 cancel refused, paid
finding: row-contradicts-invariant | blocking | Acceptance criteria | BUSINESS_CONTEXT.md:9 | AC2.R4: expects `200` for a paid order, and INV-2 says a paid order is never cancelled
finding: combination-uncovered | note | Acceptance criteria | ticket | AC2: `status: paid, actor: admin` is not covered, and the ticket says an admin may cancel any order; propose: | R5 | paid | admin | 403 |
finding: actor-uncovered | note | Acceptance criteria | app/Policies/OrderPolicy.php:9 | the policy knows a team admin, and no criterion says what an admin may cancel
```

A finding that does not follow the convention is still valid: only §3 is checked.

## 4. Blocking kinds

A closed list. Any other kind is a note, and `blocking` on it is an error (§3).

| Kind | Pass | Meaning |
|---|---|---|
| `error-path-missing` | blind spots | no criterion or case for an error path the ticket implies: a validation error, not found, a conflict, a double submit, or idempotency (*new in 1.1.0*) |
| `transition-missing` | blind spots | a state with no way out, or a refused transition the Plan does not state (*new in 1.1.0*) |
| `row-contradicts-invariant` | blind spots | a case row whose expected result contradicts the meaning of an invariant (*new in 1.1.0*) |
| `criterion-cannot-pass` | feasibility | a criterion cannot pass as written, against the code |
| `criteria-contradict` | feasibility | two criteria cannot both pass |
| `ticket-sentence-uncovered` | feasibility | a sentence of the ticket that no criterion covers |
| `criterion-without-ground` | feasibility | a criterion with no ground in the ticket |
| `invariant-not-named` | feasibility | an invariant the ticket plainly touches, not named in Implementation context; its `INV-<n>` in the text when `BUSINESS_CONTEXT.md` has ids |
| `fact-contradicted` | feasibility | a fact in Implementation context the code contradicts, which the auditor could not correct |

The pass is the auditor's order of work (§4.2). The core does not read it: a kind is
blocking or not, whichever pass found it.

**The verdict** is `NOT READY` when any finding has severity `blocking`, and `READY`
otherwise. Nothing else the agent writes changes it. A blocking blind spot counts like any
other blocking finding (D-7).

### 4.1 Named notes

*New in 1.1.0.* Kinds the auditor is given for the first pass, always as `note`. They are
named so that the same blind spot is called the same way from one audit to the next; they
are not a closed list, and the core treats them as any other note (`blocking` on one is an
error, §3).

| Kind | Meaning |
|---|---|
| `combination-uncovered` | a combination of inputs no case row covers that matters, taken from the list the core prints (§5.3), with why it matters |
| `actor-uncovered` | a kind of actor for which no criterion says what it may do |
| `existing-data-unhandled` | rows created before the change need a migration or a backfill the Plan does not mention |
| `term-misused` | a term used differently from how `## Terms` of `BUSINESS_CONTEXT.md` defines it |

*New in 1.2.0.* Kinds the auditor is given for the second pass (§4.2), one or more per
question, always as `note` (D-9):

| Kind | Question | Meaning |
|---|---|---|
| `criterion-vague` | description | a criterion two agents could implement differently and both claim to pass |
| `needs-human` | delegation | a step the Plan leaves to the agent that a person should decide or carry out: a migration of production data, access rights, legal text, prices |
| `criterion-not-verifiable` | discernment | a criterion no test or review could tell passed from failed |
| `failure-unseen` | discernment | a criterion done wrong that nothing would show |
| `privacy-risk` | diligence | personal data the Plan introduces or changes, with no criterion for who sees it, how long it is kept, or where it goes |
| `authorization-unclear` | diligence | a criterion that says what is done and not who may do it, when more than one kind of actor exists (`actor-uncovered` is an actor no criterion speaks of at all) |
| `destructive-operation` | diligence | a deletion, an overwrite or an irreversible change the Plan introduces, with no criterion for what is kept, confirmed or undone |
| `security-risk` | diligence | any other security risk the Plan introduces |

`privacy-risk`, `destructive-operation` and `security-risk` concern only what the Plan
introduces or changes, never code the Plan does not touch: that is the review's.

```
finding: criterion-vague | note | Acceptance criteria | .invar/plans/SHOP-214-cancel/spec.md:34 | AC1: "shows when it was cancelled" names no format or timezone; propose: - AC1: …, then it shows the cancellation time as the order list does.
finding: needs-human | note | Implementation context | database/migrations/2026_03_01_create_orders.php:18 | backfilling `cancelled_at` on existing orders rewrites production rows; a person should decide when and how it runs
finding: criterion-not-verifiable | note | Acceptance criteria | .invar/plans/SHOP-214-cancel/spec.md:36 | AC2: "cancelling is fast" has no threshold, so no test or review can tell pass from fail
finding: failure-unseen | note | Acceptance criteria | app/Jobs/ReleaseStock.php:14 | AC3: stock is released by a queued job, and no criterion says what shows that it never ran
finding: privacy-risk | note | Acceptance criteria | BUSINESS_CONTEXT.md:31 | AC4: the new cancellation e-mail quotes the delivery address, which is personal data
finding: authorization-unclear | note | Acceptance criteria | app/Policies/OrderPolicy.php:9 | AC2: "a user" cancels, and the policy knows the owner and a team admin; propose: - AC2: Given an order, when its owner or a team admin cancels it, …
finding: destructive-operation | note | Acceptance criteria | ticket | AC2: cancelling deletes the order's line items, and no criterion says what is kept
finding: security-risk | note | Acceptance criteria | ticket | AC2 adds a free-text reason shown to other users, and no criterion says it is escaped; propose: - AC5: Given a reason with HTML in it, when another user opens the order, then the reason is shown as text.
```

### 4.2 Two passes, in this order

The auditor works in three passes, and finishes each before it starts the next (D-5, D-9;
two passes before 1.2.0):

1. **Blind spots.** What the Plan does not say and should: the first three kinds of §4,
   the first four named notes of §4.1, and the uncovered combinations the core lists
   (§5.3), of which the auditor reports only those that matter, each with why.
2. **How it could fail** (*new in 1.2.0*). Four questions about what the Plan says:
   description, delegation, discernment and diligence, with the second-pass notes of §4.1.
   At most three notes per question, the most important first, and one finding per
   problem however many criteria it touches. The cap is on this pass only.
3. **Feasibility.** What the Plan says, against the code: the edits of §5.2 and the last six
   kinds of §4.

In every pass the auditor **never edits `## Acceptance criteria`**, a case row or a
transition: what it would add is a proposal in a finding's text (§3.2), and the developer
decides what to pass to the planner. The order is of the auditor's work, not of
`findings.md`: entries may stand in any order, and the report lists them as §7.1 says.

## 5. `invar plan audit begin <TICKET | PATH> [--restart] [--skill]`

The developer's (D-3). `plan guard` denies it to an agent's Bash; `/invar:plan-audit` runs
it in its shell block.

1. Refused, naming why, unless the Plan is a **draft** and passes `plan validate`.
2. Refused when `baseline.md` already exists, unless `--restart` is given: otherwise an
   agent that had edited a section it may not could begin again and move the baseline past
   its own edit.
3. Writes `baseline.md`, and removes any `findings.md` and `report.txt` of the ticket.
4. Prints one line, `plan audit begun: <TICKET>`, and the path of the baseline.

With `--skill`, a refusal is printed on stdout as `error: …` and the exit code is 0, as for
`plan approve --skill`.

### 5.1 What the auditor reads: `invar plan audit input <TICKET | PATH>`

Refused without a baseline. Prints, in this order and nothing else: the Plan as it is now;
the binding context, as `invar context show --binding` prints it, but whole: not refused
above `context.binding_limit`, which is a ceiling for hook output (*new in 1.2.0*, D-9); the invariant ids of
`BUSINESS_CONTEXT.md` with their first lines, when it has ids; the uncovered input
combinations (§5.3), under `=== Uncovered input combinations ===` and a blank line, when
there is any (*new in 1.1.0*); what the auditor may change (§5.2); the path and grammar of
`findings.md` (§3); and the blocking kinds (§4). Nothing from `.invar/decisions/`, and
nothing from the planner's session. The same files print the same bytes.

### 5.2 What the auditor may change

Only a draft, only `## Implementation context` and `## Scope`, and in them only facts with
one right answer in the code, each cited `file:line`: a class, method, route, column,
config key or mechanism named differently in the code, an `INV-<n>`, a path that does not
exist or is misspelled. Never `## Ticket`, `## Intent`, `## Open questions / answers`,
`## Rejected alternatives`, `## Acceptance criteria`, what `## Scope` covers (adding or
removing anything from it), any other section, or the header. Everything else is a finding.

### 5.3 Uncovered input combinations

*New in 1.1.0.* For each case table of the Plan (`plan-header.md` §6.7), the core lists the
combinations of input values that no case row covers. It is computed, never judged (D-6):
which of them matter is the auditor's to say, in a `combination-uncovered` note (§4.1).

**Which tables.** Every case table the Plan's criteria have, criteria in Plan order and the
tables of one criterion in file order. A criterion whose tables break a rule of §6.7 has no
cases (`plan-header.md` D-28), and nothing is listed for it. A table with one input column
lists nothing. A Plan with no case table lists nothing.

**The values of a column.** The **inputs** of a table are its columns other than `case`,
`inv` and the results (`→ <name>`). The values of an input column are the distinct values
of its cells, in the order they first appear in the column, top to bottom. Two values are
one when they compare equal by the rule of `business-context.md` §6.2: trimmed and
case-insensitively. A value is written as it first appears. **An empty cell is not a
value** (`plan-header.md` §6.7): it means the value does not matter to that case. An input
column whose cells are all empty has no value, and is left out of the combinations.

**The combinations.** Every combination of one value per input column that has values, in
nested column order: the first input column varies slowest, the last fastest, each through
its values in the order above. A case row **covers** a combination when each of its input
cells is empty or equal to the combination's value in that column. A combination no row
covers is **uncovered**.

**What the facts tables rule out.** A combination is left out when a facts table of
`BUSINESS_CONTEXT.md` (`business-context.md` §6) rules it out, by the rule of
`plan-header.md` §6.8 applied to the input columns only: the combination shares a column
with the table, by name compared as §6.2 says, and no data row of the table matches it in
every shared column (a facts cell `*` matches any value). It must hold against every table
it shares a column with. Results, `case` and `inv` are not compared. When
`BUSINESS_CONTEXT.md` has a facts table that cannot be read (`business-context.md` §6.4),
or the file cannot be read, nothing is left out, and the list says so (below).

**The form.** One block per table with at least one uncovered combination left, or with
too many combinations to enumerate (below):

```
  <criterion>, table at line <n> (<input>, <input>, …):
    <input>: <value>, <input>: <value>, …
    … and <m> more (<total> uncovered)
```

- `<criterion>` is the criterion's id, `AC2`; `<n>` is the 1-based line of the table's
  header row in `spec.md`; the inputs are the input columns that have values, in table
  order, named as the header writes them.
- Then one line per uncovered combination, in the order above, each input as
  `<input>: <value>`, joined by `, `.
- **At most 50 lines per table.** When more are uncovered, the 50 first are listed, then
  `    … and <m> more (<total> uncovered)`, where `<m>` is `<total>` minus 50 and
  `<total>` counts every uncovered combination of the table that the facts tables leave in.
- **At most 1,000,000 combinations are enumerated per table.** Before it enumerates a
  table, the core multiplies the numbers of values of its input columns that have values.
  When that product exceeds 1,000,000, it enumerates nothing for the table, and its block
  is one line instead of the heading and the combinations:
  `  <criterion>, table at line <n> (<input>, <input>, …): <product> combinations, too
  many to list` (on one line), `<product>` in decimal digits with no separator.
- When the facts tables cannot be read, the list starts with the line
  `  the facts tables of BUSINESS_CONTEXT.md cannot be read, so no combination is left out
  for them` (on one line), before the first block, provided there is a block.

When no table has an uncovered combination, or too many to enumerate, there is **no
list**: `input` prints no part
for it (§5.1), and the report no `uncovered combinations:` line (§7.1). The same Plan and
the same `BUSINESS_CONTEXT.md` give the same bytes.

For the table of `plan-header.md` §6.7, with `status` (`pending`, `shipped`), `paid` (`no`,
`yes`) and `actor` (`owner`, `other team`), eight combinations are possible and four rows
cover four of them:

```
  AC2, table at line 31 (status, paid, actor):
    status: pending, paid: yes, actor: other team
    status: shipped, paid: no, actor: other team
    status: shipped, paid: yes, actor: owner
    status: shipped, paid: yes, actor: other team
```

## 6. Comparing the Plan with its baseline

The Plan now and `baseline.md` are both parsed as Plans. The report is **refused**, naming
each, and restores nothing (`git diff` shows the change, and the developer decides), when:

- the Plan is no longer a draft;
- the header changed, any byte from the opening `---` to the closing one;
- a section was added, removed, renamed or moved, or text outside every section changed;
- a section other than `## Implementation context` and `## Scope` changed.

A section is the text under its `## ` heading, as `plan-header.md` §6 reads it.

## 7. `invar plan audit report <TICKET | PATH>`

Reads `baseline.md`, the Plan now and `findings.md`. Refused without a baseline, without
`findings.md`, with a `findings.md` that is not valid (every error, each with its line), and
in every case of §6. A refusal exits non-zero and writes no `report.txt`.

### 7.1 Output

In this order, each part always present but `uncovered combinations:`:

```
plan audit <TICKET>: <spec path>

changes:
  ## <section>
    -<baseline line>
    +<line now>
      reason: <reason> (<evidence>)
plan validate: <ok, or every problem>
uncovered combinations:
  <the list of §5.3>
blocking findings:
  <kind> (<section>, <evidence>): <text>
notes:
  <kind> (<section>, <evidence>): <text>
body: sha256:<hex>
plan audit <TICKET>: READY
this is an agent's assessment of the Plan, not a check; approving is yours.
```

- **changes:** per changed section, in Plan order, each hunk of the line diff from the
  baseline to now (`-` a line removed, `+` a line added, two-space indentation, no context
  lines), and under each hunk `reason:` with its edit's reason and evidence. `  none` when
  nothing changed.
- **The line diff** is the longest common subsequence of the two sections' lines, removals
  before additions within a hunk; the same input gives the same diff.
- **Pairing (§3):** the edits of a section are paired with its hunks in order. A hunk with
  no edit says `edited without a reason`. An edit with no hunk is listed under the section
  as `reason with no change: …`, and one for a section that did not change as well.
- **plan validate:** `plan validate: ok`, or `plan validate: <n> problem(s)` followed by
  each, as `plan validate` prints them. A Plan the auditor left invalid is reported, not
  refused.
- **uncovered combinations:** the list of §5.3, computed from the Plan now and
  `BUSINESS_CONTEXT.md` as it is, the same bytes `input` prints for them (*new in 1.1.0*).
  The one part that is **not always present**: when there is no list, neither is the
  `uncovered combinations:` line.
- **Findings:** blocking first, then notes, each in file order; `  none` when there are
  none.
- **`body:`** the §4d digest of the canonical body of the Plan now (`plan-header.md` §4.3):
  the same digest an approval of it with no `Acceptance` value would have (§5.3 there).
- **The last two lines,** exactly: `plan audit <TICKET>: READY`, or
  `plan audit <TICKET>: NOT READY — <n> blocking finding(s)`; then
  `this is an agent's assessment of the Plan, not a check; approving is yours.`

`report.txt` holds the same bytes. The exit code is 0 for `READY` and for `NOT READY`: it
is a report, not a gate. Byte-identical for the same baseline, Plan and findings.

### 7.2 What protects the files, and what does not

`plan guard` denies a `Write` or `Edit` of `.invar/out/<TICKET>-audit/baseline.md` and of
`.invar/out/<TICKET>-audit/report.txt`, naming the file and saying that only `findings.md`
is the auditor's; a `Write` or `Edit` of `findings.md` passes. Like every other file the
guard holds, a write through the shell (`cp`, `sed -i`, a heredoc) gets past it: a hook on
`Write|Edit` never sees one. A baseline rewritten that way makes the report, and the line
of §8, compare the Plan with the rewritten text. Nothing closes that here: the audit is
advisory (D-4), and the developer reads the Plan at the gate.

## 8. The line in `plan approve`

When it is about to record an approval, after the acceptance criteria and the invariants
and before the `Acceptance:` line, `plan approve` prints the audit's line. It **computes**
it, with the comparison of §6 and the pairing of §7.1 that `plan audit report` uses, from
`baseline.md`, `findings.md` and the Plan now. It **never reads `report.txt`** (D-4).

First, exactly one of:

```
plan audit: not run
plan audit: findings unreadable
plan audit: READY, for this version of the Plan
plan audit: NOT READY (<n> blocking), for this version of the Plan
plan audit: <READY | NOT READY (<n> blocking)>, but the Plan changed after it
```

- **`not run`:** no `baseline.md`, a `baseline.md` that is not a Plan, or no `findings.md`.
- **`findings unreadable`:** a `findings.md` that is not valid (§3).
- **The verdict** is the report's: `NOT READY` with the number of blocking findings when
  there are any, `READY` otherwise (§4).
- **"This version"** means every change from the baseline to the Plan now is one the
  audit accounts for: the sections are the same, in the same order, text outside every
  section is the same, no section but `## Implementation context` and `## Scope` changed,
  and every hunk of those two has its edit (§7.1). Otherwise **the Plan changed after
  it**: a hunk without a reason is a change the auditor did not explain, so it is one made
  after the audit, or one the auditor would not own up to. The header is not compared here:
  approving writes it.

Then, on a line of its own, for each section other than the two that differs from the
baseline, in Plan order:

```
plan audit: the <section> changed since the audit began
```

and, once, when a section was added, removed, renamed or moved, or text outside every
section changed: `plan audit: the sections changed since the audit began`.

The same lines appear with `--skill`. They refuse nothing.

## 9. Decisions and their reasons

**D-1 — READY is not a check** (1.0.0). An agent's reading of a Plan can be wrong in both
directions, and a word like "valid" or "passed" would let it stand in for the developer's.
So the verdict says what it is, on the line after it, every time: an agent's assessment,
and approving is the developer's. It is computed from the findings alone, so a summary
written by the agent cannot change it, and it gates nothing.

**D-2 — The CLI lists the edits, not the agent** (1.0.0). An agent's account of what it
changed is the agent's word; the diff from the baseline is a fact. The report prints the
diff, refuses any change outside the two sections, and only asks the agent for the reason
of each change, which it pairs by order. A change with no reason shows as one.

**D-3 — The baseline is the whole file, and begin is the developer's** (1.0.0). The header
must not change, so the baseline holds it. `begin` refuses a second time without
`--restart`, and an agent's Bash cannot run it, because a fresh baseline taken after a
forbidden edit would hide that edit from the report. The baseline sits in `.invar/out/`,
where an agent with a shell can still rewrite it. `plan guard` denies a `Write` or `Edit`
of it, and of `report.txt`, so that copying the Plan over the baseline is not one tool call
away (§7.2); a shell write still gets past it. Like the guard elsewhere, this stops the
ordinary case, and the report is advisory.

**D-4 — Advisory, like the review, and computed at the gate** (1.0.0). The developer
reads the Plan at `/invar:approve`; the audit is one more thing to read there, never a
condition. A gate on an agent's judgement would move the decision to the agent. The line
the gate shows is computed again from the baseline, the findings and the Plan now, never
read back from `report.txt`: a file any tool could write would let a hand-written `READY`
stand in for the audit. `report.txt` stays as the developer's copy of the text. "This
version" is therefore what the files can show, that every change since `begin` is one the
audit accounts for, not the moment `report` ran, which an agent could repeat at will. A
section the auditor may not edit that changed since `begin`, the acceptance criteria above
all, gets a line of its own, so that the gate says so even when the report would refuse.

**D-5 — Blind spots first, then feasibility** (1.1.0). The Plans that came back for
re-approval failed on what nobody wrote down, not on a wrong name. A Plan checked against
the code first looks finished, and the question of what it lacks is no longer asked. So
the auditor looks for what is missing before it checks what is there, and finishes that
pass before it starts the other (§4.2). It follows specification review before
implementation (requirements inspection). The order is the auditor's procedure; the core
cannot see it, and does not pretend to: it reads the findings, not when they were found.

**D-6 — Uncovered combinations are computed, never judged** (1.1.0). Which combinations of
a table's inputs no row covers is a fact of the table, the same for every reader, so the
core computes it (§5.3) and prints it where both the auditor and the developer see it. Which
of them matter is a judgement, so it is the auditor's, as a note with its reason, and never
a verdict of the core: most tables leave combinations out on purpose. The facts tables rule
out on input columns only, because a result is what the case predicts, not part of the
combination; a combination the business does not have is not a gap. The list stops at 50 a
table so that a wide table does not bury the findings, and says how many it left out. The
computation stops too: every combination is held against every row, so its cost grows
with the product of the columns' values, about 0.3 s for six columns of ten values, 3 s
for seven and 30 s for eight. Past 1,000,000 combinations the core enumerates nothing
and says how many there are, so that an audit never waits on a table that wide; a table
that wide is one the developer reads by its rules, not by its gaps. A
facts table that cannot be read rules out nothing, and the list says so rather than
refusing: the audit is advisory (D-4), and `plan validate` reports the table.

**D-7 — Three blind spots are blocking** (1.1.0). A missing error path, a missing or
unstated refused transition, and a row that contradicts an invariant each leave the coder
without the answer to a case it will meet, or with the wrong one: the coder then decides,
or the cycle comes back. They join the closed list (§4), and count like any other blocking
finding. An uncovered combination, an actor no criterion covers, data created before the
change and a misused term may be deliberate, or matter little, so they are notes with
names (§4.1). The verdict and the gate line are computed as in 1.0.0.

**D-8 — No new grammar for a blind spot** (1.1.0). The id a finding concerns and a proposed
row or criterion are written in its text, by convention (§3.2), and the core parses
neither. A finding is read by the developer, not by a program; a field for the id would
refuse findings about the Plan as a whole, and a field for the proposal would make the core
judge a row it has no reason to read. A `findings.md` written under 1.0.0 is valid under
1.1.0. The auditor never writes a proposal into the Plan: the criteria are the planner's
proposal and the developer's decision, and an auditor that fills its own gaps would grade
its own work.

**D-9 — How the Plan could fail, and an empty report is correct** (1.2.0). An audit
that sets out to confirm a Plan finds what it expects. The auditor's goal is the other
way round: every way the Plan could fail the agent that implements it or the people who
rely on it. Four questions give that goal its places to look: is each criterion clear
enough to implement without guessing (description), what should not be done by an agent
without a person (delegation), can each criterion be checked and would a wrong result be
seen (discernment), and security, personal data, destructive operations and who may do
what (diligence). They read the Plan as a contract, not against the code, so they come
before feasibility for the reason of D-5. Their kinds are notes: each may be deliberate,
or matter little, and a verdict on them would move a judgement into the gate. The closed
list of §4 does not change. Two limits keep the report one the developer reads: at most
three notes per question, one line per problem, and the diligence kinds only on what the
Plan introduces or changes, since the code the Plan does not touch is the review's. A
search for flaws must not invent them: a finding needs its evidence, and an audit that
finds nothing is a correct result. The binding context reaches the auditor through
`input`, a command it runs, not a hook, so `context.binding_limit`, which exists for
Claude Code's cap on hook output, does not apply to it, as it does not to the planner's.

## 10. Version history

**1.2.0** — how the Plan could fail (#261). A second pass between blind spots and
feasibility (§4.2): four questions, with eight named notes (§4.1): `criterion-vague`,
`needs-human`, `criterion-not-verifiable`, `failure-unseen`, `privacy-risk`,
`authorization-unclear`, `destructive-operation` and `security-risk`; the last three
only on what the Plan introduces or changes. `input` prints the binding context whole,
not refused above `context.binding_limit` (§5.1).
*Why:* the auditor confirmed what the Plan said instead of looking for how it could fail,
and an audit of a project with a large context was refused for a limit that exists for
hook output (D-9).
*Compatibility:* the grammar of `findings.md`, the closed list of §4, the verdict and the
line of §8 are unchanged; every `findings.md` valid under 1.1.x is valid with the same
verdict. `input` prints the same bytes as under 1.1.x for every context within the limit,
and prints instead of refusing above it.

**1.1.1 — Stability rule for Invar 1.0; no rule changes (#207).**

**1.1.0** — blind spots first, then feasibility (#180). The audit has two passes, blind
spots and then feasibility, in that order (§4.2). Three blocking kinds join §4:
`error-path-missing`, `transition-missing` and `row-contradicts-invariant`; four notes are
named (§4.1): `combination-uncovered`, `actor-uncovered`, `existing-data-unhandled` and
`term-misused`. A blind-spot finding's text starts with the id it concerns and may end with
`propose:` (§3.2), unparsed. `plan audit input` and `plan audit report` print the input
combinations no case row covers, per table, computed by the core and filtered by the facts
tables, and not enumerated past 1,000,000 a table (§5.3, §5.1, §7.1).
*Why:* the Plans that came back for re-approval failed on what they did not say, and the
audit only checked what they did (D-5 to D-8).
*Compatibility:* the grammar of `findings.md` is unchanged, and every `findings.md` valid
under 1.0.0 is valid under 1.1.0 with the same verdict; a finding of a new blocking kind
that was a `note` stays a note. `input` and `report` print a new part only for a Plan with
a case table that has an uncovered combination; for every other Plan they print the same
bytes as under 1.0.0. The line of §8 is computed as before.

**1.0.0** — initial version (#167), released in 0.3.0. Amended in place before that
release, after review: `plan guard` denies `Write` and `Edit` of `baseline.md` and
`report.txt` (§2, §7.2, D-3), and the line of §8 is computed from the baseline, the findings and the Plan now instead of read from
`report.txt`, with `findings unreadable`, "this version" as every change accounted for,
and a line for each section changed that the auditor may not edit (D-4).

Released in 0.3.0 as written here. Any later change bumps the version.
