# Contract: the test plan

**Version:** 1.7.0 — closing a test plan with `invar test-plan done`; see §11
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** #229 (the format of a test plan, and the `tests` section of
`invar.yaml`); builds on `plan-header.md` (the header, the approval keys, the ids of
criteria, cases and transitions, what counts as content, the placeholders) and
`invar-yaml.md` §3.11 (the closed lists a test plan's values come from)
**Read by:** the core (`invar test-plan source`, `validate`, `approve` and `check`, and
`invar plan guard`, #230; `invar test-plan results`, §15, #232; `invar test-plan source
--refresh` and `invar test-plan diff`, §13.3 and §16, #233; `invar test-plan render` and
`list`, `test-plan-render.md`, #235; `invar test-plan done`, §17, #281), the agents that write a test plan and its tests (as prose, #231), any later
reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made deliberately, in
> its own PR, with the reason recorded, the version bumped, and every reader updated in the
> same PR. New optional keys and new optional sections may be added at any time under one
> rule: **an absent key means the previous behavior.**

---

## 1. Scope

One file, `.invar/tests/<TICKET>/test-plan.md`, in a **test repository**: a repository of
end-to-end tests, separate from the application repository where the ticket's Plan was
written and approved.

An approved Plan already says what "done" means for a ticket: numbered criteria, their
cases and their transitions (`plan-header.md` §6.4, §6.7). A tester plans end-to-end tests
from it. The test plan is that plan, written down as explicitly as the Plan: one row per
test case, each naming the ids of the Plan it covers, and one row for each id it
deliberately does not cover, saying why. The tester approves it, a checksum freezes it, and
the tests are written against it.

The test plan is **written by an agent or by the tester**, not by `invar`. What this
contract fixes is the header, the one table, the two optional prose sections, and the
approval. What `invar` checks against the source Plan is stated in §8, as the rule
`invar test-plan validate` applies (#230).

Nothing in the application repository reads a test plan or waits for one. The Plan is read
from the application's pull request, and is stored next to the test plan as `source.md`,
with where it was read in `source.ref` (§13, *new in 1.1.0*). The commands that check a test
plan read both, and `invar plan guard` keeps an agent's tools away from them (§14).

## 2. Path and directory name

```
.invar/tests/<TICKET>/test-plan.md
```

- `<TICKET>` matches `^[A-Z][A-Z0-9]*-[0-9]+$`, as in `plan-header.md` §2.
- The file is always named `test-plan.md`. Other files may sit beside it: `source.md`
  and `source.ref` (§13) first among them, and `changes.txt` (§16, *from 1.3.0*).
- The directory name is the ticket id and nothing else: there is no slug. `Ticket` in the
  header must equal it (§5.1).

## 3. Encoding and line endings

As `plan-header.md` §3: UTF-8, an optional BOM ignored, `\n`, `\r\n` and `\r` all accepted
when parsing, digests computed over canonicalized text (§4d).

## 4. File structure

```
[1] opening delimiter   required   --- as the first line
[2] header              required   Key: value lines (§5)
[3] closing delimiter   required   ---
[4] body                required   ## Test cases, then the optional sections (§6)
```

### 4.1 Delimiters

Exactly as `plan-header.md` §4.1. The first line of the file, after a BOM, is exactly
`---`; leading blank lines are an error. The header ends at the first later line that is
exactly `---`. Any later `---` is body content.

### 4.2 Header

Exactly as `plan-header.md` §4.2: one `Key: value` per line, scalar values only; keys
matched case-sensitively against §5; unknown keys permitted and preserved on write; a
duplicated key an error; comments (`# …`) permitted and preserved; a key may be present with
an empty value where §5 allows it. A value is read without the whitespace around it and
without a trailing comment.

### 4.3 Body

Everything from the **first non-blank line after the closing delimiter** to the end of the
file, as `plan-header.md` §4.3 and its D-1. Blank lines between the delimiter and
`## Test cases` are not part of the body.

## 5. Header fields

| Field | Required | Allowed values | Written by |
|---|---|---|---|
| `Ticket` | yes, with a value | `^[A-Z][A-Z0-9]*-[0-9]+$`; equal to the directory name (§2) | Agent or tester |
| `Source-repository` | yes, with a value | The application repository, `<owner>/<repo>`: `^[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9._-]+$`, the repository part not `.` or `..` | Agent or tester; `invar test-plan source` records the same value (#230) |
| `Source-pr` | yes, with a value | The pull request in that repository the Plan was read from: a positive integer with no leading zero | As above |
| `Source-commit` | yes, with a value | The pull request's head commit the Plan was read at: 40 or 64 lowercase hex digits | As above |
| `Source-checksum` | yes, with a value | The Plan's `Approved-checksum` (`plan-header.md` §5): `sha256:` + 64 lowercase hex | As above |
| `Status` | yes, with a value | `draft` or `approved`, lowercase, exactly | `invar test-plan approve` sets `approved`; the agent or tester writes `draft` on creation |
| `Approved-by` | key present always; value only when `Status: approved` | Non-empty; a git `user.name` | **Command only** (`invar test-plan approve`) |
| `Approved-at` | key present always; value only when `Status: approved` | `YYYY-MM-DD` | **Command only** |
| `Approved-time` | optional (*new in 1.4.0*); value only when `Status: approved` | `YYYY-MM-DDThh:mm:ssZ`: the moment of the approval, in UTC, in whole seconds | **Command only** |
| `Accepted-open-questions` | optional (*new in 1.5.0*); value only when `Status: approved` | A positive integer, no leading zero: how many open questions the approval accepted without an answer (§6.7) | **Command only** |
| `Approved-checksum` | key present always; value only when `Status: approved` | `sha256:` + 64 lowercase hex: the approval digest (§5.2) | **Command only** |

**The four `Source-` fields have values from creation, in a draft too** (D-2). A test plan
is always written against one Plan, read at one commit of one pull request; a draft that
does not say which cannot be checked against it, even for form.

**The three approval keys are present from creation, with empty values**, for the reason of
`plan-header.md` D-3: a missing key and an empty value would otherwise be indistinguishable.

**`Approved-time` is optional** (*new in 1.4.0*, D-25). The agent or tester does not write
it; `invar test-plan approve` adds it right after `Approved-at`, and `source --refresh`
empties it. An absent key means a test plan approved before 1.4.0, which is still approved:
`results` then cannot tell a report made before the approval from one made after it, and
says so (§15). It is not one of "the three approval keys" anywhere this contract names them.

**`Accepted-open-questions` is optional** (*new in 1.5.0*, D-29), for the same reasons.
`approve --accept-open-questions` writes it, after `Approved-time`, when it accepted at least
one question; an approval that accepted none empties a value an earlier approval left, and
adds no key. `source --refresh` empties it. Absent or empty means no question was accepted
unanswered, or a test plan approved before 1.5.0. Which questions were accepted is in the
body, which the digest covers: those without an answer.

**"Command only" is a protocol rule, not an enforcement**, as in `plan-header.md` §5. What
makes an edit after approval detectable is `Approved-checksum` (§5.2).

### 5.1 Consistency rules

- `Status: draft` — the three approval values are expected to be empty. A draft that holds
  some is not an error: approving overwrites them, and while `Status` says `draft` they
  mean nothing.
- `Status: approved` — `Approved-by`, `Approved-at` and `Approved-checksum` are non-empty.
  `Approved-time` is not required (D-25).
- `Approved-time` and `Accepted-open-questions`, when they have a value, have the form of
  §5. `validate` checks the form, as
  for every non-empty value; a draft that holds one is not an error, as for the other
  approval values.
- `Ticket` equals the directory name.

**Form and approval are checked by different commands**, as in `plan-header.md` §5.1 and
its D-11. `invar test-plan validate` checks form: the path (§2), the structure (§3, §4),
every required key and the format of every non-empty value (§5), `Ticket` against the
directory name, and the body (§6, §7), then the source Plan (§8). An `approved` test plan
with an empty approval value is refused by `invar test-plan check` and by
`invar test-plan approve`, not by `validate` (example 12.9).

### 5.2 The approval digest

`Approved-checksum` is the §4d digest of this text:

```
Source-repository: <value>
Source-pr: <value>
Source-commit: <value>
Source-checksum: <value>
<the canonical body>
```

The four lines are always these, in this order, whatever order the header holds them in,
each with the value as read (§4.2), one space after the colon, and a `\n` after it whatever
line ending the file uses; then the body (§4.3), canonicalized.

**The `Source-` lines are covered because they say which Plan was tested** (D-1). Changing
any of them after approval, to point the test plan at another Plan, makes the approval
stale, as changing a row does. The other header lines are not covered: `Ticket` is fixed by
the directory, `Status` and the approval values are what the approval writes, `Approved-time`
and `Accepted-open-questions` included (D-25, D-29), and unknown keys are not part of what
was approved.

### 5.3 What approval writes

`invar test-plan approve <TICKET>` is the tester's gate. It is a person's command, as
`plan approve` is: an agent is denied it, and so is an edit of an approved test plan (§14).

In order (*new in 1.1.0*):

1. **Validate**, as `invar test-plan validate` does (§5.1, §7, §8, §13). A test plan it
   rejects is refused, with the same list of problems.
2. **Compare with an earlier approval**, as `plan approve` does (`plan-header.md` §5.3 step
   2, D-12):
   - `Status: draft` — approve; whatever the approval keys hold is overwritten.
   - `Status: approved`, all three approval values present, and `Approved-checksum` equal to
     the approval digest (§5.2) of the test plan as it is — already approved: nothing is
     written, the command prints `already approved: <path> — by <name> on <date>, and the
     body is unchanged; nothing to do`, the line `plan approve` prints in the same case, and
     succeeds.
   - `Status: approved`, and the digest differs or an approval value is empty — **refused**,
     unless `--reapprove` is given; with it, approve as for a draft.

   A new approval, `--reapprove` included, holds every reason to its kind (§8, *from 1.6.0*):
   on a test plan approved before 1.6.0, where `validate` only warns of a reason without
   one, it is **refused**, nothing is written, each reason is printed at its line, then an
   `error:` that says how many and that each needs its kind (D-31).

   2a. **The open questions** (*new in 1.5.0*, D-29). When a question of `## Open questions`
   has no answer (§6.7), the approval is **refused**, unless `--accept-open-questions` is
   given: nothing is written, every question is printed, answered or not, with its line,
   then an `error:` that says how many have no answer, that the tester answers each after
   `A:`, or accepts them with the flag. It applies under `--reapprove` too. With the flag and
   no unanswered question, a note that no open question is unanswered and the flag
   accepts nothing is printed, and the approval goes on.
3. **Read the approver, the date and the time from git**, as `plan-header.md` §5.3 step 3
   does, before anything is shown. The date and the time are one moment, git's committer
   clock (`git var GIT_COMMITTER_IDENT`): the date in the committer's local zone, the time in
   UTC (D-25).
4. **Show what is approved**: the `## Test cases` table as written, then one line per
   criterion, case and transition of the source Plan, in Plan order, with the test cases
   that cover it, or `excluded` and the reason of the `-` row that excludes it. Then
   (*new in 1.6.0*) one line that counts them, the excluded ones by the kind of their
   reason, each kind with a count above 0, in the order of §6.5's list:

   ```
   Coverage: <n> ids covered, <m> excluded[ (<k> <kind>, <k> <kind>…)]
   ```

   A table with no test case (only rows with id `-` and retired rows) is then a warning,
   on stdout, before the result: `warning: <TICKET> has no test case: every id of the Plan
   is excluded, so no end-to-end test will be written or run for it`. It refuses nothing
   (D-34).
5. **Write**, replacing the file atomically, and refused if it changed after it was shown:

- `Status: approved`;
- `Approved-by`: `git config user.name`, as `plan-header.md` §5.3 step 3 reads it;
- `Approved-at`: today's date, `YYYY-MM-DD`, as there;
- `Approved-time` (*new in 1.4.0*): the same moment in UTC, `YYYY-MM-DDThh:mm:ssZ`; a test
  plan without the key gets it right after `Approved-at`, with that line's line ending;
- `Accepted-open-questions` (*new in 1.5.0*): the number of questions accepted without an
  answer, right after `Approved-time` when the key is absent; when none was, a value an
  earlier approval left is emptied, and no key is added;
- `Approved-checksum`: the approval digest (§5.2).

Before the result it prints every open question, answered or not, each with its line and
`answered` or `unanswered` (*from 1.5.0*); then the values it wrote, the time among them, so
the tester sees when the approval is dated, and with accepted questions how many, on the
`approved:` line and as `Accepted-open-questions`. Nothing else changes: not the other header lines, not their comments, not the line
endings, not one byte of the body. A test plan approval writes **no `Approval-id` and no signature**,
even when `approval.signed` is on in the test repository's `invar.yaml` (OQ-1). It commits
nothing. What returns an approved test plan to draft after the Plan changed is
`invar test-plan source --refresh` (§13.3, D-18, *from 1.3.0*).

### 5.4 What `check` passes

*New in 1.1.0.* `invar test-plan check <TICKET>` is what the writer of the tests runs
first. It passes exactly one state, and refuses every other, each in its own words:

- the test plan is valid in form (§7), and so are the source files (§13);
- `Status: approved`, with the three approval values;
- `Approved-checksum` equals the approval digest of the test plan as it is (§5.2);
- `source.md` is approved and unchanged since, and its `Approved-checksum` equals
  `Source-checksum` in the test plan and in `source.ref`;
- the test plan's other three `Source-` values equal those of `source.ref`.

**A stale source** (*new in 1.3.0*): when the source pair holds on its own (§13.1, §13.2) and
its `Source-checksum` is not the test plan's, the stored Plan is another Plan than the one
the test plan was approved for, or, for a draft, written for. `check` says so in its own
words, `stale source`, before anything else it would refuse: both checksums, each with
where it was read, and the next step, `invar test-plan diff <TICKET>` and, under an
approved test plan, `/invar:test-plan <TICKET> <PR link> --refresh`. A pair that does not
hold on its own is not stale but damaged, and is refused as before: `source` restores it
(D-10). A pair with the same checksum and another repository, pull request or commit is
the same Plan, and is refused as a `Source-` value that differs (§8).

It does **not** apply §8 again (D-12). On success it prints `ok: <path> — approved by <name>
on <date>, unchanged since (<checksum>); source <repository>#<pr> at <commit>`, then the
test plan's body exactly as written, for the writer.

## 6. The body

```markdown
## Test cases

| id | covers | type | area | level | test | run |
|----|--------|------|------|-------|------|-----|
| T1 | …      | …    | …    | …     | …    | …   |

## Notes for the writer
…

## Open questions
…
```

### 6.1 Headings

A **level-2 heading** is a line, its trailing whitespace trimmed, that is exactly `##` or
starts with `## `. Every such line in the body is one, inside a fenced code block too: the
core does not track fences here, so two implementations cannot disagree about where a
section ends. Headings of other levels (`#`, `###`) are prose.

The body holds these level-2 headings, written exactly, case-sensitively, each at most
once and in this order:

| Heading | Required |
|---|---|
| `## Test cases` | **Yes**, and it is the body's first line |
| `## Notes for the writer` | No |
| `## Open questions` | No |

Any other level-2 heading is an error, and so is any of these out of order or repeated
(D-4). A section runs from its heading to the next level-2 heading or the end of the file.

### 6.2 `## Test cases`

The section holds **one table and nothing else**:

- between the heading and the table, blank lines only;
- the table: a run of consecutive lines each starting with `|` in the first column;
- after the table, blank lines only, up to the next heading or the end of the file.

A line of any other text in the section is an error: before the table it is a table that
does not start under the heading, and after it a second table or a note in the wrong place.
A table line that is indented, or a section with no table, is an error too.

### 6.3 The table

Read as a case table is in `plan-header.md` §6.7, rules 1, 2 and 4:

1. A row's cells are what lies between its `|`s. The leading `|` is required and a trailing
   `|` is optional. `\|` is a `|` inside a cell, not a cell boundary. A cell is read
   without the spaces and tabs around it; a cell with nothing left is **empty**.
2. The first row is the **header**. It has exactly seven cells, which are exactly, in this
   order, case-sensitively:

   ```
   id | covers | type | area | level | test | run
   ```

   A column missing, added, renamed (`Id`, `cover`) or moved is an error at the header's
   line (D-3).
3. The second row is the **delimiter row**: seven cells, each one or more `-`, with an
   optional `:` at either end.
4. At least one more row follows. Each is a **test case row** (§6.4), a **row with id
   `-`** (§6.5) or a **retired row** (§6.6, *from 1.3.0*), and has exactly seven cells.

### 6.4 A test case row

| Column | Holds |
|---|---|
| `id` | `T` and a positive integer with no leading zero: `T1`, `T2`, … |
| `covers` | One or more ids of the source Plan (below). Not empty |
| `type` | One value of `tests.types` in `invar.yaml` |
| `area` | One value of `tests.areas` |
| `level` | One value of `tests.levels` |
| `test` | `new`, or the path of an existing test this test case extends (below) |
| `run` | One value of `tests.run`: where the test runs |

**The ids** are unique, contiguous from `T1`, and in table order, counting test case rows
and retired rows (§6.6): a row with id `-` between `T2` and `T3` neither takes a number nor
leaves a gap, and a retired row keeps the number it had.
`T0`, `T01`, `t1`, `T 1` and `T1.` are not ids. `T3` is unique within the ticket's test plan,
and not across tickets, so a test names its ticket and its id, and the row's `covers` in its
last bracket: `SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]` (§15, *from 1.2.0*).

**`covers`** names ids of the source Plan: a criterion, a case or a transition, as
`plan-header.md` §6.7 writes them.

```
covers         = plan-ref *(", " plan-ref)
plan-ref       = criterion-id / case-ref / transition-ref
case-ref       = criterion-id "." case-id
transition-ref = criterion-id "." transition-id
criterion-id   = "AC" number
case-id        = "R" number
transition-id  = "T" number
number         = %x31-39 *DIGIT
```

- Several ids are separated by a comma and one space, as invariant ids are in an `inv`
  cell (`plan-header.md` §6.7). `AC1,AC2`, `AC1 ,AC2`, `AC1;AC2` and `AC1 AC2` are
  errors.
- An id named twice in one cell is read once, as `INV-1, INV-1` is. The order of the ids is
  free.
- `ac1`, `AC01`, `AC1.r2`, `AC1.R`, `AC1-R2` and `R2` alone are errors.
- Naming a criterion and one of its cases in one row (`AC1, AC1.R2`) is allowed.

**`type`, `area`, `level` and `run`** hold one value each: a cell that is empty, or that
holds a comma or whitespace, is an error, since no value of a closed list has either
(`invar-yaml.md` §3.11). Whether the value is on its list is checked against `invar.yaml`
(§8), case-sensitively: `UI` is not `ui`.

**`test`** is exactly `new`, for a test to be written, or a path, for an existing test the
test case extends:

- relative to the root of the test repository, with `/` separators;
- not absolute: no leading `/` or `\`, and no drive letter (`C:`);
- no backslash, no empty segment (`//`), no `.` or `..` segment, no trailing `/`.

The path need not be under `tests.dir` (D-6). **A path that names no file** in the test
repository is a **warning** from `validate`, never a refusal (*new in 1.1.0*, OQ-2 closed):
it catches a typo, and does not block a test plan whose test is being moved. A test file at
the root named `new` cannot be named: `new` is always the keyword.

### 6.5 A row with id `-`

A row whose `id` cell is exactly `-` (a hyphen-minus; `—`, `–` and `--` are errors) says
that ids of the source Plan are **deliberately not covered** by this test plan, and why.

| Column | Holds |
|---|---|
| `id` | `-` |
| `covers` | The ids not covered, in the grammar of §6.4. Not empty |
| `type`, `area`, `level`, `run` | Empty |
| `test` | **The reason** they are not covered |

**The reason** is content (`plan-header.md` §6, D-14: a letter or digit left after HTML
comments, list markers and checkboxes are removed) and is not a placeholder: the
placeholders are those of `plan-header.md` §6.4 (`_none_`, `none`, `n/a`, `tbd` and `todo`,
in any capitalisation, with any emphasis or trailing punctuation, when they are the whole
cell). Why the reason stands in the `test` cell and not in a column of its own is D-5.

**Its kind** (*new in 1.6.0*, D-30). The reason starts with one kind of a closed list, then
says why in words:

```
<kind>: <why>
```

| Kind | Claims | Checked |
|---|---|---|
| `locked-acceptance` | The application's locked acceptance tests cover the ids | Against the stored Plan's `Acceptance` (§8, D-32) |
| `lower-level` | The application's own unit or integration tests cover them | No: the tester's judgment |
| `not-reachable` | They cannot be reached from outside the application | No |
| `no-environment` | There is no environment or test data to test them in | No |
| `accepted-risk` | They are not tested, and the tester accepts it | No; only the tester writes it (§14, D-33) |

`<kind>` is one of the five, written exactly, lowercase, at the start of the cell; then `:`,
then whitespace, then `<why>`, the rest of the cell, which is content and not a placeholder,
by the rule above. Whether a reason has its kind is checked with the stored Plan and the
test plan's `Status`, so it is §8's rule and not §7's (D-31): `check` does not read it.

| Reason | Read as |
|---|---|
| `lower-level: the 404 for another team's order is covered by the application's own request tests` | `lower-level` |
| `accepted-risk: the export is used by two internal people` | `accepted-risk` |
| `later` | **no kind** |
| `covered by the application's tests: the 404` | **no kind**: the word before `:` is more than one word |
| `later: soon`, `Lower-level: the request tests` | **a kind not on the list**: `later`, `Lower-level` |
| `lower-level:`, `accepted-risk: tbd`, `no-environment: n/a` | **no reason after the kind** |
| `lower-level:the request tests` | **no reason after the kind**: no whitespace after `:` |

A row with id `-` may stand anywhere in the table, and there may be several. One id named in
two of them is read once.

**Not covered means not covered.** A `-` row on a criterion excludes the criterion **and
every case and transition of it**; a `-` row on a case or a transition excludes that id
alone. A test case row that names an excluded id is an error at its line: `- | AC2` with
`T4 | AC2.R1`, or `- | AC1.R3` with `T2 | AC1.R3`. Excluding one case of a criterion
whose other cases are tested is allowed: `- | AC1.R3` with `T1 | AC1.R1, AC1.R2, AC1.R4`
says the criterion is tested, case by case, and that one of its cases is left to another
kind of test. Naming `AC1` alone in `T1` would not do: it covers the criterion, not its
cases (§8, D-7).

### 6.6 A retired row

*New in 1.3.0.* A row whose `id` is a test case id and whose `covers` cell is exactly `-`
says that the test case **is one no longer**: the Plan changed, and what it tested is gone.
It keeps the id, so that no other row's id moves and no test is matched to the wrong row
(D-24).

| Column | Holds |
|---|---|
| `id` | `T<n>`, the id the test case had |
| `covers` | `-` |
| `type`, `area`, `level`, `run` | Empty |
| `test` | **The reason** it was retired |

```markdown
| T4 | - |  |  |  | removed: AC1.R3 is no longer in the Plan |  |
```

The reason is held to §6.5's rule: content, and not a placeholder. It has **no kind**
(*from 1.6.0*): a retired row excludes nothing, so it claims nothing about how an id is
tested. A row with id `-` and a retired row are told apart by their `id` cell alone, `-` or
`T<n>`, so `removed: …` is never read as a kind.

**It is not a test case.** It covers and excludes nothing (§8), `results` does not list it,
and a test titled with its id is a note (§15). Its id counts for §6.4 as a test case's
does, so a retired row is never deleted: deleting one leaves a gap, which is an error.

**It is permanent.** A retired row never becomes a test case again, even when the Plan
brings back the id it covered: that id gets a new row, with the next id after the last
row of the table, retired rows included (D-24).

### 6.7 `## Notes for the writer` and `## Open questions`

Optional, after the table, in this order. Free prose for whoever writes the tests: setup the
tests share, data they need, what the tester still has to settle. Absent means none, and a
present section with no content means none as well. The core does not read
`## Notes for the writer`; it reads `## Open questions` as below (*from 1.5.0*).

They are part of the body, so `Approved-checksum` covers them: the notes the writer follows
are notes the tester approved, and so are the answers and the assumptions.

**The questions** (*new in 1.5.0*, D-27). HTML comments are removed first. The section is
read in blocks, and **each block is one question**:

- a **top-level list item**: a line that starts, at its first column, with `- `, `* `, `+ `,
  or digits and `. ` or `) `, with the lines after it that are indented or blank, up to the
  next line that is neither, and with an unindented line right after it, with no blank line
  between, as a lazy continuation. A nested item is part of the item it is in, never a
  question of its own;
- a **paragraph of prose**: lines that are not list items, up to a blank line. It is read
  as a question, because a question written as prose is still one, and `validate` warns
  that it should be a list item.

The test-designer writes each question as `- Q: <the question> Assumed: <what the draft
assumed meanwhile>`. A block in another form is still a question.

**An answer** is the text after an `A:` token, up to an `Assumed:` token or the end of the
block, every run of whitespace one space. `A:` is a token, written exactly, followed by
whitespace or the end of a line, only:

- at the start of a line's text, after the indent and a list marker; or
- after the end of a sentence: `.`, `?`, `!` or `)`, then whitespace.

The first `A:` token of the block is the one read. The question is **answered** when that
text is content (`plan-header.md` §6, D-14: a letter or digit) and not a placeholder
(`plan-header.md` §6.4: `_none_`, `none`, `n/a`, `tbd`, `todo`). Otherwise it is unanswered.

**No question:** no section, a section with no content, or a section whose only content is
one line that is `none` in any capitalisation, emphasis and trailing punctuation, with or
without a list marker: `- None.`, `None`, `- none`, `_none_`.

| `## Open questions` | Read as |
|---|---|
| `- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.` | answered: `No, refunds are SHOP-230.` |
| `- Q: Does the history show who cancelled?`<br>`  Assumed: the customer only.`<br>`  A: Yes, staff too.` | answered, on a continuation line |
| `- Q: Plan A: or B? (see the ticket) A: plan B.` | answered: `plan B.`, after `)` |
| `- Q: Does plan A: the cheapest one, apply to refunds? Assumed: yes.` | **unanswered**: `A:` inside a sentence is no token |
| `- BLOCKER: is a refund expected on cancel? Assumed no.` | **unanswered**: a question in another form |
| `- Q: Refunds? A: TODO`, `A: ?`, `A: -`, `A:` | **unanswered**: a placeholder, or no letter or digit |
| `- Q: Refunds? a: yes`, `Answer: yes`, `Refunds?A: yes` | **unanswered**: not the token |
| `Refunds are still open with the team.` | **unanswered**, a paragraph of prose, with a warning |
| `- None so far, but refunds?` | **unanswered**: more than `none` |

**What reads them.** `validate` warns, at its line, for each unanswered question, and for a
paragraph of prose; a warning refuses nothing, so the test-designer can finish its draft.
`approve` shows every question and refuses while one has no answer, unless the tester
accepts them (§5.3 step 2a). `check` does not read them: a test plan approved is approved,
whatever its questions (D-29). Who may write an answer is §14's.

## 7. Problems `validate` reports from the file alone

Each at its line, every one in one run, as `plan validate` reports a Plan's (`plan-header.md`
§6):

- a header that breaks §4 or §5: a missing key, an empty required value, a value of the
  wrong form, `Ticket` against the directory name;
- a body that does not start with `## Test cases`, another level-2 heading, the optional
  headings out of order or repeated;
- text in `## Test cases` other than the one table, an indented table line, no table;
- a header row that is not the seven columns in order, a missing or malformed delimiter
  row, no row after it, a row with another number of cells;
- an `id` that is neither a test case id nor `-`; test case ids, a retired row's included,
  that repeat, leave a gap or are out of order;
- a `covers` cell that is empty or breaks the grammar;
- in a test case row: an empty `type`, `area`, `level` or `run`, or one with a comma or
  whitespace; a `test` cell that is neither `new` nor a valid path; an excluded id named
  (§6.5);
- in a row with id `-`: a non-empty `type`, `area`, `level` or `run`; a reason that is not
  content or is a placeholder;
- in a retired row (§6.6): the same as in a row with id `-`.

## 8. Against the source Plan and `invar.yaml`

The rule `invar test-plan validate` applies, after §7, with the source Plan stored as
`.invar/tests/<TICKET>/source.md` (§13) and the test repository's `invar.yaml`.

**The source files hold** (*new in 1.1.0*). `source.md` and `source.ref` exist and follow
§13, and the test plan's four `Source-` values equal those of `source.ref`; each that does
not is a problem at its header line, and a `Source-checksum` that does not names
`invar test-plan diff` (§16, *from 1.3.0*). Without the source files, the problem names
`invar test-plan source`.

A retired row (§6.6) is not read here: it names no id, and has no values.

**The values are on their lists.** `type`, `area`, `level` and `run` of every test case row
are values of `tests.types`, `tests.areas`, `tests.levels` and `tests.run`, compared exactly.
Without a `tests` section the command refuses and shows the section to add; with one
that cannot be used, it refuses and names each problem (`invar-yaml.md` §3.11, D-30).

**The ids exist.** Every id in a `covers` cell, of a test case row or of a row with id `-`,
is a criterion, a case or a transition of the source Plan.

**Everything is covered or excluded** (D-7):

- **A criterion** is covered when a test case row names it, or names one of its cases or
  transitions; or excluded when a `-` row names it.
- **A case or a transition** is covered when a test case row names it **itself**; or
  excluded when a `-` row names it or its criterion. A test case row that names only the
  criterion does not cover the criterion's cases and transitions.

Every criterion, every case and every transition of the source Plan is covered or excluded.
One that is neither is an error, named by its id.

**Every reason has its kind** (*new in 1.6.0*, D-30, D-31). The reason of each row with id
`-` (§6.5) starts with a kind of the list and says why after it; each that does not is
named at its line: no kind, a kind not on the list, or no reason after it. A reason that is
not content is §7's problem, and is not named again. And **`locked-acceptance` holds**
(D-32): it is refused unless the stored Plan's `Acceptance` is `required`. The problem names
the value found: `skipped`; or, for an empty or absent `Acceptance`, that the Plan has no
recorded acceptance decision (approved before `plan-header.md` 1.7.0, read as `skipped`).

In a draft, each is a problem. In a test plan that says `Status: approved`, each is a
**warning**, which says the test plan was approved before reasons had kinds and that
approving it again will refuse it: `validate` passes it, and `check` and `results` do not
read it. `approve` holds a new approval to the rule (§5.3 step 2).

## 9. Decisions and their reasons

**D-1 — The approval digest covers the `Source-` lines** (1.0.0). A test plan is approved as
a plan for one Plan, read at one commit. If those lines could change after approval, a test
plan approved against one revision of the Plan could be pointed at another and still read as
approved. They are covered the way `plan-header.md` covers `Acceptance` (its D-19): a fixed
set of header lines, in a fixed order, before the body. Order fixed by the contract, not by
the file, so that reordering the header changes nothing.

**D-2 — The `Source-` values are required in a draft.** A test plan is written from a Plan;
the `Source-` lines say which. Leaving them empty until approval would let a draft be written
from a Plan nobody recorded, and §8 could not be checked before the gate, which is when the
tester needs it.

**D-3 — One table, its columns fixed in name and order.** The table is what a person reads
at the gate and what a command checks. Fixed columns mean every test plan reads the same way,
a diff between two of them is meaningful, and a parser needs no judgement to find a column.
Optional columns can be added later under "absent means the previous behavior".

**D-4 — Only the listed headings.** The prose sections hold notes, not decisions; a free set
of headings would invite a second table, or the rows themselves written as prose, which no
check would read. Two named, optional sections are enough for notes and open questions. A
later version may add a heading; a file without it keeps its meaning.

**D-5 — The reason of a `-` row stands in its `test` cell, not in an eighth column.** The
`test` cell says how an id is tested; for an id that is not, the reason is the answer to the
same question. An eighth column would be empty in every test case row, and widen every table
for the rows that are usually the fewest. The placeholders are those of `plan-header.md`
§6.4, not a list of this contract's own: "not covered, because TBD" is as empty here as
"TBD" is as a criterion.

**D-6 — A `test` path need not be under `tests.dir`.** `dir` is where new tests go. A test
plan often extends a test that predates the section, or that lives elsewhere by the team's
convention, and refusing it would push the tester to write `new` for a test that already
exists.

**D-7 — A case or transition is covered only by name; a criterion by any of its ids.** A
criterion with cases is its cases: a test that covers one of them tests the criterion, so
naming `AC1` beside `AC1.R1` adds nothing. The reverse does not hold: a test of `AC1` says
nothing about which of its rows it exercises, and reading it as covering them all would
make a case silently untested, the gap this format exists to show. Excluding works the other
way, on purpose: a `-` row on a criterion is a statement about all of it (§6.5), so it
excludes its rows and transitions.

**D-8 — No `Approval-id` and no signature yet.** See OQ-1. An approval without them is what
an unsigned `plan approve` writes, and reads the same later when signing is added.

**D-9 — `source` does not verify a signed Plan's `approval.sig`** (1.1.0). A signature is
checked against `.invar/approvers` as the application repository's base branch holds it
(`approval-signature.md` §6). The test repository has neither that file nor the branch, and
the core reaches no network to fetch them. A check against a file the caller supplied would
prove only that the caller had a matching key, so it would be worse than none: it would
look like a guarantee. What `source` checks is what it can check on disk: the Plan is
approved and its checksum holds. The tester, at the test plan's gate, sees the `Source-`
values and can compare them with the pull request.

**D-10 — The Plan under an approved test plan is not replaced** (1.1.0). An approved test
plan was approved for one Plan. Replacing `source.md` under it would leave `check` refusing
for a reason nobody chose, and lose the Plan the approval was given for. So `source`
refuses, naming both checksums, unless `--refresh` is given (D-18). Under a draft,
or with no test plan, the Plan is replaced, and the command says so: a draft has approved
nothing yet. What D-10 guards is the Plan the approval was given for, so the pair the
approved test plan's own `Source-` lines name is written under it: a `source.md` deleted or
damaged, which `check` refuses, is restored by running `source` again with the same Plan
and values. Any other pair, even the same Plan read at another commit or from another pull
request, is refused, as the test plan does not name it.

**D-11 — The Plan verbatim, and where it was read in a file of its own** (1.1.0). The
Plan's `Approved-checksum` covers its body and its `Acceptance` value, so its bytes must not
change, or the checksum could not be computed again. The repository, the pull request and the
commit are therefore not written into it, but beside it, in `source.ref`, with the same
keys and value rules as the test plan's header, so that the two can be compared key by key.

**D-12 — `check` does not apply §8 again** (1.1.0). The approval froze the table, and
`check` holds the source Plan to its checksum, so the ids and the coverage cannot have
changed. The lists in `invar.yaml` can, and a list changed after the approval is the
team's decision, as `BUSINESS_CONTEXT.md` changed after a Plan's approval is
(`plan-header.md` D-22). `validate` and `approve` hold a test plan to the lists as they are.

**D-13 — The source files are denied to every tool, always** (1.1.0). Only
`invar test-plan source` writes them, and nothing a person or an agent does by hand to them
is ever needed. Protecting them only once a test plan is approved would leave the draft
stage, when the test plan is written from them, without a guard.

**D-14 — A flaky test, and an expected failure, are `passed`** (1.2.0). Playwright writes one
`<testcase>` per test and project, from its last attempt: by default a test that failed and then
passed on a retry is a plain pass, and the earlier attempts are seen only with `includeRetries`.
Reading it as anything else under one reporter option would make the same run read two ways, and
Playwright's own exit code passes it. A team that wants a flaky test to count as a failure runs
without retries. A test marked `test.fail()` that failed passed as written.

**D-15 — Skipped in some runs is not a failure** (1.2.0). `test.skip(isMobile, …)` is how a
Playwright suite leaves out a project a test does not apply to. Counting a skipped occurrence
against the row would make such a row fail on every run, so a row passes when one occurrence
passed and none failed, and its line says where it was skipped. Only a row whose every
occurrence was skipped is `not run`.

**D-16 — Two tests for one test case are reported, never chosen between** (1.2.0). A copied
title, or a test left behind by an earlier test plan, gives one row two tests. Choosing one
would attach a result to a test case on a guess, as `test-results.md` D-4 says of tokens.

**D-17 — What no row counts is a note, and changes no exit code** (1.2.0). A test of the ticket
with an id the table does not have is most often one an earlier test plan asked for. The test
plan is what was approved, so the exit code says whether its test cases passed, and the note
says what else is there.

**D-18 — A refresh returns the test plan to draft, and keeps its `Source-` lines** (1.3.0).
A test plan approved for one Plan approves nothing about another, so a new Plan is stored
under it only by making it a draft again, in the same command: there is never a new Plan
under an approval. `Status` and the three approval values are what the CLI writes, as the
guard denies an agent both (§14), and nothing else changes, not one byte of the body. The
`Source-` lines are kept on purpose: they say which Plan the draft was written for, which is
what `diff` compares with (§16), and `validate` refuses the draft until whoever updates it
copies the new values from `source.ref`, a deliberate step. The test plan is written
first, then the pair: if the pair cannot be written, a draft with the pair it was approved
for is left, which approves nothing, and `--refresh` run again under the draft stores the
new Plan.

**D-19 — The same Plan is not a refresh** (1.3.0). A refresh is for a Plan that changed.
When the Plan of the pull request has the checksum the approved test plan names, it is the
same Plan, read at a later commit or from another pull request: nothing is written, and the
approval stands. The pull request's head moving on for code says nothing about the tests.

**D-20 — The previous Plan comes from history, checked by its checksum** (1.3.0). The test
plan already names where its Plan was read, and the application's history holds it at that
commit, so no second copy is kept in the test repository. `diff` uses a previous Plan only
when its `Approved-checksum` is the test plan's `Source-checksum` and holds, so the
comparison is always with exactly the Plan the test plan was written for. When the skill
cannot fetch it (the commit was rebased away, the branch deleted), the core looks in the
test repository's own history for a `source.md` with that checksum: choosing a revision is
a check, not the skill's judgement. If neither has it, `diff` says the previous Plan is not
available and the whole test plan is to be reviewed: never a guess.

**D-21 — "Changed" is by id and by text** (1.3.0). The id is the join key between the Plan
and the test plan, so the comparison is by id, with each id's text read by the Plan's own
parsers, whitespace runs read as one space. Renumbering, `AC3` becoming `AC2` after `AC2`
was removed, shows as `AC2` changed and `AC3` removed: guessing that an id moved would
attach the test cases of one criterion to another on a resemblance. A diagram's lines
without an id are not compared: no test case can name them.

**D-22 — What changed is kept beside the test plan, in `changes.txt`** (1.3.0). The
test-designer is started with the ticket line only and cannot fetch from GitHub, and the
tester needs what changed until the test plan is approved again. So `diff` writes what it
printed to `.invar/tests/<TICKET>/changes.txt`, only the CLI writes it, and `diff` without
`--previous` prints it whenever its arrow names the stored Plan, whatever the test plan's
header says by then. It is a record, not a boundary: what the tester approves is the test
plan, against the stored Plan.

**D-23 — `--refresh` and `diff` are an agent's to run** (1.3.0). Neither can approve
anything: `--refresh` takes an approval away, for the tester to give again, and stores only
an approved Plan whose checksum holds (§13.3 step 2); `diff` reads and writes a record. The
skill runs both, so the tester does not have to.

**D-24 — A test case that is one no longer is retired, not deleted, and its id is never
used again** (1.3.0). A test is matched to its row by the ticket and the id (§15), and the
e2e-writer updates the test that already carries a row's id. Deleting a row and moving the
later ids down would match the removed row's test to the row after it, and call the test of
that row stale. A retired row keeps the id in the table, where `validate` sees it, so
deleting one is the gap §6.4 already refuses, and a new row takes the next id after it.
Retired is permanent: bringing a retired row back would match it to a test the e2e-writer
reported as stale, written for what the Plan said before. Allowing gaps in the ids was the
alternative, but the highest id ever used would then be known only from history, not from
the file.

**D-25 — `Approved-time` is an optional record, outside the approval digest** (1.4.0).
`Approved-at` holds a date, which cannot order an approval and a report of the same day, and
the morning's run is exactly the one a refresh and an afternoon approval leave behind (#265).
So an approval records its moment too, in UTC, in whole seconds, from the same git clock as
`Approved-at`: `git var GIT_COMMITTER_IDENT`, as every date the core writes. Taking it from
git keeps the date and the time one moment, and lets a test fix both. It also means that
`GIT_COMMITTER_DATE` moves it: a value left set in the shell, from a rebase or a rewrite of
history, dates the approval wrongly, and an old report could then read as fresh. `approve`
prints the time it wrote, so the tester sees it.

It is **optional**, not a fourth required approval key, so that every test plan approved
before 1.4.0 stays approved, and is not "approved without its values": absent means the
previous behavior, an age that cannot be checked. The guard denies it to an agent's tools as
it denies the other approval values (§14).

It is **not in the approval digest** (§5.2): adding it would change the checksum of every
approved test plan, and what is approved is the test plan, not the moment. It is a record,
as `Approved-by` is, not a boundary. A person who edits it by hand to make an old report
read as fresh gains nothing they could not have by approving again, and the report's own
`timestamp` is only as trustworthy as whoever ran the tests. The age check is there so that
a tester notices a stale report, not to stop one who means to deceive.

**D-26 — A report made before the approval is stale, and is not read** (1.4.0). A test is
matched to its row by the ticket, its id and its covers, and none of them changes when only
the text of a covered id does. After `source --refresh` and a new approval, an old report
matched every row as before, and read as passed (#265). So a report is dated (`test-results.md`
§2.5) and compared with `Approved-time`:

- **Strictly after, in whole seconds.** A report's fraction of a second is cut off, and the
  same second as the approval is stale: an approval written `10:30:12` may have happened at
  `10:30:12.9`, and the safe side is to run again.
- **A stale report's test cases are dropped before matching**, rather than counted and
  flagged. Counted, one stale file among fresh ones could still make a row passed, or make
  it `several`; dropped, a row passes only on a run made after the approval. A row whose
  only test is in a stale report says so, `not run (stale report)`, not `no test`, which
  would send the tester looking for a test that exists.
- **A stale report fails the results**, even when every row passed in another report: the
  tester gave it, and should know it was not read.
- **An age that cannot be checked is a warning, and the exit code is as before.** A report
  with no `timestamp` (PHPUnit, Pest), one with a local time and no zone (Maven Surefire),
  or a test plan approved before 1.4.0 read as they did; refusing them would break every
  such setup for a check they cannot pass. **No zone is ever assumed**: a guess would make
  a stale report fresh as easily as the reverse.
- **Clocks.** The approval is dated on the tester's machine and the report often in CI. A CI
  clock a few minutes behind makes a run just after the approval read as stale. That is the
  safe side, so it stays; the `stale report:` line says to check the clocks when the gap is
  under 10 minutes.

**D-27 — A question is any block of `## Open questions`, and an answer is an `A:` at a
sentence's start** (1.5.0). The approval must not pass a question the tester did not see
(#267), so where reading is in doubt the reader goes to the side of "unanswered": a block in
another form than `- Q: … Assumed: …` is a question, prose is a question, and only an exact
`none` means there is none. The answer borrows the form of a Plan's
`## Open questions / answers` (`- Q: … A: …`). `A:` counts only where an answer starts: at a
line's start, or after a sentence ends. Read anywhere after a space, `Does plan A: the
cheapest one, apply?` would read as answered, the one error that goes to the unsafe side. An
answer that says nothing, or a placeholder, is no answer, by the rule the contracts already
use for a reason (`plan-header.md` §6.4, D-14). An answer runs up to `Assumed:`, so that the
two can be written in either order.

**D-28 — An answer is the tester's, and the guard denies it to an agent** (1.5.0). An answer
an agent writes would satisfy the tester's gate on the tester's behalf, as an approval value
would (`CLAUDE.md` principle 6). The test-designer is told never to write one, which is a
convenience; the guard holds the same rule on the edit's text, as it holds the approval
values (§14). It compares answers, not lines, so the test-designer can rewrite a draft on a
refresh and keep the tester's answers. As every rule of §14, it is a convenience against an
agent's tools and not a boundary against the shell: the boundary is that `approve` is a
person's command, and shows every question and its answer before it records anything.

**D-29 — An unanswered question refuses the approval, unless the tester accepts it, and the
acceptance is counted** (1.5.0). The test-designer cannot stop to ask, so it writes what it
assumed and goes on; the tester then answers in the file, or accepts the assumptions as they
stand, explicitly, with `--accept-open-questions`. Refusing by default is what makes the
question seen; the flag keeps a tester who agrees with the assumptions from having to copy
them into answers. The count is recorded in `Accepted-open-questions`, outside the digest,
as `Approved-time` is (D-25): the body already says which questions have no answer, and the
count says that a person accepted them, which a test plan approved before 1.5.0 cannot say.
The flag with nothing to accept is a note, not an error, so a button or a script that always
passes it does not fail, and not silent, so a slip is seen. `check` does not refuse an
approved test plan with unanswered questions: it was approved by a person, before 1.5.0 or
with the flag, and the digest holds what they approved.

**D-30 — A reason starts with a kind of a closed list** (1.6.0). An exclusion is where a gap
in testing is accepted, and any text passed as its reason: `later` excluded a whole Plan
(#268). The why stays free text, as only a person can judge it; the kind is what a command
can count and, for one kind, check. Five kinds name the reasons a team gives: the gap is
covered elsewhere (`locked-acceptance`, `lower-level`), cannot be tested from outside
(`not-reachable`, `no-environment`), or is not covered and accepted (`accepted-risk`). The
form `<kind>: <why>` is the shape of a retired row's `removed: …`, readable in a table cell
and with no column added (D-5). A reason after the kind is held to the content rule, so
`accepted-risk: tbd` says nothing, as `tbd` alone does.

**D-31 — Refused in a draft and at a new approval; a warning on an approved test plan**
(1.6.0). This is the one exception, in this contract, to "a valid file stays valid"
(`README.md`, stability from 1.0): a draft whose reason has no kind was valid under 1.5.0 and
is refused from 1.6.0. A draft is not a decision: it is a working file that must pass
`validate` again to be approved, so refusing it only at `approve`, with a warning before,
breaks the same files later, after the test-designer's `validate` loop could have fixed
them. What the rule protects is the decision: **a test plan approved before 1.6.0 stays
approved**. `check` and `results` do not read the kind, `validate` warns, and `approve` of
an unchanged one says it is already approved. A new approval, `--reapprove` included, is a
new decision, and is held to the rule; so is a test plan `source --refresh` returns to
draft.

**D-32 — `locked-acceptance` is checked against the stored Plan's `Acceptance`** (1.6.0). It
is the one kind the test repository can check: a Plan approved without
`Acceptance: required` had no acceptance tests written and locked (`plan-header.md` §5),
so the claim is false. An empty or absent `Acceptance` reads as `skipped`, as
`plan-header.md` §5.1 says, and the message names it as a Plan with no recorded decision,
so the tester is not told of a value the file does not hold. Whether a locked test for the
excluded id exists is not checked: the test repository cannot read the application's
without the network (`CLAUDE.md` principle 2).

**D-33 — `accepted-risk` is the tester's, and the guard denies it to an agent** (1.6.0).
Accepting that an id goes untested is a person's decision (`CLAUDE.md` principle 6), as an
answer to an open question is (D-28). The test-designer writes a test case and asks under
`## Open questions` instead; the tester changes the row. The guard compares rows, not lines,
for the reasons of D-28, and as every rule of §14 it is a convenience against an agent's
tools: the boundary is that the tester approves the table, with the count of each kind in
front of them (§5.3 step 4).

**D-34 — No test case is a warning, not a refusal, and `results` says so in its summary**
(1.6.0). A ticket whose every id is excluded with a true kind can be right: a change of a
background job no end-to-end test reaches. So `approve` warns and refuses nothing, and the
counts say why. `results` printed `0 of 0 test cases passed`, which reads as a success; it
now says `no test case to check` in its summary line and in a warning, and never `passed`.
Its exit code stays 0, as §15 says: nothing failed, and the warning and the summary carry
the fact. A script that must fail on it reads the summary.

**D-35 — A test plan is closed by deleting it, and only what git still holds is deleted**
(1.7.0, #281). The test plan and the copy of the Plan are working files, as the Plan is in the
application: kept after the ticket is finished, the copy reads as current and nobody keeps it
so. What stays is the tests. So `done` deletes, and does not archive or mark. git's history
is where a closed test plan is read again, and this is why the last commit must hold the text
that is deleted, whatever is done with the deletion: `--no-commit` and a project outside git
lose it just the same. `--discard-uncommitted` says so in its name. The table and the
coverage are printed for the case git does not cover: after a squash merge, no commit of the
main branch may hold the test plan.

It deletes four files by their exact paths, and commits those paths. `invar done` commits a
whole Plan directory, which holds only Invar's files; a tester may keep notes beside a test
plan, and a commit of the directory would take in their uncommitted edits. The ticket is
always given: a test repository's branch often serves several tickets, and a wrong guess
deletes. Without `--results` it closes all the same and says that no results were checked:
the reports often live in CI, and the tester has read them there.

**D-36 — Tests of an earlier test plan are listed before a new one is written** (1.7.0,
#281). The ids of a new test plan start at `T1` (§6.4), and `results` (§15) and the
e2e-writer find a test by the ticket and the id. A test of the closed one can therefore be
counted for a new test case, or be overwritten. Going on from the last id would need the
closed test plan, which is gone, and a rule for tests someone retitled. Whether an old test is
still needed is the tester's to say, so `source` lists them and refuses nothing. It lists too
much rather than too little: a title too many costs the tester a look, and one that is missed
is overwritten with no warning. So, unlike `results`, it also takes a line that does not name
the ticket, in a file that does (§13.3 step 5).

**D-37 — A stored Plan with no test plan is removed by the same command** (1.7.0, #281).
`source` stores the Plan before there is a test plan, and a tester can stop there: at the
`earlier tests:` line, or after `--refresh` on a closed ticket. Nothing else would remove the
files. Nothing is checked, since nothing was approved, and the last commit need not hold them:
the Plan can be fetched again. The output says there was no test plan, so that nobody takes it
for a test plan that was closed.

## 10. Open questions

**OQ-1 — Signed test plan approvals.** A test plan approval writes no `Approval-id` and no
signature, even when `approval.signed` is `true` in the test repository's `invar.yaml`
(§5.3, D-8). Whether it should, and with which statement (`approval-signature.md` §3 signs a
Plan's ticket, checksum and id) is still open. #230 did not take it: a statement for a test
plan is a change of `approval-signature.md`, and the test repository's approvers are a
decision of their own. Adding it later is an optional key, under "absent means the previous
behavior".

**OQ-2 — Whether `validate` checks that a `test` path exists.** *Closed in 1.1.0:* a path
that names no file is a warning from `validate`, never a refusal (§6.4).

**OQ-3 — Re-approval, and back to draft.** *Partly closed in 1.1.0:* `invar test-plan
approve` refuses an approved test plan that changed, or whose approval values are missing,
unless `--reapprove` is given, as `plan approve` does (`plan-header.md` D-12); one that is
unchanged is left as it is (§5.3). *Closed in 1.3.0:* `invar test-plan source --refresh`
sets `Status: draft` again when the source Plan changed after the test plan was approved
(§13.3, D-18), and `invar test-plan diff` says what changed (§16).

## 11. Version history

**1.7.0 — closing a test plan (#281).**

- New §17: `invar test-plan done` deletes `test-plan.md`, `source.md`, `source.ref` and
  `changes.txt` of a ticket, stages the deletion, and commits it alone when a flag,
  `done.commit` or the slash command says so. New D-35. For a ticket with no test plan it
  removes the stored files that were left (§17.4, D-37).
- §13.3: when the ticket has no test plan, `source` lists the tests that already have a test
  case id of it, on an `earlier tests:` line (D-36); with `--refresh` it also says that there
  is `no test plan:` to refresh, and names the command that starts one.
- §15: `results` for a ticket with no test plan names that command too.
- §14: the guard denies an agent `invar test-plan done`.

**Why:** the flow in a test repository had no end: every finished ticket left its test plan
and a copy of a Plan the application had already deleted (#281).

**Compatibility:** no key, value or valid file changes. `source` prints more lines after the
ones it had, only for a ticket with no test plan; `results` for such a ticket still exits 1,
with one `error:` on stderr instead of the list of problems on stdout.

**1.6.0 — the kind of an exclusion, and a test plan with no test case (#268).**

- §6.5: a `-` row's reason starts with a kind of a closed list, then why (D-30); §6.6: a
  retired row's reason has none. §8: each reason without its kind is refused in a draft and
  a warning on an approved test plan (D-31); `locked-acceptance` is refused unless the stored
  Plan says `Acceptance: required` (D-32).
- §5.3: a new approval, `--reapprove` included, holds every reason to its kind; `approve`
  prints a `Coverage:` line that counts the ids covered and excluded by kind, and warns of a
  table with no test case (D-34).
- §15: a test plan with no test case says `no test case to check`, in its summary and in a
  warning, never `passed`; it still exits 0 (D-34).
- §14: the guard denies an agent a new `accepted-risk` row (D-33).
- Examples 12.1, 12.3 and 12.18 give their reasons a kind: `lower-level`, the kind that is
  true for a Plan approved with `Acceptance: skipped`. 12.2's `Approved-checksum` is
  regenerated by the real `approve`, from `sha256:a37a8b81…` to `sha256:0a9c500d…`. New
  examples 12.23 to 12.25.

**Why:** a reason was checked only for being text. One row with `later` excluded a whole
Plan, and `results` then printed `0 of 0 test cases passed` and exited 0; and
`covered by the developer's locked acceptance tests` was accepted against a Plan approved
with `Acceptance: skipped`, as example 12.1 itself showed (#268).

**Compatibility:** **the one exception to "a valid file stays valid"** (D-31): a draft whose
reason has no kind, valid under 1.5.0, is refused by `validate` and `approve` until the
reason starts with its kind. A draft is a working file, not a decision; every approved test
plan stays approved: `check` and `results` read no kind, `validate` passes it with a warning
per reason, `approve` says it is already approved, and only `--reapprove` or
`source --refresh`, which start a new approval, hold it to the rule. The output of
`results` changes for a test plan with no test case, its exit code does not.

**1.5.0 — open questions, answered or accepted at the approval (#267).**

- §6.7: what a question of `## Open questions` is, what answers it, and what means none
  (D-27); `validate` warns for each unanswered question.
- §5.3 step 2a: `approve` prints every question, and refuses while one has no answer, unless
  `--accept-open-questions`; it applies under `--reapprove`. §5: the optional key
  `Accepted-open-questions`, written by `approve`, emptied by `source --refresh` (§13.3),
  outside the digest (§5.2) (D-29).
- §14: the guard denies an agent an answer it did not find in the file, and the new key
  (D-28).
- Examples 12.21 and 12.22.

**Why:** a question the test-designer could not settle stayed in the draft, `validate`
passed it, and `approve` recorded the approval without mentioning it, so the tests were
written on an assumption nobody confirmed (#267).

**Compatibility:** a test plan with no section, an empty one or `- None.` is approved as
before. A draft with an unanswered question was approved before, and is now refused unless
the flag is given. Every approved test plan stays approved: `check` reads no question, and
an absent `Accepted-open-questions` means none was accepted, or an approval before 1.5.0.
The approval digest of every test plan is unchanged.

**1.4.0 — the time of an approval, and results from a report made before it (#265).**

- §5: the optional header key `Approved-time`, written by `approve` (§5.3), emptied by
  `source --refresh` (§13.3), denied to an agent (§14), outside the approval digest (§5.2).
  §5.1: an approved test plan without it is still complete.
- §15: each report's time (`test-results.md` §2.5) and its age against `Approved-time`
  (step 2a); a stale report's test cases are not read; the row state
  `not run (stale report)`; the test plan's line and a line per report; warnings for an age
  that cannot be checked; a stale report exits 1.
- D-25, D-26. Example 12.2 has `Approved-time`; example 12.15 shows the new lines.

**Why:** after `source --refresh` and a new approval, `results` read a report made before it
as passed: the match by ticket, id and covers does not change when only the text of a
covered id does, and the output said neither when the report was made nor which Plan it was
compared with (#265).

**Compatibility:** a test plan without `Approved-time` is valid and approved as before, its
approval digest unchanged; `results` reads its reports as before, with a warning, and exits
as before. A report without a `timestamp`, or with one without a zone, does the same. The
first line of `results` is still the summary, followed by new lines; its summary says how
many reports are stale, when any is. The approval digest of every test plan is unchanged.

**1.3.0 — a Plan that changed after the test plan was made (#233).**

- §13.3: `invar test-plan source --refresh` returns an approved test plan to draft, keeping
  its `Source-` lines and body, then stores the new Plan; with the same Plan it writes
  nothing. A line `previous: …` names the Plan the test plan was written for when it is not
  the stored one. D-10 now names `--refresh`; refusing without it stays the default.
- New §16: `invar test-plan diff`, the previous Plan from `--previous`, `changes.txt` or the
  test repository's history, checked by its checksum; what "changed" means; the output; the
  exit code. New file `changes.txt` (§2, §14).
- §5.4: `check` names a stale source. §8: a `Source-checksum` that differs names `diff`.
- New §6.6: a retired row, `T<n>` with `covers` `-` and a reason, which keeps its id and is
  not a test case; §6.3, §6.4, §7, §8 and §15 name it. The prose sections are now §6.7.
- D-18 to D-24. OQ-3 closed. Examples 12.16 to 12.20. #241, a duplicate of #233, is no
  longer named.

**Why:** the Plan in the application can return to draft after review comments, be revised
and approved again, and the tester must not test the old version without knowing (#233).

**Compatibility:** without `--refresh`, `source` behaves as before, but for the `previous:`
line it may print after its first two. Every test plan that was valid stays valid. A test
plan whose stored Plan is not the one it names was refused by `check` before, and still is,
in other words. Absent `changes.txt` means no refresh was compared. A retired row was an
error before, as `-` is not a `covers`; a test plan without one reads as it did.

**1.2.0 — results per test case from a JUnit report (#232).**

- New §15: what `invar test-plan results` reads, how a test is matched to a test case (the
  ticket, one test case id, the row's covers in the last bracket), the five states, what it
  prints, and its exit code. D-14 to D-17. Example 12.15.
- §6.4: a test names its ticket as well as its id, since ids restart at `T1` for every ticket.

**Why:** the tester needs to know which approved test cases passed, and a suite's report holds
every ticket's `T1` (#232).

**Compatibility:** every test plan that was valid stays valid, and no command reads one
differently. A test titled before 1.2.0 without its ticket is not read by `results`; the title
convention of the e2e-writer changes in the same release.

**1.1.0 — the source files, the commands and the guard (#230).**

- New §13: `source.md`, the approved Plan byte for byte, and `source.ref`, four `Key: value`
  lines saying where it was read; what `invar test-plan source` checks and writes, and when
  it refuses to replace the Plan (D-10, D-11). Under an approved test plan it writes only
  the pair the test plan's `Source-` lines name, which restores a deleted or damaged one,
  and prints `restored`. §1, §2 name them.
- §5.3: what `invar test-plan approve` does, in order, with `--reapprove` as in
  `plan-header.md` D-12 (OQ-3 partly closed). New §5.4: what `invar test-plan check` passes
  and prints, without §8 (D-12).
- §6.4: a `test` path that names no file is a warning (OQ-2 closed). §8: the source files
  hold, and the `Source-` values equal `source.ref`'s.
- New §14: what `invar plan guard` denies (D-13), a test plan whose `Status` cannot be
  read included. D-9: `source` does not verify
  `approval.sig`. OQ-1 stays open. §5.1 cited example 10.9 for 12.9.
- Examples 12.12 to 12.14.

**Why:** the commands that read a test plan need the Plan it was written from on disk, as
the core reaches no network, and the format said only that file's name (#230).

**Compatibility:** every test plan that was valid stays valid. Nothing read `source.md`
before; a test plan without the source files was never checked against a Plan, and is now
refused by `validate` until `invar test-plan source` stores one.

**1.0.0 — initial version (#229).**

- The path, the header with its four `Source-` fields and the approval keys, the approval
  digest over the `Source-` lines and the body, the `## Test cases` table with its seven
  columns, test case rows and rows with id `-`, the two optional prose sections, the
  problems found from the file alone, and the rule against the source Plan and
  `invar.yaml` that `invar test-plan validate` applies.
- D-1 to D-8, OQ-1 to OQ-3, examples 12.1 to 12.11.

**Why:** a tester planning end-to-end tests from an approved Plan needs that plan to be as
explicit and checkable as the Plan itself: which ids each test case covers, which ids are
deliberately left out and why, and an approval that freezes it (#229).

**Compatibility:** a new file in a new place. Nothing that exists changes meaning.

### 12.15 `results` — the real Playwright report, against 12.2

The test plan of 12.2, with its source files, and
`contracts/fixtures/junit/real/playwright-1.66.1-file.xml`:

```
results: SHOP-214 — 2 of 4 test cases passed, from 1 report
test plan: approved 2026-12-21T09:12:05Z, for example/shop#88 at b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
report: results/junit.xml, made 2026-12-21T09:50:20Z
T1 passed: SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1] (tests/orders/cancel.spec.ts), 2 runs
T2 failed: orders › cancel › SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2] (tests/orders/cancel.spec.ts), failure in 1 of 2 runs (mobile): the 403 on a small screen
T3 failed: SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3] (tests/orders/cancel.spec.ts), failure in 2 of 2 runs (desktop, mobile): the cancel of a shipped order
T4 passed: SHOP-214 › T4: the history shows the cancel [AC3] (tests/orders/history.spec.ts), 2 runs
```

The report's suites start at `2026-12-21T09:50:20.338Z`, after the approval at `09:12:05`:
it is fresh. It exits 1. T4 failed on its first attempt in both projects and passed on the retry (D-14).
On stderr, a note each for `SHOP-214 T5`, `T9`, `T6` and `T7`, which the table does not have,
and for the second `SHOP-214 T2`, whose bracket covers `AC1.R2` only. `SHOP-300 T1` and the `T1`
with no ticket are not read. With `playwright-1.66.1.xml` as well, the same test cases read the
same, each from 4 runs, and `<where>` is still the `file` the second report has.

## 13. The source Plan: `source.md` and `source.ref`

*New in 1.1.0.* Two files beside the test plan, written together by
`invar test-plan source`, and by nothing else (§14):

```
.invar/tests/<TICKET>/source.md
.invar/tests/<TICKET>/source.ref
```

### 13.1 `source.md`

The Plan, **byte for byte** as the command was given it (D-11): a Plan in the form of
`plan-header.md` §3 to §6, with `Status: approved`, the three approval values, and an
`Approved-checksum` equal to its approval digest (`plan-header.md` §5.3, D-19). Its
`Ticket` is the test plan's ticket. Its path and directory name are not a Plan's
(`plan-header.md` §2), and it is not held to a `BUSINESS_CONTEXT.md`: the application's is
not in the test repository, and the approval already was.

It **holds** when it is still all of that. Every command that reads it checks it first.

### 13.2 `source.ref`

Where the Plan was read. Its form is fixed, so that it can be read without judgement:

1. **Encoding and line endings** as §3: UTF-8, a BOM ignored, `\n`, `\r\n` and `\r` all
   accepted. The text is read **after canonicalization** (§4d): trailing whitespace on a
   line and trailing blank lines do not count.
2. It is then **exactly four lines**, in this order:

   ```
   Source-repository: <value>
   Source-pr: <value>
   Source-commit: <value>
   Source-checksum: <value>
   ```

   Each is the key, written exactly, a colon, one space and the value. No delimiters, no
   comments, no blank line between them, no other key, and no key twice: a line out of
   order, a missing or an unknown key, and a duplicated one are each a problem at its line.
3. **The values** follow the rules of the same keys in the test plan's header (§5).
4. **`Source-checksum` equals `source.md`'s `Approved-checksum`.** A pair that disagrees,
   such as one left by a write that stopped halfway, is refused by every command that reads
   it.

`invar test-plan source` writes it with `\n` endings and a final newline.

### 13.3 What `invar test-plan source` checks and writes

```
invar test-plan source <TICKET> --plan <PATH> --repository <owner/repo> --pr <N> --commit <SHA> [--refresh]
```

The skill fetches the Plan from the application's pull request, outside the core, which
reaches no network; the command checks it and stores it. In order:

1. `<TICKET>` has the form of §5, and `--repository`, `--pr` and `--commit` the forms of
   `Source-repository`, `Source-pr` and `Source-commit` (§5). Each that does not is refused,
   by name.
2. The file `--plan` names is a Plan, `approved`, with the three approval values, and its
   `Approved-checksum` holds (§13.1). A draft, an approval no command recorded, and a Plan
   changed after approval are each refused in their own words. So is a Plan whose `Ticket`
   is another ticket. A signature beside it, `approval.sig`, is not verified (D-9).
3. **The Plan under an approved test plan is not replaced** (D-10). When
   `.invar/tests/<TICKET>/test-plan.md` says `Status: approved`, and `source.md` or
   `source.ref` would change:
   - if the new pair's four values, `Source-repository`, `Source-pr`, `Source-commit` and
     `Source-checksum`, equal the test plan's own `Source-` values, the pair is the one the
     approval was given for, and it is written: this **restores** a `source.md` or a
     `source.ref` that was deleted or damaged;
   - otherwise, if the pair would not change, nothing is written and the command prints
     `unchanged`;
   - otherwise, **with `--refresh`** (*new in 1.3.0*, D-18): if the new Plan's checksum is
     the test plan's `Source-checksum`, it is the same Plan, and nothing is written (D-19).
     Else the test plan is returned to draft, written atomically and first: `Status: draft`,
     `Approved-by`, `Approved-at` and `Approved-checksum` emptied, and `Approved-time` and
     `Accepted-open-questions` when the key is there (*from 1.4.0*, *1.5.0*), their keys kept, no key added, and nothing else, not the `Source-` lines, the comments, the line endings or one byte of
     the body. Then the pair is written, as step 4 says;
   - otherwise the command refuses, naming the pair the test plan names, the stored Plan's
     checksum when there is one, and the new pair, and that `--refresh` returns the test
     plan to draft.

   A test plan whose `Status` cannot be read is treated as approved; when its `Source-`
   values cannot be read either, nothing matches them, and every pair is refused. Such a
   test plan, or an approved one that breaks a rule of §4 to §7, cannot be returned to
   draft byte for byte, and `--refresh` refuses it too.

   Under a draft test plan, or none, `--refresh` changes nothing: the pair is stored or
   replaced as without it. Under none, the output says so (step 5).
4. **Write** `source.md` and `source.ref` as a pair: both are written to temporary files
   first, then put in place, `source.md` first; if the second cannot be, the first is put
   back as it was. Whatever is left, a pair that disagrees is refused by its readers
   (§13.2 rule 4).

5. **The tests of an earlier test plan** (*new in 1.7.0*, D-36). When the ticket has no
   `test-plan.md`, never written or closed (§17), whatever step 4 did, the last lines are:
   - with `--refresh`, `no test plan: <TICKET> has none, …`, naming
     `/invar:test-plan <TICKET> <PR link>`, which starts one, and `/invar:test-done <TICKET>`,
     which removes the stored Plan (§17.4);
   - when a file under `tests.dir` that names the ticket (`test-results.md` §4.4) has a line
     listed below, `earlier tests: …` with their number, then two spaces and
     `<path>:<line>  <title>` for each, by file. Files are searched as `test-plan-render.md`
     §5.3 searches them: as text, whatever the language.

   A line is listed when it has a test case id `T<n>` (`test-results.md` §4.3), and:
   - it names the ticket. The title shown is the line from the ticket to its last `]`; or
   - it has a bracket of valid `covers` (§6.4), and does not name another ticket instead: a
     test in a describe block that names the ticket, `SHOP-214 › T2: …`. The title shown is
     the line from the `T<n>` to the end of the last such bracket.

   Another ticket is named instead when an id of the same project, such as `SHOP-300`, is
   before the `T<n>`, or an id of any project is directly before it, as in `CART-7 T2: …`.
   `UTF-8` has the form of a ticket id too, so elsewhere on the line one of another project
   excludes nothing. A line whose only `T<n>` is that of `AC1.T3` has no test case id.

   They refuse nothing. Without a usable `tests` section the search is not made, and a
   warning says so.

If the test plan cannot be returned to draft, nothing is written. If the pair cannot be
written after it was, the draft stays, with the pair it was approved for: consistent, since
a draft approves nothing, and completed by running the command again (D-18).

It prints what it did: `stored`, `unchanged`, `restored` with the checksum, `replaced` or
`refreshed` with the earlier checksum and the new one, then `  source.ref: <repository>#<pr>
at <commit>`. With the same Plan under `--refresh` it prints only `unchanged: <path>
(<checksum>) is the Plan the test plan names, read at <commit>; nothing to refresh`.

**The previous Plan** (*new in 1.3.0*). When a test plan is there and its `Source-checksum`
is not the stored Plan's, a last line names the Plan it was written for, which is where
`invar test-plan diff` starts (§16):

```
previous: <repository>#<pr> at <commit> (<checksum>)
```

## 14. What `invar plan guard` denies

*New in 1.1.0.* As for the Plan, the guard is a convenience and the checksums are the
boundary: a `Write` or `Edit` hook never sees a file changed through the shell, and
`invar test-plan check` catches every such change.

- **`.invar/tests/<TICKET>/test-plan.md`**: an edit when it says `Status: approved`; and an
  edit of a draft, or the file written for the first time, that would leave
  `Status: approved` or an approval value (`Approved-by`, `Approved-at`, `Approved-time`,
  `Accepted-open-questions`, `Approved-checksum`) it did not have. Only `invar test-plan approve` writes them.
  `Approved-time` is guarded though a test plan need not have it (*from 1.4.0*, D-25).
- **An answer in `## Open questions`** (*new in 1.5.0*, D-28): an edit of a test plan, or
  the file written for the first time, that would leave an answer (§6.7) the file did not
  have, word for word. Keeping the tester's answers, moving or rewording a question with
  its answer unchanged, adding a question with no answer, and removing an answer pass. When
  the guard cannot tell the file the call would leave, the text it writes is read as the
  section itself, and any answer in it is denied: this may over-deny, never under-deny.
- **An accepted risk** (*new in 1.6.0*, D-33): an edit of a test plan, or the file written
  for the first time, that would leave a row with id `-` whose reason has the kind
  `accepted-risk` (§6.5) the file did not have. A row is compared by its cells, each
  trimmed, so realigning the table passes; so do keeping the tester's row, removing it, and
  a row of another kind. A row of the table is any line that starts with `|`, read without
  the rest of §6, so a file that breaks a rule is read too. As for answers, a text the guard
  cannot place is read alone, and any such row in it is denied.
- **`.invar/tests/<TICKET>/test-plan.md` whose `Status` cannot be read**, or that is not
  valid UTF-8: every edit. `invar test-plan source` treats such a file as approved (§13.3),
  and the guard does the same, so an edit cannot turn a damaged approved test plan into a
  draft. An agent that wrote a draft with a broken `Status` line asks the tester to fix it.
- **`source.md` and `source.ref`** beside it: every `Write` and `Edit`, always (D-13).
- **`changes.txt`** beside it (*new in 1.3.0*): every `Write` and `Edit`, always. Only
  `invar test-plan diff` writes it (§16, D-22).
- **A shell command that runs `invar test-plan approve`**: approving a test plan is the
  tester's decision, made from their own terminal. The command is developer-only, as
  `invar plan approve` is.
- **A shell command that runs `invar test-plan done`**, with any flag (*new in 1.7.0*):
  closing a test plan is the tester's decision too, as `invar done` is the developer's (§17).

## 15. What `invar test-plan results` reports

*New in 1.2.0.* `invar test-plan results <TICKET> --results <REPORT>... [--report-root <DIR>]`
says, for each test case of an approved test plan, whether its test passed in the team's own
JUnit reports. It is the tester's report: nothing in the application repository reads it or
waits for it.

**1. The test plan.** Everything `check` passes (§5.4), or it refuses as `check` does, and
reads no report. When there is no test plan, the refusal names `/invar:test-plan <TICKET>
<PR link>`, which starts one (*from 1.7.0*).

**2. The reports.** Every report is read by `test-results.md` §2.4, without `file` required,
with `--report-root` as §3.1 says, and its time by its §2.5. A report that cannot be read is
refused, every one named, and nothing is reported.

**2a. The age of each report** (*new in 1.4.0*, D-26). Against `Approved-time`, a report is:

| Age | When |
|---|---|
| `fresh` | Its time, in whole seconds, is **strictly after** `Approved-time` |
| `stale` | Its time is `Approved-time` or before it: the same second is stale |
| `unknown` | It has no time (`test-results.md` §2.5: no `timestamp`, one without a zone, one that cannot be read), or the test plan has no `Approved-time` |

**A stale report's test cases are not read** in step 3: no row can pass, fail or be several
on them, alone or with another report, and no note is made of them. A report of unknown age
is read as before 1.4.0, with a warning (step 5).

**3. A test of a test case.** A test is the same `classname` and `name` (`test-results.md`
§2.4), with every occurrence of it across the reports that are not stale. It is the test of
the row `T<n>` when its name:

- names the test plan's ticket (`test-results.md` §4.4);
- names exactly one test case id, `T<n>` (§4.3);
- and its last bracket holds the row's `covers`: the same ids, in the same order (§4.4).

A test that names the ticket and fails one of the other two is a **note**, and counts for no
row: a test case id the table does not have, several ids or none, a bracket with other covers,
or no bracket of valid ids. A test whose id is a retired row's (§6.6) is a note that says so
(*from 1.3.0*). A test that does not name the ticket is not read.

**4. Each test case.** Rows with id `-` and retired rows are not listed. For each test case row, in table order:

| State | When |
|---|---|
| `passed` | One test, and at least one of its occurrences passed and none had a `failure` or an `error`. Skipped occurrences are said on its line |
| `failed` | One test, and an occurrence had a `failure` or an `error` |
| `not run (skipped)` | One test, and every occurrence was skipped |
| `not run (no test)` | No test |
| `not run (stale report)` | No test, and a stale report holds one by the same rule (*new in 1.4.0*) |
| `several` | Two or more tests: none is chosen, and each is named |

A test that failed and passed on a retry is as the report says: Playwright writes the last
attempt, so it is `passed` (D-14). So is a test marked as expected to fail, which failed (D-14).

**5. What it prints.** On stdout, the summary, the test plan's line, a line per report in the
order given (*new in 1.4.0*), then a line per test case:

```
results: <TICKET> — <k> of <n> test cases passed, from <r> report(s)[, and it is stale | , <s> of them stale]
results: <TICKET> — no test case to check: every id of the Plan is excluded, from <r> report(s)[, …]
test plan: approved <Approved-time>, for <repository>#<pr> at <commit>
test plan: approved on <Approved-at>, at a time not recorded, for <repository>#<pr> at <commit>
report: <path>, made <time>
stale report: <path>, made <time>, before the approval at <Approved-time>; its tests are not counted: run them again[. If the tests ran after the approval, check both machines' clocks]
report: <path>, made <time>, its age unknown
report: <path>, made at a time it does not say, its age unknown
T<n> passed: <name> (<where>), <runs> run(s)[, skipped in <s> of <runs> runs (<projects>)]
T<n> failed: <name> (<where>), <failure|error> in <f> of <runs> runs (<projects>): <message>
T<n> not run (skipped): <name> (<where>), skipped in <runs> of <runs> runs
T<n> not run (no test): no test in the reports names <TICKET> T<n> with the covers [<covers>]
T<n> not run (stale report): <name> (<where>)[; <name> (<where>)], only in a stale report
T<n> several: <k> tests name <TICKET> T<n> with its covers: <name> (<where>); <name> (<where>)
```

`<where>` is the test's `file` when a report has it, else its `classname`. `<projects>` are the
`hostname`s of those occurrences, for display only, and the parenthesis is left out when there
are none. `failed` says `error` when any occurrence had one, and the message of the first such
occurrence. Each note is a line on stderr, `note: …`, once per test.

The test plan's line names the Plan the results are compared with: the `Source-` values of
the test plan, which `check` found equal to `source.ref`'s. `<path>` is the report relative
to the project root, with `/`, when it is under it, else as given, made absolute. A time is
UTC, `YYYY-MM-DDThh:mm:ssZ`, a report's with its fraction of a second cut off. The `stale
report:` line ends with the clocks' sentence when the report is less than 10 minutes before
the approval: tests often run on another machine than the approval, such as CI, and a clock
a few minutes behind dates a run made just after the approval before it (D-26).

**A test plan with no test case** (*new in 1.6.0*, D-34), only rows with id `-` and retired
rows, has the second summary line, and a warning on stderr, `warning: no test case to check:
the test plan excludes every id of its Plan, so these reports say nothing about the
ticket`. Neither says `passed`.

A report of unknown age is a warning on stderr, `warning: …`, before the notes: `the age of
<path> cannot be checked: <why>, so a run from before the approval counts as a current one`,
once per report; and for a test plan without `Approved-time`, once in all: `the age of the
reports cannot be checked: …`, naming `invar test-plan approve <TICKET> --reapprove`, which
records it.

**6. Exit code.** 0 when every test case passed and no report is stale; 1 otherwise, a stale
report even when every test case passed in another (*from 1.4.0*). A warning changes nothing.
A refusal of 1. or 2. is an
`error: …` on stderr, and exits 1 as well; a report that was read exits 1 with no `error:` line.
A test plan with no test case exits 0, with no stale report, as before 1.6.0: nothing failed,
and refusing would break a script for a decision the tester made. **A script that reads only
the exit code cannot tell it from a passing run**: it reads the summary line, or the warning
(D-34).

## 16. What `invar test-plan diff` says

*New in 1.3.0.* `invar test-plan diff <TICKET> [--previous <PATH>]` says what changed in the
Plan between the one the test plan's `Source-` lines name and the one stored beside it. It
reaches no network, and changes nothing but `changes.txt`.

### 16.1 What it needs

The source pair holds (§13.1, §13.2), or it refuses as `validate` does. Unless `changes.txt`
answers (16.3), the test plan is valid in form (§4 to §7), or it refuses the same way; it
may be a draft. When the test plan's `Source-checksum` is the stored Plan's, there is
nothing to compare, and it says so.

### 16.2 The previous Plan

The Plan whose `Approved-checksum` is the test plan's `Source-checksum` (D-20):

1. **`--previous <PATH>`**: the Plan as the skill fetched it at the test plan's
   `Source-commit`, from a temporary file outside the repository. It is refused unless it
   is a Plan of the ticket, approved, its checksum holding (§13.1), and its checksum the
   test plan's `Source-checksum`: each in its own words.
2. **Without `--previous`**, after 16.3: the newest commit reachable from `HEAD` of the test
   repository whose `.invar/tests/<TICKET>/source.md` is such a Plan. A failure of git is
   no Plan.
3. **Neither**: it prints that the previous Plan is not available, with the checksum and
   where the test plan says it was read, and that every row and note is to be reviewed
   against `source.md`. It writes nothing, and exits 0.

### 16.3 `changes.txt`

What `diff` printed after comparing two Plans, written atomically, with `\n` endings, to
`.invar/tests/<TICKET>/changes.txt`. Without `--previous`, when the file's first line names
the stored Plan's checksum after its arrow (`→ <checksum>`), `diff` prints the file as it
is and nothing else, whatever the test plan's header now says (D-22). A file for another
Plan is ignored. Only `diff` writes it (§14).

### 16.4 What "changed" means

Each id of either Plan (`plan-header.md` §6.4, §6.7) is read as one line of text, every run
of whitespace as one space and none at either end (D-21):

| Id | Its text |
|---|---|
| A criterion `AC<n>` | The invariants it cites, `(INV-1, INV-2) `, then its statement, wrapped lines joined; not its tables or diagrams |
| A case `AC<n>.R<m>` | Each cell as `<column>=<value>`, results as `→ <column>=<value>`, then `inv=<ids>` when the table has an `inv` column; joined by ` \| ` |
| A transition `AC<n>.T<m>` | `<from> --> <to>: <label>` |

An id in the new Plan only is **added**; in the previous only, **removed**; in both with
different text, **changed**. Nothing else is compared: not the Plan's other sections, not a
diagram's lines without an id, not the alignment of a table. Renumbering shows as changes
by id; moves are not guessed.

### 16.5 What it prints

```
diff: <TICKET> — <checksum> (<repository>#<pr> at <commit>) → <checksum> (<repository>#<pr> at <commit>): <c> changed, <a> added, <r> removed
previous Plan: given with `--previous`, its checksum the test plan's `Source-checksum`
changed <id>, <standing>
  was: <text>
  now: <text>
added <id>, <standing>
  now: <text>
removed <id>, <standing>
  was: <text>
```

The first pair is what the test plan names, the second `source.ref`. Without
`--previous`, the second line is `previous Plan: source.md at <commit> of this repository`.
The ids follow in id order. `<standing>` is how the test plan stands on that id as §8 reads
it, the removed ids included: `covered by T1, T2`, ``excluded by a `-` row: <reason>``, or
`covered by nothing`. When no id changed, a line says that only the Plan's other text did.

### 16.6 Exit code

0 whenever it printed what changed, `changes.txt`, nothing to compare, or not available:
differences are what a refresh is for. A refusal is an `error: …` on stderr, and exits 1.

## 17. What `invar test-plan done` deletes

*New in 1.7.0* (#281, D-35).

```
invar test-plan done <TICKET> [--results <REPORT>... [--report-root <DIR>]]
                     [--discard-uncommitted] [-c | --commit <MESSAGE> | --no-commit]
```

The tester's last step, when the tests are written, committed and reviewed. `<TICKET>` is
required and never read from the branch; without it the command is refused and lists the
tickets that have a test plan, and apart from them the ones with only a stored Plan (§17.4).

### 17.1 What refuses it

In this order, each with nothing deleted:

1. **There is no test plan** for the ticket, nor a stored Plan (§17.4), or **everything
   `check` refuses** (§5.4), in its words. For a draft, the message also gives the `git rm`
   command that gives it up, for the files git tracks, and names the ones it does not. The
   command has `-f` when git would refuse without it: a file was changed after its last
   commit, or is staged and in no commit. The message then names the files whose text the
   last commit does not hold, line endings aside: that text is lost.
2. **The last commit does not hold the test plan's current text**: `test-plan.md` at `HEAD` is
   absent, or differs in more than line endings (CRLF and LF are the same here). Also with
   `--no-commit`, and outside a git repository. `--discard-uncommitted` deletes it anyway.
3. **With `--results`**, a report cannot be read, or not every test case is `passed`, by the
   rules of §15: a stale report refuses too. A test plan with no test case is a warning, as
   there.
4. **What stops the commit**, when one is to be made: the rules of `invar-yaml.md` §3.5, for
   an empty message, a merge, rebase, cherry-pick or revert in progress, no git repository,
   and a detached `HEAD`.

### 17.2 What it does

1. Deletes `test-plan.md`, `source.md`, `source.ref` and `changes.txt`, those that are there.
   If one cannot be deleted, the others are put back.
2. Removes `.invar/tests/<TICKET>/` when it is then empty. Anything else in it is kept, and
   named on a `kept:` line.
3. Stages the deletion of those four paths.
4. Commits it when `invar-yaml.md` §3.5 says so, under `done.test_plan_commit_message`: only
   the deletion of those of the four the last commit held. Anything else, a tracked and
   modified file in the same directory included, stays as it was. Hooks, signing and identity
   apply, and nothing is pushed. When git refuses the commit, the deletion stays staged and
   the message gives the command that finishes it.

No test is deleted, renamed or edited.

### 17.3 What it prints

In this order: the table of test cases and what covers each id, as `approve` prints them
(§5.3 step 4); the lines of `results`, or that results were not checked; the warnings; a
`kept:` line when there is one; and last a line that starts with `removed:` and says what
happened to the deletion, with the commit's abbreviated name and message.

It warns, and refuses nothing, when a file under `tests.dir` that names the ticket has
uncommitted changes, when a hook added anything to the commit but the deletion of those
files, and when the test plan has no test case.

With `--skill`, the flag `/invar:test-done` passes, warnings are on stdout, and every
refusal, a command line that is not valid included, is printed there as `error: …` with exit
code 0.

### 17.4 A stored Plan with no test plan

When the ticket has no `test-plan.md` and has any of `source.md`, `source.ref` and
`changes.txt` (D-37), the command deletes those, and:

- nothing is checked, and `--discard-uncommitted` is not needed: the Plan can be fetched again;
- with `--results` it refuses: there is no test case to check;
- §17.1 rule 4 and §17.2 hold as they are, for these three paths. A `test-plan.md` deleted by
  hand and still in the last commit is not among them: its deletion is left uncommitted;
- it prints no table. The `removed:` line names the files, and says that they are the stored
  Plan only and that there was no test plan.

## 12. Examples

The source Plan of every example is `plan-header.md` example 9.15, approved with
`Acceptance: skipped`: criteria `AC1` with cases `R1` to `R4`, `AC2` with transitions `T1`
to `T3`, and `AC3`. Its approval digest is `sha256:a1214471…`, written out in full below.
The test repository is `shop-e2e`, and its `invar.yaml` holds:

```yaml
tests:
  dir: tests
  types: [ui, api]
  areas: [orders, checkout, account]
  levels: [smoke, regression]
  run: [ci, nightly]
```

### 12.1 Valid — a draft

`shop-e2e/.invar/tests/SHOP-214/test-plan.md`:

```markdown
---
Ticket: SHOP-214
Source-repository: example/shop
Source-pr: 88
Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Test cases

| id | covers         | type | area   | level      | test                          | run     |
|----|----------------|------|--------|------------|-------------------------------|---------|
| T1 | AC1.R1, AC2.T1 | ui   | orders | smoke      | new                           | ci      |
| T2 | AC1.R2, AC2.T2 | api  | orders | regression | new                           | ci      |
| T3 | AC1.R4, AC2.T3 | api  | orders | regression | tests/orders/cancel.spec.ts   | ci      |
| -  | AC1.R3         |      |        |            | lower-level: the 404 for another team's order is covered by the application's own request tests | |
| T4 | AC3            | ui   | orders | regression | tests/orders/history.spec.ts  | nightly |

## Notes for the writer
- T1 creates an unpaid order through the API and cancels it from the order page; the
  stock is read back through the API, not from the page.
- T2 pays its order first, then sends the cancel request through the API: the order page
  shows no Cancel button for a paid order, so there is nothing to press.
- T3 extends the existing cancel spec with a shipped order; reuse its `shippedOrder`
  fixture.

## Open questions
- None.
```

Every id of the source Plan is covered or excluded (§8): `AC1` by `T1`, `T2` and `T3`
through its cases, `AC1.R3` excluded, `AC2` and its transitions by `T1` to `T3`, `AC3` by
`T4`. The `-` row between `T3` and `T4` takes no number.

### 12.2 Valid — the same test plan after `invar test-plan approve`

Only the header changes. The checksum is the real approval digest (§5.2) of 12.1:

1. take the four `Source-` lines of 12.1's header, in the order of §5.2, each as
   `<key>: <value>` and a `\n`;
2. take 12.1's body: from `## Test cases`, the first non-blank line after the closing
   `---`, to the end of the block, and canonicalize it (§4d);
3. append the canonical body to the four lines, and take the §4d digest of the result,
   as `invar hash` does for a file holding exactly that text.

A core test (`core/src/digest/tests.rs`) builds that text from the two examples and
compares the digest with the one below, so the example cannot drift from the rule.

```markdown
---
Ticket: SHOP-214
Source-repository: example/shop
Source-pr: 88
Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
Status: approved
Approved-by: rade
Approved-at: 2026-12-21
Approved-time: 2026-12-21T09:12:05Z
Approved-checksum: sha256:0a9c500d14f8b4286d31d5fa7063b7b82414aee8be6fb6e072689f8c5e6d0a64
---
```

### 12.3 Valid — a criterion excluded whole, a criterion with its cases in one row

Only the table is shown; the header is that of 12.1.

```markdown
## Test cases

| id | covers                         | type | area   | level      | test | run |
|----|--------------------------------|------|--------|------------|------|-----|
| T1 | AC1, AC1.R1, AC1.R2, AC1.R4    | api  | orders | regression | new  | ci  |
| -  | AC1.R3, AC2                    |      |        |            | lower-level: AC2 is the order's state machine, which the application's own tests cover through the action; AC1.R3 as in 12.1 | |
| T2 | AC3                            | ui   | orders | smoke      | new  | ci  |
```

`AC2` is excluded, and with it `AC2.T1` to `AC2.T3` (§6.5). Naming `AC1` beside its cases
in `T1` adds nothing and is allowed.

### 12.4 Invalid — a gap in the ids

```markdown
| id | covers | type | area   | level | test | run |
|----|--------|------|--------|-------|------|-----|
| T1 | AC1.R1 | ui   | orders | smoke | new  | ci  |
| T3 | AC3    | ui   | orders | smoke | new  | ci  |
```

**Why invalid:** test case ids are contiguous from `T1` (§6.4): `T2` is missing.

### 12.5 Invalid — columns in another order

```markdown
| id | covers | area   | type | level | test | run |
|----|--------|--------|------|-------|------|-----|
| T1 | AC3    | orders | ui   | smoke | new  | ci  |
```

**Why invalid:** the header is the seven columns in their order (§6.3, D-3). `area` before
`type` is refused at the header's line, even though every column is there.

### 12.6 Invalid — `covers` written with another separator, and an empty one

```markdown
| id | covers        | type | area   | level | test | run |
|----|---------------|------|--------|-------|------|-----|
| T1 | AC1.R1,AC2.T1 | ui   | orders | smoke | new  | ci  |
| T2 |               | api  | orders | smoke | new  | ci  |
```

**Why invalid:** ids in `covers` are separated by a comma and one space (§6.4); and a test
case row covers at least one id.

### 12.7 Invalid — two values in one cell

```markdown
| id | covers | type    | area   | level | test | run         |
|----|--------|---------|--------|-------|------|-------------|
| T1 | AC3    | ui, api | orders | smoke | new  | ci, nightly |
```

**Why invalid:** `type`, `area`, `level` and `run` hold one value each (§6.4). Two kinds of
test are two test cases.

### 12.8 Invalid — a `-` row with a placeholder and a type, and an excluded id tested

```markdown
| id | covers | type | area   | level | test | run |
|----|--------|------|--------|-------|------|-----|
| T1 | AC2.T1 | ui   | orders | smoke | new  | ci  |
| -  | AC2    | api  |        |       | TBD  |     |
```

**Why invalid:** three problems, each at its line (§6.5): the `-` row has a `type`; its
reason is a placeholder of `plan-header.md` §6.4; and `T1` names `AC2.T1`, which the `-` row
on `AC2` excludes.

### 12.9 Invalid — approved without a checksum

```markdown
---
Ticket: SHOP-214
Source-repository: example/shop
Source-pr: 88
Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
Status: approved
Approved-by: rade
Approved-at: 2026-12-21
Approved-checksum:
---
```

**Why invalid:** `Status: approved` requires the three approval values (§5.1). Refused by
`invar test-plan check` and `approve`; `validate` checks form, and accepts it, as
`plan validate` accepts `plan-header.md` example 9.3.

### 12.10 Invalid — a short commit, and no `Source-pr` value in a draft

```markdown
---
Ticket: SHOP-214
Source-repository: example/shop
Source-pr:
Source-commit: b479e65
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---
```

**Why invalid:** the `Source-` fields have values in a draft too (§5, D-2), and
`Source-commit` is the full commit id, 40 or 64 lowercase hex digits.

### 12.11 Invalid against the source Plan — an unknown id, and a case not covered

The file is valid on its own (§7); `invar test-plan validate` refuses it against the source
Plan of these examples (§8).

```markdown
| id | covers         | type | area     | level      | test | run |
|----|----------------|------|----------|------------|------|-----|
| T1 | AC1            | api  | orders   | regression | new  | ci  |
| T2 | AC1.R5         | api  | orders   | regression | new  | ci  |
| T3 | AC2.T1, AC2.T2 | ui   | payments | smoke      | new  | ci  |
| T4 | AC3            | ui   | orders   | smoke      | new  | ci  |
```

**Why invalid:** `AC1.R5` is not a case of the source Plan; `AC1.R1` to `AC1.R4` and
`AC2.T3` are neither covered nor excluded, since `T1` names only the criterion (D-7); and
`payments` is not in `tests.areas`.

### 12.12 Valid — the source files of 12.1

`source.md` is `plan-header.md` example 9.15 approved with `Acceptance: skipped`, byte for
byte. `source.ref`:

```
Source-repository: example/shop
Source-pr: 88
Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
```

The test plan of 12.1 names the same four values, so `validate` compares them and passes.

### 12.13 Invalid — `source.ref` out of order, with a comment

```
Source-pr: 88
Source-repository: example/shop
# read from the PR
Source-commit: b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3
Source-checksum: sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3
```

**Why invalid:** the four lines are in a fixed order, with nothing between them (§13.2).
Only `invar test-plan source` writes the file, so a file that breaks the form was not
written by it.

### 12.14 Refused — a new Plan under an approved test plan

The test plan of 12.2 is approved for the Plan with checksum `sha256:a1214471…`. The Plan
of the pull request was revised and approved again, and the skill passes it to
`invar test-plan source`. The command refuses, naming the stored checksum and the new one:
the approved test plan was approved for the stored Plan, and only `--refresh` returns it to
draft (D-10, D-18; example 12.16).

Run with the Plan of 12.12 and the values of its `source.ref`, the same command writes the
pair even after `source.md` was deleted or damaged, and prints `restored`: those are the
values the approved test plan names.

### 12.16 `source --refresh` — the Plan revised after review

The pull request of 12.12 was returned to draft by review comments: a paid pending order is
now refused with 409, and a new case refuses to cancel an order twice. The developer
approved the Plan again, at commit `9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b`. Its criteria
are those of `plan-header.md` example 9.15 with `AC1`'s table replaced by this one, and,
approved with `Acceptance: skipped`, its approval digest is
`sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61`:

```markdown
  | case | status    | paid | actor      | → response | → stock   |
  |------|-----------|------|------------|------------|-----------|
  | R1   | pending   | no   | owner      | 200        | released  |
  | R2   | pending   | yes  | owner      | 409        | unchanged |
  | R3   | pending   | no   | other team | 404        | unchanged |
  | R4   | shipped   | no   | owner      | 409        | unchanged |
  | R5   | cancelled | no   | owner      | 409        | unchanged |
```

Under the approved test plan of 12.2, `invar test-plan source SHOP-214 --plan <PATH>
--repository example/shop --pr 88 --commit 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b
--refresh` prints:

````text
refreshed: .invar/tests/SHOP-214/source.md (sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3 → sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61); .invar/tests/SHOP-214/test-plan.md is a draft again, for the tester to approve
  source.ref: example/shop#88 at 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b
previous: example/shop#88 at b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3 (sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3)
````

### 12.17 `diff` — what changed, against 12.16

After 12.16, with the Plan of 12.12 fetched at `b479e652…` and passed as `--previous`,
`invar test-plan diff SHOP-214 --previous <PATH>` prints, and writes to `changes.txt`:

```
diff: SHOP-214 — sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3 (example/shop#88 at b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3) → sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61 (example/shop#88 at 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b): 1 changed, 1 added, 0 removed
previous Plan: given with `--previous`, its checksum the test plan's `Source-checksum`
changed AC1.R2, covered by T2
  was: status=pending | paid=yes | actor=owner | → response=403 | → stock=unchanged
  now: status=pending | paid=yes | actor=owner | → response=409 | → stock=unchanged
added AC1.R5, covered by nothing
  now: status=cancelled | paid=no | actor=owner | → response=409 | → stock=unchanged
```

`AC1`'s table was realigned for the longer status: its cells read the same, so only `R2`
changed (§16.4). The test plan still names the Plan it was approved for, so `AC1.R5` is
covered by nothing yet. Without `--previous`, and with no commit of this repository holding
that Plan, the command says the previous Plan is not available instead, and writes nothing.

### 12.18 Valid — the test plan of 12.1, updated by the test-designer from 12.17

The four `Source-` lines are copied from the new `source.ref`; `T2` keeps its row, since
its covers did not change, and its note now names the 409 the row tests; `T5` is added for
`AC1.R5`. Every other row and note is as in 12.1, byte for byte.

```markdown
---
Ticket: SHOP-214
Source-repository: example/shop
Source-pr: 88
Source-commit: 9d2e5f04a1c3b7e86d0f2a4c6e8b1d3f5a7c9e0b
Source-checksum: sha256:ca5eb81a704db227795edd817bb9b53dd74e82abdff0802887388228db62bc61
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Test cases

| id | covers         | type | area   | level      | test                          | run     |
|----|----------------|------|--------|------------|-------------------------------|---------|
| T1 | AC1.R1, AC2.T1 | ui   | orders | smoke      | new                           | ci      |
| T2 | AC1.R2, AC2.T2 | api  | orders | regression | new                           | ci      |
| T3 | AC1.R4, AC2.T3 | api  | orders | regression | tests/orders/cancel.spec.ts   | ci      |
| -  | AC1.R3         |      |        |            | lower-level: the 404 for another team's order is covered by the application's own request tests | |
| T4 | AC3            | ui   | orders | regression | tests/orders/history.spec.ts  | nightly |
| T5 | AC1.R5         | api  | orders | regression | new                           | ci      |

## Notes for the writer
- T1 creates an unpaid order through the API and cancels it from the order page; the
  stock is read back through the API, not from the page.
- T2 pays its order first, then sends the cancel request through the API and expects 409:
  the order page shows no Cancel button for a paid order, so there is nothing to press.
- T3 extends the existing cancel spec with a shipped order; reuse its `shippedOrder`
  fixture.
- T5 cancels an unpaid order, then sends the cancel request again and expects 409.

## Open questions
- None.
```

`invar test-plan validate` passes it; `invar test-plan diff SHOP-214` still prints
`changes.txt` of 12.17, since its arrow names the stored Plan, and the tester approves the
test plan with `invar test-plan approve SHOP-214`.

### 12.19 Valid — a retired row

A later revision of the Plan removed `AC1.R5`, which `T5` of 12.18 covered alone. `T5`
stays, retired, and every other id is where it was.

```markdown
| id | covers         | type | area   | level      | test                                     | run |
|----|----------------|------|--------|------------|------------------------------------------|-----|
| T1 | AC1.R1, AC2.T1 | ui   | orders | smoke      | new                                      | ci  |
| T2 | AC1.R2, AC2.T2 | api  | orders | regression | new                                      | ci  |
| T3 | -              |      |        |            | removed: AC1.R5 is no longer in the Plan |     |
| T4 | AC3            | ui   | orders | regression | new                                      | ci  |
```

Read alone (§7), the table is valid: `T3` keeps its number, and `T4` follows it. `T3`
covers nothing, `results` does not list it, and a test titled `SHOP-214 T3: …` is a note.
A row added later is `T5`.

### 12.20 Invalid — a retired row deleted, and one with a type and a placeholder

```markdown
| id | covers | type | area   | level | test | run |
|----|--------|------|--------|-------|------|-----|
| T1 | AC1.R1 | ui   | orders | smoke | new  | ci  |
| T3 | AC3    | ui   | orders | smoke | new  | ci  |
| T4 | -      | api  |        |       | TBD  |     |
```

**Why invalid:** three problems, each at its line: `T2`, a retired row, was deleted, so `T3`
is out of sequence (§6.4, §6.6); `T4` is retired and has a `type`; and its reason is a
placeholder (§6.6).

### 12.21 Open questions — one answered, one not

The `## Open questions` of 12.1 (§12.1), written by the test-designer, and answered once by the
tester:

```markdown
## Open questions
- Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.
- Q: Does the history show who cancelled? Assumed: the customer only.
```

`validate` passes it with one warning, at the second question. `invar test-plan approve
SHOP-214` prints, with the section's heading at line 31:

```
Open questions of SHOP-214 (2, 1 unanswered):

  .invar/tests/SHOP-214/test-plan.md:32  answered    Q: Is a refund expected on cancel? Assumed: no. A: No, refunds are SHOP-230.
  .invar/tests/SHOP-214/test-plan.md:33  unanswered  Q: Does the history show who cancelled? Assumed: the customer only.

error: .invar/tests/SHOP-214/test-plan.md: 1 open question has no answer, so nothing was approved: the tests would be written on an assumption nobody confirmed. Answer it in the file after `A:` (test-plan.md §6.7) and approve again, or accept the assumptions as they stand with `invar test-plan approve SHOP-214 --accept-open-questions`
```

and exits 1, writing nothing. With `--accept-open-questions` it shows the table, the
coverage and the same questions, writes `Accepted-open-questions: 1` after `Approved-time`,
and prints `approved: .invar/tests/SHOP-214/test-plan.md, with 1 open question accepted
unanswered: the tests are written on what it assumes`.

### 12.22 Open questions — none answered, as the reader reads them

```markdown
## Open questions
- BLOCKER: is a refund expected on cancel? Assumed no.
- Q: Does plan A: the cheapest one, apply to refunds? Assumed: yes.
- Q: Is stock released at once? Assumed: yes. A: TODO

Refunds are still open with the team.
```

**Why each is unanswered:** the first is in another form, and has no `A:`; in the second
`A:` is inside a sentence, after `plan`, so it is no token; the third's answer is a
placeholder; the paragraph is prose, read as a question, with a warning that it should be a
list item (§6.7, D-27). `approve` refuses with `4 open questions have no answer`.

### 12.23 Invalid — one row that excludes the whole Plan with `later`

```markdown
| id | covers        | type | area | level | test  | run |
|----|---------------|------|------|-------|-------|-----|
| -  | AC1, AC2, AC3 |      |      |       | later |     |
```

**Why invalid:** the reason has no kind (§6.5, §8, D-30). Before 1.6.0 it was valid,
`approve` recorded it, and `results` said `0 of 0 test cases passed`.

### 12.24 Invalid — `locked-acceptance` against a Plan approved with `Acceptance: skipped`

12.1 with the reason of its `-` row written as:

```markdown
| -  | AC1.R3         |      |        |            | locked-acceptance: another team's order cannot be reached | |
```

**Why invalid:** the stored Plan of 12.12 is approved with `Acceptance: skipped`, so no
locked acceptance tests were written for it (D-32). `validate` names the value it found, at
the row's line. Against a Plan approved with `Acceptance: required` the same row is valid.

### 12.25 Valid — no test case, approved and reported

```markdown
| id | covers        | type | area | level | test | run |
|----|---------------|------|------|-------|------|-----|
| -  | AC1, AC2, AC3 |      |      |       | accepted-risk: the cancel is used by two internal people | |
```

`validate` passes it. `invar test-plan approve SHOP-214`, run by the tester, prints after
the coverage of each id:

```
Coverage: 0 ids covered, 10 excluded (10 accepted-risk)

warning: SHOP-214 has no test case: every id of the Plan is excluded, so no end-to-end test will be written or run for it
```

then the result. `invar test-plan results SHOP-214 --results results/junit.xml` prints
`results: SHOP-214 — no test case to check: every id of the Plan is excluded, from 1 report`,
the warning of §15 step 5 on stderr, and exits 0 (D-34).
