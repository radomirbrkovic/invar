# JUnit fixtures

The executable half of `contracts/formats/test-results.md`. **AT-6** is written against
them, and any later reimplementation is checked against the same expectations.

A reader tested only on hand-written XML breaks on the first real report, so `real/` holds
what the runners actually wrote.

## Layout

```
junit/
├── results.json     the contract: the expected result per report, by hand
├── sums.json        SHA-256 of every report, so that nothing rewrites one unnoticed
├── .gitattributes   keeps git from rewriting a single byte
├── tools/check.py   verifies all of it
├── real/            reports written by Pest, PHPUnit and Playwright, unedited
└── synthetic/       edge cases written by hand
```

## `real/`: how the reports were produced

| Report | Tool |
|---|---|
| `phpunit-13.4.5*.xml` | PHPUnit 13.4.5 |
| `pest-4.7.8*.xml` | Pest 4.7.8, on PHPUnit 12.5.33 |
| `pest-3.8.7*.xml` | Pest 3.8.7, on PHPUnit 11.5.56 |

All ran on PHP 8.5.12 with Composer 2.11.1, in the official image
`composer@sha256:4ed71c38c6d788eb4e4e3747b5332f5b40d5b5a6fcadd5062a1a70986a118e0a`. PHP and
Composer were not installed on the machine, and a container gives the same real tools. Pest 2
did not install on this PHP. The projects were plain PHP with throwaway tests, outside this
repository, and only the reports are checked in.

**The reports are unedited.** Each project was mounted at `/project`, so that is the path the
runners wrote, and no machine path had to be replaced:

```bash
docker run --rm -v "$PWD:/project" -v "$OUT:/out" -w /project composer:2 sh -c '<command>'
```

| Suffix | Command | Exit code |
|---|---|---|
| none | `vendor/bin/phpunit --log-junit /out/phpunit-13.4.5.xml` | 2 |
| none | `vendor/bin/pest --log-junit /out/pest-<version>.xml tests/Acceptance` | 2 |
| `-one-file` | The same, with `--log-junit` to this file and `tests/Acceptance/CancelOrderTest.php` | 1 |
| `-load-failure` | The same, with a test file whose class cannot load | 255 for PHPUnit, 1 for Pest |
| `-no-tests` | The same, with an empty directory | 0 |

What they show, and the contract relies on:

- PHPUnit writes an absolute `file`. Pest writes a relative one with `::<test name>` appended.
- A test file that cannot load leaves a **0-byte report** with all three, so `Empty` is a real
  case and not a theoretical one. No test case is reported for that file.
- A run that finds no tests writes `<testsuites/>` and exits 0.
- A data set nests one more `<testsuite>`, and its name becomes part of each test case's name.
- `markTestIncomplete`, `->todo()` and `->skip()` all write `<skipped/>`. A PHPUnit test with no
  assertions is reported as a plain pass.
- The Pest 3 and Pest 4 reports are the same except for timings.

### Playwright

| Report | Tool |
|---|---|
| `playwright-1.66.1*.xml` | `@playwright/test` 1.66.1, on Node 22.24.0 |

Run in the official image `node:22-slim`, with the project mounted at `/project`, so no
machine path had to be replaced. The project was a throwaway end-to-end suite outside this
repository, `shop-e2e`, with tests that need no browser, two projects (`desktop`, `mobile`),
`retries: 1`, and the JUnit reporter writing to the file `JUNIT_OUT` names:

```bash
docker run --rm -v "$PWD:/project" -v "$OUT:/out" -w /project node:22-slim sh -c '<command>'
```

| Suffix | Command | Exit code |
|---|---|---|
| none | `npm install && JUNIT_OUT=/out/playwright-1.66.1.xml npx playwright test` | 1 |
| `-file` | The same, with `PLAYWRIGHT_JUNIT_ADD_FILE_ATTRIBUTE=1 PLAYWRIGHT_JUNIT_INCLUDE_RETRIES=1` | 1 |

The tests are titled as a test plan's test cases are (`test-results.md` §4.3, §4.4), for
the test plan of `test-plan.md` example 12.1: `SHOP-214 T1` to `T4`, one in a describe chain,
one with the ticket as a describe block; a failure on one project only; a failure on both;
an error; `test.skip`, `test.fixme` and `test.fail()`; a flaky test; another ticket's `T1`;
a `T1` with no ticket; a test with no id; and a second `SHOP-214 T2` with other covers.

What they show, and the contract relies on:

- **No `file` by default.** `addFileAttribute` (or `PLAYWRIGHT_JUNIT_ADD_FILE_ATTRIBUTE`) writes
  it, relative to the config's directory, from 1.66.0 only: 1.65.2 has no such option. Read by
  §2.1, the default report is **No file**; `invar test-plan results` reads it by §2.4.
- `classname` and the `<testsuite>`'s `name` are the file relative to the project's `testDir`,
  with or without `file`.
- `name` is the describe chain and the title joined with ` › `. Tags given with the `tag`
  option are not in it.
- Each project writes every `<testsuite>` again, with the project's name only in `hostname`:
  the same `classname` and `name` twice, a repeat (§2.3).
- One `<testcase>` per test and project, whatever the retries: the last attempt decides. A
  test that failed and then passed reads as a plain pass. With `includeRetries` the earlier
  attempts are `<flakyFailure>`, `<rerunFailure>` and `<rerunError>` children, which §2.1
  reads as nothing.
- `test.skip` and `test.fixme` write `<skipped>`; `test.fail()` that failed as expected is a
  plain pass; an exception is `<error>`, a failed `expect` is `<failure>`.

## The contract

`results.json` was **written by hand**, never from a reader's output. One entry per report:

| Field | Meaning |
|---|---|
| `report` | The path, under this directory |
| `root` | The project root to read it with; always `/project` |
| `cases` | The expected test cases, in order: `name`, `file`, `outcome`, `criterion` |
| `same_cases_as` | In place of `cases`: another report with the same expected cases |
| `error` | In place of `cases`: the expected failure, `kind`, and `name`, `line` where they apply |

`criterion` is `null` for none, a string for one id, and a list for several. Kinds are `empty`,
`not-xml`, `wrong-root`, `no-name`, `no-file` and `outside-root`, as in contract §6. **Missing**
has no fixture: the reader takes bytes, so that one belongs to the caller.

## `tools/check.py`

`--check`, the default, runs in CI, and verifies that:

1. every file under `real/` and `synthetic/` is in `results.json` and `sums.json`, and has its
   recorded digest, which is what catches an editor or a git filter having "fixed" a report;
2. no report holds a machine path;
3. for every report with `cases`, the standard library's XML parser finds the same names, in the
   same order, with the same outcomes.

So the hand-written table is checked twice, here and by the core, by parsers that share no code.
The script has no opinion on tokens or paths. Those are checked by the core's test alone.

`tools/check.py` is executable code inside `contracts/`, under the same narrow exception as the
digest set (`../digest/README.md`, D-3). **The contract is `results.json`.**

## Adding a report

1. For `real/`: produce it with the real tool, and change nothing in it. Add the tool's version
   and the command above. For `synthetic/`: write it by hand, and say in its name what it is for.
2. Add its expected result to `results.json`, by hand.
3. Run `python3 tools/check.py --update-sums`, then `python3 tools/check.py --check`.

`--update-sums` is a separate, explicit mode. **An expectation that silently follows a code
change tests nothing.** If `cargo test` fails against `results.json`, the default assumption is
that the implementation is wrong.

## Exempt from formatting tooling

`.gitattributes` here sets `* -text -diff`. If a pre-commit hook, an editor's format-on-save or a
whitespace linter is ever added to this repository, **it must exclude this directory**.
