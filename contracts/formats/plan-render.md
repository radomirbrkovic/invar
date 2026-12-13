# Contract: the Plan render

**Version:** 1.0.0 — initial version; see §9
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** #181 (a deterministic description of a Plan for viewers); builds on
`plan-header.md` (the header, sections, criteria, cases, transitions, diagrams and
invariant citations), `business-context.md` (invariant ids), `plan-audit.md` (the audit
line), `acceptance-lock.md` (lock lines and results per id) and `test-results.md`
(JUnit reports)
**Read by:** viewers of a Plan, the VS Code preview of #182 first; written by the core
(`invar plan render --json`)

> Changing this file is a **public-contract change** (§14.3). It is made deliberately, in
> its own PR, with the reason recorded, the version bumped, and every reader updated in the
> same PR. An absent key or file means the previous behavior.

---

## 1. Scope

A Plan is read in a terminal, where tables wrap and diagrams are mermaid source. A viewer
can show it better, but it must not decide anything, and it must not show anything the
developer is not approving: an approved Plan is frozen by the checksum of its text.

`invar plan render <TICKET | PATH> --json` prints one JSON document: the Plan as it is on
disk, and what the CLI computes about it, each by the computation another command already
makes (D-1). A viewer renders it and computes nothing. No model and no network are used,
and the same files give the same bytes (§7).

## 2. The command

```
invar plan render <TICKET | PATH> --json [--results <REPORT>... [--report-root <DIR>]]
```

- **`<TICKET | PATH>`** names the Plan as `invar plan check` does, and a missing or
  ambiguous ticket is refused exactly as `plan check` refuses it: the same messages on
  stderr and the same exit code (D-5).
- **`--json`** is required (D-2). Without it the command is refused, naming the flag.
- **`--results <REPORT>...`** gives one or more JUnit reports (`test-results.md`). Each id
  then has a result (§5.4). A report that is missing, empty or cannot be read is refused,
  naming it, as for `invar acceptance verify --results`, and so is `--results` when
  `invar.yaml` has no `acceptance:` section (`acceptance-lock.md` D-41).
- **`--report-root <DIR>`** maps the paths in the reports as for `verify --results`
  (`test-results.md` §3.1), and needs `--results`.

On success it prints the document on stdout and exits 0, whatever the Plan's state and
whatever its problems (D-4). It is **refused**, non-zero and with no JSON, only when the
Plan cannot be found or read, when its header cannot be read as a Plan header, or when the
reports cannot be read. A header that cannot be read is refused as `plan check` refuses an
invalid Plan: `plan validate`'s problems on stdout, each at its line, and the reason on
stderr. Every other refusal is on stderr alone.

## 3. The document

UTF-8 JSON, pretty-printed with two spaces of indentation and LF line endings, ending with
one newline (§7). The top-level object has exactly these keys, in this order:

| Key | Type | Holds |
|---|---|---|
| `render` | string | `"1.0.0"`: the version of this contract. Always first |
| `ticket` | string | The header's `Ticket` |
| `path` | string | The Plan's `spec.md`, relative to the project root, with `/` |
| `state` | string | §4.1 |
| `checksum` | object | §4.2 |
| `approved_by` | string or null | The header's `Approved-by` as written; null when empty or absent |
| `approved_at` | string or null | The header's `Approved-at` as written; null when empty or absent |
| `acceptance` | string or null | The header's `Acceptance`, `"required"` or `"skipped"`; null when empty or absent |
| `problems` | array | §4.3 |
| `preamble` | string | §4.4 |
| `sections` | array | §4.4 |
| `criteria` | array | §5 |
| `invariants` | array or null | §6.1 |
| `audit` | array or null | §6.2 |
| `tests_without_ids` | array | §5.3 |

**Absent is null, never a missing key** (D-6). Every key of every object in this contract is
always written; a value that does not exist is `null`, and a list with nothing in it is `[]`.

## 4. The Plan

### 4.1 `state`

Computed as `invar plan check` computes it (`plan-header.md` §5.1, §5.3): the header and the
approval digest of the Plan now.

| `state` | When |
|---|---|
| `"draft"` | `Status: draft` |
| `"approved"` | `Status: approved`, every approval value present, and `Approved-checksum` equal to the approval digest now: what `plan check` passes |
| `"changed after approval"` | Approved, and the checksum is not the digest now: the body or `Acceptance` changed since |
| `"approved without its values"` | `Status: approved`, and `Approved-by`, `Approved-at` or `Approved-checksum` empty: no `plan approve` wrote it (`plan-header.md` example 9.3) |

The state is computed from the header whether or not the Plan has problems (§4.3); a Plan
with problems is never `"approved"` to `plan check`, so a viewer shows the problems beside
the state.

### 4.2 `checksum`

| Key | Holds |
|---|---|
| `recorded` | The header's `Approved-checksum` as written; null when empty or absent |
| `current` | The approval digest of the Plan now (`plan-header.md` §5.3): the value `recorded` must equal for the Plan to be `"approved"` |

A viewer shows that what it displays is the approved text when `state` is `"approved"`; the
two values let it say so, or say what differs.

### 4.3 `problems`

Every problem `invar plan validate` reports for the Plan, in its order, each as an object:

| Key | Holds |
|---|---|
| `line` | The 1-based line of the Plan it is at; null when it has none |
| `message` | The message, as `plan validate` words it, without the path and line in front |

`[]` for a valid Plan. Warnings of `plan validate` (`plan-header.md` §6.8) are not problems,
and are not in the render.

### 4.4 `preamble` and `sections`

**All the text the checksum covers is in the render.** The body (`plan-header.md` §4.3) is
split in file order into what comes before the first section, and each section:

- **`preamble`** is the body before the first `## ` heading, as written: an `# Title` line, a
  note. `""` when there is none, and the whole body when there is no section.
- **`sections`** is every level-2 section, in Plan order, each as an object:

| Key | Holds |
|---|---|
| `heading` | The heading's text after `## `, without trailing whitespace, as `plan-header.md` §6 reads it |
| `text` | The text under it, as written, line endings as in the file: what `plan-header.md` §6, `plan audit` and the gate call the section. A level-1 heading ends it, as a `## ` heading does |
| `after` | What follows `text` up to the next `## ` heading or the end of the body, as written: `""`, unless a level-1 heading ended the section (`# Appendix` and what is under it) |

**The rule.** `preamble`, then for each section `## `, its `heading`, `\n`, its `text` and
its `after`, concatenated, is the body. After canonicalization (§4d: line endings, trailing
whitespace), it is byte for byte the text the approval digest is computed over
(`plan-header.md` §5.3), which only canonicalization would make differ for a file with CRLF
line endings or trailing whitespace on a heading line. So a viewer that shows these fields
shows every byte the checksum covers, and nothing else of the body.

## 5. The criteria

### 5.1 A criterion

One object per item of `## Acceptance criteria` that has a valid id, in Plan order. A Plan
with no such items has `[]`.

| Key | Type | Holds |
|---|---|---|
| `id` | string | `AC<n>` |
| `text` | string | The criterion's text, a wrapped criterion as one line (`plan-header.md` §6.4) |
| `invariants` | array of strings | The `INV-<n>` it cites after its id, in the order written; `[]` when none |
| `cases` | array | §5.2 |
| `transitions` | array | §5.2 |
| `diagrams` | array | Each mermaid block under it, in file order, as `{ "line", "source" }` below |
| `tests` | array of strings | §5.3 |
| `result` | string or null | §5.4 |

A **diagram** is `line`, the 1-based line of its opening fence, and `source`, the lines between
its fences joined by `\n`, each without the indentation of the opening fence and otherwise as
written. It is source text: the core never interprets mermaid (`plan-header.md` D-26), and the
viewer renders it. Every mermaid block of the criterion is there, whether or not it breaks a
rule of `plan-header.md` §6.7.

Cases and transitions are read as `plan-header.md` §6.7 reads them, all or nothing per
criterion (D-28 there): a criterion whose tables or diagrams break a rule has `[]` for both,
and is then a criterion with neither in everything below.

### 5.2 A case and a transition

**A case**, in table order:

| Key | Type | Holds |
|---|---|---|
| `id` | string | `AC<n>.R<m>` |
| `line` | number | The 1-based line of its row |
| `inputs` | array | Each input cell as `{ "column", "value" }`, in table order; `value` is `""` for an empty cell |
| `results` | array | Each result cell the same way, the column named without `→ ` |
| `inv` | array of strings or null | The `INV-<n>` its `inv` cell cites; `[]` for an empty cell; null when the table has no `inv` column |
| `tests` | array of strings | §5.3 |
| `result` | string or null | §5.4 |

**A transition**, in file order:

| Key | Type | Holds |
|---|---|---|
| `id` | string | `AC<n>.T<m>` |
| `line` | number | The 1-based line of the transition |
| `from` | string | The state or node it leaves, by id (`plan-header.md` §6.7) |
| `to` | string | The state or node it reaches, by id |
| `text` | string | The label after the id |
| `tests` | array of strings | §5.3 |
| `result` | string or null | §5.4 |

### 5.3 Locked test files

The test files **locked** for the ticket: under `acceptance.dir`, found as
`acceptance-lock.md` §9.1 finds them, with a locked line for this ticket whose digest is the
file's. Pending files, files whose digest no longer holds, and files of other tickets are not
in the render: `invar acceptance verify` reports them (D-7). Each file is its path relative to
the project root, with `/`, in sorted order.

- **`tests` of a criterion, a case or a transition** lists the files whose `ac=` list names
  that id. A line written before `acceptance-lock.md` 1.7.0 lists only `AC<n>`: such a file is
  in the `tests` of the criterion, never guessed finer (D-3), even when the criterion has cases.
  `[]` when no file's list names the id.
- **`tests_without_ids`** lists the locked files whose line has no `ac=` list, written before
  `acceptance-lock.md` 1.5.0.
- An id a list names that the Plan does not have is not shown.

With no `acceptance:` section in `invar.yaml`, or no such directory, every `tests` and
`tests_without_ids` is `[]`.

### 5.4 Results

Without `--results`, every `result` is null.

With `--results`, the result of each **finest id** of the Plan (`acceptance-lock.md` §9.3: a
criterion with neither cases nor transitions, and each case and transition of one with
either) is decided by the rule of `invar acceptance run` (`acceptance-lock.md` §10.5, D-43,
D-45), on the ticket's locked files of §5.3 and the test cases of the reports:

| `result` | When |
|---|---|
| `"passed"` | A test of the id ran, every test of it passed in every occurrence, and no file's list names the id with no test of it from that file in the reports |
| `"not run"` | No test of the id ran |
| `"not passed"` | Otherwise: a test of it failed, errored or was skipped, or a file listing it ran without a test of it |

A criterion that has cases or transitions is not a finest id: its `result` is null, and its
cases and transitions have theirs. Reports that hold no test of the ticket's files make every
id `"not run"`, and that is not an error.

## 6. What the gate shows

### 6.1 `invariants`

The invariants of `BUSINESS_CONTEXT.md`, as `invar plan approve` lists them at the gate
(`plan-header.md` §6.6), one object per invariant in file order:

| Key | Type | Holds |
|---|---|---|
| `id` | string | `INV-<n>` |
| `text` | string | Its first line, as the file writes it, not cut |
| `named` | boolean | Whether `## Implementation context` names it |
| `cited_by` | array of strings | The criteria and case rows that cite it, in file order: `AC3`, `AC2.R3` |

`named: false` is what the gate prints as `NOT NAMED`. **null** when the file is missing, has
no invariants, gives them no ids, or cannot be read; the gate then shows no list either.

### 6.2 `audit`

The lines `invar plan approve` would print for the Plan audit, computed the same way from
`.invar/out/<TICKET>-audit/` and the Plan now (`plan-audit.md` §8), each line a string in the
order printed: the verdict line first, then a line for each section that changed since the
audit began. **null** when that first line would be `plan audit: not run`.

## 7. The same files, the same bytes

The document is a function of the Plan, `invar.yaml`, `BUSINESS_CONTEXT.md`, the audit's files,
the test files under `acceptance.dir` and the reports given, and of nothing else:

- keys in the order of this contract, never sorted and never from a map;
- lists in file order, or sorted where this contract says so;
- no time, no absolute path, no user name beyond what the files hold;
- two spaces of indentation, LF, one trailing newline.

So two runs on the same files print the same bytes.

## 8. Decisions and their reasons

**D-1 — The CLI computes; a viewer renders** (1.0.0). Every value a viewer shows is computed by
`invar`, by the computation another command already makes: the state as `plan check`, the
invariants as the gate, the audit line as `plan approve`, the tests and results as `acceptance
run`. So the VS Code preview, a browser page and a CI summary show the same thing, and a viewer
can never show a state the gate would not. The render adds no prose of its own.

**D-2 — JSON only, and the flag is required.** HTML would need a mermaid renderer in the core,
and #182 renders. `--json` stays required so that another form can be added later without
changing what the bare command means.

**D-3 — Cases and transitions are first-class, and a lock line is shown at the level it
names.** Tests and results are per finest id, as `acceptance-lock.md` 1.7.0 defines them. A
file locked before cases were recorded lists `AC2`, and is shown under `AC2`: placing it under
a case would be a guess the line does not make.

**D-4 — A Plan with problems is rendered, with its problems.** A draft is often invalid while
it is being written, and a viewer is most useful then. What can be read is rendered, and the
problems say why it cannot be approved yet. Only a header that cannot be read is refused,
since without it there is no ticket and no state.

**D-5 — A ticket is resolved, and refused, as `plan check` resolves it.** One way to name a
Plan, so a viewer that passes what the developer typed gets the answer the developer would.

**D-6 — Absent is null, and the bytes are fixed.** A viewer written against this contract
reads every key without asking whether it is there, and a test of it compares bytes. Typed
structures written in contract order keep the order fixed; no map is used.

**D-7 — Only locked files, and every id's list even when empty.** The render describes what was
locked and what passed; whether a file changed after locking is `acceptance verify`'s to say,
and a viewer that showed a changed file as locked would contradict it. `[]` for an id with no
file shows the gap, which is what coverage per case is for.

**D-8 — The decision draft is not in the render.** `decision.md` is a separate document with
its own approval (`decision-entry.md`), not part of what the gate approves.

**D-9 — Every byte the checksum covers is in the render.** A viewer is trusted to show the
approved text, and an `# Title` or a note before the first section, or text after a level-1
heading, is approved with the rest. So the render holds the body in parts that rebuild it
(§4.4), rather than the sections alone, and a section's `text` stays what every other
command calls the section, with what a level-1 heading starts in `after`.

## 9. Version history

**1.0.0, unchanged — Stability rule for Invar 1.0; no rule changes (#207).** The version is not bumped because it is written into every render, as the `render` key (§3), and the output does not change.

**1.0.0** — initial version (#181).

What may change in a later minor version: a key added to an object, or a new value of `state`
or `result` announced here first. A key is never renamed or removed, and a value never changes
type, before a major version. A viewer ignores keys it does not know.

## 10. Example

An approved Plan with a criterion on its own, one with a case table whose `R2` cites `INV-1`,
and one with a diagram. Its two test files were locked by `invar acceptance lock`, and it is
rendered with a report in which `AC2.R2` failed and `AC3.T1` did not run. This is the real
output, byte for byte: `core/tests/snapshots/plan-render-results.json`, which a test compares
with this block.

```json
{
  "render": "1.0.0",
  "ticket": "SHOP-214",
  "path": ".invar/plans/SHOP-214-cancel-order/spec.md",
  "state": "approved",
  "checksum": {
    "recorded": "sha256:19b17b218d85e5876a0a21b3d7023aee5038ed778bcc90e3ddac1c2259aefd8e",
    "current": "sha256:19b17b218d85e5876a0a21b3d7023aee5038ed778bcc90e3ddac1c2259aefd8e"
  },
  "approved_by": "rade",
  "approved_at": "2026-10-05",
  "acceptance": "required",
  "problems": [],
  "preamble": "",
  "sections": [
    {
      "heading": "Ticket",
      "text": "SHOP-214 — Cancel an order.\n\n",
      "after": ""
    },
    {
      "heading": "Intent",
      "text": "A customer can cancel an order while it is unpaid.\n\n",
      "after": ""
    },
    {
      "heading": "Scope",
      "text": "- app/Actions/CancelOrder.php\n\n",
      "after": ""
    },
    {
      "heading": "Open questions / answers",
      "text": "None.\n\n",
      "after": ""
    },
    {
      "heading": "Rejected alternatives",
      "text": "None.\n\n",
      "after": ""
    },
    {
      "heading": "Acceptance criteria",
      "text": "\n- AC1: Given a cancelled order, when its owner opens it, then it shows when it was cancelled.\n- AC2: Given an order, when its owner cancels it, then the response depends on its status:\n\n  | case | status  | inv   | → response |\n  |------|---------|-------|------------|\n  | R1   | pending |       | 200        |\n  | R2   | paid    | INV-1 | 403        |\n\n- AC3: Given an order, when its owner cancels it, then its status changes only as drawn:\n\n  ```mermaid\n  stateDiagram-v2\n      [*] --> pending\n      pending --> cancelled: T1 cancel, unpaid\n  ```\n\n",
      "after": ""
    },
    {
      "heading": "Implementation context",
      "text": "- AI_CONTEXT: controllers stay thin\n- BUSINESS_CONTEXT INV-1: a paid order is refused before anything changes\n",
      "after": ""
    }
  ],
  "criteria": [
    {
      "id": "AC1",
      "text": "Given a cancelled order, when its owner opens it, then it shows when it was cancelled.",
      "invariants": [],
      "cases": [],
      "transitions": [],
      "diagrams": [],
      "tests": [
        "tests/Acceptance/show_test.php"
      ],
      "result": "passed"
    },
    {
      "id": "AC2",
      "text": "Given an order, when its owner cancels it, then the response depends on its status:",
      "invariants": [],
      "cases": [
        {
          "id": "AC2.R1",
          "line": 33,
          "inputs": [
            {
              "column": "status",
              "value": "pending"
            }
          ],
          "results": [
            {
              "column": "response",
              "value": "200"
            }
          ],
          "inv": [],
          "tests": [
            "tests/Acceptance/cancel_test.php"
          ],
          "result": "passed"
        },
        {
          "id": "AC2.R2",
          "line": 34,
          "inputs": [
            {
              "column": "status",
              "value": "paid"
            }
          ],
          "results": [
            {
              "column": "response",
              "value": "403"
            }
          ],
          "inv": [
            "INV-1"
          ],
          "tests": [
            "tests/Acceptance/cancel_test.php"
          ],
          "result": "not passed"
        }
      ],
      "transitions": [],
      "diagrams": [],
      "tests": [],
      "result": null
    },
    {
      "id": "AC3",
      "text": "Given an order, when its owner cancels it, then its status changes only as drawn:",
      "invariants": [],
      "cases": [],
      "transitions": [
        {
          "id": "AC3.T1",
          "line": 41,
          "from": "pending",
          "to": "cancelled",
          "text": "cancel, unpaid",
          "tests": [
            "tests/Acceptance/cancel_test.php"
          ],
          "result": "not run"
        }
      ],
      "diagrams": [
        {
          "line": 38,
          "source": "stateDiagram-v2\n    [*] --> pending\n    pending --> cancelled: T1 cancel, unpaid"
        }
      ],
      "tests": [],
      "result": null
    }
  ],
  "invariants": [
    {
      "id": "INV-1",
      "text": "A paid order is never cancelled; it goes through the refund flow.",
      "named": true,
      "cited_by": [
        "AC2.R2"
      ]
    },
    {
      "id": "INV-2",
      "text": "Every query on team data is scoped to the current team.",
      "named": false,
      "cited_by": []
    }
  ],
  "audit": null,
  "tests_without_ids": []
}
```
