# Quickstart

One ticket, from the request to the close, on the shortest path. Everything optional
is left out; [`USAGE.md`](USAGE.md) has the rest.

You need Claude Code and `git`, in a project that is a git repository, with a test
suite that already runs on its own. Linux x86_64 or macOS.

## 1. Install

In the project's root, in your shell:

```bash
claude plugin marketplace add radomirbrkovic/invar#dist --scope project
claude plugin install invar@invar --scope project
```

## 2. Initialize

Start Claude Code in the project's root and ask:

> Run `invar init`.

Claude Code asks you for the command that runs your tests, and proposes one from your
project's files. For a Laravel project with Pest, confirm:

```bash
invar init --acceptance-run -- vendor/bin/pest --colors=never --log-junit '{report}' '{files}'
```

That turns on locked acceptance tests: before the coder starts, a test-writer turns
each acceptance criterion into a test and locks it. `'{report}'` and `'{files}'` stay
quoted and are filled in by Invar. No test suite yet? Answer no, and Claude Code runs
`invar init --no-acceptance` ([turning them off](INSTALL.md#turning-acceptance-tests-off)).

It creates `invar.yaml`, `.invar/`, and the two context files, `AI_CONTEXT.md` and
`BUSINESS_CONTEXT.md`, with their headings only. Commit them:

```bash
git add .claude/settings.json invar.yaml .invar AI_CONTEXT.md BUSINESS_CONTEXT.md .gitattributes .gitignore
git commit -m "chore: set up invar"
```

## 3. Write the two context files

Invar never writes them: only your team knows what goes there. A few lines are
enough to start. Under the headings `invar init` wrote, for example:

`AI_CONTEXT.md`, how the project is built:

```markdown
## Layers and boundaries

Controllers validate the request and call one action in `app/Actions`; actions hold
the business logic.

## Tests

Pest feature tests in `tests/Feature`, over HTTP, against the test database.
```

`BUSINESS_CONTEXT.md`, the rules the application must never break:

```markdown
## Terms

- Reserved stock: units held for an order that is not yet shipped.

## Invariants (always true, no exceptions)

- INV-1: a paid order is never cancelled by its customer; it is refunded through the
  refund flow.
```

Commit them, then start a new Claude Code session, so that it reads them.

## 4. Give Claude Code a ticket

Create a branch for the ticket, then give Claude Code its id and text:

> SHOP-214: Customers can cancel their own unpaid orders from the order page.
> Cancelling releases the reserved stock.

The **planner** agent reads the ticket, the context files and the code. It may ask you
questions first: answer them. Then it writes a draft Plan:

```
.invar/plans/SHOP-214-cancel-unpaid-order/spec.md
```

## 5. Read the Plan and approve it

Read the Plan, the acceptance criteria above all: they are what the code will be held
to. Want something changed? Say so, and the planner revises it. When you agree:

```
/invar:approve SHOP-214
```

It prints the criteria and every invariant, named in the Plan or `NOT NAMED`, records
your name, the date and a checksum of the Plan, and starts the test-writer. From now on,
a change to the Plan is refused until you approve it again.

## 6. The test-writer locks the acceptance tests

The **test-writer** agent writes a test for each criterion in `tests/Acceptance/`,
named after it (`AC1`), and `invar acceptance lock SHOP-214` runs them: each must fail
on an assertion, since the code does not exist yet. Then each file is locked with a
digest in its first lines:

```php
// invar-lock: SHOP-214 sha256:9c1e4f… ac=AC1,AC2
```

From now on nobody changes these files, the coder included. The test-writer answers
`LOCKED`, and the coder starts. If it answers `BLOCKED`, it says why (no factory for a
model, no test database): fix that and ask it to go on.

## 7. The coder implements it

The **coder** agent gets only the ticket id. It checks that the Plan is approved and
unchanged, implements it inside the Plan's Scope, makes the locked tests pass, runs your
project's checks, and answers `DONE` with a short summary. The main session runs the
locked tests once more:

```
AC1: passed
AC2: passed
acceptance: green SHOP-214
```

The main session then offers further steps, all optional; [`USAGE.md`](USAGE.md)
explains them. Commit the change, push and open the pull request as you always do.

## 8. Close the cycle

When the pull request's review is over:

```
/invar:done SHOP-214
```

It checks the Plan once more, deletes it and stages the deletion. Commit it, so that
the Plan leaves in the same pull request as the code, and merge.

## Next

- [`USAGE.md`](USAGE.md): the whole cycle, including what this page left out: case
  tables, the Plan audit, the review, decision entries, review comments.
- [`COMMANDS.md`](COMMANDS.md): every command, one entry each.
- [`INSTALL.md`](INSTALL.md): setup for a team, locked acceptance tests, and the
  optional CI checks.
