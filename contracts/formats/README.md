# On-disk format specifications (§14.3)

Prose specifications, not code. The core implements them; the Python adapter,
the MCP server and any later reimplementation read them. They are public
contracts: changing one is a deliberate, versioned PR (see `../README.md`).

| File | Version | Specifies | Implemented by |
|---|---|---|---|
| `invar-yaml.md` | 2.16.0 | `invar.yaml`: the keys M1 reads (including `done.commit`, `done.pr_body`, the `acceptance` section, the `approval` section, `review.test_paths` and the `tests` section of a test repository, with its closed lists), the §6 keys it ignores and the retired ones, value rules (§6) | M1-3; `done.*` read by `invar done`; `done.commit` and `done.test_plan_commit_message` read by `invar test-plan done` (#281); `approval.*` read by `plan approve`; `review.test_paths` read by `review-input` (#185); the `acceptance` section written by `invar init` (#219); the `tests` section read by `format/config` (#229), used by the `invar test-plan` commands (#230); `done.pr_body` read by `invar pr-body --as-configured` (#246) |
| `plan-header.md` | 1.15.1 | The Plan header and required sections (§4a, §5c), the ids of the acceptance criteria, their case tables and state diagrams with the ids of cases and transitions, `## Changes from review` and its `RC` ids, `## Acceptance tests to change`, the `Acceptance` field, what `plan approve` writes, a signature and its `Approval-id` included, the invariant ids a Plan names and cites, by criterion or case row, case rows held to the facts tables, the `Boundary:` items that name what locked tests go through, and what the gate shows of a Plan a review returned to draft | M1-6 (parsing), M1-7 (lookup), M1-8 (`plan validate`), M1-9 (`plan approve`), AT-2 (ids, the new section), #158 (invariant ids), #178 (cases and transitions), #179 (invariants per row, facts), #184 (boundaries), #186 (changes from review); read by M1-10 |
| `business-context.md` | 1.1.1 | `BUSINESS_CONTEXT.md`: the marker, the empty-file rule, what `invar init` writes, the binding limit, invariant ids, and the facts tables held against case rows | `context/` (`context show`), `context/invariants` (#158: `plan validate`, `plan approve`, `review-input`, `pr-body`), `context/facts` (#179: `plan validate`, `plan approve`) |
| `decision-entry.md` | 1.7.1 | A decision entry: filename, front matter, the five types, insert-only, who writes, and the `failed` and `revised` resets (§7, §4c); its draft in the Plan directory (§8.1); the `acceptance` key (§4.2); and the `approval-id` and `approved-checksum` a reset cancels | M1-11 (`decision record`, `decision log`), `decision validate` (the draft), AT-15 (`acceptance`), #186 (`revised`); read by M1-12 to M1-14, `plan approve` (#186) and `approval verify` |
| `acceptance-lock.md` | 1.7.1 | The `invar-lock:` line of an acceptance test: grammar, where it may stand, errors, the digest of a locked file (§4d), the ids it records (criteria, cases and transitions), what `invar acceptance lock` checks and writes, what verifying a lock means, and how the developer unlocks a test | AT-5: `format/lock`, `invar hash --lock`; AT-8: `acceptance/lock`; AT-9: `acceptance/verify`; AT-13: `acceptance/unlock`; #183: coverage per case and transition |
| `approval-signature.md` | 1.1.1 | A signed approval: `.invar/approvers` (read from the base branch), the statement signed, `approval.sig`, how `plan approve` signs, and what a verifier checks | #154: `plan approve` signs; #168: `invar approval verify`, signed `Invar-Skip` and `Invar-Config` |
| `plan-audit.md` | 1.2.0 | The Plan audit: its files under `.invar/out/<TICKET>-audit/`, its three passes (blind spots, how the Plan could fail, then feasibility), the findings the auditor writes and their closed list of blocking kinds, the named notes, what it may change, the input combinations no case row covers, the report and its verdict, the line `plan approve` computes, and the files `plan guard` protects | #167: `invar plan audit begin`, `input`, `report`; `plan approve`; `plan guard`; #180: the blind-spot kinds and the uncovered combinations; #261: the second pass's named notes, the binding context printed whole |
| `plan-render.md` | 1.0.0 | `invar plan render --json`: a deterministic JSON description of a Plan for viewers: its state and checksums, sections, criteria with cases, transitions and diagrams, invariants, the audit line, locked test files and results per id | #181: `plan render`; read by the VS Code preview (#182) |
| `test-plan.md` | 1.7.0 | A test plan in a test repository, `.invar/tests/<TICKET>/test-plan.md`: the header with its `Source-` fields and approval keys (`Approved-time`, `Accepted-open-questions` included), the approval digest, the `## Test cases` table of test case rows, rows with id `-` and the kind their reason starts with, retired rows, the optional prose sections and the open questions an approval answers or accepts, the rule that every criterion, case and transition of the source Plan is covered or excluded, the source files `source.md` and `source.ref`, what `source` (with `--refresh`), `approve`, `check`, `results` (a stale report, and a test plan with no test case), `diff` and `done` do, `changes.txt`, and what the guard denies | #229 (the format); #230: `invar test-plan source`, `validate`, `approve`, `check`, and `plan guard`; #232: `invar test-plan results`; #233: `source --refresh`, `invar test-plan diff` and retired rows; #265: `Approved-time` and stale reports; #267: open questions; #268: the kinds of an exclusion, and no test case; #281: `invar test-plan done`, and the tests of an earlier test plan `source` lists |
| `test-plan-render.md` | 1.3.0 | `invar test-plan render --json` and `invar test-plan list --json`: a deterministic JSON description of a test plan for viewers: its state as `check` classifies it, its source, `validate`'s problems, its rows, the file and line of each test case's title, its open questions, and its results as `results` reads them, each report with its age; and the list of a test repository's test plans | #235: `test-plan render`, `test-plan list`; #265: the time of the approval and of each report; #267: the open questions; #268: no test case; read by the VS Code extension's Test plans |
| `context-size.md` | 1.0.0 | `invar context size --json`: the characters of the binding context and of the conventions as printed, each file's share and state, the configured limit, and whether each is above 90% of it or over it | #245: `context size`; read by the VS Code extension's Settings view |
| `test-results.md` | 1.5.0 | The subset of JUnit XML the core reads: test cases, outcomes, a failure's type and message, the path in `file`, the criterion, case and transition token, a reading without `file`, a test plan's ticket, test case and covers tokens, when a report was made, and every error | AT-6: `format/junit`; AT-8 reads the message; #183: case and transition tokens; #232: `invar test-plan results`; #265: a report's time |

## Stability from Invar 1.0

From Invar 1.0, a contract changes only by adding under one rule: **an absent key means
the previous behavior**. A new optional key, value or section may be added, provided a file
without it keeps its meaning. One exception is recorded: without `done.commit`, the slash
command `/invar:done` commits since 1.2.0, and the CLI does as before (`invar-yaml.md` D-34).
Anything that would change the meaning of a valid file, or make one invalid, needs a new
major version of Invar.

## Why the boundary rules carry so much weight

Checksums are computed over the body alone (§4d). A parser that splits one byte
differently from another implementation produces a different digest for the
same file, and every integrity check then fails for a reason the developer
cannot see. The Plan specification therefore states the boundary as a rule that
can be implemented without judgement, and names the edge cases explicitly:
blank lines around the boundary, a `---` appearing inside a Plan's body.

## Open questions

Each file carries its own `Open questions` section. Live ones:

- **A JSON Schema for `invar.yaml`** (`invar-yaml.md` OQ-1). Not needed by any
  M1 reader; no deadline.
- **Signed test plan approvals** (`test-plan.md` OQ-1): #230 did not take it.
  OQ-3, returning an approved test plan to draft when its Plan changed, was closed by
  #233 in 1.3.0.
- **Relations between decision entries** (`decision-entry.md` OQ-1), such as
  `supersedes:`, for the post-MVP decision graph. No deadline.

The former question on date formats is closed: `Approved-at` is
`YYYY-MM-DD` (`plan-header.md` D-6). So is acceptance criteria when
`scenarios: true` (`plan-header.md` OQ-2): that shape is gone, and with it the
`.feature` metadata block `feature-metadata.md` specified, removed in #202.
Re-approving a changed Plan is closed too: refused unless `--reapprove` is
given (`plan-header.md` D-12).

Resolving one means editing the specification, bumping its version and
recording the reason — the same as any other contract change.
