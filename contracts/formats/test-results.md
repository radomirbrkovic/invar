# Contract: test results (JUnit XML)

**Version:** 1.5.0 — when a report was made, for a test plan's results; see §9
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** §14.2, §14.3; A-2, A-4, A-5 (`docs/TASKS-AT.md`)
**Read by:** the core (`format/junit`; `invar test-plan results` reads by §2.4, §2.5 and §4.3, §4.4),
any later reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made
> deliberately, in its own PR, with the reason recorded, the version bumped,
> and every reader updated in the same PR.

---

## 1. Scope

The subset of JUnit XML the core relies on: for each test case, what its outcome was,
which acceptance criterion it covers, and which file it is in. The report is the result
of a run. **The exit code of the command that wrote it is never read** (A-2): a run with
a failing test exits non-zero by design, and the outcome of each test is in the report.

This contract defines how a report is read. Running `acceptance.run`, choosing the report
path (`invar-yaml.md` §3.6), reading lock lines and refusing anything belong to the
command that uses it (AT-8).

**A report may be the team's own** (D-9). `invar acceptance lock` and `invar acceptance run`
read the report of a run they started. `invar acceptance verify --results` and `invar done
--results` read reports the team's own test run wrote, such as its CI's, which the core did not
ask for. Every report is read by the same rules, whoever wrote it (`acceptance-lock.md` §10.5).

Fixtures, including real reports from Pest, PHPUnit and Playwright: `contracts/fixtures/junit/`.

## 2. What is read

The report is UTF-8 and well-formed XML. A leading BOM is permitted and ignored. The root
element is `<testsuites>` or `<testsuite>`.

A **test case** is a `<testcase>` element whose every ancestor is a `<testsuites>` or a
`<testsuite>`, at any depth, because runners nest suites by configuration, class and data
set. Test cases are returned in document order.

Everything else is ignored: `<properties>`, `<system-out>`, timings, the counts on
`<testsuite>`, and any other element or attribute, along with everything inside an ignored
element. A `<testcase>` inside one is not a test case.

A report with no test case is valid and reads as an empty list. Runners write
`<testsuites/>` when they found no tests, and exit 0.

### 2.1 One test case

| From | Required | Meaning |
|---|---|---|
| `name` | Yes, not empty | The test's name, with XML's entities decoded |
| `file` | Yes, not empty | The file it is in, normalised by §3 |
| Direct children | No | The outcome, below |

A test case without `file` is an error naming it: without a file there is no lock line to
take the ticket from (§5).

**The outcome** comes from the test case's **direct** children:

| Children | Outcome | Means |
|---|---|---|
| None of these three | `passed` | |
| `<failure>` | `failure` | An assertion failed |
| `<error>` | `error` | An exception: a missing class, a missing route |
| `<skipped>` | `skipped` | Skipped, or marked incomplete or todo by the runner |
| More than one kind | The first of `error`, `failure`, `skipped` | D-5 |

Any other child reads as `passed`, such as a `<warning>`.

### 2.3 A test case more than once

The reader returns every test case it finds, in document order, and never merges two: the same
`name` and `file` can appear twice in one report, or in two reports, when a runner or a CI step
retries a test. **The same test** is the same `file`, after §3, and the same `name`; in a reading
by §2.4, the same `classname` and the same `name` (D-15). What a repeat means is the caller's
decision. For the results check it passes only if every occurrence passed
(`acceptance-lock.md` §10.5, D-34 there).

### 2.2 What a failure says

From the child that decided the outcome, the first of its kind when there are several, for a
person reading a refusal (D-8):

| From | Means |
|---|---|
| `type` | The failure's type. None when absent or blank |
| Its own text, trimmed, including CDATA | The message. Text inside its child elements is not read |
| `message` | The message, when there is no such text |

A message keeps its first 2000 characters. XML's five entities and numeric references in the
text are resolved. Anything else stays as written and is **never an error**, because a message
is only shown: no outcome depends on it.

### 2.4 A report read without `file`

*New in 1.4.0.* A caller may ask to read a report in which `file` is optional. Only `invar
test-plan results` asks (`test-plan.md` §15): it takes the test case from the name (§4.3, §4.4),
not from a lock line, so it needs no file. Every other caller reads by §2.1, and a test case
without `file` stays **No file** for it.

Read so, a test case has, besides `name` and its outcome:

| From | Required | Meaning |
|---|---|---|
| `file` | No | The file it is in, normalised by §3 when present. An empty value is absent |
| `classname` | No | As written, with XML's entities decoded. Playwright writes the file relative to its `testDir` |
| `hostname` of the nearest enclosing `<testsuite>` that has one | No | Playwright's project. **For display only**: nothing is decided on it |

A failure's message is read by §2.2, except that its `message` attribute, when not blank, comes
before its text: Playwright's text starts with a header that repeats the test's name, and the
attribute holds what failed. It is only shown.

`file`, when present, is read by §3 as written, with its errors. **The same test** is the same
`classname` and the same `name`, whether or not `file` is present (D-15). Every error of §6
applies except **No file**.

### 2.5 When a report was made

*New in 1.5.0.* A caller may ask when a report was made. Only `invar test-plan results` and
`invar test-plan render` ask (`test-plan.md` §15 step 2a), to tell a report made before a test
plan's approval from one made after it. Every other caller reads a report as before, and its
time is nothing to it; a `timestamp` that cannot be read is never an error of §6.

The time is read from the `timestamp` attribute of every `<testsuites>` and `<testsuite>`
element, at any depth. An attribute that is absent or blank is not one. Each value is read as:

```
YYYY-MM-DDThh:mm:ss[.fraction](Z | ±hh:mm)
```

a day and a time that exist, any number of digits after the `.`, and a zone. It is converted
to UTC, and **the fraction of a second is cut off**: the time is in whole seconds.

| The report's suites | Its time |
|---|---|
| At least one `timestamp`, every one readable | **The earliest** of them |
| A `timestamp` with a date and a time and no zone | **Unknown**: no zone is ever assumed |
| A `timestamp` that is not of the form above | **Unknown**: it cannot be read |
| No `timestamp` | **Unknown**: none is written |

When several values cannot be read, the first in the document is the one named. A suite with
no `timestamp` beside suites that have one does not make the time unknown: runners such as
PHPUnit nest suites, and write the attribute on none.

What runners write (`contracts/fixtures/junit/real/`): Playwright 1.66 writes the start of the
run, in UTC, on every `<testsuite>`, `2026-12-21T09:50:20.338Z`, the same value on each; PHPUnit
13 and Pest 4 write none. Maven Surefire writes a local time without a zone,
`2026-12-21T10:50:20`, which is unknown (D-16).

## 3. The path in `file`

Runners differ in what they write, and these are the only differences in the real reports
(`contracts/fixtures/junit/real/`):

| Runner | `file` holds |
|---|---|
| PHPUnit | `/project/tests/Acceptance/CancelOrderTest.php` |
| Pest | `tests/Acceptance/CancelOrderTest.php::it AC1 reserves stock` |

The reader takes the **project root** as an argument, and does no other I/O. In this order:

1. **Remove the suffix.** If the value ends with `::` followed by the test case's own
   `name`, that suffix is removed. Nothing else is removed, so a `::` that is not followed
   by exactly the name stays in the path (D-6).
2. **Separators.** Every `\` becomes `/`.
3. **Resolve.** Empty and `.` segments are dropped, and `..` removes the segment before it.
   This looks at the text only, and never at the file system.
4. **Make it relative.** A value starting with `/` or a drive (`C:/`) is absolute: its
   segments must start with those of the root, compared exactly, and those are removed. A
   relative value is already relative to the root.

The result is `/`-separated with no leading `./`. **It is an error** if the value is
absolute and not under the root, if a `..` climbs above the root, or if nothing remains. So
`/projectile/A.php` is not under `/project`.

The core compares text, so the root has to be the path the runner sees. A runner in a
container, or a path through a symlink, gives an absolute path outside the root, which is
reported and not guessed at, unless the caller gives the runner's root (§3.1).

### 3.1 The root the runner saw

A caller may pass a second root: the **report root**, the absolute path at which the runner saw
the project root, as `--report-root <dir>` (D-10). Laravel Sail mounts the project at
`/var/www/html`, so every absolute path in its report starts there. Absent, nothing changes.

The report root is normalised as the root is, by steps 2 and 3, and is compared as text, so it need
not exist where the core runs. In step 4, an absolute value whose segments start with those of the
report root has them removed, and the rest is relative to the project root. Otherwise step 4 applies
as written, against the project root. Relative values do not change. So with the report root
`/var/www/html`, `/var/www/html/tests/A.php` gives `tests/A.php`, and `/var/www/other/A.php` is
**Outside the root**.

## 4. The criterion, from the name

The id is the token `AC<n>` (A-5), or from 1.3.0 a case or transition id `AC<n>.R<m>` or
`AC<n>.T<m>` (§4.1), found in `name`:

- `AC` in any case, then optionally one `_` or `-`, then digits with no leading zero: the
  first digit is `1` to `9`.
- A whole token: preceded by the start or by a character that is not a letter or digit,
  and followed by the end or by a character that is not a letter or digit. Letters and
  digits are Unicode's, and underscore counts as a boundary.

So `test_ac3_rejects`, `it AC-3: rejects` and `ac_3` give `AC3`. `ACME`, `vac3`, `AC3x`,
`AC03`, `AC0`, `AC__3` and `AC 3` give nothing.

### 4.1 A case or a transition

*New in 1.3.0.* A Plan's criterion may have cases and transitions (`plan-header.md` §6.7),
and a test may name one of them (D-11). The token is `AC<n>` exactly as above, then:

- exactly one `.`, `_` or `-`;
- then `R` or `T`, in any case, and digits with no leading zero;
- and it ends as a token does: at the end, or before a character that is not a letter or
  digit.

It is written `AC<n>.R<m>` or `AC<n>.T<m>`, in capitals and with a `.`, whatever was found.

| In a name | Gives |
|---|---|
| `AC2.R3`, `it AC2.R3: refuses a paid order` | `AC2.R3` |
| `test_ac2_r3_rejects` | `AC2.R3` |
| `it AC-2-R3: refuses` | `AC2.R3` |
| `ac_4.t1` | `AC4.T1` |
| `AC2.R03`, `AC2..R3`, `AC2.R3x`, `AC2.R0`, `AC2. R3` | `AC2`: no case token, and `AC2` before the `.` is a token of §4 |
| `ac2r3`, `AC2R3` | nothing: `AC2` is followed by a letter, so it is not a token either |

**The longest token wins** (D-12). Where a case or transition token starts, the `AC<n>`
inside it is not a token of its own: `test_ac2_r3` gives `AC2.R3` alone, not `AC2` as
well. Where the case part does not make a token, `AC<n>` is read by §4 alone, as before.

### 4.2 What a name gives

The id is written `AC<n>`, `AC<n>.R<m>` or `AC<n>.T<m>` in capitals, whatever was found.
Two tokens are the same id when they are written the same. The result is one of:

| Found | Result |
|---|---|
| No token | **None** |
| One id, once or more | **One**: that id. `AC3 and ac_3` is one token, and so is `AC2.R3 and ac2_r3` |
| Two or more different ids | **Several**: all of them, in the order first found. `AC2.R3` and `AC2.R4`, `AC2.R3` and `AC5`, and `AC2.R3` and `AC2` are each several |

**None** and **several** are reported, not guessed. The reader refuses neither (D-4), and
what the caller refuses is the caller's decision (AT-8). The whole `name` is searched,
including what a runner adds to it, such as a data set's name.

### 4.3 A test case of a test plan

*New in 1.4.0.* A test plan numbers its test cases `T1`, `T2`, … (`test-plan.md` §6.4), and a test
names the one it is with that id. The token is:

- `T`, a capital only: `t3` is not a test case id;
- then digits with no leading zero;
- a whole token, with the boundaries of §4;
- and never inside a token of §4 or §4.1: where a criterion, case or transition token is, its
  characters hold no other token (D-12). `AC2.T3`, `ac2_t3` and `AC-2-T3` name the transition,
  and no test case;
- nor inside the test plan's ticket, where it is a token by §4.4: for the same reason, a ticket
  `T2-5` holds no `T2`. So the reader is given the ticket.

It does not depend on where it is in the name, because a runner adds to it: Playwright writes the
describe chain first, `orders › cancel › SHOP-214 T2: …`.

| In a name | Gives |
|---|---|
| `SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]` | `T3` |
| `orders › cancel › SHOP-214 T2: …`, `SHOP-214 › T4: …`, `test_T5_cancels` | `T2`, `T4`, `T5` |
| `T3 and T3 again` | `T3`: one id |
| `T2-5 T1: …` and `T2-5 › T1: …`, with the ticket `T2-5` | `T1` |
| `T2-5: …`, with the ticket `T2-5` | nothing |
| `T2: covers what T3 covers` | **Several**: `T2` and `T3` |
| `T03`, `T0`, `t3`, `T3x`, `AT3`, `AC2.T3`, `ac2_t3` | nothing |

The result is **none**, **one** or **several**, as in §4.2.

### 4.4 The ticket, and the covers in the title

*New in 1.4.0.* A test plan's ids restart at `T1` for every ticket, so a test names its ticket as
well: the test plan's `Ticket` value, exactly and case-sensitively, as a whole token with the
boundaries of §4. `SHOP-214 T3: …`, `SHOP-214 › T3: …` (a describe block) and `[SHOP-214] T3`
name `SHOP-214`; `SHOP-2140 T3`, `XSHOP-214` and `shop-214` do not (D-13).

The ids a test says it covers are in **the last bracket of its name**: from the last `[` to the
first `]` after it. What follows that `]` is not read, such as a tag Playwright keeps in a title
(`… [AC2] @nightly`). The bracket holds ids of the Plan as a test plan's `covers` cell writes them
(`test-plan.md` §6.4): `AC1`, `AC1.R2` or `AC1.T1`, separated by a comma and one space, each read
once, in the order written. Nothing else in the name is read for them (D-14), so a describe block
`AC1 cancel` names no covers.

| In a name | Covers |
|---|---|
| `SHOP-214 T3: cancels a shipped order [AC1.R4, AC2.T3]` | `AC1.R4`, `AC2.T3` |
| `AC1 cancel › SHOP-214 T3: … [AC2.T3]` | `AC2.T3` |
| `SHOP-214 T2: … [AC2] @nightly` | `AC2` |
| `SHOP-214 T3: … [AC1.R4,AC2.T3]`, `… [ac1]`, `… [AC1.R4] [flaky]`, `… (AC1)` | none: the last bracket holds no valid list, or there is none |

None is reported, not guessed: what it means is the caller's (`test-plan.md` §15).

## 5. The ticket is never read from the name

The ticket comes from the `invar-lock:` line of the file the test case names
(`acceptance-lock.md`). The reader returns the file, and the caller reads its lock line. A
name can be copied into any test, and a lock line cannot be without changing a locked file
(D-3).

The ticket of §4.4 is for a test plan's results, which no lock holds and nothing waits on. It
never decides a locked test's ticket (D-13).

## 6. Errors

Each is a distinct failure, and the first in the document is the one reported.

| Kind | When | The message says |
|---|---|---|
| **Missing** | There is no report. The caller finds this, since the reader takes bytes | The path it expected |
| **Empty** | The report has no bytes, or only whitespace or a BOM | That no report was written. Runners leave a 0-byte file when a test file cannot load |
| **Not XML** | Not UTF-8, or not well-formed: an element left open, a mismatched end tag, a second root, text outside the root, a malformed attribute, an entity other than XML's five and numeric ones in an attribute | What is wrong, and the line |
| **Wrong root** | The root is not `<testsuites>` or `<testsuite>` | The element found |
| **No name** | A test case with no `name`, or an empty one | The line |
| **No file** | A test case with no `file`, or an empty one | The test case's name, and the line |
| **Outside the root** | §3 | The test case's name, and the `file` value |

**No entity is ever resolved** from a DTD. A `<!DOCTYPE>` is skipped, so an external entity
is not fetched, and a reference to it in an attribute is **Not XML**. In text, a
reference is either in what is not read, or in a message (§2.2), where it stays as written.

## 7. Decisions and their reasons

**D-1 — JUnit XML is the only format, and no adapter is needed** (A-2). It is the one result
format that every relevant runner already writes, so a project only has to name a command.
An adapter per framework would put language-specific work back in the core, and would be
one more thing to install. The core runs a command it does not understand and reads a
language-neutral report.

**D-2 — `failure` and `error` stay apart** (A-4). Red before green means that a test fails on
its assertion before the code exists. A test that dies on a missing class or route has
tested nothing: it would stop failing once the class exists, whatever the behavior is. The
two elements are what tell these apart, so the reader never merges them. `skipped` stays
apart too, because a skipped test has neither passed nor failed.

**D-3 — The criterion comes from the name, and the ticket from the lock line** (A-5, A-3). The
criterion is a claim about a test, and the name is where a test can carry one that its
runner reports back. The ticket decides who owns a locked file, which a copied name must not
be able to change, so it comes from the lock line: changing that line in a locked file is
something the checks see (AT-9).

**D-4 — The token rule is exact, and a missing or doubled token is reported.** Test names are
free text, so any looser rule finds `AC` in `vacuum` or `ACME`. Accepting `_` and `-` covers
how languages spell a function name (`test_ac_3`), and the boundary is what makes both
`it('AC3: …')` and `test_ac3_rejects` work. No leading zero, because criteria are numbered
`AC1`, `AC2` (`plan-header.md` §6.4), and `AC03` would otherwise be a second spelling of one
id. Choosing among several tokens, or inventing one, would attach a test to a criterion
nobody said it covers, so the reader says what it found.

**D-5 — When a test case has several outcomes, `error` wins, then `failure`, then `skipped`.**
The worst one decides, so that nothing reads as a cleaner result than it had. In particular,
a test that failed on its assertion and then errored in teardown did not cleanly fail on an
assertion. No real report here has more than one, so this is pinned by a synthetic fixture.

**D-6 — The Pest suffix is removed only when it is exactly the test's own name.** Every Pest
report checked ends `file` with `::` and the decoded `name`, and that name can hold anything,
including `::`, so cutting at a `::` would be a guess. If a runner writes some other suffix,
the path stays as written and does not name a file, which the caller finds at once when it
reads the lock line.

**D-7 — Paths are compared as text, and the reader does no I/O.** A pure reader can be tested
on fixtures with a fixed root. Resolving symlinks would need the file system, and would hide
a runner that sees the project at another path. That is reported instead, and the caller
passes the root as the runner sees it.

**D-8 — The message is read, and only for showing.** A test-writer told only that a test "fails
for the wrong reason" has to run it again to learn the reason, and `Class "X" not found` is
usually all it needs. Nothing decides on the text, so a strange message cannot change a verdict
and is never an error. It is bounded because a stack trace can be any size, and the caller shows
only the first lines.

**D-9 — The report the team's CI wrote is read as one the core asked for** (A-2). The core never runs
the team's suite, and the team's CI already does. Reading its report is how the core learns whether
the locked tests passed without becoming a test runner. Nothing in the format tells the two apart, so
nothing in the reading does.

**D-10 — The runner's root is given, not guessed.** A container sees the project at a path of its own,
and nothing in a report says where the project root was. Matching a path by its last segments would
find `tests/A.php` in any directory, so the caller names the root the runner saw, and paths outside both
roots are still reported (D-7).

**D-11 — A test names a case or a transition by the same rule as a criterion** (1.3.0). A
criterion with five cases is five things to test, and "AC2 has a test" says nothing about the
paid order (#183). The id of a case is already written `AC2.R3` in the Plan
(`plan-header.md` §6.7), so the token is that id, with the separators a function name needs
(`test_ac2_r3`), as `AC<n>` has them. Exactly one separator between the criterion and the
case, and no leading zero, for the reason of D-4: one id, one spelling.

**D-12 — The longest token wins.** `test_ac2_r3` holds the letters of `AC2` as well. Read
both ways, every case test would also name its criterion, and would be **several** by §4.2.
So a case token is read as one id, and `AC2` is a token on its own only where no case token
starts. A name that is not quite a case token (`AC2.R03`) still names `AC2` as before 1.3.0,
and it is the caller that refuses a plain `AC<n>` where it wants a case
(`acceptance-lock.md` §9.3).

**D-13 — A test plan's test names its ticket, which a locked test never does** (1.4.0). Every
test plan counts from `T1`, so a suite run in CI holds `T1` of every ticket, and matching `T1`
alone gives a confident and wrong answer. The covers narrow it and do not make it unique: many
tickets' `T1` cover `AC1`. A row's file does not either: a `new` row names none, and Playwright
before 1.66 writes no `file`. The ticket in the name does. D-3 keeps the ticket out of a locked
test's name because the lock is a boundary, and a copied name must not move a test into another
ticket. A test plan's results decide nothing anyone waits on: a copied name gives two tests for
one test case, which is reported, never a silent answer.

**D-14 — The covers are the last bracket's, and nothing else in the name** (1.4.0). A runner adds
to a name, and a describe block can hold any token, so reading every `AC` token of the name would
make `describe('AC1 cancel')` change what a test says it covers. The bracket is where the writer
of the test copies the row's `covers`, in the row's grammar, so it is read in that grammar alone.

**D-15 — Read without `file`, a test is its `classname` and its `name`** (1.4.0). Playwright writes
`file` only when asked, from 1.66, and `classname` always. Two reports of one suite, one with
`file` and one without, would otherwise give the same test two identities, and two tests where
there is one. `file` is shown, and read by §3, when it is there.

**D-16 — A report's time is its earliest suite's, and no zone is assumed** (1.5.0). The
results of a test plan must not count a run made before its approval (`test-plan.md` D-26), and
a report says when it was made only through its suites' `timestamp`. The earliest is the
start of the run: Playwright writes the same value on every suite, and a runner that writes
one per suite starts each after the first. A value without a zone is a local time of a
machine the core does not know, often a CI runner's; reading it as UTC, or as the tester's
zone, would date it hours off in either direction, and could make a stale report fresh.
Unknown is reported, and what it means is the caller's. The fraction is cut off because the
time it is compared with is in whole seconds.

## 8. Examples

The real reports in `contracts/fixtures/junit/real/` are the executable form of these,
checked against `results.json`.

### 8.1 Valid — PHPUnit 13

```xml
<?xml version="1.0" encoding="UTF-8"?>
<testsuites>
  <testsuite name="Tests\Acceptance\CancelOrderTest" file="/project/tests/Acceptance/CancelOrderTest.php" tests="2" assertions="2" errors="0" failures="1" skipped="0" time="0.001601">
    <testcase name="test_vacuum_and_acme_are_not_tokens" file="/project/tests/Acceptance/CancelOrderTest.php" line="11" class="Tests\Acceptance\CancelOrderTest" classname="Tests.Acceptance.CancelOrderTest" assertions="1" time="0.000181"/>
    <testcase name="test_ac1_warns_then_fails" file="/project/tests/Acceptance/CancelOrderTest.php" line="16" class="Tests\Acceptance\CancelOrderTest" classname="Tests.Acceptance.CancelOrderTest" assertions="1" time="0.001421">
      <failure type="PHPUnit\Framework\ExpectationFailedException">Failed asserting that false is true.</failure>
    </testcase>
  </testsuite>
</testsuites>
```

With the root `/project`, this reads as:

| `name` | `file` | Outcome | Criterion |
|---|---|---|---|
| `test_vacuum_and_acme_are_not_tokens` | `tests/Acceptance/CancelOrderTest.php` | `passed` | None |
| `test_ac1_warns_then_fails` | `tests/Acceptance/CancelOrderTest.php` | `failure` | `AC1` |

### 8.2 Valid — Pest 4, with the suffix and an entity

```xml
<testsuites>
  <testsuite name="Tests\Acceptance\CancelOrderTest" file="tests/Acceptance/CancelOrderTest.php">
    <testcase name="it AC1 ünïcödé &amp; ampersand" file="tests/Acceptance/CancelOrderTest.php::it AC1 ünïcödé &amp; ampersand">
      <failure type="PHPUnit\Framework\ExpectationFailedException">Failed asserting that true is false.</failure>
    </testcase>
  </testsuite>
</testsuites>
```

`it AC1 ünïcödé & ampersand`, in `tests/Acceptance/CancelOrderTest.php`, is a `failure` for
`AC1`.

### 8.3 Valid — `failure` is not `error`

```xml
<testsuite>
  <testcase name="it AC-3 errors on a missing class" file="tests/A.php">
    <error type="Error">Error: Class "App\DoesNotExist" not found</error>
  </testcase>
</testsuite>
```

An `error` for `AC3`, which AT-8 will not accept as red (D-2).

### 8.3a Valid — a case and a transition

```xml
<testsuite>
  <testcase name="test_ac2_r3_refuses_a_paid_order" file="tests/A.php"><failure/></testcase>
  <testcase name="it AC-4-T1: cancels a pending order" file="tests/A.php"><failure/></testcase>
  <testcase name="it AC2.R03 is no case" file="tests/A.php"><failure/></testcase>
</testsuite>
```

Three `failure`s: for `AC2.R3`, for `AC4.T1`, and for `AC2` (§4.1).

### 8.4 Valid — a run that found no tests

```xml
<?xml version="1.0" encoding="UTF-8"?>
<testsuites/>
```

An empty list. What it means for a ticket is the caller's decision.

### 8.5 Invalid — no `file`

```xml
<testsuite>
  <testcase name="AC1 has no file"/>
</testsuite>
```

**No file**, naming `AC1 has no file`, on line 2.

### 8.6 Invalid — the file is outside the root

```xml
<testsuite>
  <testcase name="AC1" file="/other/tests/A.php"/>
</testsuite>
```

**Outside the root**, with the root `/project`.

### 8.7 Invalid — an empty report

A 0-byte file is **Empty**. PHPUnit 13 and Pest 3 and 4 all leave one when a test file
cannot load, and exit non-zero.

### 8.8 Invalid — the wrong root, and not XML

```xml
<html><testcase name="AC1" file="tests/A.php"/></html>
```

**Wrong root**, naming `html`. A file holding `this is not xml` is **Not XML**.

### 8.9 Valid by §2.4 — Playwright 1.66, without `file`

```xml
<testsuites>
<testsuite name="orders/cancel.spec.ts" hostname="mobile" tests="1">
<testcase name="orders › cancel › SHOP-214 T2: a paid pending order cannot be cancelled [AC1.R2, AC2.T2]" classname="orders/cancel.spec.ts" time="0.003">
<failure message="the 403 on a small screen" type="expect.toBe">…</failure>
</testcase>
</testsuite>
</testsuites>
```

By §2.1 it is **No file**. By §2.4 it is a `failure`, with no file, `classname`
`orders/cancel.spec.ts` and `hostname` `mobile`; by §4.3 and §4.4 it names `SHOP-214`, `T2`, and
covers `AC1.R2`, `AC2.T2`. The real reports are `real/playwright-1.66.1.xml` and, with `file`,
`real/playwright-1.66.1-file.xml`.

## 9. Version history

**1.5.0 — when a report was made (#265).** New §2.5 and D-16: the time of a report, the earliest
`timestamp` of its suites in UTC, or unknown when there is none, when one has no zone, or when one
cannot be read. *Why:* `invar test-plan results` must not count a report made before the test
plan's approval (`test-plan.md` 1.4.0). *Compatibility:* no report reads differently: the same
test cases, outcomes and errors for every caller. A `timestamp` was ignored before and is read
only for §2.5, where one that cannot be read is unknown, never an error.

**1.4.0 — a report read without `file`, and the test case tokens of a test plan (#232).** New §2.4,
§4.3, §4.4, D-13 to D-15, example 8.9; §2.3 and §5 say how they apply. *Why:* `invar test-plan
results` reads a team's end-to-end report per test case of an approved test plan, and Playwright
writes no `file` unless asked, from 1.66 only (`contracts/fixtures/junit/README.md`). *Compatibility:*
a caller that does not ask for §2.4 reads every report as under 1.3.1: `No file` is still an error
for it, and §4.3 and §4.4 give it nothing new. The real Playwright reports read by §2.1 as
`results.json` says.

**1.3.1 — Stability rule for Invar 1.0; no rule changes (#207).**

**1.3.0** — §4.1, §4.2, D-11, D-12 and example 8.3a (#183): a test name may carry a case or
transition id, `AC2.R3` or `AC4.T1`, as one whole token, and the longest token wins.
*Why:* criteria may have cases and transitions (`plan-header.md` 1.11.0), and a test of a case
must say which one, so that coverage and results can be checked per case.
*Compatibility:* a name with no case or transition token gives what it gave under 1.2.0. A name
that holds one, such as `test_ac2_r3`, gave `AC2` and now gives `AC2.R3`; a caller that reads
lock lines written before this version counts such a test for `AC2` (`acceptance-lock.md`
D-43). No report reads differently otherwise.

**1.2.0** — §1, §2.3, §3.1, D-9 and D-10 (#156): a report may be the team's own, and is read by the
same rules; a caller may give the root the runner saw, to map a container's paths; the reader returns
a repeated test case each time, and what a repeat means is the caller's. With no report root, every
report reads as it did.

**1.1.0** — §2.2 and D-8: a failure's type and message are read, for AT-8's refusals. No report
reads differently otherwise: the same test cases, outcomes and errors.

**1.0.0** — initial version (AT-6).
