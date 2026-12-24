# Installing Invar

Invar is a Claude Code plugin with the `invar` CLI inside it. **Installing the
plugin is the only required step.** The plugin carries a binary for every
supported platform, and inside Claude Code `invar` is already on the agent's
`PATH`.

Supported platforms: Linux x86_64 (any distribution, static binary), and macOS
on Apple silicon and Intel. Windows and Linux arm64 are not supported yet.

---

## For a team: set up a project once

One person does this once per repository. Everyone else gets Invar
automatically when they open the project in Claude Code.

**You need:**
- Claude Code
- `git`

**1. Register the marketplace and install the plugin for this project.** Run
in the project's root, in your shell:

```bash
claude plugin marketplace add radomirbrkovic/invar#dist --scope project
claude plugin install invar@invar --scope project
```

`#dist` is the branch the release pipeline publishes, with the binaries
included. Both commands write to `.claude/settings.json` in the project.

**2. Initialize the project.** Start Claude Code in the project and ask:

> Run `invar init`.

`invar init` first needs your answer to one question: does this project use
[locked acceptance tests](#acceptance-tests)? Claude Code asks you, and proposes the
command that runs your tests from the project's own files (`composer.json`,
`package.json`, `pyproject.toml`, …). Confirm it, correct it, or decline; Claude
Code then runs one of:

```bash
invar init --acceptance-run -- vendor/bin/pest --colors=never --log-junit '{report}' '{files}'
invar init --no-acceptance
```

The command goes after `--`, program first, with `'{report}'` and `'{files}'`
quoted: unquoted, fish and PowerShell change them. `--acceptance-dir <dir>` before
`--` changes where the tests go, `tests/Acceptance` by default. `invar init` checks
the command and never runs it.

Or run it in your shell if you have the CLI ([below](#optional-the-cli-in-your-terminal)).
It creates `invar.yaml`, `.invar/`, empty `AI_CONTEXT.md` and
`BUSINESS_CONTEXT.md`, and merges its entries into `.gitattributes`,
`.gitignore` and `.claude/settings.json` without overwriting anything.

Until `invar init` has run, the plugin's `SessionStart` hook reports an error
at the start of each session ("not inside an invar project"). It is harmless
and goes away after `init`.

**3. Commit:**

```bash
git add .claude/settings.json invar.yaml .invar AI_CONTEXT.md BUSINESS_CONTEXT.md .gitattributes .gitignore
git commit -m "chore: set up invar"
```

**4. Fill in the context files.** `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md`
hold your team's conventions and business rules. Invar never writes their
content. Until they hold something under their headings, they are treated as
absent. Start each invariant in `BUSINESS_CONTEXT.md` with an id, `- INV-1: …`,
as the comment under its heading shows: the gate then lists which invariants
a Plan leaves out. [`USAGE.md`](USAGE.md) says what goes in each, and
[Keeping the context short](#keeping-the-context-short) how much.

**5. Check your test setup, if you turned acceptance tests on.** See
[Acceptance tests](#acceptance-tests) below. If you declined, the coder writes its
own tests, unlocked, and you can turn them on later.

Then read [`USAGE.md`](USAGE.md) for the cycle itself.

### Keeping the context short

Every session receives `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md` together as the binding
context, and the coder, the test-writer, the test-designer and the e2e-writer receive
`AI_CONTEXT.md` alone as the conventions. Each is refused above `context.binding_limit`
in `invar.yaml`, 9,000 characters by default, counted on what the agents receive: the
files and the labels around them.

**What belongs there** is what the code cannot show: the business rules and invariants,
the boundaries a reviewer checks (which layer may call which, what never goes in a
controller), and the conventions a newcomer would get wrong. **What does not**: what the
code, the README or the tests already show (the framework, the directory layout, how to
run the tests, unless an agent keeps getting it wrong), long examples (name the file that
is the example instead), and history (why a rule exists belongs to the decision log,
which the planner reads).

**See the size** with `invar context size`: each output's total against the limit, each
file's share, and what the labels add. It never refuses, so it is the command to use
while you trim. When either output passes 90% of the limit, a session starts with one
line saying so, and the VS Code extension's Settings view shows the files in the
warning colour.

**Raising the limit** up to 10,000 is allowed; above it is refused. Claude Code moves
hook output above 10,000 characters into a file the agent is not asked to read, so a
longer context would stop arriving without a sign. Trim or split the files instead.

### The PR description

Before the cycle closes, the session renders the approved Plan as a PR description with
`invar pr-body <TICKET> --as-configured`. `done` in `invar.yaml` decides where it goes:

```yaml
done:
  pr_body: print   # file (the default), print or off
```

| Value | What the session does |
|---|---|
| `file` (or no key) | writes `.invar/out/<TICKET>-pr.md` and tells you its path |
| `print` | prints the description in the session, to expand and copy into the PR; the agent does not repeat it. One longer than 25,000 characters is refused, with the command that writes it to a file instead: Claude Code shows about 30,000 characters of a command's output, and a description cut short would be worse than none |
| `off` | renders nothing, and says so in one line |

**What `off` gives up.** `/invar:done` deletes the Plan. After it, the PR description is
the one place a reviewer reads the approved Plan without going through the branch's
history. With `off`, you write the description yourself, and nothing checks that it says
what was approved. `invar config check` treats a change to `off` as a weakening
([Refuse a weakened configuration](#refuse-a-weakened-configuration)); `file` and `print`
can be swapped freely.

Any other value, `Off` or `false` for instance, is read as `file`, with a warning that
names it.

## For a teammate: nothing to install

Pull the repository and start Claude Code in it. When Claude Code asks whether
you trust the folder, accept: that is what lets the project's settings install
the plugin.

**Check that it works, in a session:**
- `/plugin` lists `invar`, and the **Errors** tab is empty.
- `/hooks` shows the invar hooks (`SessionStart`, `SubagentStart`, `SubagentStop`, `PreToolUse`).
- `/agents` shows `planner`, `plan-auditor`, `test-writer`, `coder` and `reviewer`.
- `/invar:plan-audit`, `/invar:approve`, `/invar:relock`, `/invar:review`, `/invar:log`,
  `/invar:log-approve` and `/invar:done` appear in the command list.

## Acceptance tests

With acceptance tests on, a test-writer agent turns each acceptance criterion
into a test before the coder starts, proves it fails, and locks it, so the
coder cannot weaken it. They are on per project, through the `acceptance` section
of `invar.yaml`, which `invar init` writes from the test command you give it, and
decided per ticket at approval (`/invar:approve --acceptance` or
`--no-acceptance`). To turn them off, see
[Turning acceptance tests off](#turning-acceptance-tests-off).

**1. Your test setup must work on its own first.** The test-writer writes
tests; it does not set up your test environment. For a Laravel project with
Pest:

- **A test database like production's**: MySQL or PostgreSQL, not SQLite in
  memory. Strict mode, JSON columns and collation differ, and acceptance
  criteria tend to touch exactly those. Set it in `phpunit.xml` (`DB_CONNECTION`,
  `DB_DATABASE`) or `.env.testing`.
- **`RefreshDatabase`** for the acceptance directory too, in `tests/Pest.php`
  (Pest 3 and later):
  `pest()->extend(Tests\TestCase::class)->use(Illuminate\Foundation\Testing\RefreshDatabase::class)->in('Feature', 'Acceptance');`
- **A factory for every model** a criterion may need. The test-writer never
  writes or changes factories; a missing one is a `BLOCKED`.
- **The acceptance directory in a test suite**, so your own CI runs these tests
  too: add `<directory>tests/Acceptance</directory>` to a `<testsuite>` in
  `phpunit.xml`. If you add the CI checks, `invar acceptance verify --results`
  refuses a locked file your suite did not run.
- **`AI_CONTEXT.md`, under `## Tests`**: how this project writes tests. The
  framework, the database, what may be faked (`Http::fake`, `Mail::fake`) and
  what never is (your own models, scopes and policies).

Check it: `vendor/bin/pest` runs green on a clean checkout.

**2. The `acceptance` section in `invar.yaml`.** `invar init --acceptance-run` wrote
it from your command. In a project set up with `--no-acceptance`, or before
`invar init` asked, it is commented out: uncomment it and adjust:

```yaml
acceptance:
  required: true          # the default at /invar:approve; per ticket you can still say otherwise
  dir: tests/Acceptance
  run: ["vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]
  fakes_allowed: [http, mail, queue, notification]
```

- `run` is a list: the program, then each argument as its own element. It runs
  without a shell, from the project root. `{report}` becomes a temporary path
  for the JUnit XML report, and `{files}` the test files to run. Both must
  appear exactly once.
- For PHPUnit: `["vendor/bin/phpunit", "--colors=never", "--log-junit", "{report}", "{files}"]`.
  Any runner that writes JUnit XML works.
- **In a container** (Docker, Sail), the runner must be able to write the report
  to the path invar gives, which is in the host's temp directory, and see the
  test files at the paths invar passes, relative to the project root. Sail
  mounts the project at `/var/www/html` and not `/tmp`, so it does not work as
  it is in 0.1.0. Run the tests on the host, or use a container started with
  the project and the temp directory mounted at the same paths, for example
  `["docker", "run", "--rm", "-v", "/tmp:/tmp", "-v", "/path/to/project:/path/to/project", "-w", "/path/to/project", "<image>", "vendor/bin/pest", "--colors=never", "--log-junit", "{report}", "{files}"]`.

**3. Commit `invar.yaml`** if you changed it. On your machine, `invar plan check` and `invar done` now
check every lock, and the guard keeps the agents' edit tools off locked files. To have
CI check them too, see [Verify the locks in CI](#verify-the-locks-in-ci) under
[Optional: CI checks (early)](#optional-ci-checks-early).

### Turning acceptance tests off

Three ways, from the narrowest:

- **For one ticket:** `/invar:approve <TICKET> --no-acceptance`. The coder writes its
  own tests, unlocked. Already approved with tests:
  `/invar:approve <TICKET> --reapprove --no-acceptance`.
- **For the project, as the default:** set `required: false` in the `acceptance`
  section. Every ticket then goes without locked tests unless approved with
  `--acceptance`. This weakens what Invar checks, so you make the change yourself:
  the guard stops an agent's edit tools from making it. If CI runs `invar config
  check`, the commit needs your reason, as an `Invar-Config:` trailer or, with signed
  approvals, through `/invar:config-accept "<reason>"`
  ([Refuse a weakened configuration](#refuse-a-weakened-configuration)).
- **From the start:** `invar init --no-acceptance` writes the section commented out.

## For yourself only: install for every project

```bash
claude plugin marketplace add radomirbrkovic/invar#dist
claude plugin install invar@invar
```

This enables the plugin in every project, including the ones without
`invar init`, where the `SessionStart` hook reports an error at each start.
The per-project setup above avoids that.

## Updating

Each release bumps the plugin's version. To take a new release:

```bash
claude plugin marketplace update invar
claude plugin update invar@invar
```

Or, in a session, turn on **Enable auto-update** for the `invar` marketplace
under `/plugin` → **Marketplaces**.

## Installing a beta

For testers. Before a release reaches everyone, a maintainer may publish a beta
of it, such as `1.2.0-beta.1`, on its own branch, `dist-beta`, as its own
marketplace, `invar-beta`. The plugin is the same `invar`, with the same
`/invar:…` commands; only where it comes from differs. Nobody who installed
from `dist` receives a beta.

Follow this page, not the plugin's own README: the README that comes with the
beta, on `dist-beta`, is the stable one and gives the stable install commands.

Install it in one project, never for every project, and for yourself alone. In
the project's root:

```bash
claude plugin marketplace add radomirbrkovic/invar#dist-beta --scope local
claude plugin install invar@invar-beta --scope local
```

Both write `.claude/settings.local.json`, which is yours and is not committed:
nobody else on the project gets the beta.

**When the whole team tests the beta,** use `--scope project` in both commands
instead. They change `.claude/settings.json`, which is committed: once it is,
everyone who opens the project gets the beta, until the change is reverted.

Then start Claude Code there and ask it to run `invar --version`: it prints the
beta's version, `invar 1.2.0-beta.1`.

**When the stable version is installed too:**

- **For another project:** nothing to do. That project keeps the stable
  version, also after `claude plugin update invar@invar`, and this one runs the
  beta.
- **For yourself** (installed without `--scope`), **or for this project:** both
  are enabled here, and `claude plugin list` shows `invar@invar` and
  `invar@invar-beta` side by side. Turn the stable one off in this project
  only:

  ```bash
  claude plugin disable invar@invar --scope local
  ```

  It writes `.claude/settings.local.json`; every other project keeps the stable
  version.

**A new beta,** such as `1.2.0-beta.2`, is taken like a release, from the beta's
marketplace:

```bash
claude plugin marketplace update invar-beta
claude plugin update invar@invar-beta
```

**Back to the stable version.** In the project:

```bash
claude plugin uninstall invar@invar-beta --scope local
claude plugin marketplace remove invar-beta --scope local
```

If the team installed the beta with `--scope project`, use `--scope project` in
both, and commit the change to `.claude/settings.json`. Then, if you turned the
stable one off, turn it on again with
`claude plugin enable invar@invar --scope local`; if the project had no stable
one, install it as in [step 1](#for-a-team-set-up-a-project-once).

**The VS Code extension** is not published as a beta. When a beta needs a newer
extension, the maintainer gives testers an `invar.vsix`:

```bash
code --install-extension invar.vsix
```

`cursor --install-extension invar.vsix` in Cursor. Its version is the same as
the published extension's, so the version alone does not tell them apart: **say
in every bug report that you used the `.vsix`**.

The extension does not always use the beta. It looks for `invar` in this order:
the setting `invar.path`, then `invar` on your `PATH`, and only then the
plugin's installations ([which one](#optional-the-plan-preview-in-vs-code)). A
stable `invar` in `invar.path` or on `PATH` wins over the beta. When one is
there, either set `invar.path`, in your user settings, to the beta's launcher,
`~/.claude/plugins/cache/invar-beta/invar/<version>/bin/invar`, or clear
`invar.path` and take the stable `invar` off your `PATH`. Among the plugin's
installations, one for this folder comes first, so the beta wins over a stable
version installed for yourself or for another project, provided you ran the two
install commands in the folder you open in VS Code, not in a subfolder of it.

**Check which one it uses** before you test: the **Invar** Output channel must
say `invar 1.2.0-beta.1 (invar@invar-beta) from the installation for this
folder`, or, with `invar.path`, `invar from the setting invar.path`, with the
beta's path after it. Anything else is not the beta.

To go back, uninstall the `.vsix` and install the published one:
`code --uninstall-extension invar.invar`, then
`code --install-extension invar.invar`, and clear `invar.path` if you set it
for the beta.

## Optional: the Plan preview in VS Code

The **Invar** extension adds an Invar icon to the activity bar. Its sidebar lists
the Plans with their state, the decision log, the outputs under `.invar/out/` and
the settings (the context files and `invar.yaml`), and has buttons that type `/invar:review` and
`/invar:comments` into Claude Code for you to send. It shows a Plan as the gate
needs it read: its state, its criteria with case tables and state diagrams drawn,
the invariants, the Plan audit, and the acceptance tests locked for each
criterion, case and transition. It decides nothing: every value comes from
`invar plan render --json`. In a folder that does not use Invar yet, it offers
**Initialize Invar**, which runs `invar init --no-acceptance` there, and
**Initialize with locked acceptance tests…**, which asks for your test command
and runs `invar init --acceptance-run -- <command>`. Both need `invar` 1.0.0 or
later. That click is the only time it changes your workspace, and `invar init`
is what writes the files.

Install it from either marketplace, publisher `invar`:

- **VS Code**: search for *Invar* in the Extensions view, or
  `code --install-extension invar.invar`.
- **Cursor and other VS Code forks**: the same, from
  [Open VSX](https://open-vsx.org/extension/invar/invar).
- **A `.vsix`** from a `vscode-v*` release: `code --install-extension invar.vsix`.

Up to 0.4.0 the extension was published as `radomirbrkovic.invar`. If you
installed that one, uninstall it and install `invar.invar`: an extension
under a new publisher is a new extension, and the old one gets no updates.

It needs the `invar` binary, 0.4.0 or later, and looks for it in this order:

1. the setting `invar.path`, in your user settings (a workspace cannot set it);
2. `invar` on your `PATH` ([the CLI in your terminal](#optional-the-cli-in-your-terminal));
3. the binary of the Invar plugin installed in Claude Code, as above. Nothing more
   to install. An installation for this folder comes first, then yours for every
   folder, then one for any other project on this machine: `invar@invar` before
   another marketplace's, and the newest version first. It is the same plugin.

The plugin is installed in one of two scopes. **For a project**, `--scope project`
as in [step 1](#for-a-team-set-up-a-project-once), it is shared with the team
through the repository, and only that folder has it. **For yourself**, without
`--scope` as in [For yourself only](#for-yourself-only-install-for-every-project), it
is in every folder on this machine. **Initialize Invar** in a new folder therefore
needs either an installation for yourself, or one in some other project, which it
then uses: the **Invar** Output channel names it, `invar 1.2.0 (invar@invar) from
the installation for /home/rade/shop`, and so does the tooltip of `invar.yaml` in
the Settings view.

When none is found, Initialize and the **Plans** view say so, and copy either pair
of commands for you: run both lines in a terminal in that folder, then Refresh.
When the one found is older than 0.4.0, the preview says what to update, and which
installation it came from. To show test results in the
preview, list your JUnit reports, relative to the workspace folder, in the setting
`invar.results`.

**Approve** in the preview types `/invar:approve <TICKET>`, with the flags you
ticked, into Claude Code's prompt box, and does not send it: you press Enter. That
needs Claude Code's VS Code extension.
Without it, you pick a terminal running Claude Code, or a new terminal gets
`invar plan approve <TICKET>`, again typed and not run.

## Optional: the CLI in your terminal

Not required: the plugin brings its own binary. You need the CLI in a terminal
only to run `invar` outside Claude Code, for example `invar plan approve` from
your own shell or in CI.

Take the binary for your platform from the
[latest release](https://github.com/radomirbrkovic/invar/releases/latest)
(`invar-linux-x86_64`, `invar-darwin-arm64` or `invar-darwin-x86_64`), check it,
and put it on your `PATH`. With the GitHub CLI:

```bash
gh release download --repo radomirbrkovic/invar --pattern 'invar-linux-x86_64' --pattern SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS      # macOS: shasum -a 256 --check --ignore-missing SHA256SUMS
gh attestation verify invar-linux-x86_64 --repo radomirbrkovic/invar   # up to 0.3.0: --owner webzards-org
sudo install -m 755 invar-linux-x86_64 /usr/local/bin/invar
invar --version
```

Without the GitHub CLI, download the same two files from the release page and
run the `sha256sum` line.

### Verifying a binary

Each binary is built by `.github/workflows/release.yml` on GitHub's runners, from
the tagged commit, and gets a signed
[build provenance attestation](https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations).
`gh attestation verify` checks that a file is exactly what that workflow built,
and prints the commit it was built from. The binaries the plugin runs are the same
files; check the installed ones with:

```bash
for f in ~/.claude/plugins/cache/invar/invar/*/bin/invar-*; do
  gh attestation verify "$f" --repo radomirbrkovic/invar
done
```

The code they were built from is the tagged commit in this repository.

Releases up to 0.3.0 were built before the repository moved from
`webzards-org/invar` to `radomirbrkovic/invar`. Their attestations stayed with
the `webzards-org` organization and did not move with the repository, so
`--repo` finds none for them. Verify those binaries with `--owner` instead:

```bash
gh attestation verify invar-linux-x86_64 --owner webzards-org
```

The output names `webzards-org/invar` as the build repository and
`release.yml` at the release's tag as the workflow.

`gh attestation` needs GitHub CLI 2.49 or later.

## Optional: CI checks (early)

Nothing in this section is needed for the cycle: everything above works on your machine,
and that is where Invar is meant to be used today. Running the cycle in CI/CD is a later
phase. These commands exist already, for teams that want them now. What CI adds is that the
checks run on what will be merged, against the base branch, with a binary the agent on a
developer's machine cannot have changed. What it needs is a checkout with full history
(`fetch-depth: 0`), the pull request's target given as `--base`, and the attested release
binary, installed as below.

### CI: install the released CLI

Every check below runs in CI, with a binary CI installs itself: **the release, checked with
`gh attestation verify`**, never a binary committed to the repository or copied from a
plugin cache. On a developer's machine the plugin's binary, its `hooks.json` and
`.claude/settings.json` can all be changed from the agent's shell, and the guard lets a call
through when it crashes or times out. CI's own binary, attested as built by invar's release
workflow from a tagged commit, is the one an agent cannot have changed:

```yaml
permissions:
  contents: read
  attestations: read

steps:
  - uses: actions/checkout@v4
    with:
      fetch-depth: 0
      ref: ${{ github.event.pull_request.head.sha }}
  - name: Install invar
    env:
      GH_TOKEN: ${{ github.token }}
      INVAR_VERSION: v1.0.0   # pin the release you checked
    run: |
      gh release download "$INVAR_VERSION" --repo radomirbrkovic/invar --pattern invar-linux-x86_64
      # Releases up to v0.3.0 are attested under webzards-org: verify them with --owner webzards-org
      gh attestation verify invar-linux-x86_64 --repo radomirbrkovic/invar
      sudo install -m 755 invar-linux-x86_64 /usr/local/bin/invar
      invar --version
  - name: Verify acceptance locks
    run: invar acceptance verify
  - name: The configuration is not weakened
    run: invar config check --base origin/${{ github.base_ref }}
  - name: Changes to required paths went through a cycle
    run: invar cycle check --base origin/${{ github.base_ref }}
  - name: Approvals are signed by an approver
    run: invar approval verify --base origin/${{ github.base_ref }}
```

`fetch-depth: 0` is for `config check`, `cycle check` and `approval verify`, which read the
branch's history from its merge base. It also makes `actions/checkout` fetch every branch and
tag, which `approval verify` needs: it refuses an approval copied from another branch, such as
the one of a failed cycle, by searching every commit a ref reaches, and with a shallow or
single-branch fetch those commits are not there to search. `acceptance verify` needs none. `ref:` checks out the
pull request's own head: by default `actions/checkout` checks out a merge commit onto the
base, which holds the whole branch in one commit, and `approval verify` refuses it, since the
branch's commits cannot be followed through it. Each step is described below.

**Every step that compares the branch with a base passes `--base`**, the pull request's target.
Without it, these commands use the branch `origin/HEAD` points to, else `main`, and never
`git.base_branch` from `invar.yaml`: that file is on the branch being checked, and a branch that
set the key to itself would be compared with itself and pass.

With `approval.signed: true` on the base, the same steps also hold the two trailers to a
signature: `cycle check` counts an `Invar-Skip:` and `config check` an `Invar-Config:` only
when an approver signed it ([Signing a skip or a configuration
change](#signing-a-skip-or-a-configuration-change)). If your pull requests target
`develop`, `--base origin/${{ github.base_ref }}` already says so. `git.base_branch` stays for the
commands you run yourself (`plan check`, `done`, `review-input`).

### Protect the workflow

A pull request can edit the workflow file on its own branch, and its checks then run as the
branch says, or not at all. A step that is not there cannot fail. Make each of these steps a
**required status check** on the base branch (branch protection or a ruleset), so a pull
request whose workflow drops one cannot be merged, and list `.github/workflows/` and
`.invar/approvers` in **`CODEOWNERS`**, with review by code owners required, so a change to
either is reviewed by the people who own the checks and the list of approvers:

```text
/.github/workflows/  @your-org/maintainers
/.invar/approvers    @your-org/maintainers
```

### Verify the locks in CI

On your machine, `invar plan check` and `invar done` already refuse a locked test that
changed. In CI, `invar acceptance verify` checks every lock on every push, on CI's own
binary. It runs no tests and needs no Plan and no git history, so a shallow checkout is
enough and it still works after `invar done` has deleted the Plan:

```yaml
- uses: actions/checkout@v4
# Install the CLI as above, then:
- name: Verify acceptance locks
  run: invar acceptance verify
```

It prints `verified <N> locked file(s)`, or fails with every problem: a locked file whose
digest no longer matches, a malformed `invar-lock:` line, or a pending line nobody locked.
With no `acceptance:` section in `invar.yaml` it warns and exits 0.

#### Check that the locked tests pass

An unchanged test can still be red. Invar does not run your test suite: your test step
does, and writes a JUnit report that `verify --results` reads. Every locked file must have
a test case in the report, and every one of them must have passed:

```yaml
- name: Tests
  run: vendor/bin/pest --log-junit junit.xml
- name: Verify acceptance locks, and that the locked tests passed
  if: ${{ !cancelled() }}
  run: invar acceptance verify --results junit.xml
```

`if: ${{ !cancelled() }}` runs it after a red test step too, so that the job says which
locked tests failed. It prints `verified <N> locked file(s), and <M> locked test(s) passed`,
or fails naming the file, the test and its id (`AC2`, or a case or transition such as
`AC2.R3`) of each problem:

- a locked file with no test case in any report: **not run by your test suite**. Add the
  acceptance directory to a test suite (see [Acceptance tests](#acceptance-tests));
- an id the file's lock line lists (`ac=AC1,AC2.R1,AC2.R2`) with no test of it from that
  file in any report: the file **ran only in part**, as when a filter or `phpunit.xml` leaves a test
  out. `invar acceptance lock` writes the list from the run that locked the file, and the
  digest covers it;
- a test that is `failure`, `error` or `skipped`. A skipped locked test is never accepted;
- a test that passed in one run and failed in another, such as a retry. Give every report
  your CI writes (`--results junit.xml retry.xml`), and a test that passes only on a retry
  is reported.

Test cases of files that are not locked are ignored. A missing, empty or unreadable report
is an error naming it, and so is `--results` in a project whose `invar.yaml` has no
`acceptance:` section.

**Files locked before the list existed** have a lock line with no `ac=`. They still verify,
and are checked as before: some test of the file ran, and every one that ran passed. A
file whose tests ran only in part is not caught for them. `verify --results` says so on
stderr, once per file:

```
note: tests/Acceptance/CancelOrderTest.php: locked before the criteria a file covers were recorded, so only a full run of it is checked: some test of it ran, and every one that ran passed. Locking it again records them
```

A file is locked again when a later ticket changes it, or after `/invar:relock`.

**Files locked before cases were recorded** list only criteria (`ac=AC1,AC2`). A test of
theirs whose name holds a case id, such as `test_ac2_r3`, now names `AC2.R3`. It still
counts for the listed `AC2`, so the file verifies as before, and `verify --results` says so
on stderr:

```
note: tests/Acceptance/CancelOrderTest.php: AC2 is counted from the tests that name AC2.R3: the file was locked before cases and transitions were recorded. Locking it again records them
```

**In a container.** With Laravel Sail the tests run with the project at `/var/www/html`.
Pest writes paths relative to the project, which need nothing. PHPUnit writes absolute ones,
which then start with `/var/www/html` and are outside the project root as invar sees it. Say
where the runner saw the project:

```yaml
- name: Tests
  run: vendor/bin/sail exec -T laravel.test vendor/bin/phpunit --log-junit junit.xml
- name: Verify acceptance locks, and that the locked tests passed
  if: ${{ !cancelled() }}
  run: invar acceptance verify --results junit.xml --report-root /var/www/html
```

Without `--report-root`, the error for such a path says to use it.

`verify` needs no history, but `invar done` does: it compares the branch with its merge base,
and refuses when it cannot. To run `done` in CI, check out with full history and give git the
base branch by the name invar looks for, since `actions/checkout` creates only `origin/develop`:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
# Install the CLI as above, then, with `develop` as your base branch:
- run: git branch develop origin/develop
- name: Close the cycle
  run: invar done SHOP-214 --commit "chore: remove the Plan of SHOP-214"
```

In a checkout you already have, `git fetch --unshallow origin develop:develop` does the same.
Without the `develop:develop`, the fetch brings the history and still creates no branch.

To close the cycle only when the ticket's locked tests passed, give `done` the same reports:
`invar done SHOP-214 --results junit.xml`, with `--report-root` as above when the tests ran in
a container. On a red test it refuses and deletes nothing.

### Require a cycle for some paths

The main session may skip the cycle for trivial work, and nothing in Claude Code can be the
check of that decision, because the session is what the check would hold. CI can be. List
the paths a change may only reach through a cycle:

```yaml
cycle:
  required_paths:
    - "app/Models/**"
    - "app/Policies/**"
    - "app/Actions/**"
    - "database/migrations/"
    - "routes/*.php"
```

Patterns are relative to the project root. `*` stays within one segment, `**` spans any
number of them, a trailing `/` means everything under that directory, and a pattern also
covers a directory's contents (`app/Models` is `app/Models/**`). Unlike `.gitignore`, a
pattern is anchored at the root: `*.php` is only the top-level files. The full rules are in
`contracts/formats/invar-yaml.md` §3.8.

Then check every pull request:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
# Install the CLI as above, then:
- name: Changes to required paths went through a cycle
  run: invar cycle check --base origin/${{ github.base_ref }}
```

`fetch-depth: 0`, because the check reads the branch's history from its merge base, and a
shallow checkout is refused with that advice. Give `--base` in CI; without it the check uses
`origin/HEAD` or `main`, never `git.base_branch`, which the branch could point at itself.

The list is read from `invar.yaml` **on the base branch**, so a branch cannot switch off its
own check. A branch that changes the list is checked against the base's, with a note; the
change counts once it is merged. With no list on the base, the check says it is off and
exits 0.

A pull request that changes a required path passes when:

- every commit of it that touched the path was made while the Plan of a cycle closed on the
  branch was approved: approved in an earlier commit, and deleted by `/invar:done` in a later
  one. A change made before the approval, or after `done`, is not covered, whatever other
  cycle the branch closed. One pull request may close several tickets, and each covers the
  commits made while its Plan was approved. A Plan still there is an open cycle, named in the
  output, and covers nothing;
- or a commit of the branch has an `Invar-Skip:` trailer with a reason, which the developer
  writes:

  ```bash
  git commit --amend --trailer "Invar-Skip: a comment typo in Order, no behavior"
  ```

  A trailer survives `git rebase --signoff`, which drops commit signatures. One trailer
  anywhere on the branch covers it, since the pull request is what is reviewed, and the
  reason is printed in the job's output. With `approval.signed: true` on the base, the
  trailer counts only signed: run `/invar:skip <reason>` instead ([Signing a skip or a
  configuration change](#signing-a-skip-or-a-configuration-change)).

Otherwise it fails, listing each required path that is not covered, the pattern it matched,
and the commits that touched it outside a cycle.
Changes under `.invar/` never count. The plugin's guard denies an agent's `git commit` that
writes the trailer, but that is a scan of the command line: without signed approvals, nothing
proves that a person wrote it. With them, the signature does.

### Refuse a weakened configuration

Some keys of `invar.yaml` decide whether anything is checked: removing the `acceptance:`
section makes `acceptance verify` warn and exit 0. `invar config check` compares
`invar.yaml` on the branch with the base branch's, and fails a branch that weakens a check:

- the `acceptance:` section removed, or `acceptance.dir` or `acceptance.run` changed, or
  `acceptance.required` turned from `true` to `false`;
- a value added to `acceptance.fakes_allowed`, since the tests may then fake one more
  thing (removing one passes);
- `approval.signed` turned from `true` to `false`;
- a pattern removed from `cycle.required_paths`;
- `review.offer` turned from `true` to `false`;
- `done.pr_body` turned to `off` from `file` or `print`.

```yaml
- name: The configuration is not weakened
  run: invar config check --base origin/${{ github.base_ref }}
```

It names each one with its value at the base and on the branch. Adding or strengthening
a key, and every other key, pass. With no `invar.yaml` on the base it is off. A weakening
you mean, such as a test suite that moved, passes with a trailer **you** write on any commit
of the branch:

```bash
git commit --amend --trailer "Invar-Config: the acceptance tests moved under tests/Feature"
```

The reason is printed in the job. With `approval.signed: true` on the base, the trailer
counts only signed: run `/invar:config-accept <reason>` instead ([Signing a skip or a
configuration change](#signing-a-skip-or-a-configuration-change)). The plugin's guard denies
an agent's edit that weakens `invar.yaml`, and its commit that writes the trailer; both are
conveniences, and this check is the boundary.

### Signed approvals

The checksum shows that a Plan has not changed since it was approved. It does not
show who approved it: anything that can run `invar` can compute a checksum, and
`Approved-by` is your git `user.name`, which anyone on the machine can set. A
signed approval adds a signature by a key you hold, over the ticket and the
checksum, written next to the Plan as `approval.sig`.

**What it is worth depends on the key.** The agent runs in your shell, with your
environment, including `SSH_AUTH_SOCK`. A key it can use without you gives no more
than the checksum:

- a key file with no passphrase, or a key loaded in `ssh-agent` without
  confirmation, signs for the agent as readily as for you;
- a key that asks you on every use signs only when you answer. Use one of:
  - a security key (FIDO2), which needs a touch:
    `ssh-keygen -t ed25519-sk -f ~/.ssh/id_invar_sk`;
  - a key added to the agent with confirmation: `ssh-add -c ~/.ssh/id_invar`,
    which asks through your desktop's askpass each time it is used;
  - a passphrase key that is not loaded in the agent, with an askpass to ask for
    the passphrase.

`/invar:approve` runs without a terminal, so a passphrase or a confirmation is
asked through `SSH_ASKPASS`. Set it before you start Claude Code, for example
`export SSH_ASKPASS=/usr/libexec/gcr4-ssh-askpass` on a GNOME desktop. Without one,
a passphrase key fails at once, with ssh-keygen's message, and nothing is approved.
A touch on a security key needs no askpass.

**The agent can trigger the same prompt.** The prompt says which key, not what is
being signed. Answer it only right after you have run `/invar:approve` yourself. A
prompt you did not expect is a reason to say no, and to find out what asked.

To set it up:

1. Tell git to sign with that key, as for signed commits:

   ```bash
   git config --global gpg.format ssh
   git config --global user.signingkey ~/.ssh/id_invar_sk.pub
   ```

   `gpg.ssh.program` is used when you have set one, such as a password manager's
   signer.

2. Turn it on in `invar.yaml`:

   ```yaml
   approval:
     signed: true
   ```

3. List who may approve in `.invar/approvers`, one line per key, in git's
   allowed-signers format, and merge it to your base branch through review:

   ```
   dev@example.com namespaces="invar-approval,invar-skip,invar-config" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI...
   ```

   `namespaces=` says what a key may sign: `invar-approval` an approval,
   `invar-skip` a skip of the cycle, `invar-config` a change that weakens a
   check. **A line without `namespaces=` accepts every namespace**, git's commit
   signatures included. A person who approves Plans and skips the cycle, but does
   not weaken the configuration:

   ```
   lead@example.com namespaces="invar-approval,invar-skip" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI...
   ```

   A check of approvals reads this file from the base branch, never from the
   branch being checked, so a branch cannot add its own approver. Protect it with
   `CODEOWNERS` like any file that decides who may merge.

`plan approve` then signs every approval, within 90 seconds, and refuses one it
cannot sign. Nothing else changes for the team: the agents never see the key.

4. Check the approvals in CI, with the step in
   [CI: install the released CLI](#ci-install-the-released-cli):

   ```yaml
   - name: Approvals are signed by an approver
     run: invar approval verify --base origin/${{ github.base_ref }}
   ```

   It is on only once `approval.signed: true` and `.invar/approvers` are on the
   base branch: it reads both from there, never from the pull request. Then it
   follows every Plan through each commit of the pull request, and refuses an
   approval that is not signed, or signed by a key the base does not list, or
   that does not match its Plan; a Plan changed after its approval with no new
   signed approval; a Plan deleted without one; and an approval put back from
   earlier on the branch, copied from another branch, or cancelled by a `failed`
   entry on the base. For each approval it prints who signed it, the
   principal in `.invar/approvers` and the key's fingerprint: that, and not
   `Approved-by`, is the record of who approved. A pull request that turns
   `approval.signed` off is checked all the same.

**Where a replayed approval is seen.** Every approval has an `Approval-id` of
its own, which `plan approve` prints. `approval verify` refuses an id it finds
earlier on the branch, in an approved Plan at any commit a branch, tag or
remote-tracking branch of the checkout reaches, or in a `failed` entry on the
base, which records the id it cancelled. A branch deleted without being merged
takes its commits out of that search, so merge the `failed` entry of a cycle you
abandon, or keep its branch. Run the check on the branch as pushed: before a
rebased branch is pushed, the old one still holds its approvals, and they read
as replays.

**Adding an approver** is a change to `.invar/approvers` on the base branch, and
nothing else. Open a pull request that adds the line, and have it reviewed and
merged like any change to who may merge: `CODEOWNERS` for the file, and branch
protection on the base. A pull request that adds its own key gets a note from
`approval verify`, and its approvals with that key are refused until the line is
on the base. The list is read each time the check runs: an open pull request's
approvals with a new key count once the line is merged and CI runs again, and a
key whose line is removed stops counting the same way.

#### Signing a skip or a configuration change

With `approval.signed: true` on the base, two more decisions of yours are signed:
a change to required paths without a cycle, and a change that weakens a check in
`invar.yaml`. A bare `Invar-Skip:` or `Invar-Config:` trailer is listed in CI with
a note, and does not count. Sign one instead, after the change is committed:

```text
/invar:skip a comment typo in Order, no behavior
/invar:config-accept the acceptance tests moved under tests/Feature
```

or from a terminal, `invar cycle skip --reason "<reason>"` and `invar config accept
--reason "<reason>"`. Each lists what it covers (the required changes, or the
weakenings), signs it with the key git signs with, within 90 seconds, and makes one
empty commit with two trailers: the reason, and the signature on one line. Push it
with the branch. `--print` prints the two trailers instead, for a commit of your
own.

The signature covers the change as it is: each required path with its content at
the merge base and on the branch, or `invar.yaml` on the base and on the branch.
A later commit to a required path, a new one, or another edit of `invar.yaml`
needs a new signature; CI then says the signature is not over the change as it is
now. It survives `git rebase
--signoff`, which keeps the empty commit and its trailers, unless the base itself
changed what it covers. The key needs `invar-skip` or `invar-config` in its
`namespaces=`, or none.

**Checking a signature by hand.** For a Plan as it is now, against the list on
`origin/main`:

```bash
spec=.invar/plans/SHOP-214-cancel-unpaid-order/spec.md
field() { sed -n "s/^$1: //p" "$spec"; }
git show origin/main:.invar/approvers > /tmp/approvers
printf 'invar-approval 1\nticket: %s\napproved-checksum: %s\napproval-id: %s\n' \
  "$(field Ticket)" "$(field Approved-checksum)" "$(field Approval-id)" |
  ssh-keygen -Y verify -f /tmp/approvers -I dev@example.com -n invar-approval \
    -s "$(dirname "$spec")/approval.sig"
```

`Good "invar-approval" signature for dev@example.com` is the answer you want.
`invar plan check` and `invar done` do not read the signature: they check the
checksum, as before. A signature is a guarantee only where it is checked, and
checked where the agent cannot change the answer: in CI, by `invar approval
verify` on CI's own binary, against the base branch's list.

---

## Troubleshooting

**`error: unrecognized subcommand 'init'`, or any command missing.** An older
`invar` is earlier on your `PATH`, often from a `cargo install` in
`~/.cargo/bin`. Find every copy and remove the old one:

```bash
which -a invar
for b in $(which -a invar); do echo "$b"; "$b" --version; done
hash -r
```

**A hook error with exit code 127, "no binary for …".** The plugin has no
binary for this platform, or the plugin was copied without its `bin/`
directory. Install from the `dist` branch as above, never from `main`: `main`
holds no binaries.

**An agent stops at once, and says the Plan changed or `acceptance:` is
unknown.** The agents run `invar` through their Bash tool, which takes the first
`invar` on `PATH`. If an older CLI is there (a `cargo install` from before
0.1.0), it reads the Plan differently from the plugin's. Hooks are not affected,
because they name the plugin's binary. Run `which -a invar` as above and remove
or update the old copy. The main session refuses to start anything when
`invar plan check` prints no `acceptance:` line, for the same reason.

**`invar acceptance lock` says "the tests did not run".** The runner could not
even load the tests (a config error, a missing extension, the app failing to
boot) and wrote an empty report. The message shows the end of its output. Run
the `run` command by hand with one test file to see the full error.

**`SessionStart` hook error: "not inside an invar project".** The plugin is
enabled in a project where `invar init` has not run. Run it, or install the
plugin per project instead of for your user.

---

## For maintainers: publishing a release

`.github/workflows/release.yml` builds the binaries (static musl for Linux,
both macOS architectures), attests their provenance, publishes the plugin with
them on a branch, and attaches them with `SHA256SUMS` to a GitHub release for
the tag. The tag decides the branch:

| Tag | Branch | Marketplace | GitHub release |
|---|---|---|---|
| `v1.2.0` | `dist` | `invar` | a release |
| `v1.2.0-beta.1`, any tag with a pre-release part | `dist-beta` | `invar-beta` | a pre-release, never the latest |

Users install the plugin from `dist`. Of this workflow, only a stable tag
changes it. Before it builds anything, the workflow fails when the tag,
`plugin/.claude-plugin/plugin.json` and `core/Cargo.toml` do not name the same
version, or when the tag is not `vMAJOR.MINOR.PATCH` with an optional
`-pre-release` part (`.github/release/channel.py`). A manual run (**Run
workflow**) of this workflow builds and checks the same way and publishes
nothing: no branch, no release, no attestation.

> **Warning: never start Run workflow from a tag or branch older than #273.**
> GitHub runs the `release.yml` of the ref you pick, not `main`'s, and the
> one before #273 force-pushes `dist` on a manual run, replacing the stable
> version for every user. The same holds for a pushed `v*` tag: it runs the
> `release.yml` of the commit it points to, and before #273 every `v*` tag,
> a beta's too, force-pushed `dist`. Tag only commits that contain
> `.github/release/channel.py`.

Attestations need a public repository (on a private one they need GitHub
Enterprise Cloud): on a private repository the workflow stops at
**Attest build provenance**, before it publishes anything.

1. **Bump the version** in `plugin/.claude-plugin/plugin.json` and in
   `core/Cargo.toml`, to the same value. Users only receive a release whose
   plugin version changed: with the same version, their cached copy stays.
2. Merge to `main`.
3. Tag and push:

   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```

4. Check that the workflow ran, that `dist` holds
   `invar/bin/invar-linux-x86_64`, `invar-darwin-arm64` and
   `invar-darwin-x86_64`, and that the release has the same three files and
   `SHA256SUMS`.
5. Put that version's section of `CHANGELOG.md` into the release notes:
   `gh release edit v1.0.0 --notes-file <file>`.

Never commit a binary to `main`; `core/tests/plugin.rs` fails if one appears.

### A beta

The same steps, with a pre-release version, such as `1.2.0-beta.1`:

1. **Bump the version** to it in `plugin/.claude-plugin/plugin.json` and
   `core/Cargo.toml`, run `cargo update -p invar --offline` in `core/` for
   `Cargo.lock`, and merge to `main`.
2. Tag and push `v1.2.0-beta.1`. The workflow publishes on `dist-beta`, as the
   marketplace `invar-beta`, and the release is a pre-release.
3. Check that `git ls-remote origin dist` gives the same commit as before the
   tag, and that `gh release view --json tagName` still names the last stable
   release.
4. Testers install it as in [Installing a beta](#installing-a-beta). A next
   beta is `1.2.0-beta.2`, and the release itself `1.2.0`, which publishes on
   `dist` and leaves `dist-beta` as it was.

When a beta needs the VS Code extension of the same commit, give testers its
`.vsix` and push no `vscode-v*` tag: that tag publishes to both registries,
for everyone. Build it from the beta's tag, without changing its version:

```bash
git checkout v1.2.0-beta.1
cd editors/vscode && npm ci && npm run package
```

`npm run package` writes `editors/vscode/invar.vsix`.

### The VS Code extension

The extension in `editors/vscode/` has its own tag, `vscode-vX.Y.Z`. Its major
version is that of the Invar release it is made for; its minor and patch
versions are its own, a minor for a release that adds something, a patch for
one that only fixes. Release Invar first: the extension reads
`invar plan render --json` from the released CLI.

1. **Bump the version** in `editors/vscode/package.json` (`npm version X.Y.Z
   --no-git-tag-version` in `editors/vscode/`, which updates the lock file too)
   and add its section to `editors/vscode/CHANGELOG.md`. Merge to `main`.
2. Tag and push:

   ```bash
   git tag vscode-vX.Y.Z
   git push origin vscode-vX.Y.Z
   ```

   `.github/workflows/vscode.yml` checks the tag against `package.json`, runs
   the extension's checks, and publishes the same `.vsix`, in this order: to
   Open VSX, to a GitHub release that is not marked latest, and last to the VS
   Code Marketplace, tried up to three times 30 seconds apart. Each registry
   checks the version and refuses one it already has.

The Marketplace is published with **trusted publishing**, without a stored
token: the workflow runs `vsce publish --oidc`, which exchanges the run's
GitHub OIDC token for a short-lived Marketplace token. The Marketplace accepts
it only because the publisher `invar` has a policy for it, set once on
[the publisher page](https://marketplace.visualstudio.com/manage/publishers/invar)
under **Trusted Publishing**: provider *GitHub Actions*, repository owner
`radomirbrkovic`, repository `invar`, workflow `vscode.yml`, no environment.
Renaming the workflow file, or moving the repository, needs the policy changed
too. If the Marketplace step fails all three tries, during an outage or because
trusted publishing fails, the job fails with Open VSX and the GitHub release
already done: upload the `.vsix` from the release by hand on the publisher page
(**⋯ → Update**). Do not push the tag again: Open VSX would refuse the version
it already has.

Open VSX needs one secret, `OVSX_PAT`: an access token from
[open-vsx.org](https://open-vsx.org) (sign in with GitHub, link an Eclipse
account and sign the publisher agreement), for the namespace `invar`,
created once with `npx ovsx create-namespace invar -p <token>`.

For local development of the plugin itself, see `plugin/NOTES.md` §3:
`claude --plugin-dir plugin`, with a locally built binary copied to
`plugin/bin/invar-<os>-<arch>`.
