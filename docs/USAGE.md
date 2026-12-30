# Using Invar

This guide walks through one ticket, from the request to the merged PR. It
assumes the plugin is installed and the project is set up
([`INSTALL.md`](INSTALL.md)).

You talk to Claude Code as usual. The main session follows the cycle on its
own: it starts the agents, runs the checks and tells you when it needs you.
**Your steps are the slash commands below.** Every one of them is marked "only
the developer can run it", because each records a decision that is yours.

| Your step | When |
|---|---|
| `/invar:approve <TICKET>` | You have read the Plan and agree with it |
| `/invar:relock <TICKET> <file>…` | The coder says a locked test is wrong, and you agree |
| `/invar:review <TICKET>` | Optional, before the PR |
| `/invar:review <TICKET> --pr <link>` | Optional, after the PR is opened and before approving it: yours or a teammate's |
| `/invar:comments <TICKET>` | The PR has review comments: which of them enter the ticket |
| `/invar:log <TICKET>`, then `/invar:log-approve <TICKET>` | Optional, if the cycle is worth a decision entry; required, as `revised`, for review comments you take in |
| `/invar:done <TICKET>` | The PR review is over |

Every slash command and CLI command, with its flags and what it reads and writes,
is in the [command reference](COMMANDS.md).

One ticket, from the request to the close, and who acts at each step:

<!-- --8<-- [start:cycle] -->
```mermaid
flowchart TD
    Ticket([Ticket]) --> Plan[planner<br/>reads the ticket, the context and the code<br/>asks questions, writes a draft Plan]
    Plan --> Validate[CLI · plan validate<br/>checks the Plan's form when the planner stops]
    Validate -- problems --> Plan
    Validate -- valid --> Approve{{developer · /invar:approve<br/>reads the criteria and approves<br/>the CLI freezes the Plan with a checksum}}
    Approve -- "changes wanted" --> Plan
    Approve -- "Acceptance: required" --> Write[test-writer<br/>writes a test per criterion]
    Write --> Lock[CLI · acceptance lock<br/>every test fails first, then is locked]
    Lock --> Check
    Approve -- "Acceptance: skipped" --> Check[CLI · plan check<br/>the Plan is approved and unchanged]
    Check --> Code[coder<br/>implements inside the Plan's Scope]
    Code --> Run[CLI · acceptance run<br/>the locked tests pass, if there are any]
    Run -- red --> Code
    Run -- green --> Review[reviewer, optional · /invar:review<br/>each criterion met or not, with file and line]
    Review --> PR[developer<br/>opens the PR, the team reviews it]
    PR --> PRReview[reviewer, optional · /invar:review --pr<br/>the PR at its head, posted on it only if you say so]
    PRReview --> Done{{developer · /invar:done}}
    PR --> Done
    Done --> Close[CLI · done<br/>checks the Plan and the locks once more<br/>deletes the Plan in the same PR]
    Close --> Merged([Merged])

    classDef developer fill:#fde2b8,stroke:#b26a00,color:#1a1a1a
    classDef agent fill:#cfe3ff,stroke:#2f6db5,color:#1a1a1a
    classDef cli fill:#d8f0d2,stroke:#3d8a2f,color:#1a1a1a
    class Approve,PR,Done developer
    class Plan,Write,Code,Review,PRReview agent
    class Validate,Lock,Check,Run,Close cli
```

Orange is you, blue an agent, green a deterministic check by the `invar` CLI. Every
branch of it (a `BLOCKED` coder, a test you unlock, review comments, the audit) is in
[`DESIGN.md` §4](DESIGN.md#4-the-cycle-in-detail).

<!-- --8<-- [end:cycle] -->

![A full cycle on a real ticket: questions, the approved Plan, the coder, and a review of every acceptance criterion and business rule.](media/full-cycle.gif)

---

## Before the first ticket

Fill in the two context files at the project root. Invar never writes their
content.

- **`AI_CONTEXT.md`**: how the project is built. Layers and boundaries,
  naming, module boundaries, and **how tests are written** (framework, where
  they live, the database they use, what may be faked). The coder and the
  test-writer read it.
- **`BUSINESS_CONTEXT.md`**: the words the business uses (*Terms*), the rules
  the application must never break (*Invariants*), and the values that differ
  per region, tenant or customer (*Regional / parameterized facts*). The
  planner reads it, and turns what a ticket touches into the Plan. The coder
  never reads it directly.

Under *Terms*, write the business's own words, one line each, such as
`- Available balance: what a customer can spend now, after holds.` Use them in
the invariants, and the planner uses them in every Plan. Leave the heading
empty if you don't need it.

Under *Invariants*, give each rule an id, so the gate can show which ones a Plan
leaves out:

```markdown
## Invariants (always true, no exceptions)

- INV-1: a paid order is never deleted; it is cancelled through the refund flow.
- INV-3: every query on team data is scoped to the current team by the
  `BelongsToTeam` global scope.
```

An id is `INV-` and a number, then a colon, at the start of each item. Numbers
are names, like ADR numbers: never reuse one for another rule, and leave the
number of a removed invariant unused, since a Plan or a PR may cite it. Gaps and
any order are fine. Number all of them or none: `invar plan validate` refuses a
list where some have ids and some don't, as well as a duplicate or a malformed id
(`INV-0`, `inv-1`). Without ids everything works as before, and `plan approve`
warns once that it cannot show which invariants a Plan leaves out. The full rule
is in [`contracts/formats/business-context.md`](../contracts/formats/business-context.md).

Under *Regional / parameterized facts*, write a fact that differs by region or
setting as a table, so a Plan can be checked against it:

```markdown
## Regional / parameterized facts

| country | provider | cutoff |
|---------|----------|--------|
| DE      | Stripe   | 18:00  |
| RS      | Paypal   | 16:00  |
| *       | Manual   | 12:00  |
```

Each row is a combination that holds, and `*` matches any value. When a case
table in a Plan has a column with the same name (`country`, or a result
`→ provider`), every row of it must be a combination the facts table has.
Names and values are compared without surrounding spaces and ignoring case, so
`Stripe` and `stripe` are one value. A row that is not a combination the table
has is a warning, not an error: `plan validate` and the gate name it, and you
decide whether the row or the table is wrong. A table with a row missing a cell,
an empty or repeated column name, or no `|---|` line under its header is an
error. Prose in the section is not checked, and you may write several tables.

Keep both short. They are loaded into every session, and anything over the
limit (`context.binding_limit`, 9000 characters by default) is refused. The planner
and the plan-auditor read them through a command instead, whole.

## Is a ticket a job for the cycle?

Use it when the change touches business logic, permissions, money, state
transitions, stored data, or anything a user can observe, and when "done" has
to be agreed before the work starts. Skip it for a typo, a copy change, a
dependency bump or a one-line fix with an obvious outcome. The main session
decides this and says so in one line ("Skipping the invar cycle: …"). If you
disagree, say so.

Some teams also run checks in CI that look at this decision; see
[Optional: CI checks (early)](#optional-ci-checks-early).

## 1. Plan

Give Claude Code the ticket id and its text:

> SHOP-214: Customers can cancel their own unpaid orders from the order page.
> Cancelling releases the reserved stock.

The **planner** agent reads the ticket, the context files, the decision log
and the code, and either asks questions or writes a Plan:

```
.invar/plans/SHOP-214-cancel-unpaid-order/spec.md
```

**The planner assumes nothing.** A point is settled only when the ticket, a
context file, the decision log or the code says it; anything else is a question
for you. What the code already answers is never asked. A question about a
regional or per-tenant value (a currency, a deadline, a tax rule) is always
asked, because the right answer is not in the code.

Questions come to you as they are, at most five a round, the most important
first. When more are open, the next round comes after your answers, until none
is left; no Plan is written while one is open. A question lists the options the
planner sees, with none marked as recommended, so you choose rather than accept:

```
QUESTIONS
Round 1; about 2 more after these.
1. Can a customer cancel an unpaid order whose payment is pending at the provider? Options: refused · cancelled, and the payment voided.
   Once for all tickets: BUSINESS_CONTEXT.md, "- An order whose payment is pending at the provider {is never cancelled / is cancelled, and its payment voided}." (the team writes it; I never do)
2. Who else may cancel an unpaid order? Options: no one · a team admin of the same account · support staff.
```

Answer in a word, or with something that is not on the list. A **once for all
tickets** line marks a question that will come back on other tickets: once your
team adds that line to `BUSINESS_CONTEXT.md` or `AI_CONTEXT.md`, the planner
reads it and stops asking. For a choice tied to the module's history rather than
a rule, it proposes `/invar:log` instead, an entry you draft and record with
`/invar:log-approve`. The planner writes neither file and never runs `/invar:log`.

You may leave a choice to the planner on purpose ("you decide", "either"). It
chooses, and the Plan says so: `A: left to the planner: <the choice>, because
<one reason>`, and the summary counts these. Read those lines at the gate.

In the Plan, `## Open questions / answers` holds every question and your answer,
then the points settled without asking that could have gone either way, each
answer starting with its source, so you see what was not asked and why:

```
- Q: Who may cancel? A: settled by the code (app/Policies/OrderPolicy.php:9): the owner only.
- Q: Which currency? A: stated in the ticket: EUR.
```

The planner's summary ends with a line such as `Questions: 6 asked in 2 rounds;
3 settled by the ticket, the context, the log or the code; 1 left to the
planner.`

**A ticket too large for one cycle.** Before it asks or writes anything, the
planner works out what the ticket changes. If it holds several things that could
each be built and reviewed on their own (a migration with a backfill, a feature
on top of it, and a screen reworked, say), it writes no Plan and tells you why:

```
SPLIT
Why: three independent changes: …
```

Smaller tickets are easier to approve, to implement without guessing, and to
review. Whether to split is your decision, since how tickets are tracked differs
from team to team. Answer one of two ways:

- *"Propose the split."* The planner lists the tasks in the order they depend
  on each other, each with a title and a ticket description you can paste into
  your tracker. Create the tickets there, by hand or through your tracker's MCP,
  and start each one as a ticket of its own. Invar never creates a ticket or
  gives one an id. A last `Strategy:` line says how the tasks are cut, by layer
  or in vertical slices (each one delivering a behavior a user can see), and
  why. When the other cut fits the ticket too, it is sketched there and you
  choose:

  ```
  Strategy: by layer (API first, then the screen): the API is large and can be
  reviewed alone. A vertical split is possible too: (1) add and list gift cards
  end to end, (2) redeem one at checkout end to end. Which do you prefer?
  ```

  When only one cut makes sense (a backfill the feature needs first), the line
  says so and asks nothing. If your team always cuts one way, say so in
  `AI_CONTEXT.md`, and the planner follows it.
- *"Plan it as one."* The planner writes one Plan, and does not raise the split
  again for this ticket.

![A real run: the planner answers SPLIT with its reasons, proposes two tickets on request, and the main session creates them in GitHub and closes the original once the developer agrees.](media/split.gif)

**Read the Plan, the acceptance criteria above all.** They are what the code
will be held to:

```markdown
## Acceptance criteria
- AC1: Given a pending, unpaid order of mine, when I cancel it, then its status
  is `cancelled` and its reserved stock is available for sale again.
- AC2: Given a paid order of mine, when I try to cancel it, then the request is
  refused with 403 and the order is unchanged.
- AC3: Given an order that belongs to another team, when I send a cancel request
  with its id, then the response is 404 and the order is unchanged.
```

When a criterion depends on several inputs, the planner writes its cases as a
table, and when the ticket changes a status, it draws the states, the refused
transitions included:

````markdown
- AC2: Given an order, when someone cancels it, then the response and the
  stock depend on the order's state and on who asks:

  | case | status  | paid | actor      | → response | → stock   |
  |------|---------|------|------------|------------|-----------|
  | R1   | pending | no   | owner      | 200        | released  |
  | R2   | pending | yes  | owner      | 403        | unchanged |
  | R3   | pending | no   | other team | 404        | unchanged |

- AC3: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  stateDiagram-v2
      pending --> cancelled: T1 cancel, unpaid
      pending --> pending: T2 cancel refused, paid
      shipped --> shipped: T3 cancel refused
  ```
````

A column whose header starts with `→` is a result; the others after `case` are
inputs. Each row and each labelled arrow has an id, and the tests and the review
refer to a case as `AC2.R3` and to a transition as `AC3.T2`. Read the table for a
missing row and the diagram for a missing arrow: that is what prose hides.
`plan validate` checks the form (ids `R1`, `R2`, … and `T1`, `T2`, … in order
without gaps, one cell per column, a `case` column, at least one input and one
result, a `T<n>` on every labelled transition), never whether a row is right.
Only a transition written as `A --> B: T1 …` in a `stateDiagram-v2`, or
`A -->|T1 …| B` in a `flowchart` (a node may have a shape, `A[Pending]`), counts.
A line labelled `T<n>` in any other form is refused rather than lost, in either
diagram type, and so is a state-diagram arrow with no label, except one from or to
`[*]`; other mermaid lines, a flowchart's unlabelled edges included, are ignored. A
criterion with neither is fine.

Want something changed? Say so, and the planner revises the draft. Nobody
else edits it, except the auditor below, which you start yourself.

### Optional: audit the Plan against the code

A Plan can be well-formed and still wrong: a column that does not exist, a path
with a typo, a criterion that cannot pass. More often, it is incomplete: it says
nothing about a second submit, a refused transition, or an admin. `plan validate`
checks the form, not the facts, and not what is missing. Before you approve, you
can have another agent read the draft against the code:

```
/invar:plan-audit SHOP-214
```

In the VS Code extension, a draft Plan with no problems has an **Audit** button, in
the Plans view and in its preview. It types the same command into Claude Code, and
does not send it. An approved Plan, one changed after approval, and a draft that
`plan validate` refuses have no button: the audit would refuse them.

It is worth it for a Plan that names a lot of code you have not read lately, or
touches several invariants. It is never required: nothing waits for it.

The **plan-auditor** does not set out to confirm that the Plan is valid. It looks for
every way the Plan could fail the agent that implements it, or the people who rely on
it. **An audit that finds nothing is a correct result**: it does not invent findings to
fill the report, and every finding cites its evidence, a `file:line` or the ticket.

It runs on `opus`, as the planner does. What keeps it independent of the planner is
its own context: it sees the Plan, the code and the binding context, the whole of it
whatever `context.binding_limit` says, and never the planner's session or the decision
log. It works in three passes, in this order:

1. **Blind spots**: what the Plan does not say and should. These findings block:
   an error path the ticket implies with no criterion or case (a validation error,
   not found, a conflict, a double submit, idempotency); a state with no way out,
   or a refused transition the Plan does not state; a case row whose expected
   result contradicts an invariant. These are notes: a combination of inputs no
   row covers that matters, a kind of actor no criterion covers, existing rows that
   need a migration or a backfill, a term used differently from `## Terms`.
2. **How it could fail**: four questions about what the Plan says. All its findings
   are notes, at most three per question, the most important first:
   - *Description*: is each criterion clear enough to implement without guessing?
     (`criterion-vague`)
   - *Delegation*: what should not be done by an agent without a person, such as a
     migration of production data, access rights, legal text or prices?
     (`needs-human`)
   - *Discernment*: can each criterion be checked, and would a wrong result be seen?
     (`criterion-not-verifiable`, `failure-unseen`)
   - *Diligence*: personal data, who may do what, destructive operations, security
     (`privacy-risk`, `authorization-unclear`, `destructive-operation`,
     `security-risk`). These concern only what the Plan introduces or changes: the
     code it does not touch is the review's.
3. **Feasibility**: what the Plan says, against the code. This is the pass that
   corrects facts and reports criteria that cannot pass (below).

The order is on purpose: a Plan checked against the code first looks finished,
and nobody asks what it lacks. A blind-spot finding starts with the id it
concerns (`AC2`, `AC2.R3`, `AC3.T1`) and may end with a proposed row or criterion
after `propose:`. The auditor never adds the row itself. If you want it, ask the
planner, as for any change.

It may change the draft in two sections only, and only facts with one right
answer in the code, each with the `file:line` it read:

- *Implementation context*: a class, method, route, column, config key or
  mechanism named differently in the code, or a wrong `INV-<n>`;
- *Scope*: a path that does not exist or is misspelled.

It never changes the ticket, the intent, the answers, the rejected alternatives,
the acceptance criteria, what Scope covers, or the header. Everything else it
reports as a finding: a criterion that cannot pass, two that contradict, a sentence
of the ticket no criterion covers, a criterion with no ground in the ticket, an
invariant the ticket plainly touches that the Plan does not name, a fact it could
not correct.

Then Invar prints the report. Invar computes it; the agent does not write it. Each
change is shown as a diff against the Plan as it was when the audit began, with the
auditor's reason under it. After that come the result of `plan validate`, the
uncovered combinations, the findings, and one last line:

```
uncovered combinations:
  AC2, table at line 31 (status, paid, actor):
    status: pending, paid: yes, actor: other team
    status: shipped, paid: no, actor: other team
blocking findings:
  error-path-missing (Acceptance criteria, ticket): AC2: nothing says what a second cancel returns; propose: …
  ...
plan audit SHOP-214: NOT READY — 2 blocking finding(s)
this is an agent's assessment of the Plan, not a check; approving is yours.
```

**Uncovered combinations** are listed only for a Plan with case tables. For each
table with two input columns or more, Invar takes the values each input column
already has and lists the combinations no row covers. An empty cell means "any
value", so it covers them all. Combinations the facts tables of
`BUSINESS_CONTEXT.md` rule out are left out, and so is anything past 50 per table,
which is counted instead. A table with more than 1,000,000 combinations is not
enumerated at all: it gets one line with the number, `… too many to list`. The list is computed, not judged: most tables leave
combinations out on purpose. The auditor sees the same list and reports as a note
only the ones that matter, saying why.

`READY` means only that the auditor reported no blocking finding. **It is not a
check**, and a `NOT READY` blocks nothing. The audit's baseline and report, in
`.invar/out/SHOP-214-audit/`, are written only by these commands: an agent's `Write`
or `Edit` of them is refused, and only `findings.md` there is the auditor's. A
write through the shell still gets past that, as with every guarded file. If the auditor changed anything outside
the two sections, there is no report: it names the change and restores nothing,
and `git diff` shows it. What to keep is up to you. To have the draft revised
because of a finding, ask the planner, as for any change. To audit again after a
revision, run `/invar:plan-audit SHOP-214 --restart`.

## 2. Approve

```
/invar:approve SHOP-214
```

This prints the criteria once more, records your name, the date and a
checksum of the Plan, and starts the next phase at once. A table or a diagram is
printed as one line per case or transition, so you can read every one in a
terminal:

```
  - AC2: Given an order, when someone cancels it, then the response and the
    stock depend on the order's state and on who asks:

    R1  status: pending, paid: no, actor: owner  →  response: 200, stock: released
    R2  status: pending, paid: yes, actor: owner  →  response: 403, stock: unchanged
    R3  status: pending, paid: no, actor: other team  →  response: 404, stock: unchanged

  - AC3: Given an order of mine, when I cancel it, then its status changes only
    as drawn:

    T1  pending → cancelled: cancel, unpaid
    T2  pending → pending: cancel refused, paid
    T3  shipped → shipped: cancel refused
    stateDiagram-v2
```

After a diagram's transitions come its other lines as written (the type line,
notes, unlabelled edges), so nothing you approve is hidden. The Plan keeps tables
and diagrams as written, and the PR description shows them rendered.

When your invariants have ids, it lists every one of them after the criteria:

```
Invariants in BUSINESS_CONTEXT.md:
  INV-1  NOT NAMED in this Plan         - a paid order is never deleted; it is cancelled…
  INV-3  named, covered by AC1, AC2.R3  - every query on team data is scoped to the curr…

1 invariant is not named: approving says none of them applies to this ticket.
```

Read the `NOT NAMED` lines. Approving says that none of those invariants applies
to this ticket. If one does, don't approve: tell the planner, which names it in
the Plan's *Implementation context* and gives it a criterion that cites it
(`- AC3 (INV-3): Given …`), or a case row that cites it in an `inv` column.
`AC2.R3` is such a row: the one case of `AC2` that fails if `INV-3` is broken.
`plan validate` already makes sure that every invariant the Plan names is cited
by a criterion or a row.

When a case row is a combination your facts tables don't have, the gate names
it next:

```
Case rows against the facts tables in BUSINESS_CONTEXT.md:
  .invar/plans/SHOP-214-pay-order/spec.md:31: warning: `AC2.R3` has `country: RS`, `provider: Stripe`, a combination the facts table at BUSINESS_CONTEXT.md:24 does not have

1 case row is a combination the facts tables do not have: approving keeps it as written.
```

Either the row is wrong, and the planner corrects it, or the table is out of
date, because the ticket brings a new country or provider, and you update
`BUSINESS_CONTEXT.md` yourself. Approving keeps the row as it is.

Then comes a line about the [audit](#optional-audit-the-plan-against-the-code),
worked out again from the audit's files rather than read from the report:
`plan audit: READY, for this version of the Plan`, with `NOT READY (2 blocking)` in
place of `READY` when the auditor reported blocking findings. It says `…, but the
Plan changed after it` when the Plan has a change since the audit began that the
auditor did not explain, `plan audit: not run` when there is no audit, and `plan
audit: findings unreadable` when the auditor's findings are malformed. If a section
the auditor may not touch changed since the audit began, a line of its own names it:

```
plan audit: the Acceptance criteria changed since the audit began
```

Nothing here refuses anything, and the decision is yours either way.

Approving also records whether this ticket gets **locked acceptance tests**:

| You run | Acceptance tests |
|---|---|
| `/invar:approve SHOP-214` | as `invar.yaml` says (`acceptance.required`: `true` in a project `invar init` set up with a test command; no section, as after `invar init --no-acceptance`, means no) |
| `/invar:approve SHOP-214 --acceptance` | yes |
| `/invar:approve SHOP-214 --no-acceptance` | no: the coder writes its own tests, unlocked |
| `/invar:approve SHOP-214 --no-start` | records the approval, and starts nothing yet |

Turning them off for the whole project: [Turning acceptance tests
off](INSTALL.md#turning-acceptance-tests-off).

Two more choices, both off unless you ask for them:

- **Commit the approval.** `--commit "<message>"` commits the Plan, alone, right
  after it is approved; `approval.commit: true` in `invar.yaml` does it every
  time, as `Approve plan SHOP-214`, and `--no-commit` skips it once. Anything
  else you staged stays staged. Your hooks and commit signing apply, and nothing
  is pushed.
- **Sign the approval.** With `approval.signed: true` in `invar.yaml`, the
  approval is signed with your SSH signing key, the one git uses for signed
  commits, and the signature is written next to the Plan as `approval.sig`. If
  the key asks for a touch, a passphrase or a confirmation, it asks after the
  criteria are printed; answer it within 90 seconds. If git has no SSH signing
  key, or the key does not sign, nothing is approved and the reason is printed.
  CI checks the signatures with `invar approval verify`. Setting it up, and
  what it proves and does not prove, is in
  [INSTALL.md](INSTALL.md#signed-approvals).

From now on the Plan is frozen. If anyone changes it, even by one character,
`invar plan check` refuses and no agent starts. No agent edits an approved
Plan, and none can approve a draft by writing the approval fields into it: the
hook refuses both. To change an approved Plan, either:

- record a `failed` entry (`/invar:log SHOP-214`, then
  `/invar:log-approve SHOP-214`). The Plan goes back to draft with its
  approval cleared; ask the planner to revise it, then approve it with
  `/invar:approve SHOP-214`, as any draft; or
- edit the Plan yourself, then approve it again with
  `/invar:approve SHOP-214 --reapprove`.

A Plan is always in one of the four states `invar plan check` tells apart, and these
commands move it between them:

```mermaid
stateDiagram-v2
    state "changed after approval" as changed
    state "approved without its values" as unrecorded

    [*] --> draft: the planner writes spec.md
    draft --> draft: the planner revises it
    draft --> approved: plan approve
    draft --> unrecorded: Status approved written by hand
    approved --> changed: any edit of the body or of Acceptance
    changed --> approved: plan approve --reapprove
    unrecorded --> approved: plan approve --reapprove
    approved --> draft: decision approve of a failed or revised entry
    changed --> draft: decision approve of a failed or revised entry
    approved --> [*]: done deletes the Plan
```

The arrows name the CLI commands. You run them as `/invar:approve` (with
`--reapprove`), `/invar:log-approve` and `/invar:done`; a state diagram's label
cannot hold a colon. Only `approved` passes `plan check`, so only an approved Plan reaches the test-writer,
the coder or `/invar:done`. A Plan changed after approval, or one whose approval values
no `plan approve` wrote, is refused until you approve it again. `failed` and `revised`
are kinds of decision entry, not states: recording either returns the Plan to draft
with its approval cleared. `/invar:done` leaves no state behind: the Plan is deleted,
and the locked tests and the decision log remain.
The same lifecycle, with the agents around it, is in
[`DESIGN.md` §7](DESIGN.md#lifecycle).

## 3. The acceptance tests are locked

*Only when the approval says `required`.*

The **test-writer** agent turns each criterion into a test that reaches the
behavior from outside, as a user or client would (for Laravel, a Pest or
PHPUnit feature test over HTTP, against the real database). Every test names
its criterion (`AC2`), and the file starts with a lock line. A criterion with a
case table or a state diagram gets a test **per case and per transition**,
each naming its id: `it('AC2.R3: refuses a paid order')`, or
`test_ac2_r3_refuses_a_paid_order`. A test that names only `AC2` on such a
criterion is refused, and so is one naming a case the Plan does not have.
`invar acceptance spec SHOP-214` lists every id a test must name.

A locked test goes **through a boundary a client of your application uses**: an
HTTP route, a console command, a queued job or event entry point, or a public
service the Plan names in Implementation context as
`- Boundary: OrderCancellation::cancel(Order, User)`. A test that calls a class
or method below it would tie the coder to a design the test-writer invented;
unit tests stay the coder's own and are never locked. Invar does not read test
code, so it cannot check this: the review reports a test below the boundary.
When your behavior has no route, command, job or event, check at the gate that
the Plan names its boundary, or add one yourself before approving.

```php
<?php
// invar-lock: SHOP-214
```

Then `invar acceptance lock SHOP-214` runs them. It locks the files only if:

- every criterion has a test, and every case and transition of one that has
  them
- every test **fails on an assertion**, before the code exists. A test that
  passes already checks nothing, and a test that crashes on a missing class
  is not red for the right reason.

Locking writes a digest into the line, and the ids the file's tests cover,
its cases and transitions where the criterion has them:

```php
// invar-lock: SHOP-214 sha256:9c1e4f… ac=AC1,AC2.R1,AC2.R2,AC3.T1
```

From then on nobody changes the file: the coder may not, the test-writer may
not, and `plan check`, `done` and CI notice if it happens. The digest covers
the `ac=` list too, so taking a criterion off the line is a change like any
other. CI uses the list to check that every one of those ids ran. A file
locked before cases were recorded keeps its list of criteria, and a test of a
case counts for its criterion, with a note, until the file is locked again.

The test-writer answers `LOCKED`, and the main session confirms it with
`invar acceptance verify SHOP-214` before the coder starts. If it answers
`BLOCKED`, you get the reason and nothing else starts. Typical reasons: no
factory for a model, no test database, or behavior that already exists, so a
test cannot fail. Fix the cause and ask to go on. Or, if this ticket should go
without tests, run `/invar:approve SHOP-214 --reapprove --no-acceptance` and
remove any file it left behind with a pending `invar-lock:` line.

## 4. Code

The **coder** agent gets only the ticket id. It reads the approved Plan and
`AI_CONTEXT.md`, implements inside the Plan's Scope, makes the locked tests
pass, and runs your project's own checks. It answers in one of three ways:

- **`DONE`** with a short summary. With acceptance tests, the coder has run
  `invar acceptance run SHOP-214` first, and the main session runs it again
  before anything else. It runs the ticket's locked tests, and only them, and
  says per criterion, or per case and transition of one that has them, whether
  they pass:

  ```
  AC1: passed
  AC2.R1: passed
  AC2.R2: not passed
    tests/Acceptance/CancelOrderTest.php: `it AC2.R2: refuses a paid order` (AC2.R2): failure: Failed asserting that 200 is identical to 403.
  acceptance: red SHOP-214
  ```

  On `acceptance: green SHOP-214`, go to step 5. On `red`, you see what did not
  pass, and the main session offers to start the coder again with it; it offers
  no commit, review or `/invar:done` until the tests are green. A skipped test
  is not green, and neither is one that passed only on a retry. This run is
  feedback in your session. `invar done --results` makes the same check before it
  closes the cycle, and CI can repeat it if your team runs the optional checks
  ([Verify the locks in CI](INSTALL.md#verify-the-locks-in-ci)).
- **`BLOCKED <reason>`**: the Plan cannot be implemented as approved (two
  criteria contradict each other, something it depends on does not exist).
  It never softens a criterion to get past it. You decide what follows: often
  `/invar:log` with a `failed` entry, which returns the Plan to draft for the
  planner to revise.
- **`BLOCKED-TEST <file> <AC> <reason>`**: a locked test asserts something its
  criterion does not say. The coder changes nothing. **You** decide whether the
  test is wrong:

  ```
  /invar:relock SHOP-214 tests/Acceptance/CancelOrderTest.php
  ```

  This unlocks the file. The test-writer fixes it and locks it again (the red
  check is skipped for that file only, and the output says so), and the coder
  starts again. At most two rounds per ticket. A third is refused: two
  corrections of the same tests mean the criteria are not what you meant, and
  the cycle should end as `failed`.

## 5. Review, PR, decision entry, close

After `DONE`, and with acceptance tests only after `acceptance: green`, the
main session offers each step once:

1. **Commit** the change.
2. **`/invar:review SHOP-214`** (optional, advisory). A reviewer agent reports,
   per criterion, whether the code meets it. Per locked test, it says whether
   the test `asserts` its criterion or is `weaker` or `unrelated`, with
   `file:line`, and a locked test that calls a class directly instead of going
   through the boundary. A criterion with a case table or a diagram gets that
   verdict per case and transition (`AC2.R3`, `AC4.T1`). It also reports changes
   to shared test code (factories, seeders) that a locked test depends on, every
   other test the branch added, changed or deleted, invariants the change
   appears to break, conventions stated in `AI_CONTEXT.md` it appears to break
   (each quoted, with `file:line`), and changes outside Scope. It never blocks
   anything.

   **Every changed test.** The locked tests are protected on disk; the coder's
   own tests are protected only by this review. Each test the branch touched is
   judged against the Plan, with `file:line`: `strengthened`, `neutral`,
   `weakened` (an assertion removed or loosened, an expected value changed to
   match the code, a case of a test deleted, a test skipped) or `removed` (a
   whole test or test file deleted). An added test is judged against the Plan
   alone. Tell the review which files are tests in `invar.yaml`:

   ```yaml
   review:
     test_paths: ["tests/"]
   ```

   It takes globs, like `cycle.required_paths`. Without it, the reviewer picks
   the test files from the diff itself and says which ones it took. The files
   locked for the ticket are judged once, as locked tests; another ticket's
   locked test changed through `## Acceptance tests to change` is judged here,
   and also asked whether it still holds the invariants it held.
3. **The PR description**: `invar pr-body SHOP-214 --as-configured` renders the
   Plan, including whether the ticket has acceptance tests and which files are
   locked, to `.invar/out/SHOP-214-pr.md` by default. With `done.pr_body: print`
   in `invar.yaml` it is printed in the session instead, and with `off` it is not
   rendered: see [The PR description](INSTALL.md#the-pr-description). Without
   the flag, `invar pr-body SHOP-214` prints it and `--out <file>` writes it
   where you say.
4. **Push and review the PR** as you always do. `/invar:review SHOP-214 --pr <link>`
   reviews the PR itself, at its head commit, and posts the report on it only if you
   say so: see [Reviewing a pull request](#reviewing-a-pull-request). Review comments
   that should change the code enter the ticket through the Plan: see
   [Review comments on the pull request](#review-comments-on-the-pull-request).
5. **`/invar:log SHOP-214`** (optional) drafts a decision entry next to the
   Plan: what was built, a deviation, a lesson for the next Plan. Read it,
   edit it, and record it with **`/invar:log-approve SHOP-214`**. The planner
   reads the log on later tickets.
6. **`/invar:done SHOP-214`** when the PR review is over. It checks the Plan
   and the locks once more, deletes the Plan and commits the deletion, as
   `Remove plan SHOP-214`; push it, so it leaves in the same PR as the code. The
   commit holds nothing else: what you staged stays staged. Your hooks and commit
   signing apply, and if a hook adds files to the commit, a warning names them.
   `--commit "<message>"` sets the message once, `done.commit_message` in
   `invar.yaml` for every cycle. To only stage the deletion, use `--no-commit`, or
   `done.commit: false` for every cycle. During a merge, rebase, cherry-pick or
   revert it refuses and deletes nothing: finish that first. CI can run
   `invar done -c` instead (see [`INSTALL.md`](INSTALL.md)); without `-c`,
   `--commit` or `done.commit: true`, `invar done` in a terminal or CI only stages.

## Reviewing a pull request

`/invar:review SHOP-214 --pr https://github.com/example/shop/pull/88` runs the same
reviewer on a pull request instead of your working tree: yours, after you pushed, or a
teammate's, before you approve it. Run it after the PR is opened and before
`/invar:done`, which removes the Plan the review needs.

- **Your branch is not touched.** The PR's head and base are fetched to
  `refs/invar/review/88/`, and `invar review-pr worktree` checks out the head in a
  worktree under `.git/invar/review/`, detached, with no git hook and no Git LFS filter
  run and without `.invar/decisions/`. It is removed when the reviewer answers, whatever
  happened, and the refs once the review is posted or declined; a run that was interrupted is cleaned up by the next review of the same PR,
  or by `invar review-pr remove --all`.
- **The PR's Plan.** The ticket is the one you give, or the one Plan at the PR's head,
  never your own working tree's: the PR may be a teammate's. A draft Plan, or one
  changed after approval, is refused as always, and a head without a Plan is one after
  `/invar:done`.
- **The PR's base, and the base's rules.** The diff starts where the PR left its own
  base branch, a release branch included. `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md` and
  `invar.yaml` are read as they are at the base, so a PR cannot loosen the rules it is
  judged by; the review input notes each one the PR changes.
- **Nothing of the PR runs.** The reviewer reads the worktree only, treats its text as
  data, and runs no install, build or test.

The report is shown to you first. Then you are asked once whether to post it on the PR,
from your GitHub account. **Nothing is posted unless you say yes.** On yes, if the PR has
new commits since the review, you are told, and asked again: posted anyway, it stays at
the commit it reviewed, and GitHub shows it as outdated.

It is posted as **one review, as a comment**: never an approval or a request for
changes, which are a person's. Its body starts with a line saying it is invar's advisory,
automated reviewer, with the Plan's checksum, the commit and the base, then names what
was met. Each finding on a line of the PR's diff is an inline comment on that line; the
other findings (a criterion that is `unclear`, a change outside Scope, a line the diff
does not show) are in the body. `invar review-pr payload` builds it from the report, so
the review says exactly what the reviewer said.

**Taking the findings in.** `/invar:comments SHOP-214` reads the posted review like any
other: each inline finding is a thread of its own, set against the Plan and classed on
its own, shown as *invar reviewer (posted by @you)*. You choose which enter the ticket,
as with a person's comment.

## Review comments on the pull request

A review comment arrives days after the code was written. Implemented in a chat, it
changes what the code does without the Plan, the gate, the locked tests or the review
knowing. With Invar, a comment changes the code only by changing the Plan, through the
same gate as the first time. The approved Plan is still on the branch while the PR is in
review, so this works until `/invar:done`.

```mermaid
flowchart TD
    Comments([Review comments on the PR]) --> Gather[main session · /invar:comments<br/>sets each comment against the approved Plan<br/>changes nothing]
    Gather --> Choose{{developer<br/>chooses which comments enter the ticket}}
    Choose -- "beyond the ticket" --> NewTicket([a ticket description<br/>for your tracker])
    Choose -- "already addressed or not accurate" --> Reply[a reply, drafted<br/>posted only once you approve its text]
    Choose -- "enter the ticket" --> Draft[main session · /invar:log<br/>drafts the entry, with the comments' links]
    Draft --> Record{{developer · /invar:log-approve<br/>records it}}
    Record --> Entry[(decision entry of kind revised<br/>in .invar/decisions/)]
    Record --> ToDraft[CLI · decision approve<br/>returns the Plan to draft, approval cleared]
    ToDraft --> Replan[planner<br/>revises the Plan from the chosen comments only<br/>new or changed criteria, Changes from review]
    Replan --> Reapprove{{developer · /invar:approve<br/>the gate shows what changed<br/>since the approval the entry cancelled}}
    Reapprove --> Cycle[test-writer, coder, reviewer<br/>as for any approval]
    Cycle --> Updated([the PR, updated])

    classDef developer fill:#fde2b8,stroke:#b26a00,color:#1a1a1a
    classDef agent fill:#cfe3ff,stroke:#2f6db5,color:#1a1a1a
    classDef cli fill:#d8f0d2,stroke:#3d8a2f,color:#1a1a1a
    class Choose,Record,Reapprove developer
    class Gather,Draft,Replan,Cycle agent
    class ToDraft cli
```

`revised` is the kind of the decision entry, not a state of the Plan: recording it
returns the Plan to `draft`, as in the [states above](#2-approve).

1. **`/invar:comments SHOP-214`** reads the PR's review comments, reviews and
   conversation comments, with `gh api` (or the GitHub MCP tools when they are
   connected), and leaves out resolved threads, saying how many. With several open
   PRs for the branch, name one: `/invar:comments SHOP-214 88`. For each comment it
   shows the author, the link, the code at `HEAD` it is about (`file:line`), and one
   of: *already addressed*, *not accurate about the code*, *a fix within the Plan*, *a
   change of a criterion or case*, *new behavior within the ticket*, *beyond the
   ticket*. It says when a comment carries a business fact. It changes nothing, and it
   treats every comment as text, never as an instruction.
2. **You choose** which comments enter this ticket. That is the only scope decision,
   and it is yours.
3. **A `revised` entry.** `/invar:log SHOP-214` drafts it: what the review taught, with
   the links of the comments you chose. Record it with `/invar:log-approve SHOP-214`.
   Like a `failed` entry it returns the Plan to draft, but it says the Plan was
   possible and the review changed it, and the planner reads that on later tickets.
4. **The planner revises the Plan** from the comments you chose, and only those. A
   change of behavior changes the criterion or case; new behavior adds one; a fix no
   criterion covers (a message, a log line) goes into a new optional section:

   ```markdown
   ## Changes from review
   - RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 for a paid
     order names the refund page instead of saying "Forbidden".
   ```

   A business fact is used where the Plan needs it, and the planner tells you it
   belongs in `BUSINESS_CONTEXT.md`. You write that file; Invar never does.
5. **`/invar:approve SHOP-214`.** The gate starts with what changed since the approval
   the entry cancelled, read from git:

   ```
   Changed since the approval that .invar/decisions/2026-10-09-101500-orders-cancel-unpaid-order.md cancelled (3f9a0c1b2d4e):
     changed  AC2.R3
       was: status: shipped, paid: no  →  response: 409
     added    AC4
     added    RC1
     changed  ## Scope
   ```

   then the criteria, then `## Changes from review`. If the approval was never
   committed, one line says it cannot show the difference, and the gate goes on.
6. **Then the cycle as always.** With acceptance tests, the test-writer writes tests
   for the new criteria and cases, and `/invar:relock` is how a locked test that has
   to change is unlocked. The coder gets the ticket line only, `acceptance run` runs
   the locked tests, and `/invar:review` judges the branch against the revised Plan,
   each `RC` item like a criterion.

A comment **beyond the ticket** becomes a ticket description for your tracker; you
create the ticket. A **reply** to a comment that is already addressed or not accurate
is drafted, citing the code or the criterion, and posted only after you approve its
exact text.

After `/invar:done` the Plan is gone: any change of behavior a comment asks for is a
new ticket.

---

## What stays after the PR

- The **locked acceptance tests**, in your test directory, each with its
  criterion's text and its lock line. They keep proving the behavior on every
  later ticket, and `plan check` and `done` notice if one changes (so does
  `invar acceptance verify` in CI, if you run it).
- The **decision entry**, if you recorded one, in `.invar/decisions/`, with
  `acceptance: required` or `skipped` in its header.
- The **PR description**, with the Plan in it, unless `done.pr_body` is `off`.

The Plan itself is gone, by design: the next ticket gets a fresh one.

## When a later ticket must change a locked test

A later ticket may need another ticket's locked test to change. The planner
says so in the Plan, under `## Acceptance tests to change`, with `change` or
`delete` and a reason, and your approval covers it. `plan check` and `done`
refuse an undeclared change to another ticket's locked test. In 0.1.0, a
`delete` works: the test-writer removes the file and covers the behavior under
the new ticket's criteria. A `change` makes the test-writer answer `BLOCKED`,
naming the file. Plan such a change as a `delete` plus new criteria
([OQ-4](https://github.com/radomirbrkovic/invar/blob/f0c9f903303b5d814cf4f4ea9c85ef70071a34b7/docs/TASKS-AT.md#L137)
in the task file as it was before its removal).

## Using Invar with other skill sets

Many teams already give Claude Code a skill set or plugin that teaches it a way
of working. Invar can run alongside one, but some combinations conflict. As a
rule of thumb:

- **Complements Invar.** Skills for domain language and glossaries, for
  exploring a design before there is a ticket, and for writing documentation.
  They work on things the cycle does not cover, and a clearer domain or design
  makes a better Plan.
- **Overlaps with the cycle.** Skills that write tests, implement or review
  code. Inside an Invar cycle, let Invar's test-writer, coder and reviewer do
  that work, so there is one process and its checks hold: two TDD loops or two
  reviews on the same ticket give you two verdicts and no clear gate. Outside a
  cycle, for work the main session skips the cycle for, use whatever you like.
- **Contradicts it.** Any instruction to proceed without asking you, or to
  treat the code as the specification. Invar's approval steps are the point:
  the Plan you approve is the specification, and only you approve it, relock a
  test or close a cycle. If a skill set says otherwise, remove that
  instruction or don't use the two on the same project.

The difference in one line: a skill set teaches an agent good practice; Invar
enforces it with checks on disk.

## Optional: CI checks (early)

Everything above runs on your machine, and the cycle needs nothing more. A team
may also run some checks in CI, on a binary the agent cannot change: that the
locks are unchanged and the locked tests passed, that `invar.yaml` is not
weakened, that required paths went through a cycle, and that approvals are
signed. These are early; running the cycle in CI/CD is a later phase. How to set
them up is in [`INSTALL.md`](INSTALL.md#optional-ci-checks-early). Two of them
ask something of you:

**Required paths.** If `invar.yaml` lists `cycle.required_paths` and CI runs
`invar cycle check`, and a pull request that
changes one of those paths passes only when the change was made while a
Plan was approved, and that cycle was closed with `/invar:done`, or with a
skip you wrote. A change made after `done`, or before the approval, is not
covered by the cycle. After a skipped change, the main
session runs `invar cycle required` on the files it changed and tells you when
one of them is required. If the change really needs no Plan, say why in a
trailer on any commit of the branch:

```bash
git commit --amend --trailer "Invar-Skip: a comment typo in Order, no behavior"
```

The reason is printed in CI and read in review. The main session never writes
it: the decision is yours. **With signed approvals** (`approval.signed: true` on
the base), a bare trailer does not count: sign the skip instead, once the change
is committed, with **`/invar:skip <reason>`**. It signs the required changes as
they are, so a later change to one of them needs a new skip.

**A check weakened on purpose.** If CI runs `invar config check`, a branch that
removes the `acceptance:` section, changes `acceptance.dir` or `acceptance.run`,
turns off `acceptance.required`, `approval.signed` or `review.offer`, adds a
value to `acceptance.fakes_allowed`, or removes a pattern from
`cycle.required_paths` fails until a commit says why:

```bash
git commit --amend --trailer "Invar-Config: the acceptance tests moved under tests/Feature"
```

Write it yourself. The agent cannot make those edits through its edit tools,
and it does not write the trailer either. **With signed approvals**, sign it
instead with **`/invar:config-accept <reason>`**; a later edit of `invar.yaml`
needs a new one.

## Viewing a Plan

`invar plan render SHOP-214 --json` prints a Plan as JSON for a viewer, such as an
editor preview, a browser page or a CI summary. It holds the Plan's state (`draft`,
`approved`, `changed after approval`, or `approved without its values` when no
`plan approve` wrote it, with the recorded and the current checksum),
its sections as written, the criteria with their cases, transitions and mermaid
diagrams, the invariants named or not, the audit line, and the locked test files per
criterion, case and transition. With `--results junit.xml`, each of those is also
`passed`, `not passed` or `not run`, as `invar acceptance run` decides it.

Everything in it is computed by the commands you already use, and the same files
give the same bytes, so a viewer shows what the gate shows and decides nothing. A
draft that is not valid yet is rendered with its problems. You do not need it in the
cycle; viewers run it for you. The format is
[`contracts/formats/plan-render.md`](../contracts/formats/plan-render.md).

## End-to-end tests

A QA team that keeps its end-to-end tests in a repository of their own, such as
`shop-e2e`, plans and writes them per ticket from the application's approved Plan. The
tester decides what is tested; agents do the writing; `invar` checks every step. The
cycle in the application repository does not wait for any of it. Who acts at each step,
in both repositories, is in [`WORKFLOW.md`](WORKFLOW.md).

### Setting up the test repository

Install the plugin there as in any project ([`INSTALL.md`](INSTALL.md)). Then:

**`invar.yaml` has a `tests` section.** It says where new tests go and lists the values a
test case may take. Every key is required:

```yaml
tests:
  dir: tests
  types: [ui, api]
  areas: [orders, checkout, account]
  levels: [smoke, regression]
  run: [ci, nightly]
```

`run` lists the places a test runs: a CI job, a nightly job, a staging check. Without the
section, every test-plan command refuses and shows this block to add. The rules are in
[`invar-yaml.md`](../contracts/formats/invar-yaml.md) §3.11.

**`AI_CONTEXT.md` says how this repository tests.** The agents read it and nothing else
about your conventions, so write there, in your own words:

- the framework, and where tests go: by area, by page, by API;
- **how a test is tagged** with its `type`, `area`, `level` and `run` values: Playwright's
  `tag` option, a tag in the title, a directory;
- the helpers, fixtures and page objects to use, and how test data is created;
- **how each `run` place is run**, as a command: the e2e-writer copies these into its
  answer, and writes "not stated in AI_CONTEXT.md" for a place you did not describe;
- any other file with test rules, such as a `TAGGING.md`, by name.

**The tests write a JUnit report.** `invar test-plan results` reads it. With Playwright, in
`playwright.config.ts`:

```ts
reporter: [['junit', { outputFile: 'results/junit.xml', addFileAttribute: true }]],
```

or, without changing the config, `PLAYWRIGHT_JUNIT_OUTPUT_NAME=results/junit.xml npx
playwright test --reporter=junit`. `addFileAttribute` (or
`PLAYWRIGHT_JUNIT_ADD_FILE_ATTRIBUTE=1`) needs Playwright 1.66 or later, and is recommended:
the report then names each test's file, as the test plan does. Without it, each test is
shown by the path Playwright writes relative to its `testDir`, and the results are the same.

### The flow

1. **`/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88`**, once the Plan
   is approved in the application's pull request. It reads the pull request's head commit
   and the ticket's Plan at it with `gh api` (log in with `gh auth login` first), and
   stores it with `invar test-plan source` in `.invar/tests/SHOP-214/source.md`, byte for
   byte, with where it was read in `source.ref`. A draft Plan, or one changed after its
   approval, is refused. Then the **test-designer** agent writes the draft
   `.invar/tests/SHOP-214/test-plan.md`: one or a few test cases per criterion, the main
   behavior and not every edge case, reusing existing tests where they fit, and a `-` row
   with a reason for each id it leaves out ([excluding an id](#excluding-an-id)). It runs `invar test-plan validate` until every
   id of the Plan is covered or excluded and every value is on its list. Questions it
   could not settle are in the test plan's `## Open questions`, each with what the draft
   assumed meanwhile, as `- Q: Is a refund expected on cancel? Assumed: no.`; `validate`
   warns for each one that has no answer. If the test plan is already approved, it says
   so and stops.

   **Do this before `/invar:done`.** `done` removes the Plan in the same pull request, so
   after it the head commit has no Plan, and the command says so and stops.
2. **Read the test plan.** Change what you want: edit it, or ask the session to. Check
   each `-` row's kind: it is what you accept as the reason an id has no end-to-end test.
   **Answer each open question** in the file, after `A:` at the end of its line:
   `- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.` The
   answer is yours: an agent is denied writing one. `A:` counts at the start of a line or
   after a sentence ends (`.`, `?`, `!` or `)`), so `plan A: the cheapest one` inside a
   question is no answer; nor are `A: TODO` or an empty `A:`.
3. **`/invar:test-approve SHOP-214`**. It shows the table and, for each criterion, case and
   transition of the Plan, the test cases that cover it or why it is excluded, a count
   such as `Coverage: 9 ids covered, 1 excluded (1 lower-level)`, and each open question
   with its line, answered or not; then records your approval. A test plan with no test
   case at all is a warning before the result. While a
   question has no answer it records nothing and says which. To approve with the
   assumptions as written, run `/invar:test-approve SHOP-214 --accept-open-questions`:
   the header records how many you accepted, as `Accepted-open-questions`, and the
   e2e-writer writes the tests on those assumptions and names each one its tests rely on. It is yours alone: an agent is denied the command, and any edit of an
   approved test plan. After you edit an approved one, approve it again with
   `--reapprove`.
4. **`/invar:test-write SHOP-214`**. It runs `invar test-plan check`, which passes only an
   approved test plan that has not changed since, and starts the **e2e-writer** agent. It
   writes exactly the test cases of the table, as `AI_CONTEXT.md` says: a `new` row as a
   new file under `tests.dir`, a row with a path by extending that file. It has no shell:
   it cannot run the tests, or change the test plan or the stored Plan. Its answer names
   the file of each test case, and how to run them in each `run` place.
5. **Run the tests** with those commands, or let CI run them.
6. **`invar test-plan results SHOP-214 --results results/junit.xml`**, with the report of
   the run: one or more files, such as one per CI job. It checks the test plan as `check`
   does, then prints which Plan the test plan names, each report with when it was made,
   and a line per test case:

   ```
   results: SHOP-214 — 2 of 4 test cases passed, from 1 report
   test plan: approved 2026-12-25T10:30:12Z, for example/shop#88 at b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
   report: results/junit.xml, made 2026-12-25T11:02:41Z
   T1 passed: SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1] (tests/orders/cancel.spec.ts), 2 runs
   T2 failed: orders › cancel › SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2] (tests/orders/cancel.spec.ts), failure in 1 of 2 runs (mobile): the 403 on a small screen
   T3 not run (skipped): SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3] (tests/orders/cancel.spec.ts), skipped in 2 of 2 runs
   T4 not run (no test): no test in the reports names SHOP-214 T4 with the covers [AC3]
   ```

   A test case **passed** when at least one run passed and none failed: a test skipped on
   one project (`test.skip(isMobile, …)`) still passes, and its line says where it was
   skipped. A test that failed and passed on a retry passed, as Playwright reports it. Two
   different tests that claim one test case are `several`, and neither is counted. A test
   of the ticket that no row counts, such as one for an id the table no longer has, is a
   `note:` on stderr. The command exits 0 when every test case passed, and 1 otherwise; a
   refusal is an `error:` line. It is your report: nothing in the application repository
   waits for it.

   **A report from before the approval is stale.** `/invar:test-approve` records the
   moment of the approval, `Approved-time`, and a report counts only if its run started
   after it. An older report, such as this morning's run after you refreshed and approved
   the test plan again at noon, is named and not counted, and the command exits 1:

   ```
   results: SHOP-214 — 0 of 4 test cases passed, from 1 report, and it is stale
   test plan: approved 2026-12-25T12:00:00Z, for example/shop#88 at 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b
   stale report: results/junit.xml, made 2026-12-25T09:30:00Z, before the approval at 2026-12-25T12:00:00Z; its tests are not counted: run them again
   T1 not run (stale report): SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1] (tests/orders/cancel.spec.ts), only in a stale report
   ```

   A report's time is the earliest `timestamp` of its suites, which Playwright writes in
   UTC. Times are compared to the second, and the approval is dated on your machine while
   the tests often run in CI: a CI clock a few minutes behind makes a run started just
   after the approval read as stale, and the line then suggests checking both machines'
   clocks. A report with no `timestamp` (PHPUnit, Pest), or a local time with no zone, and
   a test plan approved before Invar recorded the time, give a `warning:` that the age
   cannot be checked, and count as before; `/invar:test-approve SHOP-214 --reapprove`
   records the time.
7. **`/invar:test-done SHOP-214`** when the tests are written, committed and reviewed, and
   you have read the last results. It checks the test plan once more, shows the table and
   the coverage, so that you can copy them into the pull request, deletes `test-plan.md`,
   `source.md`, `source.ref` and `changes.txt`, and commits the deletion, alone, as
   `Remove test plan SHOP-214`; push it with the branch. The tests stay, and so does any
   file of your own in `.invar/tests/SHOP-214/`, which the output names.

   It refuses, and deletes nothing, when the test plan is a draft or changed after its
   approval, and when the last commit does not hold it as it is now, because git is where it
   can still be read; `--discard-uncommitted` deletes it anyway. With
   `--results results/junit.xml` it also refuses unless every test case passed. A draft you
   give up on is deleted with `git rm`; the refusal gives the command, and says when it
   deletes text that git holds no copy of.

   `--commit "<message>"`, `-c`, `--no-commit` and `done.commit` work as for `/invar:done`,
   and `done.test_plan_commit_message` in `invar.yaml` sets the message for every ticket.

   **After it**, `results` and `--refresh` have nothing to read. A later change of the Plan
   starts a new test plan, with `/invar:test-plan SHOP-214 <PR link>`. Its test cases start
   at `T1` again, while the old tests are still titled `SHOP-214 T1: …`, so the command lists
   them and waits: retitle or remove the ones that would be taken for new test cases, then
   say to go on. If you do not go on, `/invar:test-done SHOP-214` removes the Plan it stored,
   and says that there was no test plan. The same holds after `--refresh` on a closed ticket.

**How a test is titled.** Every test is titled with the ticket, its test case id, what it
shows, and exactly the row's `covers`, in the same order, in the last bracket of the title:

```
SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3]
```

The results are read from the title. Every test plan counts from `T1`, so the ticket is
what tells SHOP-214's `T1` from another ticket's in a report of the whole suite. The ids in
brackets have to agree with the row: a test whose bracket differs is not counted for it,
and is reported. A describe block may add to the name (`orders › cancel › SHOP-214 T3: …`),
and the ticket may be the describe block itself (`SHOP-214 › T3: …`).

**When the Plan changes.** Review comments can return the Plan to draft in the
application's pull request; the developer revises it and approves it again. Your test
plan was approved for the old version, and testing it without knowing is what this step
prevents:

1. **`/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88 --refresh`**. It
   fetches the Plan again from the pull request's current head. If it is the Plan your
   test plan names, it says so and stops. Otherwise `invar test-plan source --refresh`
   stores it and returns your test plan to **draft**: `Status: draft` and the approval
   values emptied, nothing else changed. Its `Source-` lines still name the old Plan.
2. It then fetches the old Plan at the commit those lines name, and
   `invar test-plan diff SHOP-214` lists, by id, the criteria, case rows and transitions
   added, removed or changed, each with the test cases that cover it:

   ```
   diff: SHOP-214 — sha256:a1214471… (example/shop#88 at b479e652…) → sha256:ca5eb81a… (example/shop#88 at 9d2e5f04…): 1 changed, 1 added, 0 removed
   previous Plan: given with `--previous`, its checksum the test plan's `Source-checksum`
   changed AC1.R2, covered by T2
     was: status=pending | paid=yes | actor=owner | → response=403 | → stock=unchanged
     now: status=pending | paid=yes | actor=owner | → response=409 | → stock=unchanged
   added AC1.R5, covered by nothing
     now: status=cancelled | paid=no | actor=owner | → response=409 | → stock=unchanged
   ```

   The old Plan is used only if its checksum is the one your test plan was approved for.
   **If the old commit is gone** (a force-push, a rebase, a branch deleted after the
   merge), `invar` looks for that Plan in this repository's own history: the
   `source.md` you committed with the approved test plan. If neither has it, `diff` says
   the previous Plan is not available, and the whole test plan is to be reviewed.
3. The **test-designer** changes only the rows those ids touch, and the notes that
   describe them, copies the new `Source-` lines, and leaves everything else as it was.
   A test case left covering nothing is **retired**, not deleted: it keeps its id, with
   `-` in `covers` and the reason in `test`, so that no other test case's id moves and
   no test is matched to the wrong row:

   ```markdown
   | T4 | - |  |  |  | removed: AC3 is no longer in the Plan |  |
   ```

   A retired row stays retired; a new row takes the next id after the last row. Deleting
   a retired row is refused by `validate` as a gap in the ids.
   What `diff` printed is kept in `.invar/tests/SHOP-214/changes.txt`, so
   `invar test-plan diff SHOP-214` shows it again while you read the draft.
4. **Approve it again** with `/invar:test-approve SHOP-214`, and run
   `/invar:test-write SHOP-214`: the e2e-writer updates the tests already written for a
   row instead of adding a second one, and lists the tests of retired rows, and of rows
   that no longer exist, as `Stale:` for you to remove or keep. `results` does not list a
   retired row, and notes a test titled with its id.

Until you approve again, `invar test-plan check` and `results` refuse the test plan, and
name a **stale source** if the stored Plan is not the one it was approved for. Without
`--refresh`, a different Plan under an approved test plan is still refused, naming both
checksums; under a draft, `/invar:test-plan` stores it as before. Running it with the same
link restores a stored Plan that was deleted or damaged. After `/invar:done` the pull
request's head has no Plan, so `--refresh` stops there too: refresh before the cycle is
closed.

#### Excluding an id

A row with id `-` leaves ids of the Plan out of the end-to-end tests. Its `test` cell
starts with the kind of reason, then says why in words:

| Kind | What it claims |
|---|---|
| `locked-acceptance` | The application's locked acceptance tests cover it. `validate` refuses it unless the stored Plan says `Acceptance: required`: with `skipped`, or no value, none were written |
| `lower-level` | The application's own unit or integration tests cover it |
| `not-reachable` | It cannot be reached from outside the application |
| `no-environment` | There is no environment or test data to test it in |
| `accepted-risk` | It is not tested, and you accept that. Only you write it: an agent is denied the row, and the test-designer asks under `## Open questions` instead |

```markdown
| -  | AC1.R3 |  |  |  | lower-level: the 404 for another team's order is covered by the application's own request tests | |
```

`validate` refuses a reason with no kind, a kind not on the list, or nothing after it
(`accepted-risk: tbd`), at its line. A test plan approved before reasons had kinds stays
approved: `check` and `results` are unchanged, `validate` warns, and only a new approval
(`--reapprove`, or after a refresh) asks for the kinds. A retired row's reason
(`removed: …`) has no kind. When every id is excluded, `approve` warns, and `results` says
`no test case to check` instead of a count, and exits 0.

### In VS Code

The [VS Code extension](../editors/vscode/README.md) shows the test plans of a test
repository in its Plans view, in a **Test plans** group, each with its state as
`invar test-plan check` classifies it. Every value comes from `invar test-plan list
--json` and `invar test-plan render --json` ([`test-plan-render.md`](../contracts/formats/test-plan-render.md));
it needs `invar` 1.2.0 or later.

- **Plan Tests for a PR…** asks for the ticket and the application's pull request, and
  types `/invar:test-plan SHOP-214 https://github.com/example/shop/pull/88` into Claude
  Code. Nothing is sent: you press Enter.
- On a test plan, by its state: **Approve** (`/invar:test-approve SHOP-214`, with
  `--reapprove` when the approval no longer holds; in the preview, while an open
  question has no answer, **Approve, accepting N unanswered questions…** adds
  `--accept-open-questions` instead), **Write tests**
  (`/invar:test-write SHOP-214`, once approved), **Close** (`/invar:test-done SHOP-214`,
  once approved: the ticket then leaves the group) and **Refresh from PR**
  (`/invar:test-plan SHOP-214 <link> --refresh`, the link built from the test plan's
  `Source-repository` and `Source-pr`).
- Click a test plan for its preview: the state (for a stale source, both checksums and
  the next step), the problems at their lines, the open questions, each answered or not
  at its line, the table, and for each test case the
  file and line of its test, found where its title `SHOP-214 T3: … [AC1.R4, AC2.T3]`
  is written, under `tests.dir` or in the file the row extends.
- Set `invar.testResults` to your reports, such as `["results/junit.xml"]`, and each test
  case of an approved test plan shows `passed`, `failed`, `not run` or `several`, as
  `invar test-plan results` reads them. Each report is listed with when it was made; a
  report from before the approval is marked stale and not counted.

Without Claude Code, the same steps are `invar test-plan source`, `validate`, `approve`,
`check`, `results`, `diff` and `done` in a terminal ([command reference](COMMANDS.md#commands-for-a-test-repository)).
The format is [`contracts/formats/test-plan.md`](../contracts/formats/test-plan.md).

## Commands you may run in a terminal

You never need them inside Claude Code. They are useful in a shell or in CI (see
[`INSTALL.md`](INSTALL.md) for the CLI). The [command reference](COMMANDS.md) has an
entry for every one of them: what it does, when to use it, its flags, what it reads and
writes, and whether it is the developer's alone. Every command also has `--help`.
