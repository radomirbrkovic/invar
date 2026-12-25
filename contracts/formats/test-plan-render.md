# Contract: the test plan render

**Version:** 1.3.0 — a test plan with no test case, and the kinds of a reason; see §11
**Status:** stable
**Stability:** a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** #235 (test plans in a viewer); builds on `test-plan.md` (the test plan, its
source pair, `validate`, `check` and `results`), `test-results.md` (JUnit reports, the test
case and covers tokens of §4.3 and §4.4) and `invar-yaml.md` §3.11 (the `tests` section)
**Read by:** viewers of a test plan, the VS Code extension's Test plans first; written by the
core (`invar test-plan render --json`, `invar test-plan list --json`)

> Changing this file is a **public-contract change** (§14.3). It is made deliberately, in
> its own PR, with the reason recorded, the version bumped, and every reader updated in the
> same PR. An absent key or file means the previous behavior.

---

## 1. Scope

A tester reads a test plan in a terminal, through `validate`, `check` and `results`. A
viewer can show it better: the table as a table, the state at the top, each test case beside
the file and line that carries its test, and its result. It must not decide anything, and
it must not show a state the commands would not.

Two commands print what a viewer needs, as JSON:

- **`invar test-plan list --json`** (§8): the test plans of a test repository, each with its
  state, and whether `invar.yaml` has a usable `tests` section.
- **`invar test-plan render <TICKET> --json`** (§2 to §7): one test plan, as it is on disk,
  and what the CLI computes about it, each by the computation another command already makes
  (D-1).

No model and no network are used, and the same files give the same bytes (§7). The format
follows `plan-render.md`: keys in a fixed order, absent is null, a version key first.

## 2. The command

```
invar test-plan render <TICKET> --json [--results <REPORT>... [--report-root <DIR>]]
```

- **`<TICKET>`** names `.invar/tests/<TICKET>/test-plan.md`, as for every `invar test-plan`
  command. A ticket that is not a ticket id is refused as they refuse it.
- **`--json`** is required (D-2).
- **`--results <REPORT>...`** gives one or more JUnit reports, read as `invar test-plan
  results` reads them (`test-plan.md` §15 step 2, `--report-root` included), **only when the
  test plan is approved** (§6).

On success it prints the document on stdout and exits 0, whatever the test plan's state,
whatever its problems and whatever the reports say (D-3). It is **refused**, non-zero, with
the reason on stderr and no JSON, only when the ticket is not one, when there is no
`test-plan.md`, when it cannot be read or is not UTF-8, when `invar.yaml` cannot be read,
or when a report given for an approved test plan cannot be read.

## 3. The document

UTF-8 JSON, pretty-printed with two spaces of indentation and LF line endings, ending with
one newline (§7). The top-level object has exactly these keys, in this order:

| Key | Type | Holds |
|---|---|---|
| `render` | string | `"1.3.0"`: the version of this contract. Always first |
| `ticket` | string | The ticket the command was given: the directory's name |
| `path` | string | The test plan, relative to the project root, with `/` |
| `state` | string | §4.1 |
| `status` | string or null | The header's `Status`, `"draft"` or `"approved"`; null when it is neither or cannot be read |
| `approved_by` | string or null | The header's `Approved-by` as written; null when empty or absent |
| `approved_at` | string or null | The header's `Approved-at` as written; null when empty or absent |
| `approved_time` | string or null | The header's `Approved-time` as written (`test-plan.md` §5); null when empty or absent. *New in 1.1.0* |
| `accepted_open_questions` | number or null | The header's `Accepted-open-questions` (`test-plan.md` §5): how many open questions the approval accepted unanswered; null when empty or absent. *New in 1.2.0* |
| `checksum` | object | §4.2 |
| `source` | object | §4.3 |
| `problems` | array | §4.4 |
| `warnings` | array | §4.4 |
| `body` | string or null | §4.5 |
| `tests_dir` | string or null | §5.3: `tests.dir` as `invar.yaml` writes it, relative to the project root, the directory the search read; null without a usable `tests` section |
| `rows` | array | §5 |
| `found_notes` | array of strings | §5.3 |
| `open_questions` | array | §4.6. *New in 1.2.0* |
| `results` | object or null | §6 |

**Absent is null, never a missing key.** Every key of every object in this contract is always
written; a value that does not exist is `null`, and a list with nothing in it is `[]`.

## 4. The test plan

### 4.1 `state`

The classification of `invar test-plan check` (`test-plan.md` §5.4), and no other (D-1). In
the order `check` decides:

| `state` | When |
|---|---|
| `"stale source"` | The source pair holds, the test plan is valid in form, and its `Source-checksum` is not the stored Plan's: it names another Plan |
| `"invalid"` | What `check` refuses as not valid: the test plan breaks a rule of §4 to §7 of `test-plan.md`, the source pair is missing or does not hold (§13), or the test plan's `Source-` values are not `source.ref`'s |
| `"draft"` | `Status: draft` |
| `"approved without its values"` | `Status: approved`, and an approval value is empty |
| `"changed after approval"` | Approved, and `Approved-checksum` is not the approval digest now |
| `"approved"` | What `check` passes |

`check` does not apply `test-plan.md` §8 (its D-12): a draft whose rows do not cover the
Plan is `"draft"`, and its problems are in `problems`. `status` tells a stale draft from a
stale approved test plan, and an invalid draft from an invalid approved one.

### 4.2 `checksum`

| Key | Holds |
|---|---|
| `recorded` | The header's `Approved-checksum` as written; null when empty or absent |
| `current` | The approval digest of the test plan now (`test-plan.md` §5.2); null when the test plan breaks a rule of its §4 to §7, since there is then no body to digest by the rule |

### 4.3 `source`

| Key | Holds |
|---|---|
| `named` | The four `Source-` values of the test plan's header, as `{ "repository", "pr", "commit", "checksum" }`; null unless all four are present and well formed |
| `stored` | The same four values of `source.ref`; null unless the source pair holds (`test-plan.md` §13.1, §13.2) |

A viewer that offers to fetch the Plan again builds the pull request from `repository` and
`pr`, of `named`, else of `stored`. The render holds no link: which host serves the
repository is the viewer's to know, not the core's (D-4).

### 4.4 `problems` and `warnings`

Every problem `invar test-plan validate` reports, in its order, file by file, each as an
object:

| Key | Holds |
|---|---|
| `path` | The file it is in, relative to the project root, with `/`: the test plan, `source.md`, `source.ref` or `invar.yaml` |
| `line` | The 1-based line it is at; null when it has none |
| `message` | The message, as `validate` words it, without the path and line in front |

`warnings` holds `validate`'s warnings the same way, each message without the `warning: `
`validate` prints before it. `[]` for none.

### 4.5 `body`

The test plan's body as written (`test-plan.md` §4.3): from its first non-blank line after
the closing delimiter to the end of the file. It is there whether or not the body breaks a
rule, so a viewer shows what was written when the table cannot be read. Null when the
delimiters themselves cannot be read.

### 4.6 `open_questions`

*New in 1.2.0.* The questions of the body's `## Open questions`, as `approve` reads and shows
them (`test-plan.md` §6.7), in file order; `[]` when there is none, or when the body cannot be
read. Each is an object:

| Key | Type | Holds |
|---|---|---|
| `line` | number | The line its block starts at, counted from 1 in the file |
| `text` | string | The block's text, every run of whitespace one space, without the list marker |
| `answered` | boolean | Whether it has an answer (§6.7); `false` is what `approve` refuses unless accepted |

A viewer shows them before the approval, so the tester sees what `approve` will refuse; it
decides nothing from them (D-1).

## 5. The rows

### 5.1 A row

One object per row of the `## Test cases` table, in table order, **when the test plan
breaks no rule of `test-plan.md` §4 to §7**; `[]` otherwise, and the problems say why.

| Key | Type | Holds |
|---|---|---|
| `id` | string | `T<n>`, or `-` |
| `line` | number | The 1-based line of the row |
| `kind` | string | `"test case"`, `"excluded"` (a row with id `-`, §6.5) or `"retired"` (§6.6) |
| `covers` | array of strings | The ids of the Plan in its `covers` cell, each once, in the order written; `[]` for a retired row |
| `type`, `area`, `level`, `run` | string | The cells as read; `""` when empty |
| `test` | string | The `test` cell as read: `new`, a path, or a reason |
| `reason` | string or null | The reason of an excluded or a retired row, the same text as `test`; null for a test case |
| `extends` | object or null | §5.2 |
| `found` | array | §5.3 |
| `result` | object or null | §6 |

### 5.2 `extends`

For a test case whose `test` is a path: `{ "path", "exists" }`, the path as written and
whether it names a file in the test repository, which is what `validate` warns of when it
does not (`test-plan.md` §6.4). Null otherwise.

### 5.3 `found`: where each test case's title is

The test of a test case carries its title, `SHOP-214 T3: cancels a shipped order [AC1.R4,
AC2.T3]` (`test-plan.md` §6.4). The render says where that title is written, by a **text
search**, so that it holds for any language and any test framework (D-5):

1. **The files.** Every file under `tests.dir`, when `invar.yaml` has a usable `tests`
   section, and every file a test case row's `test` cell names, even outside `tests.dir`:
   the writer of the tests puts an extended row's title in that file. Symbolic links are not
   followed, names starting with `.` are skipped, and **a file larger than 1 MiB
   (1,048,576 bytes) or that is not UTF-8 is not read** (D-6).
2. **A title** is a line, its `\r` removed, that names the test plan's ticket (`test-results.md`
   §4.4), names exactly one test case id (§4.3), and whose last bracket holds a valid list of
   covers (§4.4). Any other line is not read: a comment `// SHOP-214 T3 reuses a fixture`
   names no row.
3. **A title is a row's** when `invar test-plan results` would count a test of that name for
   the row (`test-plan.md` §15 step 3): its id is a test case's, and its bracket holds that
   row's covers, the same ids in the same order.

**`tests_dir`** names the directory of step 1, so that a viewer can watch it and render
again when a test is written there; the files rows extend are in their rows' `extends`.

`found` lists every place of the row's titles, as `{ "path", "line" }` with the path
relative to the project root and the 1-based line, in path order, then line order. `[]`
when there is none: no test is written yet, or its title is not on one line. **Two or more**
are all listed and none is chosen, as `results` says `several`. A row with id `-` and a
retired row have `[]`.

**`found_notes`** says, for each title that is no row's, at `<path>:<line>`, why: the
id is a retired row's or no row's, or its covers are not the row's, in the words `results`
uses for a test. `[]` when there is none.

## 6. Results

Without `--results`, `results` is null and every row's `result` is null.

With `--results`, `results` is an object:

| Key | Type | Holds |
|---|---|---|
| `reports` | number | How many reports were given |
| `report_files` | array | Each report, in the order given, as below; `[]` when the reports were not read. *New in 1.1.0* |
| `summary` | string or null | The first line `invar test-plan results` prints |
| `passed` | number or null | How many test cases passed |
| `total` | number or null | How many test cases there are |
| `notes` | array of strings | What `results` prints on stderr as `note: …`, each once, without `note: ` |
| `warnings` | array of strings | What `results` prints on stderr as `warning: …`, each once, without `warning: `: why an age cannot be checked (*new in 1.1.0*), and that there is no test case to check (*from 1.3.0*) |
| `withheld` | string or null | Why the reports were not read; null when they were |

A report of `report_files` (*new in 1.1.0*), by `results`' own computation (`test-plan.md` §15
step 2a):

| Key | Type | Holds |
|---|---|---|
| `path` | string | The report as `results` names it: relative to the project root, with `/`, when it is under it; else the path given, made absolute |
| `time` | string or null | When it was made (`test-results.md` §2.5), in UTC, `YYYY-MM-DDThh:mm:ssZ`; null when unknown |
| `state` | string | `"fresh"`, `"stale"` or `"unknown"`: its age against `approved_time` |

**A test plan with no test case** (*from 1.3.0*, `test-plan.md` §15 step 5): `summary` is
`results: <TICKET> — no test case to check: every id of the Plan is excluded, from …`,
`passed` and `total` are `0`, and `warnings` says so. No string says `passed`; a viewer shows
it as nothing to check, never as passed.

`passed` and every row's `result` count no stale report: a row whose only test is in one is
`"not run (stale report)"`, never `"passed"`. A viewer shows a `"stale"` report as not counted,
and `warnings` as such.

**The reports are read only when `state` is `"approved"`**, as `results` reads them only
after everything `check` passes (`test-plan.md` §15 step 1). Otherwise no report is read,
none is refused, `withheld` says so, the other values are null and `notes` is `[]`.

When they are read, the `result` of each test case row is, by `results`' own computation
(D-1):

| Key | Type | Holds |
|---|---|---|
| `state` | string | `"passed"`, `"failed"`, `"not run (skipped)"`, `"not run (no test)"`, `"not run (stale report)"` (*from 1.1.0*) or `"several"` (`test-plan.md` §15 step 4) |
| `line` | string | The line `results` prints for the row, exactly |
| `tests` | array | The tests counted for it, each `{ "name", "where" }`: its name, and its `file` when a report has it, else its `classname`, else null. For `"not run (stale report)"`, the tests the stale reports hold for it, which are not counted |

Rows with id `-` and retired rows have `result` null. A red result is a value, never a
refusal (D-3).

`where` is shown, not opened: Playwright's `classname` is relative to its own test
directory, not to the repository (D-5).

## 7. The same files, the same bytes

The document is a function of the test plan, its source pair, `invar.yaml`, the files
searched (§5.3, `tests_dir`) and the reports given, and of nothing else: keys in the order of this
contract, lists in file order or the order stated, no time of its own (`approved_time` and a
report's `time` are read from the files), no absolute path but that of a report given outside
the project, two spaces of indentation, LF, one trailing newline.

## 8. The list

```
invar test-plan list --json
```

Refused only when there is no project root or `invar.yaml` cannot be read. It prints:

| Key | Type | Holds |
|---|---|---|
| `list` | string | `"1.3.0"`, the version of this contract. Always first |
| `tests_section` | object | `{ "state", "problems" }`, below |
| `test_plans` | array | One object per test plan, below |

**`tests_section.state`** is `"ok"` when `invar.yaml` has a `tests` section that can be used,
`"unusable"` when it has one that cannot, with each of its problems in `problems` as
`invar-yaml.md` §3.11 words them, and `"missing"` when it has none (`invar-yaml.md` D-30).
`problems` is `[]` unless `"unusable"`.

**A test plan** is a directory under `.invar/tests/` whose name is a ticket id and that
holds a `test-plan.md` file, in name order:

| Key | Type | Holds |
|---|---|---|
| `ticket` | string | The directory's name |
| `path` | string | Its `test-plan.md`, relative to the project root, with `/` |
| `state` | string | As §4.1, by the same computation |
| `problem_count` | number | How many problems `invar test-plan validate` reports, as §4.4 lists them |

The list searches no file (§5.3) and reads no report: a viewer runs it on every change.

## 9. Decisions and their reasons

**D-1 — The CLI computes; a viewer renders.** The state is `check`'s classification, the
problems `validate`'s, a result `results`' outcome of the row, computed by the same code: so
the extension cannot show a state the gate before the tests would not, and a test case
`results` calls `failed` is never shown green. The render adds no rule of its own; the one
thing it adds, the place of a title, is matched by `results`' own rule.

**D-2 — JSON only, and the flag is required**, as `plan-render.md` D-2.

**D-3 — Red results and problems are rendered, not refused.** A viewer is most useful when
something is wrong. Only what leaves nothing to render is refused.

**D-4 — No link.** The source of a test plan is `<owner>/<repo>` and a number; the core knows
no host. The viewer builds the link the skill takes, and checks it there.

**D-5 — A title is found by text, by `results`' rule.** A test framework is not parsed, so the
search works for a Playwright spec, a pytest file and a Cypress test alike (`CLAUDE.md`
principle 5). Matching by `results`' rule means that the place a viewer opens is the test
`results` counts. The JUnit reports are not the source of a link: `file` is written only on
request, and `classname` is relative to the runner's directory, not the repository's.

**D-6 — A bounded search.** A viewer renders again on every change it watches, for every open
preview, so the search skips what no test file is: anything over 1 MiB, anything not UTF-8,
and hidden directories. The list searches nothing.

## 10. Example

The test plan of `test-plan.md` example 12.2, approved, with its source pair, in a test
repository whose `tests/orders/cancel.spec.ts` holds the titles of `T1` to `T3`, one per line
(`T2`'s inside a `describe` block, on line 5), and whose `tests/orders/history.spec.ts` holds
`T4`'s, rendered with `contracts/fixtures/junit/real/playwright-1.66.1-file.xml`, the report
of `test-plan.md` example 12.15. This is the real output, byte for byte:
`core/tests/snapshots/test-plan-render-results.json`, which a test compares with this block.

```json
{
  "render": "1.3.0",
  "ticket": "SHOP-214",
  "path": ".invar/tests/SHOP-214/test-plan.md",
  "state": "approved",
  "status": "approved",
  "approved_by": "rade",
  "approved_at": "2026-12-21",
  "approved_time": "2026-12-21T09:12:05Z",
  "accepted_open_questions": null,
  "checksum": {
    "recorded": "sha256:0a9c500d14f8b4286d31d5fa7063b7b82414aee8be6fb6e072689f8c5e6d0a64",
    "current": "sha256:0a9c500d14f8b4286d31d5fa7063b7b82414aee8be6fb6e072689f8c5e6d0a64"
  },
  "source": {
    "named": {
      "repository": "example/shop",
      "pr": "88",
      "commit": "b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3",
      "checksum": "sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3"
    },
    "stored": {
      "repository": "example/shop",
      "pr": "88",
      "commit": "b479e652c1cd135cf9eb4fc13cba0bcca68cd7e3",
      "checksum": "sha256:a1214471a2f67f726004e8ae4604d30b476611858aaf884453e8f92e97da01f3"
    }
  },
  "problems": [],
  "warnings": [],
  "body": "## Test cases\n\n| id | covers         | type | area   | level      | test                          | run     |\n|----|----------------|------|--------|------------|-------------------------------|---------|\n| T1 | AC1.R1, AC2.T1 | ui   | orders | smoke      | new                           | ci      |\n| T2 | AC1.R2, AC2.T2 | api  | orders | regression | new                           | ci      |\n| T3 | AC1.R4, AC2.T3 | api  | orders | regression | tests/orders/cancel.spec.ts   | ci      |\n| -  | AC1.R3         |      |        |            | lower-level: the 404 for another team's order is covered by the application's own request tests | |\n| T4 | AC3            | ui   | orders | regression | tests/orders/history.spec.ts  | nightly |\n\n## Notes for the writer\n- T1 creates an unpaid order through the API and cancels it from the order page; the\n  stock is read back through the API, not from the page.\n- T2 pays its order first, then sends the cancel request through the API: the order page\n  shows no Cancel button for a paid order, so there is nothing to press.\n- T3 extends the existing cancel spec with a shipped order; reuse its `shippedOrder`\n  fixture.\n\n## Open questions\n- None.\n",
  "tests_dir": "tests",
  "rows": [
    {
      "id": "T1",
      "line": 18,
      "kind": "test case",
      "covers": [
        "AC1.R1",
        "AC2.T1"
      ],
      "type": "ui",
      "area": "orders",
      "level": "smoke",
      "test": "new",
      "run": "ci",
      "reason": null,
      "extends": null,
      "found": [
        {
          "path": "tests/orders/cancel.spec.ts",
          "line": 3
        }
      ],
      "result": {
        "state": "passed",
        "line": "T1 passed: SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1] (tests/orders/cancel.spec.ts), 2 runs",
        "tests": [
          {
            "name": "SHOP-214 T1: an unpaid pending order is cancelled [AC1.R1, AC2.T1]",
            "where": "tests/orders/cancel.spec.ts"
          }
        ]
      }
    },
    {
      "id": "T2",
      "line": 19,
      "kind": "test case",
      "covers": [
        "AC1.R2",
        "AC2.T2"
      ],
      "type": "api",
      "area": "orders",
      "level": "regression",
      "test": "new",
      "run": "ci",
      "reason": null,
      "extends": null,
      "found": [
        {
          "path": "tests/orders/cancel.spec.ts",
          "line": 5
        }
      ],
      "result": {
        "state": "failed",
        "line": "T2 failed: orders › cancel › SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2] (tests/orders/cancel.spec.ts), failure in 1 of 2 runs (mobile): the 403 on a small screen",
        "tests": [
          {
            "name": "orders › cancel › SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2]",
            "where": "tests/orders/cancel.spec.ts"
          }
        ]
      }
    },
    {
      "id": "T3",
      "line": 20,
      "kind": "test case",
      "covers": [
        "AC1.R4",
        "AC2.T3"
      ],
      "type": "api",
      "area": "orders",
      "level": "regression",
      "test": "tests/orders/cancel.spec.ts",
      "run": "ci",
      "reason": null,
      "extends": {
        "path": "tests/orders/cancel.spec.ts",
        "exists": true
      },
      "found": [
        {
          "path": "tests/orders/cancel.spec.ts",
          "line": 7
        }
      ],
      "result": {
        "state": "failed",
        "line": "T3 failed: SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3] (tests/orders/cancel.spec.ts), failure in 2 of 2 runs (desktop, mobile): the cancel of a shipped order",
        "tests": [
          {
            "name": "SHOP-214 T3: a shipped order cannot be cancelled [AC1.R4, AC2.T3]",
            "where": "tests/orders/cancel.spec.ts"
          }
        ]
      }
    },
    {
      "id": "-",
      "line": 21,
      "kind": "excluded",
      "covers": [
        "AC1.R3"
      ],
      "type": "",
      "area": "",
      "level": "",
      "test": "lower-level: the 404 for another team's order is covered by the application's own request tests",
      "run": "",
      "reason": "lower-level: the 404 for another team's order is covered by the application's own request tests",
      "extends": null,
      "found": [],
      "result": null
    },
    {
      "id": "T4",
      "line": 22,
      "kind": "test case",
      "covers": [
        "AC3"
      ],
      "type": "ui",
      "area": "orders",
      "level": "regression",
      "test": "tests/orders/history.spec.ts",
      "run": "nightly",
      "reason": null,
      "extends": {
        "path": "tests/orders/history.spec.ts",
        "exists": true
      },
      "found": [
        {
          "path": "tests/orders/history.spec.ts",
          "line": 1
        }
      ],
      "result": {
        "state": "passed",
        "line": "T4 passed: SHOP-214 › T4: the history shows the cancel [AC3] (tests/orders/history.spec.ts), 2 runs",
        "tests": [
          {
            "name": "SHOP-214 › T4: the history shows the cancel [AC3]",
            "where": "tests/orders/history.spec.ts"
          }
        ]
      }
    }
  ],
  "found_notes": [],
  "open_questions": [],
  "results": {
    "reports": 1,
    "report_files": [
      {
        "path": "results/junit.xml",
        "time": "2026-12-21T09:50:20Z",
        "state": "fresh"
      }
    ],
    "summary": "results: SHOP-214 — 2 of 4 test cases passed, from 1 report",
    "passed": 2,
    "total": 4,
    "notes": [
      "SHOP-214 T5: an error thrown, not an assertion [AC2] (tests/orders/cancel.spec.ts) names SHOP-214 T5, which is not a test case of the test plan; it is counted for none",
      "SHOP-214 T9: skipped on purpose [AC1] (tests/orders/cancel.spec.ts) names SHOP-214 T9, which is not a test case of the test plan; it is counted for none",
      "SHOP-214 T6: fixme [AC1] (tests/orders/cancel.spec.ts) names SHOP-214 T6, which is not a test case of the test plan; it is counted for none",
      "SHOP-214 T7: expected to fail [AC2] (tests/orders/cancel.spec.ts) names SHOP-214 T7, which is not a test case of the test plan; it is counted for none",
      "SHOP-214 T2: the same id with other covers [AC1.R2] (tests/orders/history.spec.ts) names SHOP-214 T2 with the covers [AC1.R2], and T2 covers [AC1.R2, AC2.T2]; it is counted for none"
    ],
    "warnings": [],
    "withheld": null
  }
}
```

## 11. Version history

**1.3.0** — a test plan with no test case, and the kinds of a reason (#268, `test-plan.md`
1.6.0): `results.summary` and `results.warnings` for a test plan with no test case (§6); the
reason of an excluded row now starts with its kind (`test-plan.md` §6.5), which `reason` and
`test` carry as written, and `problems` and `warnings` carry what `validate` says of it.
*Why:* `0 of 0 test cases passed` read as a success. *Compatibility:* no key added, renamed or
changed in type. The list document changes only its version. Example §10 has the reason of
`test-plan.md` 12.1 with its kind, and the approval digest of 12.2 that follows from it.

**1.2.0** — the open questions (#267): `accepted_open_questions` and `open_questions`
(`test-plan.md` 1.5.0 §6.7). *Why:* a tester approving from a viewer must see the questions
`approve` reads, and which of them have no answer. *Compatibility:* keys only added. The list
document changes only its version. Example §10 has `accepted_open_questions` null and
`open_questions` `[]`, as 12.2's `- None.` reads.

**1.1.0** — the time of the approval and of each report (#265): `approved_time`,
`results.report_files` and `results.warnings`, and the row result state
`"not run (stale report)"` (`test-plan.md` 1.4.0 §15). *Why:* a report made before the test
plan's approval must not show as passed, and the viewer must show which reports were read.
*Compatibility:* keys only added, no key renamed or changed in type: `results.reports` is still
a number, and the list of reports has its own key. A 1.0.0 viewer shows the new state as given.
The list document changes only its version. Example §10 has `approved_time` and the report of
`test-plan.md` 12.15, fresh, and its row lines move by one, the line `Approved-time` takes in
12.2's header.

**1.0.0** — initial version (#235): `invar test-plan render --json` and `invar test-plan list
--json`.

What may change in a later minor version: a key added to an object, or a new value of
`state`, `kind` or a result's `state`, announced here first. A key is never renamed or
removed, and a value never changes type, before a major version. A viewer ignores keys it
does not know, and shows a `state` it does not know as given.
