# Contract: `invar.yaml`

**Version:** 2.16.0 — `done.test_plan_commit_message`; see §11
**Status:** stable
**Stability:** frozen for Invar 1.0: a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)), with one
recorded exception since, for the slash command `/invar:done` only (D-34).
**Implements:** §6 (Config file), §13c (the review's base branch), §14.3; light
mode L-2 and L-7 (`docs/TASKS-M1.md`); A-2, A-6 and A-7 (`docs/TASKS-AT.md`); #229 (the
`tests` section of a test repository)
**Read by:** the core (`format/config`; `invar done` for `done.*`; `plan approve`
for `acceptance.required`; `invar acceptance lock` for `acceptance.dir` and `run`), the protocol skill (`review.offer`, M1-18), `invar pr-body --as-configured` (`done.pr_body`, #246), `invar review-input` (`review.test_paths`), the `invar test-plan` commands (the `tests`
section, #230; `test-plan.md`), any later
reimplementation

> Changing this file is a **public-contract change** (§14.3). It is made
> deliberately, in its own PR, with the reason recorded, the version bumped,
> and every reader updated in the same PR. New optional keys may be added at
> any time under one rule: **an absent key means the previous behavior.**

---

## 1. Scope

One file, `invar.yaml`, at the project root. Its presence is what makes a
directory the project root: commands find the root by walking upward from the
current directory until they find this file (M1-4).

`invar init` creates it (M1-15); after that it belongs to the team. **The core
reads it and never writes it back.** That is what allows this file, unlike the
Plan header, to be read with a YAML library (D-1): nothing has to survive a
round trip.

§6 of the design document describes the full key set the finished system will
read. Version 1.0.0 of this contract covered **light mode** (M1), which read
four keys (unchanged in 2.0.0); 2.1.0 adds the two keys of the `done` section,
and 2.2.0 the `acceptance` section. 2.11.0 retires `scenarios`: light mode is the
only Plan shape, so there is no mode to choose (§5.1). 2.13.0 adds the `tests` section,
which a test repository's test plans are checked against (§3.11).
The rest of §6 is listed in §5 below so that a config written for a
later milestone is read by this one without failing and without noise.

## 2. Encoding and document shape

- UTF-8. A leading BOM is permitted and ignored. Invalid UTF-8 is an error.
- `\n`, `\r\n` and `\r` line endings are all accepted.
- **Exactly one YAML 1.2 document.** A second document (`---` followed by more
  content) is an error.
- The document is a **mapping**, or empty. An empty file, or one containing
  only comments, is valid and means every key takes its default (§3).
- Comments (`# …`) are permitted anywhere YAML permits them.
- A key appearing twice in the same mapping is an error.

## 3. Keys read

| Key | Type | Default | Meaning in M1 |
|---|---|---|---|
| `review.offer` | bool | `true` (since 2.0.0; `false` before) | Whether the protocol skill offers `/invar:review` before `invar done` (L-7, D-8) |
| `review.test_paths` | list of strings | empty: no file is picked out as a test | The test files `invar review-input` shows the reviewer on their own, with a budget of their own; see §3.10 |
| `git.base_branch` | string | detected, see §3.3 | Base branch for the review diff |
| `context.binding_limit` | integer | `9000` | Character ceiling for `invar context show --binding` (M1-14) |
| `done.commit` | bool | none: `/invar:done` commits, `invar done` in a terminal or CI does not | Whether the deletion of the Plan is committed when no flag says so; see §3.5 |
| `done.commit_message` | string | `Remove plan {ticket}` | The message of that commit; `{ticket}` is replaced by the Plan's ticket id |
| `done.test_plan_commit_message` | string | `Remove test plan {ticket}` | The message of the commit `invar test-plan done` makes; see §3.5 |
| `done.pr_body` | string: `file`, `print` or `off` | `file` | What the protocol skill does with the PR description before `invar done`, through `invar pr-body --as-configured`; see §3.12 |
| `acceptance.required` | bool | `true` when the section is present | The default of `plan approve` for whether a ticket needs acceptance tests; see §3.6 |
| `acceptance.style` | string | `integration` | The kind of acceptance tests; `integration` is the only value |
| `acceptance.dir` | string | none: **required** in the section | Where the acceptance tests live, relative to the project root |
| `acceptance.run` | list of strings | none: **required** in the section | The command that runs them, with no shell |
| `acceptance.fakes_allowed` | list of strings | empty | What the tests may fake; not interpreted by the core |
| `approval.signed` | bool | `false` | Whether `plan approve` signs the approval (`approval-signature.md`); see §3.7 |
| `approval.commit` | bool | `false` | Whether `plan approve` commits the approval without being given `--commit` |
| `approval.commit_message` | string | `Approve plan {ticket}` | The message of that commit; `{ticket}` is replaced by the Plan's ticket id |
| `cycle.required_paths` | list of strings | empty: nothing required | The paths a branch may change only through a cycle, or with a skip a person wrote, as `invar cycle check` reads them **from the base branch**; see §3.8 |
| `tests.dir` | string | none: **required** in the section | Where new end-to-end tests go, relative to the project root; see §3.11 |
| `tests.types` | list of strings | none: **required** in the section | The closed list of a test plan's `type` values |
| `tests.areas` | list of strings | none: **required** in the section | The closed list of its `area` values |
| `tests.levels` | list of strings | none: **required** in the section | The closed list of its `level` values |
| `tests.run` | list of strings | none: **required** in the section | The closed list of its `run` values: where a test runs |

A dotted key is a key inside a section: `review.offer` is written as

```yaml
review:
  offer: true
```

The sections `review`, `git`, `context`, `done`, `acceptance`, `approval`, `cycle` and `tests` must be mappings
when present. An empty section (`review:` with nothing under it) is the same as an
absent one.

### 3.1 `scenarios` (retired)

Retired in 2.11.0, and ignored silently whatever it holds (§5.1). It chose
between light mode and a `.feature` workflow that was never built; acceptance
tests are written by the test-writer in the project's own test framework, and
there is one Plan shape. The section number is kept so that references to
§3.2–§3.11 stay valid.

### 3.2 `review.offer`

Read by the protocol skill, not by a CLI command. `true` — the default — makes
the skill offer `/invar:review` once, after the coder answers `DONE` and before
`invar done`; `false` makes it stay silent about the review. The review itself
is advisory and never blocks `invar done` (L-7), so this key changes what the
developer is offered, never what is enforced. Why the default is `true` is D-8.

### 3.3 `git.base_branch`

A branch name as `git` resolves it, such as `main`, `develop` or
`origin/main`. It is used for the diff `/invar:review` reads (M1-20).

When the key is absent, the base branch is detected, in this order:

1. `git symbolic-ref refs/remotes/origin/HEAD`
2. `main`

The key exists for repositories where
that detection is wrong — a team that merges into `develop`, or a clone without
an `origin/HEAD` ref.

Valid values: a non-empty string containing no whitespace. The reader does not
check that the branch exists; the commands that use it do, at the point they
call `git`, and fail loudly if it does not.

#### 3.3.1 Which base a CI command uses

**Nothing a branch changes chooses what that branch is checked against** (D-20). The
commands CI runs — `invar config check`, `invar cycle check`, `invar approval verify`, and
`invar acceptance verify` with a ticket — find their base in this order:

1. `--base <ref>`;
2. `git symbolic-ref refs/remotes/origin/HEAD`, the remote's default branch;
3. `main`.

They never read `git.base_branch`, from the working tree or from `HEAD`. When no `--base`
is given and `invar.yaml` at `HEAD` sets `git.base_branch` to another branch than the one
found, they say so in a note naming both, and recommend `--base`: a team whose pull
requests target `develop` gives `--base origin/develop`. `invar acceptance verify` without
a ticket compares nothing with a base, and is unchanged.

The local commands — `plan check`, `done`, `review-input`, `acceptance lock` — keep the
order above with `git.base_branch` first. They run for the developer, and CI is the
boundary.

### 3.4 `context.binding_limit`

The largest number of characters `invar context show --binding` may print.
Above it the command fails, naming both context files and their sizes (M1-14).

Valid values: an integer from `1` to `10000` inclusive.

The upper bound is not arbitrary. Claude Code moves hook output above 10,000
characters into a file and gives the agent its path, without asking the agent
to read it (`plugin/NOTES.md` §5). Binding context is delivered by a
`SessionStart` hook, so a limit above 10,000 would let the invariants silently
stop reaching the agent — the exact failure the limit exists to prevent. The
default of 9,000 leaves room for the origin labels the command adds (D-5).

### 3.5 `done.commit` and `done.commit_message`

Read by `invar done`. The Plan is deleted at the very end of a cycle, when the
code is already committed and reviewed, so the deletion is a commit of its own
that nobody has to think about. `done.commit_message` is its message, with
`{ticket}` replaced by the Plan's ticket id (`Remove plan SHOP-214`).

The first of these that applies decides (*since 2.15.0*):

| | Given | Result |
|---|---|---|
| 1 | `--commit <MESSAGE>` | Commits under that message |
| 2 | `-c` | Commits under `done.commit_message` |
| 3 | `--no-commit` | Only stages the deletion |
| 4 | `done.commit`, `true` or `false` | As it says, under `done.commit_message` |
| 5 | None of these, through `/invar:done` | Commits under `done.commit_message` (D-34) |
| 6 | None of these, `invar done` in a terminal or CI | Only stages the deletion |

`-c`, `--commit` and `--no-commit` exclude each other. `-c` takes no value. So an
absent `done.commit` is not the same as `false`, and a reader has to tell the two
apart: `false` makes `/invar:done` only stage. `/invar:done` is known by `--skill`,
the flag its shell block passes.

The commit is the same one in every row: only the Plan directory goes into
it, anything else that is staged stays staged, the project's hooks, signing and
identity apply and are never bypassed, and nothing is pushed. A hook can add files
to it; `invar done` then names them in a warning and leaves the commit as it is.

A run that would commit is refused, with nothing deleted, during a merge, rebase,
cherry-pick or revert. Outside a git repository, rows 1, 2 and 4 are refused too,
and row 5 deletes the Plan and warns that nothing was committed. On a detached `HEAD`,
row 5 is refused, with nothing deleted, because the commit would be on no branch; rows
1, 2 and 4 commit there, as a CI checkout needs, and the output says that the commit is
on no branch.

`done.commit_message` valid values: one line, non-empty once surrounding
whitespace is removed (it is removed). `{ticket}` may appear any number of
times, or not at all. A message that starts with a YAML indicator or contains
`: ` must be quoted: `commit_message: "chore: remove the Plan of {ticket}"`.
The key applies only when a commit is made; set alone, it changes nothing.

**`invar test-plan done`** (*since 2.16.0*, `test-plan.md` §17), which closes a ticket's test
plan in a test repository, follows the same table, `done.commit` included, with
`/invar:test-done` for `/invar:done`. Its message is `done.test_plan_commit_message`,
`Remove test plan {ticket}` by default, by the rules of `done.commit_message`; it never uses
`done.commit_message`, nor `invar done` this key. What refuses the commit is the same. Only
the deletion of the test plan's files goes into it. Outside a git repository and on a file no
commit holds, the command itself refuses first (`test-plan.md` §17.1).

### 3.6 The `acceptance` section

```yaml
acceptance:
  required: true                  # default when the section is present
  style: integration              # the only value
  dir: tests/Acceptance           # required
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]   # required
  fakes_allowed: [http, mail, queue, notification]                 # default []
```

**Absent means the previous behavior:** the project has no acceptance tests, and
`plan approve` defaults to `skipped`. A section in which every key is empty is the
same as an absent one (D-3).

**`required`** is the default of `plan approve` for this project, and `true` when
the section is present (D-10). It is only a default: the developer still decides
per ticket at approval, and a flag or a recorded value comes first (`plan-header.md`
§5.3).

**`style`** is `integration`. Any other value is an error that names the allowed one.
Until 2.11.0, `gherkin` was reserved for a `.feature` workflow that was never built.

**`dir`** is a path relative to the project root: not empty, not absolute, with no
`..` segment and no trailing separator. A backslash counts as a separator, and a
leading drive letter (`C:`) as absolute, so the rule does not depend on the platform
reading the file. Whether the directory exists is not checked here.

**`run`** is a list of strings with at least one element. The core runs it without a
shell (D-11): element 0 is the program, and the rest are its arguments, with no
splitting and no quoting rules. Element 0 is not empty and is not a placeholder. A
string is an error with its own message saying to write a list; it is never split.

| Placeholder | Must appear | Becomes |
|---|---|---|
| `{report}` | Exactly once, as a whole element | One path the core chooses |
| `{files}` | Exactly once, as a whole element | Zero or more arguments, one per test file |

The examples pass `--colors=never` because the runner's output is shown as it is when the
tests did not run, and colour codes would make it unreadable there.

`{files}` is required because without it, locking the tests of one ticket would run
the whole suite. A **placeholder** is `{`, then one or more letters, digits, `_` or
`-`, then `}`, anywhere in an element. Any other placeholder is an error, so a typo
such as `{reports}` is caught. Any other brace is a literal one: `{}`, `{a,b}` and
`{"k": 1}` are passed on as they are.

Reading the command runs nothing. `invar acceptance lock` is what executes it
(`acceptance-lock.md` §9.2).

**`fakes_allowed`** is a list of non-empty strings, empty by default. The core does
not interpret it and passes it on to the test-writer, so unknown values are accepted
as they are. A value added to it weakens the checks (§3.9, D-21).

`invar init` writes this section with the command and directory the developer gives it,
`required: true`, or, given `--no-acceptance`, commented out (D-27). Either way it is the
developer's choice, made at init; a file without the section still means no acceptance
tests.

### 3.7 The `approval` section

Read by `invar plan approve`. Absent, or empty, it changes nothing: no signature
is made, and no commit (D-13).

```yaml
approval:
  signed: true
  commit: true
  commit_message: "chore: approve the Plan of {ticket}"
```

**`signed`**, `false` by default. When `true`, `plan approve` signs every
approval it writes with the developer's SSH signing key, and refuses an approval
it cannot sign (`approval-signature.md` §5). The signature is written next to the
Plan as `approval.sig`. The key only says what `plan approve` writes: whether a
branch's approvals are signed is checked where the agent cannot change the
answer, against the base branch's `.invar/approvers` (`approval-signature.md`
§6). **Verification is required when `invar.yaml` at the base has
`approval.signed: true`.** A branch that turns it off is still checked, with a
note, by the rule of §3.3.1: `invar approval verify` reads the key from the base,
never from the branch. `invar config check` reports the change as a weakening
(§3.9).

**`commit`** and **`commit_message`** decide on a commit of the approval, as
`done.commit` and `done.commit_message` do for the deletion (§3.5), but there is no
`-c`, and an absent key is `false` for `/invar:approve` too:

1. `plan approve --commit <MESSAGE>` commits under that message, whatever the
   config says;
2. `--no-commit` writes the approval and commits nothing, whatever the config
   says;
3. otherwise `approval.commit` decides. Absent, it is `false`.

The commit holds the Plan's `spec.md`, and its `approval.sig` when there is one,
and nothing else: anything else that is staged stays staged. The project's hooks,
signing and identity apply and are never bypassed, and nothing is pushed. The
commit is a convenience: the guarantee is the signature, which does not depend on
any commit (`approval-signature.md` D-1). `commit_message` follows the rules of
`done.commit_message`: one line, non-empty once surrounding whitespace is removed,
`{ticket}` any number of times or not at all.

### 3.8 `cycle.required_paths`

Read by `invar cycle check`, which CI runs on a pull request, and by `invar cycle required`,
which the main session runs. Absent, empty, or an empty list, and no path needs a cycle:
`cycle check` says the check is off and exits 0 (D-14).

```yaml
cycle:
  required_paths:
    - "app/Models/**"
    - "app/Policies/**"
    - "database/migrations/"
```

**The value** is a list of patterns, each a string. A single string is an error, not a
list of one: it is how a pattern written without brackets looks. Each pattern is relative
to the project root, with `/` between segments. **An error**, each reported with the
others: an empty pattern, an absolute one (a leading `/` or a drive such as `C:`), a `\`,
an empty segment (`app//Models`), and a `.` or `..` segment. A trailing `/` is allowed,
below.

**Matching**, a small and exact part of `.gitignore`'s rules, with none of its others (no
`!`, no `?` or `[…]`, no matching at any depth):

1. A pattern and a path are split at `/` into segments, and the pattern is **anchored at
   the project root**: `*.php` matches `index.php` and not `app/User.php`.
2. **`*`** matches any run of characters within one segment, the empty one included, and
   never a `/`.
3. **`**`** as a whole segment matches any number of segments, none included:
   `app/**/Order.php` matches `app/Order.php` and `app/a/b/Order.php`. Inside a segment,
   `**` is the same as `*`.
4. Every other character matches itself, case included.
5. A pattern matches a path when it matches **the whole path, or a directory the path is
   in**: `app/Models` matches `app/Models/Order.php`.
6. A pattern ending in **`/`** matches only a directory the path is in:
   `database/migrations/` matches every file under it, and not a file of that name.

**Read from the base branch, never from the branch checked** (D-14). `cycle check` reads
`invar.yaml` from the commit the base names (`git show <base>:invar.yaml`), as a verifier of
approvals reads `.invar/approvers` (`approval-signature.md` §6.1, D-3): a branch must not be
able to switch off its own check. A branch that adds, removes or changes a pattern is
checked against the base's list, and the output says how its own list differs. A change to
the list applies to the branches after it is on the base. An invalid `invar.yaml` at the
base is an error. `invar cycle required` is the session's question about its own working
tree, and reads the working tree's file.

**The base** is found by §3.3.1: `--base`, else the remote's default branch, else `main`,
and never `git.base_branch`. In CI give the pull request's target
(`--base origin/${{ github.base_ref }}`).

**What `invar cycle check` decides.** The **commits of the branch** are `<base>..HEAD`: what
the branch merged in from the base is the base's, not the branch's. It needs the history
from the merge base of the base and `HEAD` to `HEAD`: a shallow checkout that does not reach it is an error naming
`fetch-depth: 0`. Then:

- **The required changes**: every file that differs between the merge base and `HEAD`,
  committed only, under the project root, with `.invar/` left out: added, changed, deleted,
  and both names of a rename. Each one a pattern matches is a required change, named with
  the first pattern that matches it.
- **A closed cycle**: a Plan `.invar/plans/<TICKET>-<slug>/spec.md` that is absent at
  `HEAD`, that some commit of the branch deleted, and whose text at some commit of the
  branch is an **approval that holds**: `Status: approved`, every approval value present,
  and `Approved-checksum` the digest of that text (`plan-header.md` §5.3). The ticket is the
  Plan header's (D-16). A Plan the branch added or changed that is still at `HEAD` is an
  **open cycle**: it is named, with `/invar:done`, and does not count.
- **A skip**: a trailer `Invar-Skip: <reason>` on **any commit of the branch**, with a
  reason that is not empty once trimmed. git matches the key without regard to case. A
  trailer with no reason is named, and does not count (D-15). **When `approval.signed` is
  `true` at the base**, a skip counts only with an `Invar-Skip-Signature` beside it that
  verifies against the base's `.invar/approvers` over the branch's required changes as they
  are (`approval-signature.md` §6.5); a trailer without one, or with one that does not
  verify, is named with the reason and a note, and does not count. The developer makes a
  signed skip with `invar cycle skip --reason <reason>`.

- **A covered commit**: a commit of the branch is **covered by ticket T** when, at its first
  parent, T's Plan is there and its approval holds there, and T is a closed cycle of the
  branch (D-17). A root commit is covered by nothing.
- **A covered required change**: every commit of the branch that touched its path is covered
  by some ticket. A rename touches both names, and each name that is a required change is
  judged on its own. git's default history simplification applies, so a merge that only
  brought in a change made elsewhere did not touch the path.

The branch **passes** when there is no required change, or every required change is
covered, or there is at least one skip. One pull request may close several tickets, and each
covers the commits made while its Plan was approved. Otherwise it **fails**, non-zero, with
every required change that is not covered, its pattern and the commits that touched it
outside a cycle (each its short name and subject) on stderr, and the two ways out: a change
made while a Plan is approved and closed with `/invar:done`, or a trailer the developer
writes.

The output on stdout always says what was decided on: the base and the merge base, the
patterns, each required change with `covered by <TICKET>, …` or `not covered: <sha>
<subject>, …`, the closed cycles with the commit that deleted each Plan,
the open cycles, the skips with their commits and reasons, and the note on a changed list.
Its last line is one of `cycle check: off: <why>`, `cycle check: passed: <why>` and
`cycle check: failed`. It writes nothing, and it is not a developer-only command.

**Who writes the trailer.** A skip is a person's decision. `plan guard` denies an agent's
Bash command line that runs `git commit` and holds the key `Invar-Skip`, in any case
(`-m`, `--trailer`, a here-document), and tells the agent to ask the developer. That is a
scan of words, like the rest of the guard: a message written to a file and given with `-F`
gets past it. It makes a skip visible in CI and owned in review, not proven to be a
person's. With `approval.signed` on at the base, the signature is what proves it, and the
guard is a convenience; `invar cycle skip`, which signs, is a developer-only command the guard
denies an agent.

**`invar cycle required <path>...`** prints `<path>: required (<pattern>)` for each path a
pattern of the working tree's list matches, then `cycle: required` or `cycle: not
required`, and exits 0.

### 3.9 Weakening the checks

Some keys decide whether the Plans, the locked tests and the required paths are checked at
all. Changing them in one direction switches a check off, and an agent with an edit tool
could do that with one edit (#157). **Weakening** is this closed list, and nothing else
(D-18). Values are compared as read, with their defaults, so removing a key whose default is
the stronger value weakens nothing:

| A change from the base to the branch | Why it weakens |
|---|---|
| The `acceptance:` section removed | `acceptance verify` then warns and exits 0, and `plan check` and `done` no longer look at any lock (`acceptance-lock.md` D-21) |
| `acceptance.dir` changed | The locked files at the old path are no longer looked at |
| `acceptance.run` changed | `lock` and `acceptance run` would run something else, which could pass anything |
| `acceptance.required` from `true` to `false` | New tickets are approved without acceptance tests by default |
| A value added to `acceptance.fakes_allowed` | The test-writer may fake one more thing, so the locked tests check less of the real code (D-21) |
| `approval.signed` from `true` to `false` | Approvals are no longer signed, so an approval written by an agent looks like a person's |
| A pattern removed from `cycle.required_paths`, the key or the section with it | Changes to those paths no longer need a cycle; `cycle check` reads the base's list, and this keeps the change from landing quietly |
| `review.offer` from `true` to `false` | The main session stops offering the review before a pull request |
| `done.pr_body` from `file` or `print` to `off` | No PR description is rendered, and after `invar done` deletes the Plan it is the one place the approved Plan stays readable (D-31) |

Adding a key or a pattern, or changing a value the other way, is never weakening, and every
key not in the list stays free to change. `done.pr_body` between `file` and `print`, and from
`off` to either, is free. `review.test_paths` is not on the list (D-22), and
neither is the `tests` section (D-29). `git.base_branch` is not on the list, since no CI
command reads it (§3.3.1); `config check` notes a change of it all the same. A whole `invar.yaml` removed is every weakening its
keys allow. A change of `dir` or `run` is any change of its text, even one that names the
same thing (`./tests/Acceptance`). A value of `fakes_allowed` is compared as text, so
`HTTP` in place of `http` is a value added; removing a value, or reordering them, is not.

**The boundary is CI.** `invar config check [--base <ref>]` reads `invar.yaml` at the base
and at `HEAD`, with the base found by §3.3.1, as `cycle check` reads it (§3.8), and lists every weakening with its
value at both. It passes with none. It passes a weakening when any commit of the branch
(`<base>..HEAD`) has an **`Invar-Config: <reason>`** trailer with a reason that is not empty
once trimmed, read as `Invar-Skip` is (D-15), and prints each reason and its commit. **When
`approval.signed` is `true` at the base**, the trailer counts only with an
`Invar-Config-Signature` beside it that verifies against the base's `.invar/approvers` over
`invar.yaml` at the base and at `HEAD` (`approval-signature.md` §6.5); otherwise it is named
with a note and does not count. The developer makes one with `invar config accept --reason
<reason>`.
Otherwise it fails, non-zero, naming each weakening and the way out: `git commit --amend
--trailer "Invar-Config: <reason>"`. No `invar.yaml` at the base: the check is off, and
exits 0. One at the base or at `HEAD` that is not a valid config: an error. A shallow
checkout that does not reach the merge base: the error of §3.8. Its last line is one of
`config check: off: <why>`, `config check: passed: <why>` and `config check: failed`. It
writes nothing, and it is not a developer-only command.

**The guard is a convenience** (D-19). `plan guard` denies a `Write` or `Edit` of the
project's `invar.yaml` when the file it would leave weakens the one there now, and names
each weakened key; it allows the call whenever it cannot tell, or either side is not a valid
config, because CI refuses what it lets through. An `invar.yaml` that is not the project's
own, such as one in a subdirectory with no project of its own, is not judged. It denies an
agent's `git commit` that writes the `Invar-Config` key, as it does `Invar-Skip`: a scan of
words, which a message given with `-F` gets past. With `approval.signed` on at the base, the
signature binds the trailer to the developer's key, as for a skip.

### 3.10 `review.test_paths`

Read by `invar review-input`, from the working tree, as the protocol skill reads
`review.offer`. It says which of the files a branch changes are **tests**, so that the review
judges every test the coder added, changed or deleted, not only the locked ones (#185).

```yaml
review:
  test_paths:
    - "tests/"
    - "src/**/*Test.php"
```

**The value** is a list of patterns with the rules of §3.8: the same errors, each reported
with the others, a single string refused as there, and the same matching. Absent, empty, or
an empty list, and no file is picked out: there is **no default**, because which directories
hold tests depends on the framework, and the core knows none.

**What `review-input` prints.** After the diff of the branch, one more section, always:

```
=== Tests changed on the branch against <base> — the files review.test_paths matches; .invar/ left out ===

<the list>

<the diffs>

=== end of tests changed on the branch ===
```

- **The files** are those the branch adds, changes, deletes or renames between the merge
  base and `HEAD`, committed only, `.invar/` left out, as for the diff of the branch,
  whose path relative to the project root a pattern matches. A rename is one file, and
  matches when either of its names does.
- **The list**, one line per file, sorted by path (a rename by its new name):
  `<status>  <path>`, the status one of `added`, `modified`, `deleted` and `renamed`, and a
  rename's path written `<old> → <new>`. A change of a file's type is `modified`. After the
  path, each that applies, in this order:
  - ` — binary`: git shows no lines of it;
  - ` — locked for <TICKET>, the ticket reviewed: judged under the locked tests, not here`:
    the file's lock line, read at `HEAD` (at the merge base for a deleted file), names the
    ticket reviewed and records a digest (D-23);
  - ` — locked for <OTHER>`: it names another ticket and records a digest (D-24).

  A lock line is looked for only when the `acceptance` section is present, and only in
  files under `acceptance.dir`; a pending line, or one that cannot be read, marks nothing.
- **The diffs**: one patch of every listed file but those locked for the ticket reviewed,
  made as the diff of the branch is. When it is longer than its budget, the same 40,000
  characters as the diff of the branch's but counted apart from it (D-25), it is left
  out: each line of the list then starts with `+<added> -<deleted>  ` (`binary  ` for a
  binary file), and the list is followed by a blank line and `The diffs are <n> characters,
  over the budget of <budget>, so they are not included: read the files you need from the
  repository.` When every listed file is locked for the ticket reviewed, there are no
  diffs, and the list is all the section holds.
- **No file matches:** the section holds the one line `No file matching review.test_paths
  changed on this branch.`
- **No `test_paths`:** the section holds the one line `review.test_paths is not set in
  invar.yaml, so no file is picked out as a test: take the test files from the diff of the
  branch, and say which ones you took.`

Nothing from `.invar/` is ever in the section, the decision log included. The diff of the
branch is unchanged: test files stay in it too (D-25).

**What the reviewer does with it** is the plugin's (`plugin/agents/reviewer.md`); the
verdicts it gives each test are fixed here only so that every reader means the same by
them (D-26). For each test the section shows — a test function or method, or a deleted
file — one of:

- **`strengthened`** — it checks more of what the Plan states than before: a criterion, a
  case, an invariant;
- **`neutral`** — what it checks is unchanged, or the Plan states nothing about it;
- **`weakened`** — it checks less than before, or less than, or the opposite of, what the
  Plan states: an assertion removed or loosened, an expected value changed to match the
  code, a case of a test that still exists deleted (a dataset or data-provider row), a test
  skipped;
- **`removed`** — the whole test no longer exists: a test function or method deleted, or a
  deleted file.

An **added** test has no before: it is judged against the Plan alone. A test of another
ticket's locked file, changed as the Plan's `## Acceptance tests to change` declares, is
judged here, with one more question: does it still hold the invariants it held before. The
review stays advisory: nothing here blocks closing the cycle (L-7).

### 3.11 The `tests` section

*New in 2.13.0.* Read in a **test repository**: a repository of end-to-end tests, separate
from the application repository whose Plans it tests. A test plan there
(`test-plan.md`) gives each test case a `type`, an `area`, a `level` and a `run` place, and
this section holds the closed list of each, and the directory new tests go in.

```yaml
tests:
  dir: tests                          # required
  types: [ui, api]                    # required
  areas: [orders, checkout, account]  # required
  levels: [smoke, regression]         # required
  run: [ci, nightly]                  # required
```

**Absent means the previous behavior.** The `invar test-plan` commands (#230) refuse, and
the message names the section and shows the minimal form to add. Nothing else reads the
section, and every other command behaves as before. A section in which every key is empty
is the same as an absent one (D-3).

**Every key is required** when the section is present (D-28). A present section with one of
them missing, or empty, is unusable (below), and the problem names the key.

**A section that breaks these rules is unusable, never invalid** (D-30). It does not make
`invar.yaml` invalid: the file loads, every other key is read, and every command but the
test-plan commands goes on, with one warning per problem on stderr:

```
warning: invar.yaml: the `tests` section cannot be used: `tests.levels` is required: the closed list of values a test plan may use, such as `[smoke, regression]`; the test-plan commands refuse until it is fixed (invar-yaml.md §3.11)
```

The test-plan commands refuse, naming every problem. Whatever YAML the section holds is
read this way: a string, a list or a number where the mapping should be, a number or a
boolean where a string should be. What breaks §2 is still an error of the whole file, inside
the section as anywhere: a YAML syntax error, a duplicated key. Unknown keys under `tests`
are warnings, as in every section (§6), and leave the section usable.

**`dir`** has the rules of `acceptance.dir` (§3.6): relative to the project root, not empty,
not absolute, with no `..` segment and no trailing separator. Whether the directory exists
is not checked here. A test plan's `test` path need not be under it (`test-plan.md` D-6).

**`types`, `areas`, `levels` and `run`** are each a **closed list** of values:

- a list with at least one element; a string is an error with its own message saying to
  write a list, as for `cycle.required_paths` (§3.8);
- each value matches `^[A-Za-z0-9][A-Za-z0-9._-]*$`: it starts with a letter or a digit,
  and holds only letters, digits, `.`, `_` and `-`. A value is read from a cell of a
  test plan's table, so it can hold no `|`, comma or whitespace;
- no value appears twice in one list, compared exactly. Values are case-sensitive: `UI`
  and `ui` are two values, and a test plan's `ui` matches only `ui`.

The same value may stand in two lists: a `smoke` level and a `smoke` run place are
unrelated.

**The closed lists are what `invar` checks; the rules for using them stay prose.** A
project's own conventions, such as a `TAGGING.md` that says which tests are `smoke` or how
an area maps to directories, are for the agents and the people who write test plans and
tests to read. The core reads no such file, and checks a test plan's values only against
these lists (D-28).

The section is read wherever `invar.yaml` is, so an application repository may hold it too;
it has no effect there until a test plan is written in it.

### 3.12 `done.pr_body`

*New in 2.14.0.* Read by `invar pr-body <TICKET> --as-configured`, which the protocol skill
runs before `invar done`, while the Plan still exists. After `invar done` deletes the Plan, the PR
description `invar pr-body` renders is the one place the approved Plan stays readable
(outside the branch's history). Some teams write their own descriptions, or want it only on
screen:

| Value | `invar pr-body <TICKET> --as-configured` |
|---|---|
| `file` (the default) | Writes `.invar/out/<TICKET>-pr.md`, as `--out .invar/out/<TICKET>-pr.md` would, and prints its path |
| `print` | Prints the description on stdout and writes nothing. A description longer than 25,000 characters is refused, exit 1, with one line naming its length and the command that writes it to a file; nothing of it is printed (D-32) |
| `off` | Renders nothing, and prints one line saying so, exit 0 |

Absent, empty or `~`, it is `file`: the behavior before the key existed. Valid values are
exactly `file`, `print` and `off`, lower case. `off` needs no quotes: under §4 it is a
string, never a boolean, and `"off"` is the same value. Any other value, `Off`, `false` or
`none` included, is a **warning** naming it, and the key reads as `file` (D-33).

The key changes only what `--as-configured` does. `invar pr-body` without the flag does
what its flags say, whatever the key. `file` or `print` to `off` is a weakening (§3.9, D-31).

## 4. Value rules

These apply to every key in §3.

- **Booleans are `true` or `false`.** YAML 1.2 also accepts `True`, `TRUE`,
  `False` and `FALSE`. `yes`, `no`, `on`, `off`, `y`, `n`, `1` and `0` are
  **errors**, never booleans (D-6).
- **Integers** follow YAML 1.2. Write them in decimal (`9000`).
- **Strings that YAML would read as something else must be quoted.** A branch
  named `1.10` is written `base_branch: "1.10"`; unquoted, YAML reads it as the
  number `1.1`. A plain value that resolves to a number, a boolean or null
  where a string is expected is an error (D-7).
- **A key with an empty value is the same as an absent key.** `offer:` with
  nothing after it under `review`, and `offer: ~`, both mean the default (D-3).
- **Quoted booleans and integers are not part of this contract.** Write
  `true`, not `"true"`; `9000`, not `"9000"`. A reader may accept the quoted
  form or reject it. The core currently accepts it, because its YAML library
  does; another implementation is free not to, and a config relying on it is
  not portable.

## 5. §6 keys this version ignores

These keys are described in §6 of the design document and belong to later
milestones. Version 1.0.0 **ignores them silently**: no warning, and no
validation of their values, which may be any YAML at all. A config written for
a later milestone therefore reads cleanly here (D-2).

| Key | Arrives with |
|---|---|
| `language` | Language adapters (§14.2) |
| `framework` | Framework context (§5b) |
| `infrastructure` (and everything under it) | Framework context (§5b) |
| `pipeline` (and everything under it) | Nothing planned: it served the retired `.feature` workflow (§5.1) |
| `context.sync_on_plan` | `invar context sync` (§5b) |
| `context.business_context_ref` | Business context by reference (§5, post-MVP) |
| `lint` (and everything under it) | Lint (§6, L-3) |
| `exclude` | Lint (§6) |

Note that `context` is a section M1 reads: `context.binding_limit` is read,
and the two keys above are ignored beside it.

### 5.1 Retired keys

A retired key was read by an earlier version and is no longer. It is ignored
silently, with everything under it and whatever its value, like a key of a later
milestone: a file that was valid stays valid, and no command warns about it.

| Key | Retired in | Why |
|---|---|---|
| `scenarios` | 2.11.0 | It chose a `.feature` workflow that was never built. Every config `invar init` wrote before 2.11.0 holds `scenarios: false`; it can be deleted |

## 6. Unknown keys

A key that is neither read (§3) nor ignored (§5) is **unknown**. An unknown key
produces a **warning and never a failure**: a config written by a newer
version of `invar` must not break an older one.

- The warning names the key by its full dotted path (`review.ofer`,
  `senarios`), so a typo is easy to find.
- Unknown keys are reported at the top level and inside the eight sections
  this version reads. Keys inside an ignored subtree (`lint.rules.…`) are never reported;
  that subtree belongs to a later milestone as a whole.
- The value of an unknown key is not validated. It may be any YAML.

The warning is what makes a typo visible. Without it, `revew: {offer: false}` would be
silently ignored and the team would believe it had turned the review off.

## 7. Errors

Each of these is a distinct failure, so a caller can tell them apart:

| Failure | When | The message says |
|---|---|---|
| **Missing** | No `invar.yaml` in the project root | The path it looked for, and that `invar init` creates it |
| **Unreadable** | The file exists but cannot be read (permissions, a directory of that name) | The path and the operating system's reason |
| **Invalid** | Not UTF-8, not valid YAML, not a mapping, a duplicated key, a value outside §3 and §4, an `acceptance` section that breaks §3.6, a `cycle.required_paths` that breaks §3.8, a `review.test_paths` that breaks §3.10 | The path, the line and column where YAML reports one, and what is wrong |

A `tests` section that breaks §3.11 is not among them: the file loads, with a warning
per problem, and only the test-plan commands refuse (§3.11, D-30). Neither is a
`done.pr_body` that is not `file`, `print` or `off`: a warning, and the key reads as `file`
(§3.12, D-33).

An invalid file reports every problem with a known key's value in one message
where it can. A YAML syntax error stops reading at the first one, because what
follows it cannot be trusted.

## 8. Decisions and their reasons

**D-1 — A real YAML parser, not a hand-written flat reader.** M1 reads only
four keys, which makes a line-oriented reader look sufficient. It is not,
because M1 must also *skip* everything else a valid config may contain: the
nested `lint.rules` maps of §6, lists, flow mappings (`{enabled: true}`),
anchors, and block scalars. A block scalar is the dangerous case:

```yaml
notes: |
  done:
    commit: true
```

A flat reader sees `commit: true` and commits; a YAML parser sees a
string value of `notes`. Skipping arbitrary YAML correctly *is* parsing YAML.
The Plan header is the opposite case (M1-6): written by the tool, flat by
specification, and required to round-trip byte for byte — which a YAML library
cannot do, and a line-oriented parser can.

*Implementation note, not part of the contract:* the core uses `serde-saphyr`
(pure Rust, no `unsafe`, YAML 1.2), with strict booleans and duplicate keys as
errors. `serde_yaml` is deprecated, and its best-known fork `serde_yml` is
flagged unsound and unmaintained (RUSTSEC-2025-0068). Any reader satisfying
§2–§7 is conforming.

**D-2 — Keys from later milestones are ignored silently; unknown keys warn.**
Two different situations that look alike. A §6 key such as `lint` is known to
be meaningful later, and warning about it on every command — including the
`SessionStart` hook, which runs in every session — would teach the team to
ignore warnings. A key nobody has defined is most likely a typo, and the
warning is the only thing that makes it visible. Neither fails.

**D-3 — An empty value means absent.** In YAML, `key:` with nothing after it is
null. Treating null as its own state would add a third meaning to every key —
set, unset, and explicitly empty — that no key here needs. For the Plan header
the opposite rule applies, because there the empty value is meaningful
(`plan-header.md` D-3); here it is not.

**D-4 — `scenarios` is retired and ignored, not refused (2.11.0).** Until
2.11.0 the reader accepted `scenarios: true` and every command refused it, because
the `.feature` workflow it chose did not exist. That workflow is not coming: the
test-writer writes acceptance tests in the project's own framework. Every config
`invar init` wrote holds `scenarios: false`, so refusing or warning about the key
would make every existing project noisy for a value that never meant anything
but the one Plan shape. It is ignored silently instead (§5.1).

**D-5 — `context.binding_limit` is capped at 10,000.** The cap is Claude Code's
hook output limit (§3.4), not a preference. If Claude Code changes that limit,
this bound changes with it — in a versioned change to this contract.

**D-6 — Strict booleans.** YAML 1.1 reads `no`, `off` and `n` as `false`; YAML
1.2 reads them as strings. The same file would mean different things to
different readers, and to a team member who knows only one of the two
specifications. Rejecting the ambiguous forms is the only rule every reader
can implement identically.

**D-7 — Strings that resolve to another type must be quoted.** Some YAML
libraries let the expected Rust type decide, so an unquoted `1.10` stays
`"1.10"`; others, including Python's, produce the number `1.1`. Requiring
quotes is what makes the value mean the same thing to every reader.

**D-8 — `review.offer` defaults to `true`** (2.0.0). Since DESIGN v3.1 the coder
reads `AI_CONTEXT.md` and nothing of `BUSINESS_CONTEXT.md`: business rules reach
it only as the approved Plan states them (§5c). An invariant the planner did
not carry into the Plan is then invisible to the coder, and the review — which
checks the branch against the business rules — is the one place that can catch
it before the PR (§13c). A safety net that has to be switched on is one most
teams never switch on. The review stays advisory: the default changes what is
*offered*, never what *blocks* (L-7), and a team that does not want the offer
writes `offer: false`.

This is the one place the contract's own compatibility rule — *an absent key
means the previous behavior* — is broken on purpose, which is why the version is
a major one (§11).

**D-9 — `done.commit` is a project setting, and defaults to `false`** (2.1.0).
By the time `invar done` runs, the code is committed and reviewed, and the
Plan's deletion should be the last commit of the PR, alone. Typing
`--commit "…"` at the end of every cycle is a step with no decision in it, so a
project can make it once, here. The default stays `false` because invar makes
no commit unless asked (§12 of the design document), and an absent key must
mean the previous behavior. The message is configurable because many projects
run a commit-message hook (Conventional Commits and the like) that would refuse
the default; `invar done` never bypasses it, so the project chooses a message
its own hook accepts. *Since 2.15.0 the default is not `false` for `/invar:done`*
(D-34); the rest holds.

**D-10 — `acceptance.required` defaults to `true` when the section is present**
(2.2.0). A team that writes down a directory and a test command has asked for
acceptance tests, so it gets them by default, and a ticket that needs none is a
decision someone makes at approval with `--no-acceptance`. Skipping is the weaker
guarantee, so skipping is what has to be asked for (A-6). This does not break the
rule that an absent key means the previous behavior: an absent *section* still does,
and a config with the section did not exist before this version.

**D-11 — `acceptance.run` is a list, and runs without a shell** (2.2.0). A string form
would make the core define shell splitting and quoting, which is a language of its
own that every reimplementation would have to match. Handing the string to a shell
would make the command depend on the platform, and on which shell it finds. A list
needs neither: each element is one argument, exactly as written. A project that does
need a shell says so: `["sh", "-c", …]`, or a script of its own.

Each placeholder is a whole element for the same reason. `{files}` becomes any number
of arguments, which has no meaning inside a longer one, and keeping `{report}` to the
same rule means the core never rewrites text inside an argument.

**D-12 — `invar init` writes the `acceptance` section commented out** (2.2.0; superseded
by D-27 in 2.12.0). `run`
and `dir` depend on the project, and the core must not guess them (A-2). An active
section with a wrong command would stop the first cycle at the test-writer, on a
project that has not chosen acceptance tests at all. Commented out, the section is one
edit away, and a project that does nothing keeps the behavior of an absent section.

**D-13 — Signing is opt-in** (2.3.0). A signature needs a key set up for SSH
signing, and, to be worth more than the checksum, one that asks a person on each
use (`approval-signature.md` §7). A project that has neither keeps working as
before, and turns it on once it has.

**D-14 — The required paths are opt-in, and read from the base** (2.4.0). Which paths need a
Plan is the team's decision: Invar can recommend models, policies and migrations, and only the
team knows its code. Absent, nothing changes, so every project keeps the behavior it had. The
list is read from the base because the branch is what is checked: a list read from the branch
could be emptied by the branch, and the check would pass a change it exists to catch.

**D-15 — A skip is a commit trailer, and one anywhere on the branch is enough** (2.4.0). The
main session may still skip the cycle for trivial work (L-9); what changes is that a skip on a
required path is visible in CI and has to be explained. A trailer, because it is part of the
commit message, and survives `git rebase --signoff` and every other rewrite that keeps
messages, where a commit signature is dropped by any rebase (`plugin/NOTES.md` §19). One
trailer on any commit, and not on every commit that touches a required path, because the pull
request is what is reviewed: one reason a reviewer reads covers the branch, and asking for it
on every commit would only teach people to paste it. That it is a person's is not proven here:
the guard is a scan, and a signed statement for a skip belongs with #154.

**D-16 — A closed cycle is read from the history, not from the branch name** (2.4.0). A branch
name is the developer's text and proves nothing. The commits do: a Plan whose approval holds in
one of them, deleted in a later one, is what `plan approve` and `invar done` leave behind. The
approval must hold in that text, and not only say `Status: approved`, so that a header typed by
hand is not a cycle. Whose approval it was is #154's to check.

**D-17 — A change is covered by the cycle whose approved Plan was at its parent** (2.4.0).
One closed cycle anywhere on a branch covering every change on it would pass a Plan about
documentation followed, after `done`, by a change to a model with no Plan at all. Which paths
a Plan is about is in its `## Scope`, and Scope is prose: matching it would be a guess. The
history answers instead, without reading it: the work of a cycle is made while its Plan is
approved, so a commit is the cycle's when the Plan is approved at the commit's parent. That
covers the coder's commits and the deletion by `done`, and not a commit made before the
approval or after the deletion. The parent, and not the commit, because the commit that
deletes the Plan is the cycle's and has no Plan of its own, and the commit that approves a
Plan was made before it was approved. A `failed` reset and a later approval need no rule of
their own: a commit is covered only while some approval holds. The rule is deterministic and
reads only what `plan approve` and `invar done` write.

**D-18 — Weakening is a closed list** (2.5.0). Which keys switch a check off is a fact about
the checks, and the same list has to be used by the guard and by CI, so it is stated once,
here. A list that grew by judgement ("anything that looks like a relaxation") could not be
checked by a program and would block ordinary edits; keys outside it, such as
`context.binding_limit` or `done.commit`, change what a command does and not whether
something is checked. Comparing values with their defaults keeps removing a key that only
restated its default from being reported.

**D-19 — CI is the boundary, the guard a convenience, and a trailer the way out** (2.5.0).
The guard sees only the edit tools: a shell, or a branch rewritten elsewhere, never reaches
it. CI compares what will be merged with what is there, with its own binary, which the agent
cannot change. A weakening is sometimes right (a suite moved, a key dropped for a while), so
it is not forbidden: it needs a reason a person wrote, which the pull request shows. The
trailer, and not a signed commit, for the reason of D-15: it survives `git rebase
--signoff`.

**D-20 — A branch does not choose its base** (2.6.0). A check compares the branch with what it
will be merged into. When the base came from `git.base_branch` in the branch's own
`invar.yaml`, one commit could set it to the branch itself: the merge base was `HEAD`, nothing
had changed, and `config check`, `cycle check` and the branch rule of `acceptance verify` all
passed a branch that stopped signing, changed a required path and deleted another ticket's
locked test (#165). The approvers list has the same answer for the same reason: it is read from
the base, never the branch (`approval-signature.md` §6.1, D-3). So the CI commands take the base
from their command line, where the CI configuration, not the branch, sets it, or from the
remote, and only note the key. Putting `git.base_branch` on the weakening list instead would
still let the branch name the base the list is read from. The local commands keep the key:
there the developer runs them, and a wrong base costs them a wrong answer, not a check.

**D-21 — Allowing a fake is weakening** (2.9.0). A locked test that fakes the mail or the
queue does not check that the code sends the mail or queues the job. Each value added to
`fakes_allowed` takes a part of the system out of what the tests can catch, and one edit
does it, as one edit of `acceptance.dir` did (#157). Removing a value fakes less, so it is
strengthening. The core still does not interpret the values; it only compares them, so a
spelling it cannot know is another value (#172).

**D-22 — `review.test_paths` is not weakening** (2.10.0). It changes what the advisory review
is shown, never what a command checks or refuses: no gate, lock or CI command reads it. A
branch that empties it gets a review that says it was not told which files are tests and
takes them from the diff itself, naming them. Putting it on the list of §3.9 would make
every change of a glob a CI failure that protects nothing. It is read from the working tree
for the same reason: the review is the developer's, run on their branch.

**D-23 — The ticket's own locked files are listed, and not judged twice** (2.10.0). They are
judged under the locked tests, against the criterion, case or transition they name, by a
rule written for them. A second verdict here, against the same Plan in looser words, could
only disagree with the first. They are listed so that the section is a complete account of
the test files the branch touched, and their diff is left out because the diff of the branch
already holds it.

**D-24 — Another ticket's locked file is judged here, and marked** (2.10.0). It changes only
through the Plan's `## Acceptance tests to change`, so the question about it is not whether
it asserts this ticket's criteria but whether it still holds what it held for its own: the
invariants above all. The mark is read from its lock line, a fact on disk, so that which
question the reviewer asks is not a guess from a file name.

**D-25 — Tests have a budget of their own, and stay in the diff of the branch** (2.10.0). A
large change of code would otherwise push the tests out of the review input, and tests are
where the cheapest way to make a branch green lives: loosening them. The diff of the branch
keeps them, because the criteria and Scope are judged on the whole change; taking them out
would change what every earlier check is shown. The section repeats their diffs, so it
stands on its own, and comes last, after the diff it adds to.

**D-26 — `removed` is a whole test, `weakened` everything less, and an added test is judged
against the Plan** (2.10.0). A deleted test function or file leaves nothing to read, so it
has its own word; a case deleted from a test that still runs is a loosening of that test,
like any other. An added test has no earlier version to compare with, so it is compared
with what the Plan states: a new test that asserts the opposite of a criterion is as weak
as an old one changed to.

**D-27 — `invar init` writes the `acceptance` section active, from the developer's
answer** (2.12.0; supersedes D-12). Locked acceptance tests are one of Invar's guarantees,
and with the section commented out a new project never met them. D-12 kept it off so that a
wrong command could not stop a project that had never chosen acceptance tests. That risk is
gone once the choice is explicit: `invar init` refuses to create `invar.yaml` until the
developer either gives the command (`--acceptance-run`, with `--acceptance-dir`) or declines
(`--no-acceptance`). The values are checked by the same rules as §3.6 before anything is
written, so a section init writes is always valid. The core still guesses no command and no
directory (A-2), and init still runs nothing. The meaning of an absent section does not
change: the default comes from what init writes, not from how a missing section is read.

**D-28 — The `tests` section is closed lists, every key required, and nothing more**
(2.13.0). A test plan is as checkable as the Plan only if its values are: a `type` that
could be anything would let `ui`, `UI` and `e2e-ui` mean one thing, and no command could
say a test plan is complete. So the values come from lists the team writes once, and a
value off the list is refused. Every key is required because a section with a list missing
would leave a column of every test plan unchecked, and a default list would be a guess the
core cannot make, as for `acceptance.run` (A-2). How a team decides which value a test
gets is judgement, and stays prose in the team's own files, which the agents read.

**D-29 — The `tests` section is not on the weakening list** (2.13.0). §3.9 lists the changes
that switch a check off. Removing the section does not: the test-plan commands then refuse
(§3.11), so it fails closed. Adding a value to a list widens what a test plan may say, not
what is checked, and every row is still checked against the list and the source Plan
(`test-plan.md` §8). Changing `dir` moves where new tests go, which no check depends on.

**D-30 — An unusable `tests` section is a warning, not an invalid file** (2.13.0). Until
2.13.0 `tests` was an unknown key: a warning, and its value never validated, so a file
holding any `tests` value was valid. From Invar 1.0 a valid file may not become invalid
([the rule](README.md#stability-from-invar-10)), and an invalid `invar.yaml` stops every
command and hook, in an application repository too, where nothing uses the section. So a
section that breaks §3.11 leaves the file valid and reads as unusable: every command warns,
naming each problem, and the test-plan commands, the only ones that need it, refuse. It
fails closed where it matters, and nowhere else. Only §3.11's rules are relaxed this way;
§2 holds for the whole document, as it always did.

**D-31 — `done.pr_body: off` is a weakening** (2.14.0). By the precedent of `review.offer`,
which is on the list because the main session stops offering something, `off` stops
producing the only readable record of the approved Plan after `invar done`. An agent with an
edit tool could switch it off in passing, and a team that chose `file` would lose its
descriptions without seeing why. So `file` or `print` to `off` goes through `config check`
and `invar config accept` like the rest of §3.9. `file` and `print` both give the developer
the description, so a change between them is free; removing the key reads as `file`, so it
weakens nothing.

**D-32 — `print` is bounded, and never shorter** (2.14.0). The protocol skill runs `invar
pr-body` through Claude Code's Bash tool, which shows a successful command's output inline up
to about 30,000 characters by default and, past that, a file path and a preview of the
start; the limit is a setting of the developer's (`BASH_MAX_OUTPUT_LENGTH`,
`bashOutputMaxChars`), which invar cannot read. A description cut there would look whole.
So `print` prints at most 25,000 characters, a margin under the default for the warnings
`pr-body` writes on stderr, and refuses a longer one with a line that names its length and
`invar pr-body <TICKET> --out .invar/out/<TICKET>-pr.md`. It never prints a part, and never
switches to a file on its own: the developer chose not to have one.

**D-33 — An invalid `done.pr_body` is a warning, not an invalid file** (2.14.0). Until 2.14.0
`done.pr_body` was an unknown key: a warning, its value never read, so a file holding any
value there was valid, and from Invar 1.0 a valid file may not become invalid ([the
rule](README.md#stability-from-invar-10)). So a value other than `file`, `print` and `off`
is a warning naming it, and the key reads as `file`, its default: the description is still
rendered, which is the safe side of D-31.

**D-34 — An absent `done.commit` commits through `/invar:done`** (2.15.0). This is an
exception to *an absent key means the previous behavior*: `/invar:done` only staged until
2.15.0. There is no decision left in that commit. The code is committed and reviewed, the
developer has just closed the cycle themselves, and the message is the project's; a setting
that has to be found and written in every project left most developers to write the message
and commit by hand (#280). D-9 kept the default `false` so that invar makes no commit
nobody asked for; running `/invar:done` is asking to close the cycle in the pull request.

The exception is limited to the slash command, which a person runs and whose output they
read. `invar done` in a terminal, a script or CI does what it did, because a workflow that
commits the staged deletion in its next step would fail on a commit it did not expect. No
key, value or valid file changes, and `done.commit: false` gives the previous behavior back.
It is not a precedent for `approval.commit`, whose default stays `false`: another absent key
that should change its meaning needs a decision of its own.

What the commit could fail on is therefore looked at before the Plan is deleted, and what
nobody asked for does not refuse: outside a git repository row 5 warns, where `-c`,
`--commit` and `done.commit: true` refuse. A detached `HEAD` is the other way round: a
commit someone asked for is made, and row 5 refuses, because a commit on no branch is
easily lost and is not what closing the cycle in the pull request means.

## 9. Open questions

**OQ-1 — JSON Schema.** `contracts/README.md` lists a JSON Schema for
`invar.yaml` under `schemas/`. It would give editors completion and validation
for free. Not needed by any M1 reader; write it when the key set grows beyond
four, or when an editor integration asks for it.

## 10. Examples

The examples are executable: the core's tests read each block below by its
marker comment and check the documented result.

### 10.1 Valid — a project

<!-- example: valid-project -->
```yaml
# invar.yaml — written by `invar init`, then adjusted by the team

review:
  offer: true

git:
  base_branch: develop

context:
  binding_limit: 8000

done:
  commit: true
  commit_message: "chore: remove the Plan of {ticket}"
```

Reads as: the review is offered, `develop` is the base branch,
binding context may be at most 8,000 characters, and `invar done` commits the
Plan's deletion as `chore: remove the Plan of SHOP-214`. There are no acceptance
tests. No warnings.

### 10.2 Valid — empty

<!-- example: valid-empty -->
```yaml
# Nothing set yet: every key takes its default.
```

Reads as: `review.offer: true` (D-8), base branch
detected, `binding_limit: 9000`, `done.commit` absent (`/invar:done` commits, `invar done`
in a terminal or CI does not, §3.5), no `acceptance` section.

### 10.3 Valid — written for a later milestone

<!-- example: valid-later-milestone -->
```yaml
language: python
framework: fastapi

infrastructure:
  database: postgresql
  cache: redis

pipeline:
  require_confirmation: true
  test_framework: pytest-bdd
  tests_dir: tests

scenarios: false

context:
  sync_on_plan: true
  binding_limit: 9000

lint:
  enabled: true
  rules:
    no-bare-except: {enabled: true, severity: error}

exclude:
  - "specs/**/drafts/**"
```

Reads as the defaults plus `binding_limit: 9000`. Every other key is a §5 key,
or retired (§5.1) like `scenarios`: ignored, and **no warnings**.

### 10.4 Valid, with a warning — a typo

<!-- example: valid-typo-warns -->
```yaml
revew:
  offer: false
review:
  ofer: false
```

Reads as the defaults — the review offered — with **two warnings**, for `revew`
and `review.ofer`. This is why unknown keys warn: the file reads without error,
and without the warnings the team would believe it had turned the review off.

### 10.5 Invalid — a YAML 1.1 boolean

<!-- example: invalid-yaml11-boolean -->
```yaml
done: {commit: no}
```

**Why:** `no` is `false` under YAML 1.1 and the string `"no"` under YAML 1.2
(D-6). Reported as an invalid boolean on line 1, with the hint that only `true`
and `false` are accepted.

### 10.6 Invalid — a binding limit above the hook cap

<!-- example: invalid-binding-limit -->
```yaml
context:
  binding_limit: 12000
```

**Why:** above 10,000 characters, Claude Code moves `SessionStart` output out
of the agent's context (§3.4, D-5). A team that raised the limit to fit a
growing `BUSINESS_CONTEXT.md` would stop delivering its invariants and not
notice. The fix is to trim or split the context files, not to raise the limit.

### 10.7 Valid — a full `acceptance` section

<!-- example: valid-acceptance-full -->
```yaml
acceptance:
  required: true
  style: integration
  dir: tests/Acceptance
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]
  fakes_allowed: [http, mail, queue, notification]
```

Reads as written. No warnings.

### 10.8 Valid — a minimal `acceptance` section

<!-- example: valid-acceptance-minimal -->
```yaml
acceptance:
  dir: tests/Acceptance
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]
```

Reads as `required: true` (D-10), `style: integration` and no `fakes_allowed`.

### 10.9 Invalid — `acceptance` without `run`

<!-- example: invalid-acceptance-no-run -->
```yaml
acceptance:
  dir: tests/Acceptance
```

**Why:** a section with no command cannot run the tests it asks for.

### 10.10 Invalid — `run` without `{report}`

<!-- example: invalid-acceptance-no-report -->
```yaml
acceptance:
  dir: tests/Acceptance
  run: ["vendor/bin/pest", "{files}"]
```

**Why:** the report is where the core reads the result, so the command has to be told
where to write it.

### 10.11 Invalid — a `style` other than `integration`

<!-- example: invalid-acceptance-style -->
```yaml
acceptance:
  style: gherkin
  dir: tests/Acceptance
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]
```

**Why:** `integration` is the only style. Until 2.11.0 `gherkin` was reserved (A-7)
for a `.feature` workflow that was never built; it is now an error like any other value.

### 10.12 Invalid — a `..` in `dir`

<!-- example: invalid-acceptance-dir -->
```yaml
acceptance:
  dir: ../shared/tests
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]
```

**Why:** the tests the core runs and locks stay inside the project.

### 10.13 Valid — a signed approval, committed

<!-- example: valid-approval -->
```yaml
approval:
  signed: true
  commit: true
```

**Why:** every approval is signed, and committed as `Approve plan <TICKET>`.

### 10.14 Valid — required paths

<!-- example: valid-cycle -->
```yaml
cycle:
  required_paths:
    - "app/Models/**"
    - "app/Policies/**"
    - "database/migrations/"
    - "routes/*.php"
```

**Why:** a branch that changes a model, a policy, a migration or a route file passes `invar
cycle check` only with a closed cycle or an `Invar-Skip:` trailer.

### 10.15 Invalid — a `..` in a pattern

<!-- example: invalid-cycle-dot-dot -->
```yaml
cycle:
  required_paths: ["../shared/**"]
```

**Why:** a pattern names paths under the project root as they are.

### 10.16 Valid — test paths for the review

<!-- example: valid-review-test-paths -->
```yaml
review:
  test_paths:
    - "tests/"
    - "src/**/*Test.php"
```

**Why:** `review-input` shows the reviewer every file under `tests/`, and every
`…Test.php` under `src/`, that the branch adds, changes, deletes or renames.

### 10.17 Invalid — test paths as one string

<!-- example: invalid-review-test-paths-string -->
```yaml
review:
  test_paths: tests/
```

**Why:** the value is a list of patterns; one pattern is written `["tests/"]`.

### 10.18 Valid — a `tests` section

<!-- example: valid-tests -->
```yaml
tests:
  dir: tests
  types: [ui, api]
  areas: [orders, checkout, account]
  levels: [smoke, regression]
  run: [ci, nightly]
```

Reads as written. No warnings.

### 10.19 Valid, with a warning — `tests` without `levels`

<!-- example: unusable-tests-no-levels -->
```yaml
tests:
  dir: tests
  types: [ui, api]
  areas: [orders]
  run: [ci]
```

**Why:** every key of the section is required when it is present (§3.11, D-28): without
`levels`, no test plan's `level` could be checked. The file loads; every command warns
that the section cannot be used, and the test-plan commands refuse (D-30).

### 10.20 Valid, with a warning — a list written as one string

<!-- example: unusable-tests-string -->
```yaml
tests:
  dir: tests
  types: ui, api
  areas: [orders]
  levels: [smoke]
  run: [ci]
```

**Why:** `types` is a list; two values are written `[ui, api]`. The string is never split.
The section is unusable, as in 10.19.

### 10.21 Valid, with warnings — a value with a space, a value twice, an empty list

<!-- example: unusable-tests-values -->
```yaml
tests:
  dir: tests
  types: [ui, ui]
  areas: [orders, "order history"]
  levels: []
  run: [ci]
```

**Why:** three problems, three warnings: `ui` appears twice in `types`; `order history`
holds a space, which no cell of a test plan can match as one value; and `levels` is empty.
The section is unusable, as in 10.19.

### 10.22 Valid — the description printed, not written

<!-- example: valid-pr-body-print -->
```yaml
done:
  pr_body: print
```

`invar pr-body <TICKET> --as-configured` prints the description and writes no file.

### 10.23 Valid — the step off, unquoted and quoted

<!-- example: valid-pr-body-off -->
```yaml
done:
  pr_body: off
```

<!-- example: valid-pr-body-off-quoted -->
```yaml
done:
  pr_body: "off"
```

Both read as `off`: under §4 a plain `off` is a string, never a boolean. From `file` or
`print` at the base, either is a weakening (§3.9).

### 10.24 Valid, with a warning — a value that is not one of the three

<!-- example: warns-pr-body-value -->
```yaml
done:
  pr_body: Off
```

**Why:** values are lower case. One warning names `Off`, and the key reads as `file` (D-33):
the description is still written.

### 10.25 Valid, with a warning — a boolean

<!-- example: warns-pr-body-boolean -->
```yaml
done:
  pr_body: false
```

**Why:** `false` is a boolean, not one of the three values. One warning, and the key reads as
`file` (D-33). To turn the step off, write `off`.

## 11. Version history

**2.16.0 — `done.test_plan_commit_message` (#281).**

- §3, §3.5: a new key, the message of the commit `invar test-plan done` makes,
  `Remove test plan {ticket}` by default. `done.commit` decides for that command as it does
  for `invar done`.

**Why:** a test repository closes a test plan as an application closes a cycle, and a commit
hook of the project may refuse the default message (#281). It is a key of its own because the
two messages name different things, and one repository can hold both.

**Compatibility:** absent means the default message, for a command that did not exist before.
A value that is not one non-empty line is an error, as for `done.commit_message`; until 2.16.0
the key was unknown, and gave a warning whatever it held.

**2.15.0 — `/invar:done` commits by default, and `-c` (#280).**

- §3, §3.5: with no flag and no `done.commit`, `/invar:done` commits the Plan's deletion
  under `done.commit_message`; `invar done` in a terminal or CI still only stages. New flag
  `-c` commits under that message, also with `done.commit: false`. An absent `done.commit` is
  told apart from `false`. A run that would commit is refused during a merge, rebase,
  cherry-pick or revert, and the slash command's default on a detached `HEAD`. New D-34; D-9 and example 10.2 point at it.

**Why:** the deletion is a commit with no decision in it, and it was automatic only for a
project that had found the setting (#280).

**Compatibility:** **an exception to "an absent key means the previous behavior"** (D-34),
for the slash command only. No key, value or valid file changes. A project that wants
`/invar:done` to only stage, as before, writes `done.commit: false`. Scripts and CI that run
`invar done` see no change, except that one that commits is refused during an unfinished
merge, rebase, cherry-pick or revert, where git refused after the Plan was deleted.

**2.14.0 — `done.pr_body` (#246).**

- §3, new §3.12: `done.pr_body`, `file` (the default), `print` or `off`, read by `invar pr-body
  --as-configured`, which the protocol skill runs before `invar done`. `print` is refused above
  25,000 characters. §3.9: `file` or `print` to `off` is a weakening. §7: an invalid value is
  a warning. New D-31 to D-33, examples 10.22 to 10.25.

**Why:** some teams write their own PR descriptions, or want the description only on screen;
the skill wrote a file every time (#246).

**Compatibility:** absent means the previous behavior: `file`, the file the skill wrote
before. Every file that was valid stays valid: a `done.pr_body` key, which an earlier `invar`
reported as unknown, is now read, and a value it does not know is a warning, not an error
(D-33).


**2.13.0 — the `tests` section (#229).**

- §3, new §3.11: the `tests` section of a test repository: `dir`, and the closed lists
  `types`, `areas`, `levels` and `run` that a test plan's values come from
  (`test-plan.md` 1.0.0). Every key is required when the section is present; each list has
  at least one value, no value twice, and values of letters, digits, `.`, `_` and `-`. A
  project's own tagging rules stay prose. A section that breaks these rules is unusable,
  not invalid: every command warns, naming each problem, and only the test-plan commands
  refuse. §3.9: the section is not a weakening. §6: eight sections. §7: an unusable section
  is not an invalid file. New D-28 to D-30, examples 10.18 to 10.21.
- The core reads and validates the section (`format/config`); the commands that use it
  come with #230.

**Why:** a test plan planned from an approved Plan should be as checkable as the Plan, and
its `type`, `area`, `level` and `run` values can only be checked against lists the team
wrote down (#229).

**Compatibility:** absent means the previous behavior: no command but the test-plan
commands reads the section, and they refuse without it. Every file that was valid stays
valid, and every command but the test-plan commands behaves as before. A file with a
`tests` key, which an earlier `invar` reported as an unknown key, is now read: a section
that follows §3.11 loads with no warning, and one that does not loads with a warning per
problem instead of the unknown-key warning (D-30).

**2.12.1 — Stability rule for Invar 1.0; no rule changes (#207).**

**2.12.0 — `invar init` turns acceptance tests on (#219).**

- §3.6: `invar init` writes the section active, `required: true`, with the `run` and `dir`
  the developer gives it, or commented out with `--no-acceptance`. New D-27; D-12 is
  superseded.
- Nothing about how a file is read changes.

**Why:** locked acceptance tests are one of the guarantees that set Invar apart, and with
the section commented out a new project, and a first-time user, never saw one. D-12 kept
it off so that a wrong command could not stop a project that had not chosen acceptance
tests; now the developer chooses at init, explicitly, so that risk is gone.

**Compatibility:** existing configs are untouched, and every file reads exactly as before:
an absent section still means no acceptance tests. Only what `invar init` writes in a new
project changes, and `invar init` now refuses to create `invar.yaml` unless given
`--acceptance-run` or `--no-acceptance`.

**2.11.0 — `scenarios` retired (#202).**

- §1, §3: light mode is the only Plan shape; the `scenarios` row is gone from the
  table, and §3.1 says the key is retired. New §5.1, retired keys: `scenarios` is
  ignored silently, whatever it holds. §7: the *Scenarios not supported* failure is
  gone. D-4 rewritten.
- §3.6: `acceptance.style: gherkin` is no longer reserved; it is an invalid value like
  any other. Example 10.11 shows it so.
- §4, D-1 and examples 10.1, 10.2, 10.4 and 10.5 no longer use `scenarios`; example
  10.1 is named `valid-project`.

**Why:** the `.feature` workflow `scenarios: true` and `gherkin` were reserved for was
never built, and will not be: the test-writer writes acceptance tests in the
project's own language and framework, linked to the criteria and locked (#202).

**Compatibility:** every file that was valid stays valid, and reads the same:
`scenarios: false` and an absent key meant light mode, the only shape there is.
`scenarios: true`, which every command refused, is now ignored. `style: gherkin`
stays an error, with another message.

**2.10.0 — `review.test_paths` (#185).**

- §3, new §3.10: `review.test_paths`, a list of patterns with the rules of §3.8, read by
  `invar review-input`; the section `Tests changed on the branch` it adds to the review
  input, with a budget of its own; and the four verdicts the review gives each changed
  test. §3.9: the key is not weakening. §7: an invalid value is an error. New D-22 to D-26,
  examples 10.16 and 10.17.

**Why:** the review judged the locked tests only, and every other test the coder could
loosen, skip or delete to make the branch green went unread by anything (#185).

**Compatibility:** absent means the previous behavior for the key: no file is picked out as
a test. The review input of every project gains the section, which then says the key is not
set; nothing that was in the review input before changes. Every valid file stays valid.

**2.9.0 — `acceptance.fakes_allowed` on the weakening list (#172).**

- §3.9: a value added to `acceptance.fakes_allowed` is a weakening; removing or reordering
  values is not. §3.6 points to it. New D-21.
- `plan guard` denies a `Write` or `Edit` of `invar.yaml` that adds one, and `invar config
  check` fails on one without an `Invar-Config` trailer, as for every other weakening.

**Why:** the list omitted it, and allowing the tests to fake one more thing makes them check
less, in one edit (#172).

**Compatibility:** no key, value or default changes, so every valid file stays valid and
reads as it did. A branch that adds a value to `fakes_allowed` now needs an `Invar-Config`
trailer in CI, signed when `approval.signed` is on at the base.

**2.8.0 — signed skips and configuration changes (#168).**

- §3.8, §3.9: when `approval.signed` is `true` at the base, `Invar-Skip` and `Invar-Config`
  count only with a signature trailer that verifies against the base's `.invar/approvers`
  (`approval-signature.md` §6.5); a bare trailer is named with a note. The developer signs
  with `invar cycle skip --reason` and `invar config accept --reason`.

**Why:** both trailers were text, and the guard that keeps an agent from writing them is a
scan of words (#157, #168).

**Compatibility:** no key, value or default changes. With `approval.signed` off at the base,
or absent, both trailers work as before. A project that has it on needs signed trailers from
this version: a bare `Invar-Skip` or `Invar-Config` on an open pull request stops counting.

**2.7.0 — where the verifier reads `approval.signed` (#168).**

- §3.7: verification of signed approvals is required when `invar.yaml` at the base
  has `approval.signed: true`; a branch that turns it off is still checked, with a
  note. §3.3.1: `invar approval verify` is one of the CI commands, and finds its base
  as they do.

**Why:** `approval-signature.md` §6.1 read the approvers list from the base, but not
the switch, so a branch could turn the check off for itself (#168).

**Compatibility:** no key, value or default changes, so every valid file stays valid
and reads as it did. `plan approve` reads the key as before.

**2.6.0 — the CI commands do not take their base from the branch (#165).**

- §3.3, new §3.3.1: `config check`, `cycle check` and `acceptance verify <TICKET>` use
  `--base`, else `origin/HEAD`, else `main`, never `git.base_branch`, and note a key they did
  not use. §3.8 and §3.9 point to it; `config check` notes a change of the key. New D-20.
- `invar acceptance verify` takes `--base <ref>` for the branch rule.

**Why:** a branch that set `git.base_branch` to itself was compared with itself, and passed
every CI check (D-20).

**Compatibility:** no key or value changes. A CI step without `--base`, in a repository whose
`origin/HEAD` is not the branch pull requests target, now compares with the remote's default
branch, and says so; give `--base`. Local commands behave as before.

**2.5.0 — weakening the checks (#157).**

- §3, new §3.9: the closed list of weakenings, `invar config check`, the `Invar-Config:`
  trailer, and the guard on `invar.yaml`. New D-18 and D-19.
- `plan guard` reads the list for `invar.yaml`; `invar config check` reads it in CI.

**Why:** removing the `acceptance:` section, or changing `acceptance.dir`, switched the lock
check off in one edit, and CI stayed green (#157). The keys added since, `approval.signed`
and `cycle.required_paths`, can switch off a check the same way.

**Compatibility:** no key, value or default changes, so every valid file stays valid and
reads as it did. What is new is a command and a guard that compare two files.

**2.4.0 — `cycle.required_paths` (#155).**

- §3, new §3.8: the key, its glob rules, that `invar cycle check` reads it from the base
  branch, what the check decides, and the `Invar-Skip:` trailer. New D-14 to D-17, and
  examples 10.14 and 10.15.
- Revised in review, before 2.4.0 was released (D-17): a required change is covered only when
  every commit of the branch that touched it was made while a closed cycle's Plan was
  approved at the commit's parent, and not by any closed cycle on the branch. The branch's
  commits are `<base>..HEAD`.
- §6: unknown keys are reported inside `cycle` too. §7: **Invalid** covers the key.
- New commands read it: `invar cycle check` and `invar cycle required`. `plan guard` denies
  an agent's `git commit` that writes the trailer.

**Why:** whether a change goes through the cycle was decided only by the main session, the
agent the cycle constrains, and a branch that skipped it looked in CI like one whose Plan was
closed (#155).

**Compatibility:** a new optional section. Absent, nothing is required and `cycle check`
exits 0, so every valid file stays valid and every command behaves as before. A file written
for 2.4.0 and read by an older core gets a warning for the unknown `cycle` key.

**2.3.0 — the `approval` section (#154).**

- §3, new §3.7: `approval.signed`, `approval.commit` and `approval.commit_message`.
  New D-13 and example 10.13.
- §6: unknown keys are reported inside `approval` too.
- `plan approve` reads them: it signs the approval (`approval-signature.md` 1.0.0),
  and commits it when asked.

**Why:** an approval anyone with a shell can write is not a person's decision. A
signature by a key the developer holds is one the agent cannot make, where the key
asks a person on each use (#154).

**Compatibility:** an absent section is today's behavior, so every valid file stays
valid and means what it meant. A file written for 2.3.0 and read by an older core
gets a warning for the unknown `approval` key, and nothing is signed.

**2.2.2 — `--colors=never` in the examples (AT-11).** Pest's colour codes reached the messages
of `invar acceptance lock`. No key, value or rule changes.

**2.2.1 — `acceptance.run` is executed (AT-8).** §3.6 no longer says that the core does
not run it. No key, value or rule changes, so every valid file stays valid.

**2.2.0 — the `acceptance` section (AT-4).**

- §3, new §3.6: `acceptance.required`, `style`, `dir`, `run` and `fakes_allowed`. New
  D-10, D-11 and D-12; new examples 10.7 to 10.12.
- §6: unknown keys are reported inside `acceptance` too.
- §7: **Invalid** covers a section that breaks §3.6.
- `plan approve` reads `acceptance.required` (`plan-header.md` §5.3), and refuses
  `--acceptance` when the section is absent. Nothing runs the command yet.

**Why:** acceptance tests need a command and a directory that only the project knows,
and keeping them in configuration keeps the core ignorant of any test framework (A-2).
The default for a ticket belongs here too, and the decision stays a person's (A-6).

**Compatibility:** new optional section. A config without it behaves exactly as
before, so no file that was valid becomes invalid. A config written for 2.2.0 read by
an older `invar` warns about the unknown key `acceptance` and keeps working.


**2.1.0 — `done.commit` and `done.commit_message`.**

- §3, new §3.5: `invar done` commits the Plan's deletion when
  `done.commit: true`, under `done.commit_message` (default
  `Remove plan {ticket}`). `--commit <MESSAGE>` and the new `--no-commit`
  override it. New D-9; example 10.1 sets both keys.
- §6: unknown keys are reported inside `done` too.

**Compatibility:** new optional keys only. Absent, `done.commit` is `false`,
which is the previous behavior, so no file that was valid becomes invalid and
no command's behavior changes. A config that sets `done` is read by an older
`invar` with a warning for the unknown key `done`, and nothing is committed.

**2.0.1 — `invar clean-spec` is gone.**

- §3, §3.3: `git.base_branch` no longer feeds `clean-spec --merged`, which was
  removed with the command; it serves the review diff alone.

**Compatibility:** the key, its default and its values are unchanged.

**2.0.0 — `review.offer` defaults to `true` (M1-25).**

- §3: the default of `review.offer` is `true`; §3.2 and examples 10.2 and 10.4
  say so. New D-8.

**Why:** the coder no longer reads `BUSINESS_CONTEXT.md` (DESIGN §5c, M1-24), so
the review is the safety net for an invariant the planner missed (§13c), and a
net that is off by default is not one.

**Compatibility:** no file that was valid becomes invalid, and no command's
behavior changes. A project that never set `review.offer` is now offered the
review before `invar done`, where it was not before; one that wants the old
behavior writes `offer: false`. That change in what an absent key means is why
this is a major version.

**1.0.0** — initial version (M1-3).
