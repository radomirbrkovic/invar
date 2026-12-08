# Contract: Plan header and required sections

**Version:** 1.14.0 — the optional `## Changes from review` section, and what the gate shows of a Plan a review returned to draft; see §10 for what changed and why
**Status:** stable
**Implements:** §4a (Plan document structure), §4d (Checksums), §5c (Context
delivery), §12 (Plan lifecycle); light mode L-1, L-2, L-5
(`docs/TASKS-M1.md`); A-3, A-5, A-6 (`docs/TASKS-AT.md`); #158 (invariant ids, with
`business-context.md`); #178 (case tables and state diagrams); #179 (invariants per
case row, facts tables); #184 (the boundary of locked tests); #186 (review comments
through the Plan)
**Read by:** the core (`format/`), the planner and coder agents (as prose),
`/invar:review` (M1-20), any later reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made
> deliberately, in its own PR, with the reason recorded, the version bumped,
> and every reader updated in the same PR. New optional keys and new optional
> sections may be added at any time under one rule: **an absent key means the
> previous behavior.**

---

## 1. Scope

One file: `.invar/plans/<TICKET>-<slug>/spec.md`.

The Plan is **written by the agent**, not by `invar`. There is no `plan new`
command: the core validates and approves, it does not author. Consequently the
body is deliberately loosely specified — how a Plan reads varies with the agent
and the ticket. What this contract fixes is the **header**, the **minimum
required sections**, and the **ids of the acceptance criteria**, since those are
what the core and the coder depend on.

Which sections are required depends on `scenarios` in `invar.yaml`
(`invar-yaml.md` §3.1). **Light mode** — `scenarios: false`, and the default —
is what M1 implements: acceptance criteria live in the Plan, as numbered prose,
and no `.feature` files exist (L-1). The rules for `scenarios: true` stay in this
contract, marked as such, for the milestone that introduces `.feature` files.

A Plan is a consumable instruction, not documentation. It is deleted inside the
same PR once its cycle passes (§12), which is why absence is a normal state and
not an integrity failure (§4d).

## 2. Path and directory name

```
.invar/plans/<TICKET>-<slug>/spec.md
```

- `<TICKET>` matches `^[A-Z][A-Z0-9]*-[0-9]+$` — the same pattern as the
  `.feature` `Ticket` field.
- `<slug>` matches `^[a-z0-9]+(-[a-z0-9]+)*$`, non-empty.
- The file is always named `spec.md`. Other files may sit beside it; the core
  reads `spec.md`, and, since 1.8.0, `approval.sig`, the signature of a signed
  approval (`approval-signature.md` §4). Absent, the approval is unsigned.
- The directory name is the join key across the Plan, the branch and the
  decision entry, matched by plain substring (§4a, §12). `plan validate` fails
  loudly when the shape does not match.
- Lookup by ticket is a substring match over directory names, on **whole
  segments**: the query must not have a letter or digit directly before or
  after it in the name (D-10). `PROJ-412`, `412` and `reserve-stock` all find
  `PROJ-412-reserve-stock`; `PROJ-41` does not. Matching is case-sensitive.
- Zero matches, more than one match, a single match whose name does not have
  the shape above, and a single match without a `spec.md` are distinct, loud
  errors — never a guess. A malformed name that matches counts as a match:
  next to a well-formed one, the lookup is ambiguous, not resolved by
  preferring either.

## 3. Encoding and line endings

As for `.feature` files: UTF-8, optional BOM ignored, all three line
terminators accepted when parsing, digests computed over canonicalized text
(§4d). `init` writes a `.gitattributes` entry marking
`.invar/plans/**/*.md` as `text eol=lf`.

## 4. File structure

```
[1] opening delimiter   required   --- as the first line
[2] YAML header         required   Key: value lines
[3] closing delimiter   required   ---
[4] body                required   the required sections
```

### 4.1 Delimiters

- The **first line of the file** — after stripping a BOM — must be exactly
  `---`. Leading blank lines are an error: permitting them would mean two
  implementations could disagree about where the header starts.
- The header ends at the **first subsequent line** that is exactly `---`.
- Any later `---` in the file is ordinary body content (a markdown horizontal
  rule), not a delimiter. Only the first two count.

### 4.2 Header

YAML mapping, one key per line, scalar values only. No nested structures,
lists or multi-line values are used; a parser may reject them.

- Keys are matched **case-sensitively** against §5.
- Unknown keys are **permitted and preserved on write.** This is the opposite
  of the `.feature` rule (D-2 there) and deliberately so: the header is
  delimited, so an unknown key cannot move the header/body boundary. Nothing is
  at risk, and tolerance here costs nothing.
- A duplicated key is an error.
- Comments (`# …`) are permitted and preserved.
- A key may be present with an empty value; §5 says where that is required.

### 4.3 Body

Everything from the **first non-blank line after the closing delimiter** to the
end of the file. Blank lines between the delimiter and the first heading are not
part of the body (see D-1).

The body's first line may not read `Acceptance: required` or `Acceptance: skipped`
once canonicalized (§4d), which ignores a BOM and trailing whitespace (D-19).

## 5. Header fields

| Field | Required | Allowed values | Written by |
|---|---|---|---|
| `Ticket` | yes | `^[A-Z][A-Z0-9]*-[0-9]+$`; must match the directory name | Agent |
| `Module` | yes | `^[A-Za-z][A-Za-z0-9_]*$`, or `global`; case is kept as written (D-15) | Agent |
| `Status` | yes | `draft` or `approved`, lowercase, exactly | `plan approve` sets `approved`; a `failed` or `revised` decision entry sets `draft` (`decision-entry.md` §7); the agent writes `draft` on creation |
| `Approved-by` | key present always; value only when `Status: approved` | Non-empty; a git `user.name`. Text: with a signed approval, the signature says who approved (`approval-signature.md` §6.4) | **Command only** (`plan approve`) |
| `Approved-at` | key present always; value only when `Status: approved` | `YYYY-MM-DD` | **Command only** (`plan approve`) |
| `Approved-checksum` | key present always; value only when `Status: approved` | `sha256:` + 64 lowercase hex, over the **body**, and over the `Acceptance` value when there is one (§5.3, D-19) | **Command only** (`plan approve`) |
| `Lockfile-checksum` | **optional** since 1.1.0 — absent and empty both mean no observation (§5.2) | `sha256:` + 64 lowercase hex, or empty | **Command only** (`plan approve`, from the milestone that introduces package context; never in light mode) |
| `Acceptance` | **optional** since 1.7.0 — absent and empty both mean not decided yet | `required` or `skipped`, lowercase, exactly, or empty | **Command only** (`plan approve`, which adds the key if it is absent; a `failed` entry clears the value and keeps the key) |
| `Approval-id` | **optional** since 1.10.0 — absent and empty both mean no signed approval | 32 lowercase hex digits (128 random bits), or empty | **Command only** (`plan approve`, with `approval.signed` only, which adds the key if it is absent and writes a new value on every approval; an unsigned approval and a `failed` entry clear the value and keep the key) |

**The three approval keys — `Approved-by`, `Approved-at` and
`Approved-checksum` — must be present as keys from the moment the agent creates
the file**, with empty values (D-3). A missing key and an empty value would
otherwise be indistinguishable, and `plan validate` could not tell a Plan that
follows the convention from one that forgot half of it. `Lockfile-checksum` is
exempt: it may be left out entirely (D-7). So are `Acceptance` and
`Approval-id`: the agent writes neither, and a Plan created before 1.7.0, or
1.10.0, does not have them.

**"Command only" is a protocol rule, not an enforcement.** A misbehaving agent
can write `Status: approved` itself. What makes the ordinary failure mode
detectable is `Approved-checksum`: if the body or the `Acceptance` value changes
after approval, the approval is stale, and `plan check` refuses — and with it `invar done`
(M1-10, M1-12). With `scenarios: true`, `scenario confirm` refuses as well
(§4a, honesty note). The checksum does not show who approved: anything that can
run `invar` can compute it. A signed approval does, with `approval.signed` in
`invar.yaml` (`approval-signature.md`, D-21).

### 5.1 Consistency rules

- `Status: draft` — the three approval values are expected to be empty, and so
  are `Lockfile-checksum`, `Acceptance` and `Approval-id` when their keys are
  present. Nothing
  treats a draft that
  holds some as an error: `plan check` refuses every draft for being one, and
  `plan approve` overwrites whatever the approval keys hold (§5.3). While
  `Status` says `draft` the values mean nothing.
- `Status: approved` — `Approved-by`, `Approved-at` and `Approved-checksum`
  must be non-empty. `Lockfile-checksum` may be absent, empty, or a digest.
  `Acceptance` is `required` or `skipped`, or has no value. No value means the
  Plan was approved before 1.7.0, and it is treated as `skipped`, because no
  test-writer existed then.
  `Approval-id` has a value when the approval was signed, and none when it was
  not (`approval-signature.md` §3).
- `Ticket` must equal the `<TICKET>` part of the directory name.
- *When `scenarios: true`:* every `.feature` file confirmed against this Plan
  carries the same `Ticket`.

**Form and approval are checked by different commands** (D-11).
`plan validate` checks **form**: the path and directory name (§2), encoding
and structure (§3, §4), the presence of every required key and the format of
every non-empty value (§5), `Ticket` against the directory name (above), and
the sections (§6). It does not look at whether the Plan's approval holds, and
reads `Status` for one thing only: whether criteria with no ids may stand
(D-16). The second rule above — an `approved` Plan has its three values — is
checked by `plan check` (M1-10), which `invar done` runs, and by
`plan approve` (M1-9), which refuses such a Plan without `--reapprove`
(D-12). A draft is valid whatever its approval values hold, and so is the
Plan of example 9.3 as far as `plan validate` is concerned.

### 5.2 `Lockfile-checksum`

**Optional since 1.1.0 (L-5).** Light mode neither writes nor reads it: it
records an observation that only matters once package context exists (§5b),
and no M1 command produces package context. A Plan without the key, and a Plan
with the key and an empty value, both mean the same thing — no lockfile
observation was made.

When written, it is the canonical digest (§4d) of the project's lockfile at
approval time. Which file that is, is an adapter concern (§14.2).

It sits in the **header**, so it is not covered by `Approved-checksum`. That is
intentional: it records an observation made at approval time, not part of the
approved specification. `Acceptance` sits in the header too, and is covered,
because it is a decision and not an observation (D-19).

Drift is a **warning, never a failure** (§4a). A dependency upgraded mid-cycle
or a rebase onto a branch that upgraded one makes the Implementation context
describe a version that is no longer installed; the tests judge whether the code
works against what is actually installed, and a blocking check here would fire
on every routine rebase.

### 5.3 What `plan approve` writes

`invar plan approve <TICKET | PATH>` is the human gate (§4a).

In order:

1. **Validate.** A Plan that `plan validate` rejects is refused, with the same
   list of problems. A new approval must have numbered criteria (§6.4), so
   `--reapprove` also refuses, listing each one, criteria that `plan validate`
   accepts only because an earlier approval stands (D-16). It holds the Plan's
   invariant ids, those its case rows cite included, to `BUSINESS_CONTEXT.md` as
   it is now (§6.6), and its case rows to the file's facts tables (§6.8), as `plan
   validate` holds a draft, so `--reapprove` checks them too. A combination the facts
   tables lack refuses nothing: it is printed in step 4.
2. **Compare with any earlier approval** (D-12):
   - `Status: draft` — approve. Any values already in the approval keys are
     overwritten.
   - `Status: approved`, all three approval values present, and
     `Approved-checksum` equal to the approval digest (step 6) of the Plan as it
     is — already approved; nothing is written, and the command succeeds. A flag
     that names another value than the one recorded changes nothing, and the
     command says so and names `--reapprove`. With `--reapprove`, and only with
     such a flag, approve as for a draft, replacing the earlier values (D-20).
   - `Status: approved` and the approval digest differs from `Approved-checksum`,
     or any of the three approval values is empty — **refused**, unless
     `--reapprove` is given; with it, approve as for a draft, replacing the
     earlier values.

   **The value of `Acceptance` is decided here**, once it is known which approval
   is being replaced, and before anything is printed. In this order: `--acceptance`
   (`required`) or `--no-acceptance` (`skipped`), which exclude each other; the value
   of the approval being replaced, as far as D-20 allows; `acceptance.required` from
   `invar.yaml` (`invar-yaml.md` §3.6); `skipped`. A draft replaces no approval,
   whatever its key holds (§5.1), so a draft reset by a `failed` entry goes on to
   `invar.yaml`. So does an approval with no value, such as one from before 1.7.0,
   and one with approval values missing, which no command recorded (example 9.3).
   With no flag, a value changed since approval while the body stayed the same is
   **refused** here, naming both values and both flags (D-20).

   **`--acceptance` is refused when `invar.yaml` has no `acceptance:` section**,
   whatever state the Plan is in, because there is no command to run the tests with.
   The message names the section and shows the minimal form to add.
   `--no-acceptance` needs no section. A recorded `required` kept with no section is
   not refused: the recorded value comes before the config. One warning line says that
   no tests can be run for it until a section is added.
3. **Read the approver and the date from git**, before anything is shown:
   - `Approved-by` is `git config user.name`, run in the project root, with
     surrounding whitespace trimmed. Unset or empty is an error, never an
     empty field.
   - `Approved-at` is today's date, `YYYY-MM-DD`, in the approver's local time
     zone, as git dates a commit made now (D-13).
   - Both must be writable into a header line as they are — a name with a
     newline or a ` #` in it is not — and a pair that is not is refused here,
     before anything is shown.
4. **Print `## Acceptance criteria`** — what the code will be judged against —
   then `## Changes from review` when the Plan has it (§6.9, *new in 1.14.0*), and
   one line with the value of `Acceptance` and where it came from:
   `Acceptance: required (from --acceptance)`,
   `Acceptance: skipped (from --no-acceptance)`,
   `Acceptance: required (kept from the earlier approval)`,
   `Acceptance: required (from the header; the earlier approval cannot confirm it)`,
   `Acceptance: required (from invar.yaml)`, `Acceptance: skipped (from invar.yaml)`
   or `Acceptance: skipped (default)`. When the header holds a value the approval did
   not cover, the line says so:
   ``Acceptance: skipped (default; the `required` in the header was not part of the approval)``,
   and the same after `from invar.yaml`.

   **A criterion's cases and transitions are printed, not its markdown** (§6.7,
   *new in 1.11.0*). Where a case table stands, one line per case: its id, then
   the inputs as `<column>: <value>` separated by `, `, then `→` and the results in
   the same form, with `(empty)` for an empty cell. Where a diagram stands, one line
   per transition: its id, then `<from> → <to>: <what happens>`, each state as the
   diagram writes it, so a flowchart node shows its shape text
   (`T1  P[Pending] → C(Cancelled): cancel`). After the transitions, **every other
   line of the diagram** that is not empty, verbatim and in order: its type line,
   notes, comments, unlabelled edges, state declarations. Ids are padded to the
   longest in the table or diagram, and each line keeps the indentation of the table
   or diagram it stands for. The rest of the section is printed as written.

   ```
     - AC2: Given an order, when its owner or another team's user cancels it, then the
       response and the stock depend on the order's state:

       R1  status: pending, paid: no, actor: owner  →  response: 200, stock: released
       R2  status: pending, paid: yes, actor: owner  →  response: 403, stock: unchanged
       R3  status: pending, paid: no, actor: other team  →  response: 404, stock: unchanged
       R4  status: shipped, paid: no, actor: owner  →  response: 409, stock: unchanged

     - AC3: Given an order, when its owner cancels it, then its status changes only as
       drawn, and every other cancel is refused with the status unchanged:

       T1  pending → cancelled: cancel, unpaid
       T2  pending → pending: cancel refused, paid
       T3  shipped → shipped: cancel refused
       stateDiagram-v2
       [*] --> pending
   ```

   Only a table's delimiter row, which says nothing, and the fences of a diagram are
   left out. Nothing else under the checksum is hidden at the gate: a note or an
   unlabelled edge may change what a person reads the diagram to mean, even though
   no test refers to it. The file, as written, is what is approved, and the PR shows
   it rendered.

   **`## Changes from review`** follows the criteria, under its own line, each line
   as written and indented as the criteria are:

   ```
   Changes from review of SHOP-214 — fixes no criterion covers; the review judges each:

     - RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 message names the refund page
   ```

   **Before the criteria, what a review changed** (*new in 1.14.0*, D-33), only for a
   Plan with `Status: draft` whose ticket's newest `failed` or `revised` decision
   entry (`decision-entry.md` §9 order; entries that cannot be parsed are passed over)
   is `revised`. The approval that entry cancelled is found in git by its
   `approved-checksum` (`decision-entry.md` D-18): the newest commit reachable from
   `HEAD` that changes the Plan's `spec.md`, at its current path, and in which that
   file is a Plan whose `Approved-checksum` is that value and equals its approval
   digest (step 6). The Plan in that commit is compared with the Plan as it is:

   - each criterion by its id: its text, as one line, and its citation;
   - each case and transition by its reference, `AC2.R3`, `AC3.T1`: the line step 4
     prints for it;
   - each item of `## Changes from review` by its id (§6.9): its link and text;
   - every other level-2 section by its heading: its text, canonicalized (§4d).

   One line per difference, `added`, `changed` or `removed`, then the id or
   `## <heading>`; a changed or removed criterion, case, transition or item is
   followed by its earlier text after `was:`. Criteria come in id order, each followed
   by its cases and transitions, then the items, then the sections in Plan order and
   the removed ones after them. The current text is not repeated: the criteria follow.

   ```
   Changed since the approval that .invar/decisions/2026-10-09-101500-orders-cancel-unpaid-order.md cancelled (3f9a0c1b2d4e):
     changed  AC2
       was: Given a paid order, when its owner cancels it, then the response is 403.
     added    AC2.R3
     added    RC1
     changed  ## Scope
   ```

   With no difference, the first line ends `: nothing`. When the text cannot be found —
   the entry has no `approved-checksum`, the project is not a git repository, or no
   such commit is reachable — one line says so, naming the entry, and the gate goes on:
   `What changed since the approval that <entry> cancelled cannot be shown: <why>`. It
   refuses nothing either way.

   **Between the criteria and that line, the invariants** (§6.6, D-22), when
   `BUSINESS_CONTEXT.md` gives them ids: one line per invariant, in file order, with
   its id, whether this Plan names it and what cites it, and its first line cut to 60
   characters. What cites it is the criteria and the case rows (*new in 1.12.0*),
   together in the order they stand in the Plan, a row by its reference: `covered by
   AC1, AC2.R3` (D-29).

   ```
   Invariants in BUSINESS_CONTEXT.md:
     INV-1  named, covered by AC1, AC2.R3  - every tenant-scoped query is filtered by…
     INV-2  NOT NAMED in this Plan         - an operator action notifies the customer
   
   1 invariant is not named: approving says none of them applies to this ticket.
   ```

   **After the invariants, the case rows the facts tables lack** (§6.8, *new in
   1.12.0*): one warning per row and facts table, as `plan validate` prints it
   without the advice meant for the planner, then one line saying what approving
   means, counting each row once. Nothing when there is none.

   ```
   Case rows against the facts tables in BUSINESS_CONTEXT.md:
     .invar/plans/SHOP-214-cancel-order/spec.md:31: warning: `AC2.R3` has `country: RS`, `provider: Stripe`, a combination the facts table at BUSINESS_CONTEXT.md:24 does not have

   1 case row is a combination the facts tables do not have: approving keeps it as written.
   ```

   The summary line is printed only when some are not named. When the invariants
   have no ids, one warning instead says that coverage cannot be shown, and how to
   add ids. No file, an empty one, or no invariant: nothing. It refuses nothing
   that step 1 did not; it only shows. The same text appears with `--skill`.
5. **Sign**, only when `approval.signed` is on in `invar.yaml`: a new
   `Approval-id`, 128 random bits from the operating system, and the statement
   of `approval-signature.md` §3, built from `Ticket`, the `Approved-checksum`
   about to be written and that id, signed with the developer's SSH signing key,
   within 90 seconds (`approval-signature.md` §5). A refusal here writes nothing.
6. **Write.** `Status` becomes `approved`; `Approved-by`, `Approved-at`,
   `Approved-checksum` and `Acceptance` get their values, and `Approval-id` the
   id from step 5. If the header has no `Acceptance` key, it is added right after
   `Approved-checksum`, and with a signature, no `Approval-id` key is added right
   after `Acceptance`, each with that line's line ending. An unsigned approval
   empties an `Approval-id` an earlier one left, and adds no key. Nothing else
   changes — not the other header lines, not their comments, not the line
   endings, not one byte of the body. `Lockfile-checksum`
   is left as it is (§5.2). The file is replaced atomically, and refused if it
   changed after the criteria were printed.

   With a signature from step 5, `approval.sig` is written next to the Plan
   first, replacing any earlier one, and put back as it was if the header then
   cannot be written (`approval-signature.md` §5).

   `Approved-checksum` is the **approval digest**. When the header has an
   `Acceptance` value, that is the §4d digest of the line `Acceptance: <value>`, a
   newline (`\n`, whatever the file uses), then the canonical body (§4.3). When it
   has none, it is the §4d digest of the body alone, as before 1.7.0 (D-19). A new
   approval always has a value, so only a Plan approved before 1.7.0 has the
   second form.
7. **Commit**, only when asked: `--commit <MESSAGE>`, or `approval.commit` in
   `invar.yaml` (`invar-yaml.md` §3.7). One commit of `spec.md`, and of
   `approval.sig` when there is one, and nothing else, under the project's own
   hooks and signing; nothing is pushed. A commit that fails leaves the approval
   written, and says so.

`plan check` reads the field back: on success it prints, after its `ok:` line, one
fixed line, `acceptance: required` or `acceptance: skipped`. A Plan with no value
prints `skipped`.

## 6. Required sections

The required sections depend on `scenarios` in `invar.yaml`. Each is a level-2
heading written exactly as shown, and they appear in the order shown.

**Light mode — `scenarios: false` (and absent).** Seven headings:

```markdown
## Ticket
## Intent
## Scope
## Open questions / answers
## Rejected alternatives
## Acceptance criteria
## Implementation context
```

`## Scenarios to write` and `## Scenarios to delete` are **not required** in
light mode. If a Plan contains them anyway, they are ordinary additional
sections: the core ignores them, and the rules of §6.2 and D-5 do not apply
(D-9).

Two sections are **optional** in light mode: `## Changes from review`, right after
`## Acceptance criteria` (§6.9, *new in 1.14.0*), and `## Acceptance tests to
change`, after the criteria and after `## Changes from review` when both are there
(§6.5). Absent means none.

**`scenarios: true`.** Eight headings, as specified in version 1.0.0:

```markdown
## Ticket
## Intent
## Scope
## Open questions / answers
## Rejected alternatives
## Scenarios to write
## Scenarios to delete
## Implementation context
```

Whether `## Acceptance criteria` is required in this mode as well is open
(OQ-2) and is decided by the milestone that introduces `.feature` files. In this
mode `## Acceptance criteria` and `## Acceptance tests to change` are ordinary
additional sections: the rules of §6.4 and §6.5 do not apply (D-17).

**Rules for both modes:**

- Order is fixed so a reviewer reads every Plan the same way and so a diff
  between two Plans is meaningful (D-4).
- Heading text is matched **exactly**, case-sensitively, after trimming
  trailing whitespace. `## Acceptance Criteria` is an error.
- Additional sections beyond the required ones are permitted, anywhere, and
  ignored by the core. Only the relative order of the required ones is checked.
- A required section may be empty of prose only where §6.1 says so. What
  counts as **content** is defined once, for every required section (D-14): a
  line that still has at least one letter or digit after HTML comments
  (`<!-- … -->`, also across lines), a leading list marker (`-`, `*`, `+`,
  `1.`, `1)`) and a leading checkbox (`[ ]`, `[x]`) are removed. A comment, an
  empty list item and a lone `...` are not content.
- `plan validate` reports **all** missing, misspelled or misordered headings in
  one run, not one per invocation. A developer fixing a Plan should need one
  round trip.

### 6.1 What each section must contain

| Section | Content | May be empty |
|---|---|---|
| `## Ticket` | The pasted ticket text, verbatim | No |
| `## Intent` | What the change is meant to achieve, in the developer's terms | No |
| `## Scope` | Modules and layers touched; what is explicitly out of scope | No |
| `## Open questions / answers` | The clarifying questions of Phase 1 and the developer's answers | Yes — with an explicit line saying none were needed |
| `## Rejected alternatives` | Approaches considered and dropped, with the reason | Yes — same |
| `## Acceptance criteria` | What the change will be judged against, as numbered items (§6.4) — light mode | **No** — and no placeholder counts as content (D-8, D-14) |
| `## Changes from review` | Fixes from a PR review that no criterion covers, one numbered item each (§6.9) — light mode, **optional** | Absent means none; if present, at least one item |
| `## Acceptance tests to change` | Another ticket's locked tests this ticket changes or deletes (§6.5) — light mode, **optional** | Absent means none; if present, not blank — `_none_` when there are none |
| `## Scenarios to write` | A machine-readable list (§6.2) — `scenarios: true` only | No |
| `## Scenarios to delete` | A machine-readable list (§6.2) — `scenarios: true` only | Yes — written `_none_`, never left blank (D-5) |
| `## Implementation context` | Ticket-specific guidance for Phase 2 (§6.3) | Yes — with an explicit line saying no context source applies |

`## Open questions / answers` and `## Rejected alternatives` are the sections
that justify the Plan's existence: everything else could be inferred from the
ticket and the diff, and these two cannot.

### 6.2 List sections — machine-readable form (`scenarios: true` only)

**Applies when `scenarios: true`.** In light mode these sections are not
required and, if present, not parsed (§6, D-9).

The core parses `## Scenarios to write` and `## Scenarios to delete`; the bulk
form of `scenario confirm` and the deletion check of §4c depend on them.

One item per line, no nesting, no blank lines inside the list:

```
- <path>
- <path> — <reason>
```

- `<path>` is a `.feature` path **relative to the project root**, starting
  with `specs/`, as the first token after `- `.
- In `## Scenarios to delete` a reason is required, separated by a space, an em
  dash and a space. In `## Scenarios to write` anything after the path is
  ignored.
- An empty list is expressed as a single line: `_none_`. An absent line is an
  error, since "no items" and "the agent forgot the section" must be
  distinguishable.

`scenario confirm --plan <ticket>` confirms every draft scenario this list
names and **refuses on any mismatch, in either direction**, between the list
and the files on disk. That check is what keeps the bulk form honest: it cannot
confirm a scenario the approved Plan never announced.

### 6.3 `## Implementation context`

The ticket-specific distillate of all context sources (§5c). One item per line:

```
- <source> <version-info>: <guidance>
```

with `<source>` one of `AI_CONTEXT`, `BUSINESS_CONTEXT`, a package name, or the
framework name, and `<version-info>` — required for external context — giving
the installed version, the published version and the match class exactly as
`context show` labels them (§5b). External context is out of scope for M1, so
in light mode every item names `AI_CONTEXT` or `BUSINESS_CONTEXT` and carries
no version information.

**An invariant is named by its id** when `BUSINESS_CONTEXT.md` gives it one
(`business-context.md` §5). *New in 1.9.0.*

```
- BUSINESS_CONTEXT INV-2: <guidance>
```

`INV-<n>` is `INV-`, a positive integer with no leading zero, then `:`; one id per
item. The old form, `- BUSINESS_CONTEXT invariant: <guidance>` (or any
`BUSINESS_CONTEXT` item without an id), is valid **only when the file has no ids**:
absent, empty, or with invariants that carry none. When the file has ids it is an
error at its line (§6.6), because an invariant named without its id is one the core
cannot see: the gate would list it as not named, and no criterion would have to cite
it. An item whose token after `BUSINESS_CONTEXT` is
meant as an id and is not one (`INV-0:`, `inv-2:`, `INV-2` without the colon) is an
error. Which ids the file defines is checked by `plan validate` (§6.6). Only the ids in a
criterion's parentheses and in `BUSINESS_CONTEXT INV-<n>:` items are checked; an id
mentioned in prose is not, since the core does not read prose (A-5).

**A boundary is named as its own item** (*new in 1.13.0*): the public application
service a locked acceptance test reaches the behavior through, when that is not an
HTTP route, a console command or a queued job or event entry point (the conventions
`invar acceptance spec` prints for `style: integration`).

```
- Boundary: OrderCancellation::cancel(Order, User)
```

`Boundary` exactly as written, then `:`, then text that is not empty after trimming;
one boundary per item, and any number of items. The text is free-form and kept as
written: the core never checks it against the code, since it does not parse code
(A-5). An item whose first word, case-folded and without a trailing `:`, is `boundary`
is meant as one: `- boundary: …`, `- BOUNDARY: …`, `- Boundary …` without the colon,
and `- Boundary:` with nothing after it are errors at their line. `- Boundaries: …`
and `- The boundary is …` are prose. A draft and a new approval are held to this; an
approved Plan is not, and an item it holds that breaks it is simply not a boundary
(D-31). A Plan without `Boundary:` items reads as before.

`invar acceptance spec` prints the texts, in Plan order, right under the rule they
serve, so that the test-writer sees them without reading the Plan. **Whether a locked
test goes through that boundary is not checked on disk:** the core never parses test
code. It is a convention the review reports (`## Locked tests below the boundary`),
with red-before-green catching the common case, a test of a class that does not exist
yet, which fails on an error rather than an assertion.

The core does not parse the guidance text; it checks only that the section
exists and is non-empty, the ids above, and the form of `Boundary:` items. The form is fixed anyway so a reviewer
can see at a glance where a rule came from.

**A distillate, never a copy.** Only what this ticket needs. A Plan that pastes
whole context files in defeats both purposes of the section: it spends the token
budget twice, and it becomes too long to be genuinely read at the gate — which
is how a gate turns into a click.

Because the section is part of the body, `Approved-checksum` covers it: the
guidance Phase 2 follows is guidance a human approved, frozen with the rest of
the specification.

### 6.4 `## Acceptance criteria`

New in 1.1.0. **Required in light mode, and never empty.** It states what the
change will be judged against: by the developer approving the Plan, by the
coder in Phase 2, by `/invar:review` before the PR (M1-20), and later by the
`.feature` files written from it (L-1).

**Non-empty, in substance.** The section must contain at least one criterion:
a line of real text (§6, D-14) that is not a placeholder. The placeholders are
`_none_`, `none`, `n/a`, `tbd` and `todo`, in any capitalisation and with any
emphasis or trailing punctuation (`**TBD**`, `N/A.`), when they are the whole
line. A Plan with nothing to accept cannot be reviewed against, cannot be
approved meaningfully — there is nothing for the person at the gate to agree
to — and cannot be turned into tests later. Unlike `## Scenarios to delete`,
"nothing" is never a valid answer here, so `_none_` is not an escape (D-8), and
neither is any other way of writing it (D-14).

**One criterion per list item, numbered, in Given/When/Then prose.** *Numbered
since 1.6.0.*

```markdown
- AC1: Given <the starting state>, when <the action>, then <the observable outcome>.
- AC2: Given <the starting state>,
  when <the action>, then <the observable outcome>.
```

A criterion that covers invariants cites them after its id, before the colon
(*new in 1.9.0*):

```markdown
- AC3 (INV-2): Given <the starting state>, when <the action>, then <the outcome>.
- AC4 (INV-1, INV-4): Given …, when …, then ….
```

The ids are `INV-<n>` as in §6.3, separated by a comma and a space, between `(` and
`)`, with one space between the criterion's id and the `(`. Anything else in that
place (`(INV-0)`, `(inv-2)`, `(INV-2,INV-3)`, an unclosed `(`) is an error; the
criterion's id still counts, so no gap is reported on top of it. The rules for the
criterion id itself, below, are unchanged, and so is what the id is to every reader:
`acceptance spec`, `acceptance lock` and a test's name in JUnit (`test-results.md` §4)
know the criterion as `AC3`, never by its citation.

The number is the criterion's **id**, and these rules are checked (D-18):

- An id is `AC` followed by a positive integer with no leading zero, then `:`
  and a space. It is the first token after the list marker, and after a checkbox
  if the item has one. `AC01`, `ac1`, `AC 1:` and `AC1` without the colon are
  not ids. An id is written plain, and emphasis around it (`**AC1:**`) is an
  error; emphasis in the criterion's text is fine.
- Ids are unique, contiguous from `AC1`, and appear in order. `AC1`, `AC3` is a
  gap; `AC2`, `AC1` is out of order.
- A list item may wrap. A line indented by two spaces or a tab, under an item,
  belongs to that item, which keeps its one id. An indented line that has a list
  marker and an id is a criterion of its own. Case tables and diagrams indented
  under an item belong to it in the same way (§6.7, *new in 1.11.0*).
- What counts as a criterion is what counted before: comments, bare list markers
  and placeholders are not criteria. A placeholder after an id (`AC1: TBD`) is
  still a placeholder.
- Any other line of real text in the section is an error: every criterion is a
  numbered list item.

**A Plan approved before 1.6.0 has no ids**, and its body is frozen, so an
approved Plan whose criteria carry **no ids at all** is valid as it was approved
(D-16). It must not be edited to add them. An approved Plan with some ids and a
broken rule is invalid, as a draft is. A new approval always needs ids.

Each criterion should describe one behavior, observable from outside the code —
a response, a stored state, what a user sees — so that it can be checked without
reading the implementation.

**The core parses the section as far as the ids, and no further.** It never
interprets the Given/When/Then prose (D-18). Since 1.11.0 it also reads the
structure of a criterion's case tables and diagrams, and their ids, never what they
say (§6.7). `plan validate` checks that the
heading is present, in order, that the section is non-empty, and the rules above
(M1-8). The form of the prose is fixed anyway, for the readers that depend on it:

- **The developer at the gate.** `plan approve` prints the criteria before
  approving (M1-9). They are the part of the Plan the code will be held to, so
  they are the part a person must actually read.
- **`/invar:review`** reports each criterion by its id as `met`, `not met` or
  `unclear`, with evidence (M1-20). One criterion per item is what lets it answer
  per criterion instead of for the section as a whole.
- **The PR description** carries them to the reviewer (M1-16).
- **The later conversion into `.feature` files** (L-1). One Given/When/Then
  criterion becomes one `Scenario:`; a criterion written that way converts
  without reinterpretation.

**Invariants need a criterion that would catch their violation.** Every
`BUSINESS_CONTEXT` invariant named in `## Implementation context` should have
at least one acceptance criterion that would fail if the invariant were broken
— the criterion that would have caught the incident the invariant exists to
prevent. **With ids, the core checks that such a criterion exists by its
citation** (§6.6): an invariant named by id that no criterion cites is refused.
It never checks that the criterion's words would catch the violation: matching
prose criteria to prose invariants is a judgement, and a mechanical check on shared
words would teach a planner to repeat them without covering anything (D-22). That
judgement is the developer's at the gate, and `/invar:review` reports the invariants
the diff appears to break (M1-20). Without ids, this is guidance to the planner, as
before 1.9.0.

Because the section is part of the body, `Approved-checksum` covers it: the
criteria are frozen at approval exactly as a confirmed scenario would be (L-1).

### 6.5 `## Acceptance tests to change`

New in 1.6.0. **Optional, and light mode only** (D-17). It is how a later ticket
is allowed to change or remove another ticket's locked acceptance tests: the
change is declared in the Plan, so it passes the gate and a person sees it (§4c,
A-3). Absent means none.

It comes right after `## Acceptance criteria`, or after `## Changes from review` when
the Plan has both (§6.9), and in any case before `## Implementation context`. The
list form is that of §6.2:

```
- <path> — change — <reason>
- <path> — delete — <reason>
```

- `<path>` is relative to the project root, the first token after `- `. It is
  not checked here that the file exists or is locked.
- The action is exactly `change` or `delete`.
- The reason is required: a placeholder is not a reason.
- The separators are a space, an em dash and a space. Each item is one
  unindented line.
- If the section is present it must not be empty. `_none_` is allowed as its
  single line, as in §6.2.

As with `## Acceptance criteria`, `Approved-checksum` covers it.

**What a path must be.** `plan validate` checks only the form above, since it has no
`acceptance.dir` to compare with. `plan check` and `done` check the rest
(`acceptance-lock.md` §10.2): relative to the project root, `/` separators, no `..`, under
`acceptance.dir`. A path that breaks this is refused there. One that was not a locked test at
the merge base, or that did not change, is a warning.

**What an undeclared change does.** `plan check` and `done` refuse a change to, or a deletion of,
a test that another ticket locked, unless it is listed here with that action. So a typo cannot
let a change through: the declaration matches nothing, and the change is still refused.

The PR description and `invar review-input` show it right after the criteria,
when it lists something: the point of the section is that a person sees the
change. Absent or `_none_`, they show nothing, not even the heading.

### 6.6 Invariant ids against `BUSINESS_CONTEXT.md`

*New in 1.9.0.* `plan validate` holds a Plan that is not approved, and
`plan approve` every approval it is about to record, to `BUSINESS_CONTEXT.md` as it
is at that moment (`business-context.md` §5). It refuses, in the same run as every
other problem, each at its line:

- an `INV-<n>` in the Plan, in `## Implementation context`, in a criterion's
  citation or in a case row's `inv` cell (§6.7), that the file does not define (a
  file without ids defines none);
- an invariant named in `## Implementation context` that no criterion and no case
  row cites;
- a criterion or a case row citing an invariant that `## Implementation context`
  does not name: the coder reads only the Plan, so an invariant it is held to must
  be stated there;
- when the file has ids, an Implementation context item in the old form
  (`- BUSINESS_CONTEXT invariant: …`), with the ids the file defines (§6.3);
- the problems of the file itself (`business-context.md` §5.2, §6.4), each at its
  line of `BUSINESS_CONTEXT.md`.

**A Plan cites an invariant when a criterion or a case row does** (*new in 1.12.0*,
D-29). `AC3 (INV-2): …` cites it for the whole criterion; a row with `INV-2` in its
`inv` cell cites it for that case, `AC2.R3`, the one that protects it. Either is
enough for an invariant the Plan names, and both may cite the same one.

A Plan with no ids, against a file without ids, is checked for none of this, as
before 1.9.0. A Plan with no ids against a file with ids is valid: the gate lists
every invariant as not named (§5.3 step 4), and approving says none of them applies.

**An approved Plan is not held to the file again** (D-22): `plan check`, `done`,
`review-input` and `pr-body` do not refuse a Plan whose ids the file no longer
defines. The body is frozen, and the file may move on after approval. `review-input`
marks each invariant of the file `(named in the Plan)` or `(not named in the Plan)`,
and `pr-body` lists the ids the Plan names and how many it does not, both read from
the file as it is.

### 6.7 Cases and transitions

*New in 1.11.0.* A criterion may carry **case tables** and **diagrams**, indented
under its item. A table lists the combinations of inputs the criterion covers and
the result of each; a diagram draws the states the ticket changes, with the
transitions that are refused as well as those that succeed. They follow
specification by example (decision tables) and explicit state machines: a
combination in prose is easy to skim past, and a missing one is invisible, while a
missing row or arrow is a visible gap at the gate (D-24).

````markdown
- AC2: Given an order, when its owner or another team's user cancels it, then the
  response and the stock depend on the order's state:

  | case | status  | paid | actor      | → response | → stock   |
  |------|---------|------|------------|------------|-----------|
  | R1   | pending | no   | owner      | 200        | released  |
  | R2   | pending | yes  | owner      | 403        | unchanged |
  | R3   | pending | no   | other team | 404        | unchanged |
  | R4   | shipped | no   | owner      | 409        | unchanged |

- AC3: Given an order, when its owner cancels it, then its status changes only as
  drawn, and every other cancel is refused with the status unchanged:

  ```mermaid
  stateDiagram-v2
      [*] --> pending
      pending --> cancelled: T1 cancel, unpaid
      pending --> pending: T2 cancel refused, paid
      shipped --> shipped: T3 cancel refused
  ```
````

A criterion with neither is what it was before 1.11.0 (§6.4).

**The ids.** Each case and each transition has an id, the join key for everything
after the gate exactly as `AC<n>` is (D-18): a test, the gate and the review refer
to a case as `AC2.R3` and to a transition as `AC3.T1`.

```
case-ref       = criterion-id "." case-id
transition-ref = criterion-id "." transition-id
criterion-id   = "AC" number
case-id        = "R" number
transition-id  = "T" number
number         = %x31-39 *DIGIT        ; a positive integer, no leading zero
```

- Within a criterion, cases are numbered from `R1` and transitions from `T1`,
  separately: a criterion may have `R1` and `T1`.
- Ids are unique, contiguous and in order, as criterion ids are (D-27). A
  criterion may carry several tables and several diagrams; the numbering runs on
  across them in file order, so a second table after `R1` to `R4` starts at `R5`.
- `R` and `T` are upper case. `R01`, `r1`, `R 1` and `T1x` are not ids.

**Where they stand.** A table, or the opening fence of a diagram, belongs to the
criterion whose item it is indented under, by two spaces or a tab, as a wrapped
line belongs to it (§6.4). Prose may continue after it, indented the same way, and
any number of tables and diagrams may follow one another under the same criterion.
A table or a diagram that is not indented, or that comes before the first
criterion, is an error, as any other line outside a criterion is.

**A case table** is a GitHub-flavoured markdown table:

1. It is a run of consecutive lines whose text, after the indentation, starts with
   `|`. The first line that does not start with `|` ends it; a later run is another
   table.
2. A row's cells are what lies between its `|`s. The leading `|` is required and a
   trailing `|` is optional. `\|` is a `|` inside a cell, not a cell boundary, as in
   GFM. A cell is read without the whitespace around it.
3. The first row is the **header**. Its first cell is exactly `case`. No header cell
   is empty. A header that starts with `→` (U+2192) and a space is a **result
   column**, named by what follows, which must not be empty. A header that starts
   with `→` not followed by a space, such as `→response`, is an error: it is meant
   as a result and not marked as one. Every other column after `case` is an
   **input** (D-25), except one whose header is exactly `inv` (*new in 1.12.0*),
   which is the **invariant column** (below). The table has at least one input
   column and at least one result column, in any order after `case`, and at most one
   `inv` column, anywhere after `case`. **No two columns have one name**, compared
   without the `→ ` of a result, trimmed and case-insensitively: `provider` and
   `→ provider`, or `Status` and `status`, are one name, and so are `case` and
   `Case`. The `inv` column and a result `→ inv` are two names.
4. The second row is the **delimiter row**: one cell per column, each one or more
   `-`, with an optional `:` at either end.
5. At least one **case row** follows. Each has one cell per column. Its first cell
   is the case id and nothing else; the others may be empty. **An empty cell means
   the value does not matter to that case** (*new in 1.12.0*): a refusal that
   happens whatever the provider leaves `→ provider` empty. What that means against
   the facts tables is `business-context.md` §6.3: an empty cell is not compared.
   An empty cell in the `inv` column cites nothing (below).

**The invariant column** (*new in 1.12.0*, D-29). A case table may carry a column
headed exactly `inv`. Its cell names the invariants of `BUSINESS_CONTEXT.md` that the
row is the case protecting, in the form of a criterion's citation (§6.4): empty, one
id, or several separated by a comma and a space.

```
inv-cell = "" / inv-id *(", " inv-id)
inv-id   = "INV-" number
```

```markdown
- AC2: Given an order, when someone cancels it, then the response depends on its
  state and on who asks:

  | case | status  | actor      | inv          | → response |
  |------|---------|------------|--------------|------------|
  | R1   | pending | owner      |              | 200        |
  | R2   | paid    | owner      | INV-1        | 403        |
  | R3   | pending | other team | INV-3        | 404        |
  | R4   | paid    | other team | INV-1, INV-3 | 404        |
```

`AC2.R3` cites `INV-3`. The column is neither an input nor a result: it is not part
of a case's combination, the gate does not print it among the inputs, and it is not
compared with the facts tables (§6.8). `INV-01`, `inv-3`, `INV-1,INV-3`,
`INV-1; INV-3` and anything else that is not the form above are errors at the row's
line. Only the header `inv`, exactly, makes the column. A header that is `inv` only
when case-folded, such as `INV` or `Inv`, is an error at the header's line: it is
meant as the column and not written as it, and read as an input it would turn the
citations into a value of the combination. Several ids in one cell are read once
each, `INV-1, INV-1` as `INV-1`, as in a criterion's citation.

**A diagram** is a fenced code block, indented under its criterion, whose info
string is exactly `mermaid`. It opens and closes as any fence does in CommonMark
(three or more backticks or tildes; the closing fence uses the same character, at
least as many, and nothing else). The core reads the type line and the transition
lines, refuses a line that looks meant as a transition and is not one (below), and
ignores every other: it neither interprets nor validates mermaid (D-26).

1. **The diagram type** is the first line that is not blank and does not start with
   `%%`: `stateDiagram-v2`, or `flowchart` or `graph`, alone or followed by one of
   `TB`, `TD`, `BT`, `RL` and `LR`. Any other type is an error, and so is a block
   with no type line.
2. **A transition line**, in the form of the diagram's type. A state, or a node's
   id, is one or more letters, digits or `_`; in a state diagram, a state may also
   be `[*]`. In a flowchart, a node may carry a shape right after its id: `A[text]`,
   `A(text)`, `A{text}`, `A([text])` or `A((text))`, whose text is not empty and
   holds no bracket. The transition is between the ids, so
   `A[Pending] -->|T1 cancel| B(Cancelled)` goes from `A` to `B`. Spaces around
   `-->`, `:` and `|` are optional.

   | Type | Transition line | Example |
   |---|---|---|
   | `stateDiagram-v2` | `<state> --> <state>: <label>` | `pending --> cancelled: T1 cancel, unpaid` |
   | `flowchart`, `graph` | `<node> -->\|<label>\| <node>` | `pending -->\|T1 cancel, unpaid\| cancelled` |

   The line holds nothing else, apart from its indentation.

   **Every transition is testable.** In a state diagram, an arrow between two
   states with no label, `pending --> cancelled`, is an error at its line: a test
   could not name it. Only an arrow from or to `[*]`, which marks where the diagram
   starts or ends, may go unlabelled (`[*] --> pending`); it is not a transition
   and has no id.

   **The two types differ here, on purpose.** A flowchart's arrow with no label,
   `A --> B`, is ignored, not refused: a flowchart may draw a process, not only
   behaviour, and the core cannot tell which of its arrows are meant as
   transitions. A state diagram draws only states and the changes between them, so
   each of its arrows is one a test must be able to name.

   **A `T<n>` label is never ignored**, in either type. A line that is not a
   transition line, and whose label starts with `T` and a digit, is an error at its
   line: it is meant as a transition, and an id written there would identify
   nothing. In a state diagram, a label is what follows `:` after a `-->`, so
   `[*] --> "Pending order": T1 order placed`, `pending order --> cancelled: T1
   cancel` and `pending --> cancelled, shipped: T1 cancel` are errors; a `note …:`
   line has no arrow and no label, and is ignored. In a flowchart, a label is
   between `|`s or after `--`, `==` or `-.`, so `A -.->|T1 cancel| B`,
   `A -- T1 cancel --> B`, `A -->|T1 cancel| B;`, two edges on one line, and a node
   shape not listed above, such as `A[(Orders)]`, are errors. A line whose label
   does not start with `T` and a digit (`A -.->|cancel| B`) is ignored, unless it is
   an unlabelled arrow of a state diagram, above.
3. **The label** is a transition id, a space and what happens, with at least one
   letter or digit: `T1 cancel, unpaid`. A label that does not start with an id, an
   id that is not one (`T01`, `t1`), and an id with nothing after it are errors.
4. A diagram has **at least one** transition line, and is **closed**.

**The core checks the structure, never the meaning** (D-24). It never checks that
a table holds every combination of its inputs, that the results are right, or that
the states of a diagram are those of the code. Whether a row says what the
developer means is the developer's judgement at the gate. `plan validate` refuses,
each at its line:

- a case or transition id that appears again, is out of order, or leaves a gap;
- a table whose first column is not `case`, with an empty header cell, with a
  header that starts with `→` and no space after it, with two columns of one name,
  without an input column or
  without a result column, with more than one `inv` column, with a header that is
  `inv` only when case-folded (`INV`, `Inv`); a missing or malformed
  delimiter row; a table with no case row; a row with another number of cells than
  the header; a first cell that is not a case id; an `inv` cell that is not a list
  of invariant ids;
- a mermaid block whose type is neither, one that is never closed, one with no
  transition line; a transition label without an id, with a malformed id, or with
  nothing after its id; a state-diagram arrow with no label that neither starts nor
  ends at `[*]`; a line, in either type, labelled with a transition id that is not a
  transition line;
- a table or diagram that does not belong to a criterion.

**An approved Plan is not refused for its tables and diagrams** (D-28). Before
1.11.0 they were prose, and the body is frozen, so `plan check`, `done`,
`review-input` and `pr-body` never refuse an approved Plan for one that breaks a
rule. They read it **all or nothing per criterion**: a criterion whose tables and
diagrams break no rule has its cases and transitions, and one whose tables or
diagrams break any rule has none at all, never the rows or arrows that happen to
parse. A draft is held to every rule, and so is every new approval,
`--reapprove` included, as for criterion ids (D-16).

**What reads them.** `plan approve` prints each criterion with its cases and
transitions (§5.3 step 4). The PR description keeps the tables and diagrams
exactly as written, and GitHub renders both. `Approved-checksum` covers them, as it
covers the rest of the body.

### 6.8 Case rows against the facts tables

*New in 1.12.0.* `BUSINESS_CONTEXT.md` may hold the facts that differ by region or
setting as tables (`business-context.md` §6): which payment provider a country uses,
its cutoff. A case row that pairs a country with a provider the business does not
use there contradicts a fact the planner was given. `plan validate` holds every case
row of a Plan that is not approved, and `plan approve` every case row of an approval
it is about to record, to those tables as the file is at that moment.

A case row and a facts table are compared on the columns they share, by name, the
inputs and the results alike, a result named without `→ `: `→ provider` meets
`provider`. The `case` and `inv` columns are not compared. A row whose values in the
shared columns match no data row of a facts table is **a combination the table does
not have**. Names and values compare trimmed and case-insensitively, and `*` in the
facts table matches any value. The rules are `business-context.md` §6.2 and §6.3.

**It is a warning, never a refusal** (D-30). `plan validate` prints it, with the
Plan's other problems if it has any, and passes a Plan that has no problem:

```
.invar/plans/SHOP-214-cancel-order/spec.md:31: warning: `AC2.R3` has `country: RS`, `provider: Stripe`, a combination the facts table at BUSINESS_CONTEXT.md:24 does not have; correct the row, or ask the developer whether the table is out of date (business-context.md §6)
ok: .invar/plans/SHOP-214-cancel-order/spec.md
```

Each warning names the case and its line in the Plan, the values compared, and the
line of the facts table's header. `plan approve` prints the same warnings before the
approval, after the invariants (§5.3 step 4), and records the approval.

A malformed facts table is a problem of the file, an error like the file's other
problems (§6.6; `business-context.md` §6.4). A file without a facts table, or with
only tables that have no data row, and a Plan whose case tables share no column with
one, are checked for nothing here, as before 1.12.0.

**An approved Plan is not held to the facts again**, as it is not to the invariants
(D-22): `plan validate` of an approved Plan, `plan check`, `done`, `review-input` and
`pr-body` print no such warning. The file may move on after the approval.

### 6.9 `## Changes from review`

*New in 1.14.0.* **Optional, and light mode only.** A PR review can ask for a fix
that changes no behavior a criterion states: a message, a name, a log line, a
missing guard the criteria already imply. When the developer takes such a comment
into the ticket (`decision-entry.md` §7, a `revised` entry), the planner writes it
here, so that it passes the gate and the review judges it like a criterion (D-32).
Absent means none.

**Never a change of behavior.** A comment that changes what a criterion or a case
says changes that criterion or case, and new behavior within the ticket is a new
criterion or case: those are judged by the locked tests and the review as before.
This section is for the rest. The core cannot tell the two apart; the planner and
the developer at the gate do.

It comes right after `## Acceptance criteria`, and before `## Acceptance tests to
change` and `## Implementation context`. One numbered item per fix:

```markdown
## Changes from review
- RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 for a paid
  order names the refund page instead of saying "Forbidden".
- RC2 (https://github.com/example/shop/pull/88#discussion_r104): the cancel action
  logs the order id at `info`.
```

These rules are checked, in every Plan that has the section, draft or approved:

- An item is a line that starts `- RC`, unindented. Its id is `RC` and a positive
  integer with no leading zero, then one space, `(`, the link, `)`, `:` and a space,
  then the text.
- The link is `https://` and at least one more character, none of them whitespace or
  `)`: where the comment is, for the developer and the review to open.
- The text is content (§6, D-14) and not a placeholder (§6.4).
- Ids are unique, contiguous from `RC1`, and in order, as criterion ids are (§6.4).
- An item may wrap: a line indented by two spaces or a tab belongs to it.
- Blank lines and comments are allowed. Any other line of real text is an error,
  and so is a section that holds no item: there is no `_none_` here, since an absent
  section already says none.

Each problem is reported at its line, with the Plan's other problems, in one run.
`Approved-checksum` covers the section, as it does the criteria. The gate prints it
after the criteria (§5.3 step 4); `invar review-input` and the PR description show it
right after the criteria, under its heading, as written, and the review reports each
item by its id as `met`, `not met` or `unclear`.

## 7. Decisions and their reasons

**D-1 — The body starts at the first non-blank line after the closing
delimiter.** Same reasoning as in `feature-metadata.md`: canonicalization
strips trailing blank lines, not leading ones (§4d), so counting them would let
a cosmetic edit invalidate an approval.

**D-2 — Unknown header keys are preserved, not rejected.** The header is
delimited, so an unknown key cannot move the boundary. This differs from the
`.feature` rule for that reason alone, and the difference is recorded here so
neither side looks like an oversight.

**D-3 — The three approval keys are present from creation, with empty
values.** `Approved-by`, `Approved-at` and `Approved-checksum`. Otherwise
`plan validate` cannot distinguish convention from omission, and `plan
approve` would have to decide whether to insert or update a key — two code
paths where one will do. *Changed in 1.1.0:* this rule covered four keys;
`Lockfile-checksum` left it when it became optional (D-7).

**D-4 — Section order is fixed.** The Plan is read by a human at the gate and
by a reviewer in the PR diff. A stable order is what makes that reading fast
enough to actually happen.

**D-5 — `_none_` rather than an absent line** (`scenarios: true`). An empty
section and a forgotten section must not look the same. This matters most for
`## Scenarios to delete`, where "nothing to delete" and "the agent did not
consider deletions" have very different consequences (§4c).

**D-6 — Dates, not timestamps.** `Approved-at` and `Confirmed-at` are both
`YYYY-MM-DD`. These fields are read by a developer checking when an approval
happened, not by a machine ordering events — the decision log's timestamped
filenames already carry ordering (§7). A date is what a human can verify
against their own memory of the day; the extra precision would be there for a
reader that does not exist.

**D-7 — `Lockfile-checksum` is optional, and may be absent** (1.1.0). It
records an observation that only matters once package context exists (L-5). A
key that every Plan must carry and no command ever fills is noise the planner
has to remember and the reviewer has to skip. Absent and empty mean the same
thing, so a 1.0.0 header with the empty key is still valid; the D-3 argument
does not apply, because no command needs to tell "forgotten" from "not yet
written" for a key no command writes.

**D-8 — `## Acceptance criteria` is never empty, and `_none_` does not count**
(1.1.0). D-5 gives list sections a way to say "nothing" because nothing can be
a correct answer there. Here it cannot: a change with no observable outcome to
accept is either not ready for approval or does not need a Plan at all (L-9).
Accepting `_none_` would turn the one section the gate depends on into a
formality.

**D-9 — In light mode, the scenario sections are ignored, not rejected**
(1.1.0). A Plan written from an older planner prompt, or by a team preparing
for `.feature` files, may carry them. Rejecting them would fail a Plan for
containing extra information; parsing them would enforce rules for files that
do not exist in this mode. They are ordinary additional sections, which is
also what makes switching modes later a change of required headings, not of
parsing.

**D-10 — Lookup matches whole segments** (1.2.0). Plain substring matching
lets `PROJ-41` find `PROJ-412-reserve-stock`. When `PROJ-41` has a Plan of its
own the lookup is ambiguous and fails loudly; when it has none, the lookup
returns `PROJ-412`'s Plan with complete confidence — one specification
approved, another implemented, and no ambiguity check can catch it because
there is only one match. Requiring a non-alphanumeric character (or the end of
the name) on both sides of the match closes that hole and keeps everything
substring matching is used for: a full ticket id, its number alone, or a word
of the slug.

**D-11 — `plan validate` checks form, not approval** (1.2.1). The validator
runs while the Plan is being written — by the planner after each draft and by
the hook when the planner stops (M1-8, M1-17). At that point the Plan is a
draft by definition, and the approval values belong to `plan approve`, which
the agent never runs. Checking them there would only ever fire on an agent
that wrote `Status: approved` itself, and the place that has to catch that is
the one that guards the code: `plan check`, run by `invar done`. Keeping the
two apart also means a body edited after approval surfaces as a stale
approval from `plan check`, with its own wording, instead of as a form error.

**D-12 — A changed approval is refused without `--reapprove`** (1.3.0,
resolves OQ-1). `plan approve` on a Plan that is already approved but whose
body no longer matches `Approved-checksum` could re-approve it and issue a new
checksum. It does not: a body edited after approval is exactly the failure
the checksum exists to catch, and a command that renews the approval as a
matter of course turns that check into one more step of the routine. Asking
for `--reapprove` makes renewing a deliberate act of someone who knows the
text changed — and the command prints the criteria again before writing.
The same applies to `Status: approved` with empty approval values (example
9.3): no command recorded that approval, so there is nothing to keep, but
writing a real one over it is still a decision about a Plan someone already
calls approved. An approval that is still current is left alone, with or
without the flag: re-running the command is harmless, and the original
approver and date stay on record.

**D-13 — `Approved-at` is the approver's local date, as git sees it**
(1.3.0). D-6 makes it a date a person can check against their own memory of
the day, and that is the local day: an approval at 00:30 in Belgrade belongs
to that day, not to the previous one in UTC. The core reads it from git
(`git var GIT_COMMITTER_IDENT`, with the identity overridden so a missing
`user.email` does not matter) rather than computing it: the standard library
has no local time zone, git already resolves it on every platform, and the
date then matches the commit that carries the approval — `GIT_COMMITTER_DATE`
included.

**D-14 — Content means text, not just a non-blank line** (1.4.0). The gate
rests on `## Acceptance criteria`, and a check that only asks for a non-blank
line is satisfied by `-`, `TBD` or `<!-- fill in -->` — the placeholders an
agent or a template leaves behind. §6 therefore defines content once, for every
required section: a line with a letter or digit left once HTML comments, a
leading list marker and a leading checkbox are removed. The acceptance criteria
add a short list of placeholder lines (§6.4) that do not count either, because
in that section "nothing" is never an answer (D-8). The list is deliberately
small and is not extended with every spelling of "nothing yet": a planner can
learn to satisfy any mechanical check, so this one only removes what is
unambiguously not a criterion. Whether a criterion is a *good* one remains what
the person at the gate is for.

**D-15 — `Module` may be capitalized** (1.5.0). Laravel projects name their
modules `Billing`, `Invoicing`; a rule that only accepted `billing` would make
the planner write a name that exists nowhere else in the project. The value is
a label: nothing in the core compares modules, so case is kept as written and
no normalization is applied. `-` stays out of the name because the decision
entry's filename (`decision-entry.md` §2) ends the module at the first `-`.

**D-16 — An approved Plan with no ids stands; a new approval needs them**
(1.6.0). `plan check` and `done` run `plan validate`, so requiring ids of every
Plan would refuse each Plan approved under 1.5.0 before its cycle closed — and
its body cannot gain ids, because `Approved-checksum` freezes it. So the rule
follows the state: criteria with **no ids at all** are valid when `Status` says
`approved`. That is not a way around the numbering. A draft that claims
`Status: approved` passes `plan validate` and nothing else: `plan check` refuses
it because no approval of that text was recorded, and `plan approve --reapprove`
refuses it for its missing ids, since the exception covers the approval that accepted those criteria and no
later one. A Plan that has some ids is numbered, and every rule applies, whatever
its `Status`. `decision record --type failed` still returns such a Plan to draft,
with its body untouched (§4c); it is then an ordinary draft, and needs its ids
before it can be approved again.

**D-17 — The new rules apply in light mode only** (1.6.0). With
`scenarios: true`, `## Acceptance criteria` is not required (OQ-2), and locked
acceptance tests are written from numbered criteria, so neither those criteria
nor a list of changes to their tests has a meaning yet. Both are ordinary
additional sections there, as the scenario sections are in light mode (D-9). The
milestone that introduces `.feature` files decides again, with OQ-2.

**D-18 — The core reads the id and nothing after it** (1.6.0). A later command
joins criteria to tests, to the review and to the PR by id (A-5), and that is a
comparison of tokens. Matching prose to prose would be a judgement, which the
core never makes, so the prose stays unparsed (D-14). Emphasis around an id is
refused by name rather than read through, because a token is compared as it is
written. Wrapping is decided by indentation alone, and an indented list item with an id still counts as a
criterion: otherwise a wrongly indented `AC2` would disappear into `AC1`, and no
later check would know that it had existed.

**D-19 — The approval digest covers `Acceptance`** (1.7.0, closes OQ-3 of
`docs/TASKS-AT.md`). Whether a ticket gets acceptance tests is a person's decision
(A-6), and skipping them is the weaker guarantee, so it must not change silently.
The field sits in the header because every reader already looks there, and because
the command writes it, as it writes the approval values; the body is the agent's
text, and no place for a value only `plan approve` may set. It is still covered,
unlike `Lockfile-checksum`, which is a deliberate observation outside the approval
(§5.2): that one records what was installed, and this one records what was decided.
So the digest takes the line `Acceptance: <value>` in front of the canonical body,
and changing the value, removing the line or clearing it each stale the approval. A
Plan with no value keeps the digest of its body alone, which is what keeps an
approval from before 1.7.0 standing, and also why adding the line to such a Plan
stales it. An empty value counts as no value, so a Plan approved before 1.7.0 that
gains an empty key still stands, and still reads as `skipped`. Line and body are
hashed as one text, so moving the line out of the header to the top of the body
would give the same digest with no value in the header. §4.3 refuses a body that
starts that way; it is the one body the digest cannot tell apart.

**D-20 — An approval changes its `Acceptance` only when a flag asks for it**
(1.7.0). One rule, for an approval that still holds and for one that changed:
replacing an approval keeps its value unless `--acceptance` or `--no-acceptance`
names another. A developer who fixes a sentence and re-approves must not lose the
ticket's acceptance tests without asking, and neither the default nor a changed
`invar.yaml` may undo a decision that was recorded. So `--reapprove` alone keeps the
value of a changed approval, and does nothing to a current one, which D-12 leaves
alone. A person may still decide to add or drop the tests of a Plan that has not
changed, so `--reapprove` with a flag naming another value replaces a current approval
too. Without `--reapprove`, a flag never writes, because re-running the command is
harmless (D-12).

A changed approval is one whose header may have changed too, so its value is kept
only as far as the digest confirms it. With no flag, `plan approve` compares
`Approved-checksum` with the approval digest of the body as it is now, in four cases:

1. **It matches the value in the header.** The value is confirmed, and is printed as
   `kept from the earlier approval`. A Plan in this state is a current approval, so
   this path does not reach it in practice; the case is here so that the label has
   one meaning.
2. **It matches another value.** The body is what was approved, and the value is not:
   someone changed it, or removed or cleared the line, which is exactly the change the
   approval exists to catch. Renewing it as a matter of course would launder that
   change, so the command **refuses**, before the criteria are shown, naming what was
   approved, what the header says now, and both flags. A person chooses.
3. **It matches the body alone.** The Plan was approved before 1.7.0 and a value was
   added later. Nothing was recorded, so the value comes from `invar.yaml` or the
   default, and the printed line says that the one in the header was not part of the
   approval.
4. **It matches nothing.** The body changed as well, and the digest cannot say which
   value was approved. The header's value is kept, because dropping `required` when a
   developer fixes a sentence is the failure this decision exists to prevent, and it is
   printed as `from the header; the earlier approval cannot confirm it`, because that
   is all that is known. With no value in the header there is nothing to keep, and it
   goes on to `invar.yaml` and the default.

So a value changed together with the body is not caught here: the digest cannot tell it
from an honest edit, and the line printed with the criteria is the only signal. A label
never claims what the digest did not show.

**D-21 — Who approved is a signature, not a header field** (1.8.0, #154).
`Approved-by` is `git config user.name`, which anyone on the machine can set, and
`Approved-checksum` is computed by a binary the agent can run as well. Neither
says that a person approved. A signature by the developer's key, over the ticket
and the checksum, can. It sits in its own file, `approval.sig`, because an armored
signature is several lines and the header is one line per key, and because the
header's fields must stay readable by every reader that knows nothing of
signatures. Optional and opt-in (`invar-yaml.md` D-13): an absent file means what
an approval meant before.

**D-22 — Invariant ids, and the gate shows what a Plan leaves out** (1.9.0, #158).
The coder never reads `BUSINESS_CONTEXT.md` (§5c): it gets the invariants a ticket
touches as the planner's distillate. The cost the design names is an invariant the
planner fails to carry into the Plan, and an absence is the hardest thing to see in a
document. With ids the core can list every invariant of the file against the Plan, and
the developer no longer has to notice what is missing: approving with an invariant
marked `NOT NAMED` is a conscious "this does not apply". It follows criterion ids
(D-18): the id is the join key, and the core never matches prose to prose. No flag is
asked for unnamed invariants; a flag typed every cycle becomes a habit, not a review.
The references are checked when the Plan is written and approved, not afterwards,
because the approved body is frozen and the file is the team's to change.

**D-23 — Each signed approval has an id of its own** (1.10.0, #168). The signed
statement was the ticket and the checksum, so two approvals of the same body
signed the same text to the same signature, and one undone by a `failed` entry
could be put back from history and pass every check (`approval-signature.md`
D-7). The id is in the header, where every other approval value is, so that a
verifier builds the statement from the Plan alone, and a reader that knows
nothing of signatures ignores one more value. It is outside the approval digest:
it says which approval this is, not what was approved, and the digest of a body
must not change with the act of approving it. It is command-only like the other
approval values, so `plan guard` denies an agent that writes it, and a `failed`
entry clears it.

**D-24 — Cases and transitions in the criterion, with ids, checked for structure
only** (1.11.0, #178). Cancelling that depends on status, payment and who asks is
four or five cases, and a ticket that changes statuses is a state machine; in prose,
one sentence at a time, a missing case is invisible at the gate, and coverage can
only say "AC2 has a test". A table and a diagram show the whole set, and an id per
row and per arrow is what lets a test, the gate and the review name one case, as
`AC<n>` lets them name a criterion (D-18). They stay in the Plan, under its checksum:
no other specification file. The core checks the structure, because that is
mechanical, and never the meaning, because that is the judgement the gate exists
for. Numbering cases and transitions separately keeps each list readable on its
own; letting a criterion carry several tables and diagrams, numbered on across them,
lets one criterion hold a table per actor without renumbering. A table or diagram
belongs to its criterion by indentation, the rule that already makes a wrapped line
belong to one.

**D-25 — A result column is marked by `→` in its header** (1.11.0, #178). A
reader that lists missing input combinations, or a test that asserts results, must
know which columns are which without reading prose. A fixed name (`result`) allows
one result where a criterion often has two (a response and a stored state), and
"every column after the last input" makes the meaning of a column depend on where
an author put it. A header that starts with `→` and a space says it in the column
itself, and reads as "leads to" in a rendered table. Only `→`: `->` is a common
prefix of ordinary text, and one marker is one rule. A header that starts with `→`
but has no space after it is refused rather than read as an input: the arrow says
the author meant a result, and reading it as an input would put the expected
outcome among the conditions without anyone noticing. **No two columns share a
name**, compared without the arrow, trimmed and case-insensitively: a case with
`provider` as an input and `→ provider` as a result would have two values for one
thing, and a reader joining on the name (the facts tables of `business-context.md`
§6, a test, the review) could not say which is meant. Refusing it is one rule;
choosing between the two would be a judgement.

**D-26 — Diagrams are mermaid, and the core reads only their transition lines**
(1.11.0, #178). GitHub and most editors render mermaid, so the diagram the developer
approves is the one the reviewer sees in the PR. `stateDiagram-v2` is the natural form
for statuses; `flowchart` (and `graph`, its older keyword) is what many teams already
draw. The core reads the type line and one fixed form of transition line per type,
and nothing else: mermaid is a large language, and interpreting it would make the
core a mermaid parser with mermaid's bugs. But a transition the core does not read is
a transition no test is held to, so none may be lost silently: in either type, a
line labelled with what looks like a transition id is refused unless it is a
transition line. A `T<n>` label is never ignored. The node shapes most diagrams use are read, by the id before the
shape, so that drawing a node as a box is not a reason to lose its edges. For the
same reason, a state diagram labels every transition with its id; only the arrows
from and to `[*]`, which mark the start and the end rather than a change a test can
make, may go unlabelled. A flowchart's unlabelled edges are still ignored: a
flowchart draws more than transitions, and the core cannot tell which of its arrows
are meant as one. A diagram with no labelled transition holds nothing the core can
refer to, and is refused.

**D-27 — Case and transition ids are contiguous from 1, in order** (1.11.0, #178).
The same rule as criterion ids (D-18), for the same reason: a gap or a repeat is
what an edit leaves behind, and a reader that joins on ids must not have to guess
whether `R3` was dropped on purpose. One rule for every id is also one rule for a
planner to learn.

**D-28 — An approved Plan is not refused for its tables and diagrams** (1.11.0,
#178). Under 1.10.0 an indented table or mermaid block under a criterion was prose,
and an approved body is frozen: holding it to rules written after its approval would
invalidate it with nothing to fix but a new approval. So an approved Plan is read
leniently, as one without criterion ids is (D-16), and every new approval is held to
the rules. Leniently means all or nothing per criterion: a criterion whose tables or
diagrams break any rule has no cases and no transitions. A partial read would hand
a reader ids that a draft would have been refused for, such as `R1` twice from a
table with a repeated row, and a coverage check joining on them would report on cases
the developer never approved as such. None is the honest answer: the criterion is
judged by its prose, as before 1.11.0.

**D-29 — A case row may cite an invariant, and counts as citing it** (1.12.0, #179).
With case tables, a criterion is often several cases, and only one of them is the one
that protects an invariant: a paid order is refused (`INV-1`), another team's order is
not found (`INV-3`). `covered by AC2` at the gate says the criterion cites it, not
which case would fail if the invariant broke. A column of the row's own, in the
citation form criteria already use, names that case, and the gate shows it as
`AC2.R3`. It is a column, not a marker in a cell, so that it is read by the table
rules already in place, and it is neither an input nor a result, so that nothing that
counts combinations or compares facts takes it for one. For the same reason `INV` or
`Inv` is refused rather than read as an input: a planner who meant the column would
otherwise see its citations silently become a value of every row's combination. A row's citation is held to
the rules of a criterion's (§6.6): the invariant must be defined by the file and named
in `## Implementation context`, and a named invariant needs a criterion or a row
citing it. The gate lists criteria and rows together in the order they stand, because
that is the order the developer has just read them in.

**D-30 — A case row against the facts tables is a warning** (1.12.0, #179). Holding
rows to the facts tables is mechanical (`business-context.md` D-5), but the table can
be wrong where the row is right: a ticket may be what introduces a country or a
provider. Refusing would make the planner bend the row to an outdated table, or stop
the cycle until someone edits the file. A warning reaches the planner while it writes,
and the developer at the gate, next to the invariants; the developer knows which side
is out of date and decides. A malformed table is still an error, because then no
warning it would lead to can be trusted (`business-context.md` D-11).

**D-31 — A boundary is named in the Plan, and the core reads only that it is named**
(1.13.0, #184). A locked test written before the code has to reach the behavior
somehow, and when it calls a class or a method it had to invent, the lock ties the
coder to that design and takes away the refactor step; after the merge it defends a
structure rather than a behavior. A route, a console command and a job or event entry
point are boundaries a client of the application uses, and need no naming. A public
application service is a boundary only when someone decided it is one, so the Plan
names it and the developer approves it with the rest. It is an item of
`## Implementation context`, not a new section, because it is guidance to Phase 2 like
the others, and a section the planner must always fill would be empty for most
tickets. The core reads that the item is one and keeps its text, never what the text
says: whether a class or a method exists, or whether a test calls it, is a question
about code, which the core does not parse (A-5). A malformed item is an error, as a
malformed invariant id is, because a boundary the developer approved and the
test-writer never sees is worse than none. An approved Plan is not held to the form,
as for tables (D-28): `- boundary: …` was prose before 1.13.0, and an approval must not
need renewing for a rule written after it.

**D-32 — Fixes from a review go through the Plan, in a section of their own** (1.14.0,
#186). A review comment implemented in a chat changes what the code does without the
Plan, the gate, the locked tests or the review knowing. So it enters the cycle the way
everything else does: the developer chooses it, a `revised` entry returns the Plan to
draft, the planner writes it into the Plan, the developer approves the Plan again, and
the coder reads only the Plan. A comment that changes behavior changes a criterion or a
case, where the tests and the review already look. What is left, a fix no criterion
covers, would otherwise have nowhere to stand: a criterion for a log line inflates the
criteria and asks for a locked test, and prose in Implementation context is guidance
the review does not judge. One item per comment, with its link, so the developer and
the review can go back to what was asked. Numbered like criteria, so the review can
answer per item. The rules hold for every Plan: no approval before 1.14.0 could have
the section in this form, so none needs to be spared (compare D-28).

**D-33 — The gate shows what a review changed, read from git** (1.14.0, #186). A Plan a
review returned to draft is approved a second time, and the developer has already read
it once: what they need first is what is different. The approved text is gone from the
work tree after the reset, but it is in git, since the approval came before the PR. The
`revised` entry names its `approved-checksum` (`decision-entry.md` D-18), which every
approval has, signed or not; the newest commit reachable from `HEAD` whose Plan holds
that checksum, and matches it, is found by the same search every time. The comparison
is by id and heading, because those are what the developer and the review talk about;
a line diff of a Plan would show wrapped prose as changed. Only `revised`: after a
`failed` entry the Plan was impossible, and the next approval reads it whole. When the
text cannot be found, one line says so and the gate goes on: showing the difference is
a help to the person approving, not a condition of the approval.

## 8. Open questions

## 8. Open questions

**OQ-1 — Re-approving an already approved Plan.** *Resolved in 1.3.0 by
D-12:* refused unless `--reapprove` is given.

**OQ-2 — `## Acceptance criteria` when `scenarios: true`.** Light mode
requires it; the 1.0.0 shape for `scenarios: true` does not have it. Once
`.feature` files exist, the criteria could stay as the human-readable source
the scenarios are written from (L-1), or the scenarios could replace them.
Decide in the milestone that introduces `.feature` files; until then the
`scenarios: true` section list is the 1.0.0 one, unchanged.

## 9. Examples

Examples 9.1 to 9.3 and 9.5 to 9.28 are light mode. Example 9.4 applies when
`scenarios: true`.

### 9.1 Valid — a light-mode draft, as the agent creates it

A Laravel + Vue ticket. `Lockfile-checksum` is absent, which is valid since
1.1.0 (D-7), and there are no scenario sections.

```markdown
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-214 — As a customer I want to cancel an order that has not been paid
yet, so I don't have to contact support. Paid orders go through the refund
flow, not through this button.

## Intent
Let customers cancel their own unpaid orders from the order page. Cancelling
releases the reserved stock and keeps the order in the history as
`cancelled`.

## Scope
Backend: `App\Actions\Orders\CancelOrder`, `OrderPolicy::cancel`, the route
`POST /orders/{order}/cancel` and its controller method. Frontend: a Cancel
button on `resources/js/Pages/Orders/Show.vue`, shown only for cancellable
orders. Out of scope: refunds, cancellation by staff, e-mail notifications.

## Open questions / answers
- Q: Can an order be cancelled once it has been paid? A: No. Only `pending`,
  unpaid orders; paid orders go through the refund flow.
- Q: Is a cancelled order deleted? A: No. It stays, with status `cancelled`,
  for the customer's history and for reporting.

## Rejected alternatives
- Soft-deleting the order: removes it from the customer's history and from
  reporting.
- Releasing the stock in a queued job: leaves a window in which the stock is
  neither reserved nor sellable.

## Acceptance criteria
- AC1: Given a pending, unpaid order of mine, when I cancel it, then its status
  is `cancelled` and its reserved stock is available for sale again.
- AC2: Given a paid order of mine, when I try to cancel it, then the request is
  refused with 403 and the order is unchanged.
- AC3: Given an order that belongs to another team, when I send a cancel request
  with its id, then the response is 404 and the order is unchanged.
- AC4: Given an order I cancelled, when I open my order history, then it is
  listed with status `cancelled`.

## Implementation context
- AI_CONTEXT: controllers stay thin — the change lives in
  `App\Actions\Orders\CancelOrder`, and authorization goes through
  `OrderPolicy`, never through inline checks
- AI_CONTEXT: stock changes go through `StockLedger`, inside the action's
  database transaction
- BUSINESS_CONTEXT invariant: every query on team data is scoped to the
  current team by the `BelongsToTeam` global scope; request handling never
  calls `withoutGlobalScopes()`
```

`AC3` is the criterion the invariant asks for (§6.4): it fails if the cancel
route loads the order without the team scope — exactly the incident the
invariant exists to prevent. The other criteria come from the ticket and the
answers in `## Open questions / answers`.

### 9.2 Valid — the same Plan after `plan approve`

Only the header changes; the body is untouched, which is what makes
`Approved-checksum` verifiable later. Light mode writes no
`Lockfile-checksum`. With no flag and nothing in `invar.yaml`, `Acceptance` is
`skipped`. The checksum is the real approval digest of that value and example
9.1's body (§5.3); the core's tests approve 9.1 as `rade` on 2026-10-05 and
compare the result with this header.

```markdown
---
Ticket: SHOP-214
Module: orders
Status: approved
Approved-by: rade
Approved-at: 2026-10-05
Approved-checksum: sha256:b017737bb6bfa67784b6eb2979946c4703c7e28f37ee363501ca0b886978aea5
Acceptance: skipped
---
```

### 9.3 Invalid — approved with no checksum

```markdown
---
Ticket: SHOP-214
Module: orders
Status: approved
Approved-by: rade
Approved-at: 2026-10-05
Approved-checksum:
---
```

**Why:** `Status: approved` requires a non-empty `Approved-checksum` (§5.1).
Without it nothing can detect a body edited after approval, so the Plan asserts
an approval that cannot be checked — which is the exact state §4a's honesty
note exists to prevent. Most likely cause: an agent writing the status itself
instead of running `plan approve`. Reported by `plan check`; `plan validate`
checks form only and accepts it (§5.1, D-11); `plan approve` refuses it
without `--reapprove` (D-12).

### 9.4 Invalid (`scenarios: true`) — missing section, and an ambiguous empty list

```markdown
---
Ticket: PROJ-412
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
Lockfile-checksum:
---

## Ticket
PROJ-412 — Reserve stock when an order is placed.

## Intent
Reserve at placement, reject when stock is insufficient.

## Scope
`orders` only.

## Open questions / answers
None were needed.

## Rejected alternatives
None considered.

## Scenarios to write
- specs/orders/reserve-stock.feature

## Scenarios to delete
```

**Why, two reasons:** `## Implementation context` is absent (§6), so Phase 2
would have to redo the research Phase 1 already did — the failure this section
exists to prevent. And `## Scenarios to delete` is empty without `_none_`
(D-5), so "nothing to delete" cannot be distinguished from "deletions were
never considered". Both are reported in the same `plan validate` run.

In light mode the second reason would not apply — the scenario sections are
ignored there (D-9) — but the Plan would still be invalid: it lacks both
`## Acceptance criteria` and `## Implementation context`.

### 9.5 Invalid (light mode) — empty acceptance criteria

The header and every other section as in 9.1; only this part differs:

```markdown
## Rejected alternatives
- Soft-deleting the order: removes it from the customer's history and from
  reporting.

## Acceptance criteria

## Implementation context
- BUSINESS_CONTEXT invariant: every query on team data is scoped to the
  current team by the `BelongsToTeam` global scope; request handling never
  calls `withoutGlobalScopes()`
```

**Why:** `## Acceptance criteria` is present and in order, but empty (§6.4).
There is nothing for the developer to approve the change against, nothing for
`/invar:review` to check, and nothing to write tests from later. Writing
`_none_` under the heading would be invalid in the same way (D-8). `plan
validate` reports it as an empty required section, naming the heading.

### 9.6 Valid — numbered criteria and `## Acceptance tests to change`

```markdown
---
Ticket: SHOP-301
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-301 — A paid order can be cancelled too, for 24 hours, and it is refunded.

## Intent
Let customers cancel a paid order within 24 hours of paying for it.

## Scope
`App\Actions\Orders\CancelOrder` and `OrderPolicy::cancel`. Out of scope:
partial refunds.

## Open questions / answers
None were needed.

## Rejected alternatives
None considered.

## Acceptance criteria
- AC1: Given an order of mine paid 23 hours ago, when I cancel it, then its status
  is `cancelled` and a full refund is recorded.
- AC2: Given an order of mine paid 25 hours ago, when I try to cancel it, then the
  request is refused with 403 and the order is unchanged.

## Acceptance tests to change
- tests/Acceptance/Shop214CancelTest.php — change — its 403 no longer holds within 24 hours
- tests/Acceptance/Shop190PaidTest.php — delete — it pins "paid is never cancelled"

## Implementation context
- AI_CONTEXT: stock and refund changes stay inside the action's transaction
```

### 9.7 Invalid — a gap in the ids

The header and every other section as in 9.1; only this part differs:

```markdown
## Acceptance criteria
- AC1: Given a pending, unpaid order of mine, when I cancel it, then its status
  is `cancelled`.
- AC3: Given a paid order of mine, when I try to cancel it, then the request is
  refused with 403.
```

**Why:** ids are contiguous from `AC1` (§6.4). `AC2` either was forgotten or was
removed without renumbering, and every later reader joins on the id. `plan
validate` reports it on the line of `AC3`, saying that `AC2` is missing.

### 9.8 Invalid — an unknown action

The header and every other section as in 9.1, with this section added after
`## Acceptance criteria`:

```markdown
## Acceptance tests to change
- tests/Acceptance/Shop214CancelOrderTest.php — rewrite — the 403 no longer holds
```

**Why:** the action is exactly `change` or `delete` (§6.5). A later check treats
the two differently, and it can only do that for words it knows. `plan validate`
names the line and the word.

### 9.9 Valid — approved under 1.5.0, with no ids

`contracts/fixtures/plan/approved-1.5.0-no-ids.md` is example 9.1 and its approval
as 1.5.0 wrote them: `Status: approved`, the real digest, and these criteria:

```markdown
## Acceptance criteria
- Given a pending, unpaid order of mine, when I cancel it, then its status is
  `cancelled` and its reserved stock is available for sale again.
```

**Why valid:** it passes `plan validate` and `plan check`, and `done` closes it
(D-16). Adding ids would change the body and stale the approval. Under
`Status: draft` the same text is invalid: every item lacks its id.

### 9.10 Valid — example 9.1 approved with `--acceptance`

The checksum is the §4d digest of `Acceptance: required`, a newline, and example
9.1's body (§5.3).

```markdown
---
Ticket: SHOP-214
Module: orders
Status: approved
Approved-by: rade
Approved-at: 2026-10-05
Approved-checksum: sha256:d06d08d4c20d81e4d30b2240ed3307cb7973c07f7b4fb8e3fca30dfcc7e692e2
Acceptance: required
---
```

Changing the value to `skipped`, or removing the line, leaves the file valid in
form, and `plan check` and `done` refuse it: the Plan changed after it was approved
(D-19).

### 9.11 Invalid — an unknown `Acceptance` value

```markdown
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
Acceptance: optional
---
```

**Why:** the value is `required`, `skipped` or empty (§5). A later reader acts on
the two words it knows. `plan validate` names the line and the word, whatever
`Status` says.

### 9.12 Valid — example 9.1 approved under 1.6.0, with no `Acceptance`

The checksum is the digest of example 9.1's body alone.

```markdown
---
Ticket: SHOP-214
Module: orders
Status: approved
Approved-by: rade
Approved-at: 2026-10-05
Approved-checksum: sha256:b9caa4c64bc83723bb4e930d7fedeae733950c5210ee0e30f4ece84eb2c2cf7b
---
```

**Why valid:** the approval keeps its digest and stands, and `plan check` prints
`acceptance: skipped` (§5.1, D-19). Adding `Acceptance: required` by hand stales it.

### 9.13 Valid — example 9.1 with invariant ids

`BUSINESS_CONTEXT.md` is example 8.1 of `business-context.md`, where `INV-3` is the
team scope. Only the two sections that change are shown in full.

```markdown
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-214 — As a customer I want to cancel an order that has not been paid yet.

## Intent
Let customers cancel their own unpaid orders from the order page.

## Scope
`App\Actions\Orders\CancelOrder`, `OrderPolicy::cancel` and the route
`POST /orders/{order}/cancel`.

## Open questions / answers
- Q: Can a paid order be cancelled? A: No; it goes through the refund flow.

## Rejected alternatives
- Soft-deleting the order: removes it from the customer's history.

## Acceptance criteria
- AC1: Given a pending, unpaid order of mine, when I cancel it, then its status
  is `cancelled`.
- AC2: Given a paid order of mine, when I try to cancel it, then the request is
  refused with 403 and the order is unchanged.
- AC3 (INV-3): Given an order that belongs to another team, when I send a cancel
  request with its id, then the response is 404 and the order is unchanged.

## Implementation context
- AI_CONTEXT: controllers stay thin — the change lives in
  `App\Actions\Orders\CancelOrder`
- BUSINESS_CONTEXT INV-3: the cancel route loads the order through the
  `BelongsToTeam` scope and never calls `withoutGlobalScopes()`
```

At the gate, `INV-3` is `named, covered by AC3`, and `INV-1` and `INV-4` are
`NOT NAMED in this Plan`: approving says neither applies to cancelling an unpaid
order.

### 9.14 Invalid — a citation that is not a list of ids

```markdown
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-214 — Cancel an unpaid order.

## Intent
Let customers cancel their own unpaid orders.

## Scope
`App\Actions\Orders\CancelOrder`.

## Open questions / answers
- Q: Paid orders? A: Refund flow.

## Rejected alternatives
- Soft-deleting the order.

## Acceptance criteria
- AC1 (inv-3): Given another team's order, when I cancel it, then 404.

## Implementation context
- BUSINESS_CONTEXT INV-3: load the order through the team scope.
```

**Why invalid:** `(inv-3)` is not `(INV-3)` (§6.4). With the citation fixed, the Plan
is example 9.13 in miniature.

### 9.15 Valid — example 9.1 with a case table and a state diagram

The cases of cancelling are one table, and the statuses one diagram. The refused
transitions are drawn too: they are what a test must show does not happen.

````markdown
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-214 — As a customer I want to cancel an order that has not been paid
yet, so I don't have to contact support. Paid orders go through the refund
flow, not through this button.

## Intent
Let customers cancel their own unpaid orders from the order page. Cancelling
releases the reserved stock and keeps the order in the history as
`cancelled`.

## Scope
Backend: `App\Actions\Orders\CancelOrder`, `OrderPolicy::cancel`, the route
`POST /orders/{order}/cancel` and its controller method. Frontend: a Cancel
button on `resources/js/Pages/Orders/Show.vue`, shown only for cancellable
orders. Out of scope: refunds, cancellation by staff, e-mail notifications.

## Open questions / answers
- Q: Can an order be cancelled once it has been paid? A: No. Only `pending`,
  unpaid orders; paid orders go through the refund flow.
- Q: And a shipped order? A: Refused with 409; it is past cancelling.

## Rejected alternatives
- Soft-deleting the order: removes it from the customer's history and from
  reporting.

## Acceptance criteria
- AC1: Given an order, when someone cancels it, then the response and the
  stock depend on the order's state and on who asks:

  | case | status  | paid | actor      | → response | → stock   |
  |------|---------|------|------------|------------|-----------|
  | R1   | pending | no   | owner      | 200        | released  |
  | R2   | pending | yes  | owner      | 403        | unchanged |
  | R3   | pending | no   | other team | 404        | unchanged |
  | R4   | shipped | no   | owner      | 409        | unchanged |

- AC2: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  stateDiagram-v2
      [*] --> pending
      pending --> cancelled: T1 cancel, unpaid
      pending --> pending: T2 cancel refused, paid
      shipped --> shipped: T3 cancel refused
  ```

- AC3: Given an order I cancelled, when I open my order history, then it is
  listed with status `cancelled`.

## Implementation context
- AI_CONTEXT: controllers stay thin — the change lives in
  `App\Actions\Orders\CancelOrder`, and authorization goes through
  `OrderPolicy`, never through inline checks
- BUSINESS_CONTEXT invariant: every query on team data is scoped to the
  current team by the `BelongsToTeam` global scope; request handling never
  calls `withoutGlobalScopes()`
````

A test refers to the case of another team's order as `AC1.R3`, and to the refused
cancel of a paid order as `AC2.T2`. `[*] --> pending` has no label: it is not a
transition, and has no id.

### 9.16 Invalid — a table without a result column, a gap, a label without an id

Only the section that changes is shown; the rest is example 9.15.

````markdown
## Acceptance criteria
- AC1: Given an order of mine, when I cancel it, then the response depends on
  its state:

  | case | status  | paid | response |
  |------|---------|------|----------|
  | R1   | pending | no   | 200      |
  | R3   | pending | yes  | 403      |

- AC2: Given a pending, unpaid order of mine, when I cancel it, then its status
  changes as drawn:

  ```mermaid
  stateDiagram-v2
      pending --> cancelled: cancel
  ```
````

**Why invalid**, each at its line (§6.7): the header has no result column, since
`response` does not start with `→ `; `R3` follows `R1`, so `R2` is missing; and the
label `cancel` has no transition id.

### 9.17 Invalid — flowchart edges whose transition would be lost

Only the section that changes is shown; the rest is example 9.15.

````markdown
## Acceptance criteria
- AC1: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  flowchart LR
      P[Pending] -->|T1 cancel, unpaid| C(Cancelled)
      P -.->|T2 cancel refused, paid| P
      S -->|T3 cancel refused| S;
      P --> S
  ```
````

**Why invalid**, each at its line (§6.7): `T2` is on a dotted edge and `T3` has a
`;` after its target node, so neither is a transition line, and each id would
identify nothing. `T1` is read, from `P` to `C`. `P --> S` has no label and is
ignored.

### 9.18 Invalid — a state transition without an id

Only the section that changes is shown; the rest is example 9.15.

````markdown
## Acceptance criteria
- AC1: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  stateDiagram-v2
      [*] --> pending
      pending --> cancelled: T1 cancel, unpaid
      pending --> pending
      cancelled --> [*]
  ```
````

**Why invalid**, at its line (§6.7): `pending --> pending` has no label, so no test
could name the refused cancel it draws. Write it `pending --> pending: T2 cancel
refused, paid`. `[*] --> pending` and `cancelled --> [*]` mark the start and the end,
and may go unlabelled.

### 9.19 Invalid — a state-diagram label whose transition would be lost

Only the section that changes is shown; the rest is example 9.15.

````markdown
## Acceptance criteria
- AC1: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  stateDiagram-v2
      [*] --> pending
      pending --> cancelled: T1 cancel, unpaid
      pending --> "awaiting refund": T2 cancel, paid
      note right of pending: T9 is a note, not a transition
  ```
````

**Why invalid**, at its line (§6.7): `"awaiting refund"` is not a state id, so the
line is not a transition line, and `T2` would identify nothing. Write the state as an
id, `pending --> awaiting_refund: T2 cancel, paid`. The `note` line has no arrow, so
its text is not a label, and it is ignored.

### 9.20 Invalid — a result header without its space

Only the section that changes is shown; the rest is example 9.15.

````markdown
## Acceptance criteria
- AC1: Given an order of mine, when I cancel it, then the response depends on
  its state:

  | case | status  | paid | →response |
  |------|---------|------|-----------|
  | R1   | pending | no   | 200       |
  | R2   | pending | yes  | 403       |
````

**Why invalid**, at the header's line (§6.7): `→response` starts with `→` and has
no space after it, so it is neither a result column nor an input. Write it
`→ response`.

### 9.21 Valid — a case row citing an invariant, held to a facts table

`BUSINESS_CONTEXT.md` defines `INV-1` (a paid order is never deleted) and `INV-3` (the
team scope), and holds the facts table of `business-context.md` §6.1. Only the two
sections that change from example 9.15 are shown.

```markdown
## Acceptance criteria
- AC1 (INV-1): Given a paid order of mine, when I try to delete it, then the request
  is refused with 403 and the order is unchanged.
- AC2: Given an order, when someone pays for it at checkout, then the response
  depends on who asks and where:

  | case | country | actor      | inv   | → provider | → response |
  |------|---------|------------|-------|------------|------------|
  | R1   | DE      | owner      |       | Stripe     | 200        |
  | R2   | RS      | owner      |       | Paypal     | 200        |
  | R3   | DE      | other team | INV-3 | Stripe     | 404        |
  | R4   | FR      | owner      |       | Manual     | 200        |

## Implementation context
- BUSINESS_CONTEXT INV-1: a paid order is cancelled through the refund flow, never
  deleted
- BUSINESS_CONTEXT INV-3: the checkout route loads the order through the
  `BelongsToTeam` scope
```

At the gate, `INV-1` is `named, covered by AC1` and `INV-3` is `named, covered by
AC2.R3`. Every row holds against the facts table on `country` and `provider`: `R4`
by its `*` row. `cutoff` is not in the case table, so it is not compared.

### 9.22 Invalid — two `inv` columns, a malformed cell, a row citing an unnamed invariant

```markdown
## Acceptance criteria
- AC1: Given an order, when someone cancels it, then:

  | case | actor      | inv    | inv   | → response |
  |------|------------|--------|-------|------------|
  | R1   | other team | INV-3  |       | 404        |

- AC2: Given an order, when someone cancels it, then:

  | case | actor      | inv    | → response |
  |------|------------|--------|------------|
  | R1   | owner      | INV-01 | 200        |
  | R2   | other team | INV-4  | 404        |

## Implementation context
- BUSINESS_CONTEXT INV-3: load the order through the team scope.
```

**Why invalid:** `AC1`'s table has two `inv` columns; `AC2.R1`'s `INV-01` is not an
id; `AC2.R2` cites `INV-4`, which `## Implementation context` does not name. And
`INV-3`, named, is cited by no criterion and no row, because `AC1`'s table is refused.

### 9.23 Valid, with a warning — a row the facts table lacks

Example 9.21 with `R2` written as `| R2 | RS | owner | | Stripe | 200 |`. The table
says `RS` uses `Paypal`, and its `*` row says `Manual`, so no data row matches
`country: RS`, `provider: Stripe`. `plan validate` prints a warning naming `AC2.R2`
and the facts table's header line, and passes: the Plan is valid. `plan approve`
prints the same warning at the gate.

### 9.24 Valid — two boundaries

Example 9.13, whose behavior is also reached by the nightly expiry job and by the
support tool, which calls the service directly. Only the section that changes is shown.

```markdown
## Implementation context
- AI_CONTEXT: controllers stay thin — the change lives in
  `App\Actions\Orders\CancelOrder`
- BUSINESS_CONTEXT INV-3: the cancel route loads the order through the
  `BelongsToTeam` scope and never calls `withoutGlobalScopes()`
- Boundary: OrderCancellation::cancel(Order, User)
- Boundary: the `orders:expire-unpaid` console command
```

`invar acceptance spec` prints both texts, in this order, under its boundary rule. The
test-writer may reach AC1 through the route, the command, or the service; a test that
constructs `CancelOrder` and calls its `handle()` goes below all of them, and the review
reports it.

### 9.25 Invalid — items meant as boundaries

```markdown
## Implementation context
- AI_CONTEXT: controllers stay thin.
- boundary: OrderCancellation::cancel(Order, User)
- Boundary OrderCancellation::cancel(Order, User)
- Boundary:
- Boundaries: the HTTP routes of the orders module
```

**Why invalid**, in a draft: the second item is `boundary`, not `Boundary`; the third
has no colon; the fourth names nothing. Each is an error at its line (§6.3). The last is
prose: its first word is not `boundary`. In an approved Plan the same items are not
errors, and none of them is a boundary (D-31).

### 9.26 Valid — example 9.1 with `## Changes from review`

```markdown
## Acceptance criteria
- AC1: Given an unpaid order, when its owner cancels it, then it is cancelled and its
  reserved stock is released.

## Changes from review
- RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 for a paid
  order names the refund page instead of saying "Forbidden".

## Implementation context
- AI_CONTEXT: controllers stay thin.
```

**Why valid:** one item, `RC1`, with a link and a text, right after the criteria. The
wrapped line belongs to it (§6.9).

### 9.27 Invalid — a gap, no link, and a line that is not an item

```markdown
## Changes from review
- RC1 (https://github.com/example/shop/pull/88#discussion_r103): the 403 names the refund page.
- RC4 (https://github.com/example/shop/pull/88#discussion_r104): log the order id.
- RC5: rename the button.
Also tidy the controller.
```

**Why invalid:** `RC4` follows `RC1`, a gap of two ids, more than the one malformed item
could fill (§6.4); `RC5` has no link; the last line is real text and not an item. Each
is reported at its line (§6.9).

### 9.28 Invalid — the section in the wrong place

```markdown
## Acceptance criteria
- AC1: Given an unpaid order, when its owner cancels it, then it is cancelled.

## Acceptance tests to change
_none_

## Changes from review
- RC1 (https://github.com/example/shop/pull/88#discussion_r103): log the order id.
```

**Why invalid:** `## Changes from review` comes right after the criteria, before
`## Acceptance tests to change` (§6).

## 10. Version history

**1.14.0 — `## Changes from review`, and the gate after a review (#186).**

- New §6.9: an optional section, light mode only, right after `## Acceptance
  criteria` and before `## Acceptance tests to change`: one item per fix a PR review
  asked for that no criterion covers, `- RC<n> (<https link>): <what changes>`, ids
  contiguous from `RC1`, in order. Never a change of behavior. Checked in every Plan
  that has it. §6, §6.1, §6.5: its place among the sections.
- §5.3 step 4: the gate prints the section after the criteria; and before the
  criteria, for a draft whose ticket's newest resetting entry is `revised`
  (`decision-entry.md` 1.6.0), what changed since the approval that entry cancelled,
  read from git at the commit that holds its `approved-checksum`, by criterion, case,
  transition, item and section. One line, and no refusal, when it cannot be found.
- §5: a `revised` entry sets `Status: draft`, as a `failed` one does.
- `invar review-input` and the PR description show the section after the criteria.
- New D-32 and D-33, examples 9.26 to 9.28.

**Why:** review comments changed the code without the Plan, the gate or the review
knowing (#186). They now go through the Plan, and a fix that changes no criterion needs
a place there. A developer approving a revised Plan needs to see what the revision
changed before reading it again.

**Compatibility:** a Plan without the section is read, digested and shown as before. A
Plan that had a section headed `## Changes from review` as an ordinary additional
section, which no tool wrote, is now held to §6.9 and may need fixing. The gate prints
the new lines only for a Plan that has the section, or that a `revised` entry reset.


**1.13.0 — `Boundary:` items in Implementation context (#184).**

- §6.3: a new, optional kind of item, `- Boundary: <text>`, naming the public
  application service a locked acceptance test reaches the behavior through. Any
  number, one per item. The core reads that an item is one and its text, never what
  the text says. An item whose first word is `boundary` in any case and is not that
  form, or whose text is empty, is an error at its line in a draft and a new
  approval; an approved Plan is not held to it. New D-31, examples 9.24 and 9.25.
- `invar acceptance spec` prints the boundary rule of the `integration` style and,
  under it, the Plan's `Boundary:` texts in Plan order.

**Why:** a locked test that calls an internal class ties the coder to a design the
test-writer invented (#184). Routes, commands and job or event entry points need no
naming; a service is a boundary only when the developer approves it as one, and the
test-writer reads the spec, not the Plan, so the core has to carry the text there.

**Compatibility:** a Plan without `Boundary:` items is read as before, and its digest
does not change. A draft holding an item whose first word is `boundary` and that is not
`- Boundary: <text>`, which was prose under 1.12.0, is now refused until it is fixed.
Every approved Plan stays valid (D-31). Whether a test goes through the boundary is a
convention the review reports, not a check.


**1.12.0 — invariants per case row, and case rows against the facts tables (#179).**

- §6.7: a case table may carry one column headed exactly `inv`, whose cell is empty
  or a list of invariant ids in the citation form, `INV-1, INV-3`. It is neither an
  input nor a result. More than one `inv` column, a header that is `inv` only when
  case-folded (`INV`, `Inv`), and a cell that is not that form, are errors. An
  empty cell of a case row means the value does not matter to that case, and is not
  compared with the facts tables (`business-context.md` §6.3).
- §6.6: a case row's citation counts as the Plan citing the invariant, and is held to
  the same rules as a criterion's: defined by the file, named in `## Implementation
  context`. A named invariant needs a criterion or a row citing it.
- New §6.8: every case row of a draft and of a new approval is compared with the
  facts tables of `BUSINESS_CONTEXT.md` (`business-context.md` 1.1.0, §6) on the
  columns they share. A combination a table lacks is a warning in `plan validate` and
  at the gate, never a refusal. A malformed facts table is an error.
- §5.3 steps 1 and 4: the gate lists what cites each invariant as criteria and case
  rows, `covered by AC1, AC2.R3`, and prints the facts warnings after the
  invariants. New D-29, D-30, examples 9.21 to 9.23.

**Why:** a criterion with a case table is several cases, and only one of them may be
the case that protects an invariant; `covered by AC2` could not say which (#179). And a
row could pair a country with a provider the business does not use there, which only
the developer's memory caught.

**Compatibility:** a Plan with no `inv` column is read as before, and a case table
with a column headed `inv` was valid only since 1.11.0, which was never released. A
Plan whose case tables share no column with a facts table, and every Plan against a
file without one, behave as before. A new warning never makes a valid Plan invalid. An
approved Plan is never refused or warned about for any of this (D-22, D-28). The gate
line of an invariant cited by a row changes from `named, covered by no criterion` to
`named, covered by AC2.R3`.

**1.11.0 — case tables and state diagrams (#178).**

- New §6.7: a criterion may carry case tables and mermaid diagrams
  (`stateDiagram-v2`, `flowchart`, `graph`), indented under its item, any number of
  each. Case ids `R<n>` and transition ids `T<n>`, numbered separately within the
  criterion, contiguous from 1, in order across its tables and its diagrams;
  referred to as `AC<n>.R<m>` and `AC<n>.T<m>`. A result column's header starts
  with `→ `. The core reads a diagram's type line and its transition lines, one
  fixed form per type, the node shapes of a flowchart included. A state-diagram
  arrow with no label is an error unless it starts or ends at `[*]`, and a
  flowchart's is ignored; a line of either type labelled with a transition id in any
  other form is an error; every other line is ignored. A header that starts with
  `→` and no space is an error, and so are two columns of one name, compared
  without the `→ `, trimmed and case-insensitively. New D-24 to D-28, examples 9.15
  to 9.20.
- §6.4: tables and diagrams belong to the criterion they are indented under; the
  core reads their structure, never the prose.
- §5.3 step 4: `plan approve` prints a criterion's cases and transitions one per
  line, in place of the table and the diagram.

**Why:** combinations and status changes are what prose at the gate loses: a
missing case is invisible in a paragraph, and coverage could only be per criterion
(#178). The ids are the join key for coverage per case, the gate and the review
that build on them.

**Compatibility:** a Plan with no table and no diagram is unchanged, and so is its
digest. Under 1.10.0, an indented line starting with `|`, or an indented mermaid
block, under a criterion was prose; in a draft it is now read as a case table or a
diagram, and a draft whose such lines break §6.7 is refused until they are fixed. An
approved Plan is never refused for them (D-28), so every approval stays valid. A
fenced block in another language is read as before. `plan approve` prints a table
and a diagram differently; the rest of its output is unchanged.

**1.10.0 — `Approval-id` (#168).**

- §5: new optional key `Approval-id`, 32 lowercase hex digits, written only by
  `plan approve` with `approval.signed`, new on every approval; an unsigned
  approval and a `failed` entry clear its value and keep its key. §5.1: a draft's
  is empty. New D-23.
- §5.3: step 5 chooses the id and signs it with the ticket and the checksum
  (`approval-signature.md` §3); step 6 writes it, adding the key right after
  `Acceptance` when it is absent.

**Why:** a signed approval undone by a reset could be replayed from history, the
same signature over the same statement (`approval-signature.md` D-7).

**Compatibility:** every Plan that was valid stays valid, and its approval digest
does not change: the key is optional, outside the digest, and the planner does not
write it. A value other than 32 lowercase hex digits under an `Approval-id` key,
which was an unknown key before, is now an error. An unsigned approval writes what
it wrote before.

**1.9.0 — invariant ids (#158).**

- §6.3: an invariant is named by its id, `- BUSINESS_CONTEXT INV-<n>: <guidance>`; the
  old form is valid only when the file has no ids, and an error when it has them. Only
  ids in those items and in a criterion's citation are checked, never one in prose.
- §6.4: a criterion cites the invariants it covers, `- AC3 (INV-2): …`; a malformed
  citation is an error. The criterion id rules are unchanged. The planner guidance on
  a criterion per invariant becomes a check when there are ids.
- New §6.6: `plan validate` and `plan approve` hold the ids to `BUSINESS_CONTEXT.md`;
  an approved Plan is not held to it again.
- §5.3: step 1 checks the ids on `--reapprove` too; step 4 prints every invariant,
  named or not, before the `Acceptance` line. New D-22, examples 9.13 and 9.14.

**Why:** an invariant the planner leaves out was invisible at the gate, and the rule
that a named invariant has a criterion could not be checked without matching prose
(#158).

**Compatibility:** every approved Plan stays valid and keeps its digest: nothing is
checked of it again. A draft that was valid stays valid, unless it names an invariant as
`BUSINESS_CONTEXT INV-<n>:` that the file does not define or no criterion cites, or
names an invariant in the old form once the file has ids;
`AC1 (…):` was a malformed id before, so no valid draft had a citation. A project whose `BUSINESS_CONTEXT.md` has no ids sees one warning at the
gate, and nothing else changes.

**1.8.0 — a signed approval (#154).**

- §2: `approval.sig` may sit beside `spec.md`, and the core reads it.
- §5: `Approved-by` is text; with a signed approval, the signature says who
  approved. New D-21.
- §5.3: new step 5, signing when `approval.signed` is on, before anything is
  written; step 6 writes `approval.sig` with the header; new step 7, the commit
  when asked. The format of the signature, its statement and its verification are
  in the new `approval-signature.md` 1.0.0.

**Why:** the approval is the one decision every later check relies on, and on
disk nothing showed that a person made it (#154).

**Compatibility:** no key, value or section changes, so every Plan that was valid
stays valid and means what it meant. Without `approval.signed`, `plan approve`
writes what it wrote before.

**1.7.1 — what a declared test path must be (AT-9).** §6.5 says what `plan check` and `done`
check of a path, and what an undeclared change does. `plan validate` checks what it did, so no
valid Plan becomes invalid.

**1.7.0 — the `Acceptance` field (AT-3).**

- §5: new optional key `Acceptance: required | skipped`, written only by
  `plan approve`. A `failed` entry clears its value and keeps its key.
- §5.1: what the value means for a draft and for an approved Plan; no value on an
  approved Plan is `skipped`.
- §5.3: where the value comes from (a flag, the approval being replaced as far as
  the digest confirms it, `invar.yaml`, `skipped`), what is printed, what is written,
  the approval digest, and the line `plan check` prints. New D-19 and D-20.
- §4.3: the body's first line may not be an `Acceptance` line (D-19).
- Example 9.2 shows the field and its digest; examples 9.10 to 9.12 are new.

**Why:** skipping acceptance tests is a weaker guarantee, so it has to be a person's
decision, recorded where every later reader looks and impossible to flip silently
(A-6). OQ-3 asked how the digest should cover it, and D-19 answers.

**Compatibility:** every draft that was valid stays valid: the key is optional, and
the planner does not write it. A Plan approved before 1.7.0 keeps its digest and
stays approved, and an absent field reads as `skipped`. Two things that were
accepted are now refused: a value other than `required` or `skipped` under an
`Acceptance` key, which was an unknown key before, and a body whose first line is
an `Acceptance` line. The success line of `plan approve` is unchanged, and
the checksum it shows is the new digest. `plan check` prints one more line.

**1.6.0 — numbered criteria and `## Acceptance tests to change` (AT-2).**

- §6.4: every acceptance criterion is a list item that starts with its id, `AC<n>:`;
  ids are unique, contiguous from `AC1` and in order, and any other line of real
  text in the section is an error. New D-18.
- New §6.5: `## Acceptance tests to change`, optional, in light mode, shown by
  the PR description and `invar review-input` when it lists something. New D-17.
- §5.1, §5.3 and new D-16: criteria with no ids at all stay valid under an
  existing approval; a new approval, `--reapprove` included, needs ids.
- Example 9.1 is numbered, so example 9.2 carries its new digest; examples 9.6 to
  9.9 are new.

**Why:** a criterion id is the join key for everything after the gate: the test
that covers it, the lock, the review, the PR (A-5). Without one, a coverage check
would have to match prose to prose, which is the judgement the core never makes.
The new section keeps locked tests changeable, but only through a Plan a person
approved (§4c).

**Compatibility:** Plans are consumable and do not outlive their cycle (§12), so a
required id format is safe for new Plans. A Plan already **approved** under 1.5.0
keeps working until its cycle closes: its criteria have no ids, and it passes
`plan validate`, `plan check` and `done` unchanged (D-16). A Plan that is still a
**draft** under 1.5.0 is invalid until its criteria have ids. So is an approved
Plan returned to draft by a `failed` entry, or one being re-approved after an
edit. An approved Plan with some ids and a broken rule is invalid as well; under
1.5.0 such ids were only prose. A section named `## Acceptance tests to change`
was an ignored additional section under 1.5.0 and is now read.

**1.5.0 — capitalized module names.**

- §5: `Module` matches `^[A-Za-z][A-Za-z0-9_]*$` (or `global`) instead of
  `^[a-z][a-z0-9_]*$`. New D-15.

**Why:** the project's own modules are capitalized (`Billing`), and the lowercase
rule made `plan validate` refuse a Plan that named the module correctly.

**Compatibility:** every Plan that was valid stays valid; one that named a
capitalized module was invalid and now passes.

**1.4.1 — a draft's approval values, and when they are checked (M1-9).**

- §5.1 no longer says that `plan check` and `plan approve` check a draft's
  approval values. They never did, and nothing needs them to: `plan check`
  refuses a draft for being one, and `plan approve` overwrites the values
  (§5.3). §5.1 now says so.
- §5.3 step 3: values that cannot be written into a header line are refused
  before the criteria are printed, not after.

**Why:** the text promised a check that no command makes, so a reader
implementing it from the contract would add a refusal the reference
implementation does not have; and the order of §5.3 promised that nothing is
shown for an approval that cannot be recorded, which the first implementation
only kept for what git reports.

**Compatibility:** no Plan that was valid becomes invalid, and none that was
refused is accepted. The contract now describes what the core does.

**1.4.0 — what counts as content (M1-6).**

- §6 defines *content* for every required section (D-14): HTML comments, bare
  list markers, empty checkboxes and lines with no letter or digit do not count.
- `## Acceptance criteria` additionally rejects placeholder lines — `_none_`,
  `none`, `n/a`, `tbd`, `todo` (§6.4, D-14).
- §6.1: `## Scenarios to delete` is empty only as `_none_`, as D-5 and example
  9.4 already said; the table said otherwise.

**Why:** the gate rests on the acceptance criteria, and "at least one non-blank
line" accepted `-`, `TBD` and `<!-- fill in -->`: exactly what a template or a
hurried agent leaves behind, and exactly what the person at the gate is least
likely to notice.

**Compatibility:** a Plan that was valid under 1.3.0 is invalid under 1.4.0 only
if a required section holds nothing but comments, bare list markers or
punctuation, or if its acceptance criteria are only placeholders. Plans are
consumable and do not outlive their cycle (§12), so at most a Plan in flight
needs one line rewritten.

**1.3.0 — `plan approve` (M1-9).**

- New §5.3: what `plan approve` writes, where each value comes from, and in
  what order it checks, prints and writes.
- OQ-1 resolved by D-12: an approved Plan whose body changed — or whose
  approval values are empty — is refused unless `--reapprove` is given; one
  that is still current is left alone.
- D-13: `Approved-at` is the approver's local date, read from git.
- Example 9.2 carries the real digest of example 9.1's body instead of a
  placeholder, and is now checked by a test.

**Why:** the approval is the one point that records a person accepted the
Plan; every later refusal rests on it. Writing down exactly what it records,
and that it is never renewed without being asked, is what lets `plan check`
and `done` rely on it.

**Compatibility:** no Plan that was valid becomes invalid. `--reapprove` is
new; a Plan approved before 1.3.0 is read the same way.

**1.2.1 — which command checks which rule (M1-8).**

- §5.1 states that `plan validate` checks form and `plan check` checks the
  approval values against `Status` (D-11). Example 9.3 says which command
  rejects it.

**Why:** §5.1 listed every consistency rule without saying who enforces it,
and M1-8 fixes `plan validate` to form only. Without the note, example 9.3
reads as a case `plan validate` must fail.

**Compatibility:** no rule changed; only where each is checked is stated.

**1.2.0 — whole-segment lookup (M1-7).**

- Plan lookup by ticket matches whole segments of the directory name, not any
  substring (§2, D-10). `PROJ-41` no longer finds `PROJ-412-…`.
- The distinct lookup errors are listed in §2: none, several, malformed name,
  missing `spec.md`.

**Why:** implementing the lookup exposed that plain substring matching can
resolve one ticket to another ticket's Plan without any ambiguity to report —
the exact failure the lookup exists to prevent.

**Compatibility:** every query that found a single Plan under 1.1.0 and was a
full ticket id still finds the same Plan. A query that relied on a partial
match inside a segment (`PROJ-41` for `PROJ-412`) now reports no match instead
of a wrong one.

**1.1.0 — light mode (M1-5).**

- Required sections now depend on `scenarios` in `invar.yaml`. Light mode
  (`scenarios: false`, the default) requires seven sections, including the new
  `## Acceptance criteria` (§6.4); `## Scenarios to write` and
  `## Scenarios to delete` are not required there and are ignored when present
  (D-9). Their rules (§6.2, D-5) are unchanged and apply when
  `scenarios: true`.
- `Lockfile-checksum` is optional; absent and empty both mean no observation
  (§5.2, D-7). The "present from creation" rule (D-3) covers three keys instead
  of four.
- New decisions D-7, D-8, D-9 and open question OQ-2. Example 9.1 rewritten as
  a light-mode Laravel ticket, examples 9.2 and 9.3 updated to match, 9.4
  marked as `scenarios: true`, 9.5 added.

**Why:** M1 ships the Plan gate without `.feature` files (L-1), so acceptance
criteria live in the Plan as prose and are frozen by `Approved-checksum`.
Changing the contract before any code reads the Plan means the parser (M1-6)
is written once, against the shape M1 actually uses.

**Compatibility:** a 1.0.0 header — including its empty `Lockfile-checksum` —
stays valid. A 1.0.0 body has no `## Acceptance criteria`, so a 1.0.0 Plan is
invalid in light mode. That is safe for the same reason §14.3 gives for
`## Implementation context`: Plans are consumable and do not outlive their
cycle (§12), and no Plan exists yet that any version of the core has read.

**1.0.0** — initial version.
