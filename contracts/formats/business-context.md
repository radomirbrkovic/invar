# Contract: `BUSINESS_CONTEXT.md`

**Version:** 1.1.1 — Stability rule for Invar 1.0; no rule changes; see §11
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** §5 (Business context), §5c (Context delivery), M1-14 (`context show`),
#158 (invariant ids), #179 (facts tables against case rows)
**Read by:** the core (`core/src/context/`: `context show`; `context/invariants/`:
`plan validate`, `plan approve`, `review-input`, `pr-body`; `context/facts/`:
`plan validate`, `plan approve`), the planner and reviewer agents (as prose), any
later reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made
> deliberately, in its own PR, with the reason recorded, the version bumped,
> and every reader updated in the same PR. New optional forms may be added at
> any time under one rule: **an absent form means the previous behavior.**

---

## 1. Scope

`BUSINESS_CONTEXT.md`, at the project root, holds the rules of the business that the
application must obey: the words the business uses, the invariants, and the facts that
differ by region or parameter (§5). **The team writes it. Invar never writes its content**:
`invar init` creates the file with the marker, the headings and one comment (§4), and no
command adds, changes or removes a line of it afterwards.

The file is read by the core in two ways:

- **whole**, as binding context: `invar context show --binding` prints it for every
  session, and `--planning` for the planner (§2, §3). Never `--conventions`, which the
  coder reads: the coder meets business rules only as the approved Plan states them (§5c);
- **by invariant id**, under `## Invariants` (§5), so the gate and the review can say which
  invariants a Plan names and which it leaves out;
- **by facts table**, under `## Regional / parameterized facts` (§6), so that a case row
  of a Plan (`plan-header.md` §6.7) whose values form no combination of the table is
  named before the developer approves it.

`AI_CONTEXT.md` follows §2 and §3 too (the same reader), and has no ids.

## 2. The marker

The first non-blank line is exactly:

```
<!-- invar-context: v1 -->
```

A UTF-8 BOM before it, CRLF line endings and spaces around it are allowed. A marker
anywhere else does not count: a document that merely quotes it would otherwise be loaded
as binding context.

| State | Meaning | `context show` | Reported |
|---|---|---|---|
| absent | no such file | nothing | no |
| unrecognized | the first non-blank line is not the marker | nothing: it is not loaded | **yes**, on stderr |
| empty | the marker, then only blank lines, headings and HTML comments | nothing | no |
| loaded | the marker, then anything else | the text after the marker | no |

A file that exists and cannot be read, or is not UTF-8, is an error, never "absent".

*Code:* `core/src/context/mod.rs` (`MARKER`, `classify`, `has_content`).

## 3. The empty-file rule

**An empty file behaves exactly as an absent one**, on stdout and on stderr. `invar init`
scaffolds the file, and writing it must not switch anything on that the team never asked
for. What counts as content is decided line by line: a blank line, an ATX heading (one to
six `#`, then a space or the end of the line) and an HTML comment (`<!-- … -->`, on one
line or across lines) are not content; anything else is. `#hashtag` is content.

The scaffold of §4 is empty by this rule, comment included.

## 4. What `invar init` writes

```markdown
<!-- invar-context: v1 -->
# BUSINESS_CONTEXT.md

## Terms

## Invariants (always true, no exceptions)

<!-- - INV-1: ... -->

## Regional / parameterized facts

<!--
| country | provider | cutoff |
|---------|----------|--------|
| ...     | ...      | ...    |
-->
```

Only when the file does not exist; an existing file is never touched. The three headings
are the ones the planner is told to read:

- `## Terms` — the business's own words, which the invariants use in that sense (#142);
- `## Invariants …` — rules that hold always, with no exception (§5);
- `## Regional / parameterized facts` — facts that differ by region or setting, which
  oblige the planner to ask which applies.

The comment under `## Invariants` shows the form of an id (§5), and the one under
`## Regional / parameterized facts` the form of a facts table (§6). Neither states a
rule: the columns are an example, and `...` is a placeholder. *Code:*
`core/src/init/mod.rs` (`business_context`, `INVARIANT_FORM`, `FACTS_FORM`).

## 5. Invariant ids

### 5.1 The rule

**Each top-level list item under `## Invariants` starts with its id, `INV-<n>:`.**

- `## Invariants` is a level-2 heading whose text is `Invariants`, alone or followed by
  whitespace and more words, as `invar init` writes it. The section runs to the next
  level-1 or level-2 heading; level-3 headings inside it group invariants and are allowed.
  Several such sections are read as one list.
- An id is `INV-`, a positive integer with no leading zero, then `:` and a space (or the end
  of the line). It is the first token of the item, after the list marker (`-`, `*`, `+`,
  `1.` or `1)`).
- **Ids are unique in the file.** Gaps are allowed, and order is free.
- A top-level item is one not indented by two spaces or a tab. **A wrapped line, or a
  sub-item, belongs to the item above it**, which keeps its one id.
- A line of text that is not a list item is not an invariant, and is not read. Items in a
  fenced code block or an HTML comment are not invariants.
- `## Terms` and `## Regional / parameterized facts` have no ids in this version. The
  facts are read by table instead (§6).

**Ids are stable names, like ADR numbers.** A Plan, a decision entry or a pull request may
cite `INV-2`, and the citation must keep meaning the same rule after the file has changed.
So an id is never reused for another rule, and a removed invariant leaves its number
unused. That is why gaps and any order are allowed: renumbering to close a gap would
silently change what every earlier citation means (D-1).

### 5.2 Problems

A file with ids is checked by `plan validate` (`plan-header.md` §6.3, §6.4), and each
problem is named with its line of `BUSINESS_CONTEXT.md`:

- **a duplicate id**: the same `INV-<n>` on two items;
- **a malformed id**: something meant as an id that is not one — `INV-0:`, `INV-01:`,
  `INV-x:`, `inv-1:`, `INV1:`, `INV-1` without the colon, `**INV-1:**`. What is "meant as
  an id" is a first token that starts with `inv` in any case, behind any emphasis, followed
  by anything but a letter; `Invoices are …` is text;
- **a mixed list**: some items with an id and some without. Each item without one is named.
  Coverage cannot be shown honestly for half a list (D-2).

### 5.3 A file without ids

**A file whose items under `## Invariants` carry no id at all behaves as before this
version** (D-3). `plan validate` checks nothing against it, except that a Plan citing an
`INV-<n>` cites one the file does not define; `plan approve` prints one warning that
coverage cannot be shown, and how to add ids; `review-input` and `pr-body` show nothing.
An absent, unrecognized or empty file, or one with no item under the heading, shows
nothing at all, warning included.

### 5.4 What the core reads of an invariant

Its id, its line, and the text of its first line after the id — to show it, never to
interpret it. The core never matches an invariant's words with a Plan's: the id is the
join key (D-4).

*Code:* `core/src/context/invariants/mod.rs` (`parse`, `Invariants`).

## 6. Facts tables

*New in 1.1.0.* A fact that differs by region or setting — which payment provider a
country uses, its cutoff, its time zone — is a combination of values. Written as a
table, it can be held against the case rows of a Plan, table against table: a row that
pairs `RS` with `Stripe` when the table says `RS` uses `Paypal` is named before the
developer approves it, by the core, without a model and without reading prose (D-5).

### 6.1 What is read

- **The section** is a level-2 heading whose text is `Regional / parameterized facts`,
  alone or followed by whitespace and more words, as `invar init` writes it. It runs to
  the next level-1 or level-2 heading; level-3 headings inside it are allowed. Several
  such sections are read as one.
- **Only tables are read.** Prose, lists and every other line of the section stay prose:
  the planner reads them, the core does not (D-5). Lines in a fenced code block or an HTML
  comment are not read, so the scaffold's comment (§4) is no table.
- **A table** is a run of consecutive lines whose text, after any indentation, starts with
  `|`. The first line that does not start with `|` ends it; a later run is another table.
  A row's cells are what lies between its `|`s: the leading `|` is required and a trailing
  `|` is optional, `\|` is a `|` inside a cell, and a cell is read without the whitespace
  around it. These are the rules of a case table (`plan-header.md` §6.7, rules 1 and 2).
- **Its first row is the header**: the names of the columns. **Its second row is the
  delimiter row**, one cell per column, each one or more `-` with an optional `:` at either
  end. **Every row after it is a data row**: one combination that holds.
- **A table with no data row is no table** (D-10). It neither matches nor refuses
  anything.
- **Several tables are each read on their own** (D-8), in file order: a country's provider
  in one and its time zone in another are two facts, not one combination.

```markdown
## Regional / parameterized facts

Payment providers by country. Ask which applies when a ticket does not say.

| country | provider | cutoff |
|---------|----------|--------|
| DE      | Stripe   | 18:00  |
| AT      | Stripe   | 17:00  |
| RS      | Paypal   | 16:00  |
| *       | Manual   | 12:00  |
```

The sentence is prose and is not read. The table says four combinations hold, the last
one in every country (§6.2).

### 6.2 Comparing

A **name** is a header cell; a **value** is a data cell. Both are compared the same way
(D-6):

- **trimmed**, without the whitespace around them;
- **case-insensitively**, by their Unicode lowercase;
- with `\|` read as `|`.

So `Stripe`, ` stripe ` and `STRIPE` are one value, and `Country` and `country` one name.
Nothing else is normalized: `18:00` is not `18.00`, and `Germany` is not `DE`.

**`*` matches anything** (D-7). A data cell that is exactly `*` matches every value in its
column. An empty cell of a case row is never compared (§6.3). In a case row `*` is an ordinary value, matched only by
`*` or a facts cell that is `*`. `\*` and `**` are ordinary values too.

### 6.3 A case row against a facts table

A case row of a Plan (`plan-header.md` §6.7) has values in named columns: its inputs, and
its results named without `→ `. `→ provider` in a case table is the column `provider`. The
case id and the `inv` column (`plan-header.md` §6.7) are not compared, and neither is an
**empty cell**: it says the value does not matter to the case (D-9).

**The shared columns** of a case row and a facts table are the columns whose names
compare equal (§6.2) and where the row's cell is not empty. For each case row and each
facts table that share at least one column:

- the row **holds** when some data row of the facts table matches it in every shared
  column: the facts cell is `*`, or compares equal to the case's value;
- otherwise the row is **a combination the table does not have**.

Only the shared columns are compared (D-9). A facts table with `country`, `provider` and
`cutoff`, against a case table with `country` and `→ provider`, compares `country` and
`provider` and ignores `cutoff`. A case table that shares only `country` holds when its
country appears in the table at all, or the table has a `*` row. A row whose shared cells
are all empty is not compared with the table at all.

A case table has no two columns of one name (`plan-header.md` §6.7), so each shared
column holds one value of the row.

A row must hold against **every** facts table it shares a column with (D-8). A case table
that shares no column with a facts table is not compared with it.

| Case row | Holds against the table of §6.1? |
|---|---|
| `country: DE`, `→ provider: stripe` | yes: `DE`, `Stripe` |
| `country: FR`, `→ provider: Manual` | yes: the `*` row |
| `country: RS`, `→ provider: Stripe` | **no**: `RS` is `Paypal`, and `*` is `Manual` |
| `country: DE`, `cutoff: 17:00` | **no**: `DE` is `18:00`; `AT` is `17:00` |
| `country: RS`, `→ provider:` (empty) | yes: compared on `country` alone |
| `country:` (empty), `→ provider:` (empty) | not compared: every shared cell is empty |
| `status: paid`, `→ response: 200` | not compared: no shared column |

**A combination the table does not have is a warning, never a refusal** (D-12). `plan
validate` prints it for a draft and still passes, and `plan approve` prints it at the gate
before the approval (`plan-header.md` §6.8). The table may not yet hold a fact the ticket
itself introduces, and the developer, who knows, decides. The warning names the case
(`AC2.R3`), its line in the Plan, the shared values, and the line of the facts table's
header in this file:

```
.invar/plans/SHOP-214-cancel-order/spec.md:31: warning: `AC2.R3` has `country: RS`, `provider: Stripe`, a combination the facts table at BUSINESS_CONTEXT.md:24 does not have; correct the row, or ask the developer whether the table is out of date (business-context.md §6)
```

### 6.4 Problems

A facts table whose structure cannot be read honestly is a **problem**, checked by `plan
validate` and `plan approve` with the other problems of the file (§5.2), each at its line
of this file (D-11):

- **a missing delimiter row**: the second row is not one, or the table has only a header;
- **a row with another number of cells than the header**, the delimiter row included;
- **an empty header cell**;
- **two columns with one name**, after comparing (§6.2): `Country` and ` country`.

A row with the wrong number of cells cannot say which value is in which column, and an
empty or repeated name cannot say which case column it meets. Matching anyway would warn
about rows that are right, or let through rows that are wrong.

### 6.5 Without facts tables

**A file without a facts table behaves as before this version**, and so does a Plan whose
case tables share no column with one, or that has no case table (D-13). An absent,
unrecognized or empty file has no facts tables. A table with no data row is no table
(D-10).

**An approved Plan is not held to the facts again** (`plan-header.md` D-22, D-28). The
facts are checked for a draft and for every new approval, `--reapprove` included, and
never for a Plan already approved: the file is the team's to change after an approval,
and the body is frozen.

*Code:* `core/src/context/facts/mod.rs` (`parse`, `Facts`); the comparison in
`core/src/gate/facts/mod.rs`.

## 7. The binding limit

`invar context show --binding` prints both context files with their labels, and refuses
output longer than `context.binding_limit` characters (`invar-yaml.md` §3.4; default 9,000,
at most 10,000), naming each file and its size. The limit is on exactly what is printed,
labels included, counted in characters, because Claude Code moves hook output above 10,000
characters into a file the agent is not asked to read. Ids add a few characters per
invariant and count like any other text. *Code:* `core/src/context/mod.rs`
(`render_as_within`).

## 8. Examples

### 8.1 Valid — ids with a gap, out of order, one wrapped

```markdown
<!-- invar-context: v1 -->
# BUSINESS_CONTEXT.md

## Terms

- Available balance: the balance minus every pending reservation.

## Invariants (always true, no exceptions)

- INV-3: every query on team data is scoped to the current team by the
  `BelongsToTeam` global scope.
- INV-1: a paid order is never deleted; it is cancelled through the refund flow.
- INV-4: an operator action on an order notifies its customer.

## Regional / parameterized facts

- VAT: 19% in DE, 20% in AT.
```

`INV-2` was removed, and its number stays unused.

### 8.2 Valid — no ids, as before 1.0.0

```markdown
<!-- invar-context: v1 -->
## Invariants (always true, no exceptions)

- Every query on team data is scoped to the current team.
- A paid order is never deleted.
```

`plan approve` warns once that coverage cannot be shown.

### 8.3 Invalid — a duplicate, a malformed id, an item without one

```markdown
<!-- invar-context: v1 -->
## Invariants

- INV-1: every query on team data is scoped to the current team.
- INV-1: a paid order is never deleted.
- inv-2: an operator action notifies the customer.
- Stock is never negative.
```

Line 5 repeats `INV-1`; line 6's `inv-2:` is not an id; line 7 has none while the others
do. `plan validate` names all three.

### 8.4 Valid — two facts tables, a wildcard and prose

```markdown
<!-- invar-context: v1 -->
## Regional / parameterized facts

Ask which country applies when a ticket does not say.

| country | provider |
|---------|----------|
| DE      | Stripe   |
| RS      | Paypal   |
| *       | Manual   |

| Country | time zone     |
|---------|---------------|
| DE      | Europe/Berlin |
| RS      | Europe/Belgrade |

| region | note |
|--------|------|
```

Two tables. A case row with `country` and `→ provider` is held to the first; one with
`country` alone to both, so `RS` passes and `FR` holds against the first (`*`) and not
the second. The third table has no data row, so it is no table. The sentence is not read.

### 8.5 Invalid — four problems in one table

```markdown
<!-- invar-context: v1 -->
## Regional / parameterized facts

| country | Country |  | cutoff |
| DE      | Stripe  | x | 18:00 |
| RS      | Paypal  |
```

Line 4 has an empty header cell and two columns named `country`; line 5 is not a
delimiter row; line 6 has two cells and the header four. `plan validate` names each, at
its line of `BUSINESS_CONTEXT.md`, for every draft.

## 9. Decisions and their reasons

**D-1 — Ids are names, not positions.** Criterion ids (`plan-header.md` D-18) are
contiguous because they live and die with one Plan. Invariant ids outlive every Plan that
cites them, so they follow ADR numbering: unique, never reused, gaps allowed.

**D-2 — Some with ids and some without is refused.** The gate lists every invariant as
named or not named. An item without an id could be neither, so the list would show fewer
invariants than the file has and look complete. A file with no ids at all says plainly that
coverage is not shown; a half-numbered one would hide it.

**D-3 — No ids means the previous behavior.** Ids are the team's to add, when they choose
(§1); a project that has not added them must not start failing.

**D-4 — The core matches ids, never prose.** Whether a Plan covers an invariant written in
other words is a judgement, and a check on shared words would teach a planner to repeat
words without covering anything. With ids, "the Plan names `INV-2`" and "`AC3` cites it" are
facts, and the judgement left — does `AC3` really catch a broken `INV-2`? — stays the
developer's at the gate.

**D-5 — Facts are held to cases by table, never by prose** (1.1.0, #179). A row that pairs
a country with a provider the business does not use there contradicts a fact the planner
was given, and nothing but the developer's memory catches it at the gate. Both sides are
tables, so the check is a lookup: names against names, values against values. Prose in
the section stays the planner's to read, because reading it would need interpretation,
which the core never does (D-4). A team that wants a fact checked writes it as a table.

**D-6 — Trimmed and case-insensitive.** A table is written by hand, and `Stripe` in one
file and `stripe` in another mean the same provider. Exact text would make the warning
fire on capitalization, and a warning that fires for nothing is soon ignored. Nothing
beyond whitespace and case is normalized, because anything more (`DE` for `Germany`,
`18.00` for `18:00`) is a judgement.

**D-7 — `*` in a facts table matches anything; in a case row it does not.** A fact that
holds in every country is common (a default provider, a fallback cutoff), and listing every
country for it would make the table wrong the day a country is added. In a case row, `*`
would claim every value at once, which is what a case exists not to do: a row is one
combination.

**D-8 — Several tables are each checked on their own.** Two tables are two facts, often
about different things (providers, time zones), and their rows do not line up. A row must
hold against each table it shares a column with, because each is a fact the row must not
contradict.

**D-9 — Only the shared columns are compared.** A case table names what a criterion is
about, rarely every column of a facts table. Requiring every facts column would leave most
rows unchecked; comparing the shared ones still catches the contradiction that matters, a
country with a provider it does not use. An empty cell in a case row is left out the same
way: it says the value does not matter to that case (a refusal that happens whatever the
provider), so comparing it as the empty value would warn about a row that claims nothing.
A row with only empty shared cells claims nothing about the table, and is not compared.

**D-10 — A table with no data row is no table.** A header alone says no combination holds,
which would warn about every row that shares a column. That is a table being started, not
a fact.

**D-11 — A malformed facts table is an error.** A row with a missing cell, or a column
whose name is empty or repeated, cannot say which value is in which column, so any warning
it led to could be wrong either way. It is the file's problem, reported where the file's
other problems are (§5.2), and fixed once by the team.

**D-12 — A combination the table lacks is a warning.** A refusal would keep the planner
fixing the row before the developer reads it, and that is right while the table is
correct. But a ticket may be what introduces the fact (a new country, a new provider), and
the table may lag behind it. Refusing would force the planner to change the row to fit an
outdated table, or block the cycle until someone edits the file. A warning, printed again
at the gate next to the invariants, leaves the decision with the developer, who knows
which is out of date.

**D-13 — Without a table, or without shared columns, nothing changes.** A table is the
team's to add, when they choose, as ids are (D-3).

## 10. Open questions

- **Ids for regional / parameterized facts**, for the mandatory clarifying question (§5).
  Later, as a separate step (#158).

## 11. Version history

**1.1.1 — Stability rule for Invar 1.0; no rule changes (#207).**

**1.1.0 — facts tables (#179).** §6 is new: the tables under `## Regional / parameterized
facts`, how a name and a value are compared, `*`, how a case row of a Plan is held to
them, and the problems of a table. The scaffold (§4) gains a comment with the form of a
table. §6 to §10 of 1.0.0 are now §7 to §11.

**Why:** the facts that differ by region were prose the planner was asked to respect, and
a case row contradicting one reached the gate unnoticed. With case tables in a Plan
(`plan-header.md` 1.11.0), a table of facts can be held to them mechanically (D-5).

**Compatibility:** a file without a table under the heading, and a Plan whose case tables
share no column with one, behave as before (§6.5). A combination a table lacks is a
warning, never a refusal (D-12). A malformed table is a new problem: a file that already
held a table in that section with a row missing a cell, or with a repeated column name,
now has every draft refused until the table is fixed (D-11). The scaffold's new comment is
not content (§3), so a freshly scaffolded file is still empty; an existing file is never
touched.


**1.0.0 — first version (#158).** §2 to §4 and §6 write down what the core already did:
the marker, the empty-file rule, the scaffold (with the new comment under
`## Invariants`), and the binding limit. §5 is new: invariant ids, their problems, and what
a file without them means.

**Compatibility:** a file without ids behaves as before (§5.3). The scaffold gains one
comment, which is not content (§3), so a freshly scaffolded file is still empty.
