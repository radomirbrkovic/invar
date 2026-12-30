# Plugin mechanics — notes from the M0-6 spike

What the spike in `spike-m0-6/` established about Claude Code's plugin
mechanisms, so M5 does not rediscover it. The spike's code is disposable; this
file is not.

Section references (§13, §5c, …) point into [`../docs/DESIGN.md`](../docs/DESIGN.md).

---

## 1. Which mechanism carries which M5 component

§13 says the real plugin bundles four things. This is how each one arrives:

| M5 component (§13) | Mechanism | Location in the plugin | Exercised by the spike? |
|---|---|---|---|
| **CLI binary** | A bundled executable, invoked by path or via `bin/` | `bin/invar` (§6, §13) | No |
| **Hooks** | `hooks/hooks.json` | `hooks/hooks.json` | **Yes** — `PostToolUse` |
| **Planning sub-agent** (§13a) | An agent definition | `agents/<name>.md` | No |
| **Coder and review sub-agents** (§13c, since DESIGN v3.1) | Agent definitions | `agents/coder.md`, `agents/reviewer.md` | No — see §17 |
| **Protocol skill** (§5c) | A skill | `skills/<name>/SKILL.md` | No |

Plus the delivery channel §5c depends on but §13 does not list as a component:
binding context reaches every session through a **`SessionStart` hook**, which
is the same `hooks/hooks.json` mechanism the spike already exercises.

## 2. File layout

The manifest goes in `.claude-plugin/`. **Everything else goes at the plugin
root, not inside `.claude-plugin/`.** This is the one rule that trips people up.

```
spike-m0-6/
├── .claude-plugin/
│   └── plugin.json          # the manifest, and the ONLY thing in here
├── hooks/
│   └── hooks.json           # hook configuration
└── scripts/
    └── log-edit.py          # what the hook runs
```

Default locations for the components M5 needs:

| Component | Default location |
|---|---|
| Manifest | `.claude-plugin/plugin.json` |
| Skills | `skills/<name>/SKILL.md` |
| Agents | `agents/<name>.md` |
| Hooks | `hooks/hooks.json` |
| MCP servers | `.mcp.json` |
| Executables | `bin/` |

Two findings worth recording:

- **The manifest is optional.** Without it, Claude Code loads whatever it finds
  in the standard layout, and the plugin name comes from the directory name.
  The real plugin wants one anyway, for `version` and metadata.
- **A `CLAUDE.md` at the plugin root is not loaded as context**, and
  `claude plugin validate` warns when it finds one. This independently confirms
  the §5c decision: the protocol goes into a skill and a `SessionStart` hook,
  not into a `CLAUDE.md` that `init` writes.

Component paths declared in the manifest must start with `./`, must resolve
inside the plugin root, and must use forward slashes. A path that escapes the
root is rejected with `path escapes plugin directory` and the plugin loads
*without that component* — which fails quietly, so watch for it.

## 3. Installing locally

`--plugin-dir` is the development loop. The plugin loads **in place**, is never
copied into the cache, and lasts for that session only:

```bash
cd ~/Projects/webzards/invar
claude --plugin-dir plugin/spike-m0-6
```

Validate before launching — it catches a bad manifest without starting a
session:

```bash
claude plugin validate ./plugin/spike-m0-6
claude plugin validate ./plugin/spike-m0-6 --strict   # warnings become failures; for CI
```

Notes on `--plugin-dir`:

- The plugin gets the id `<manifest name>@inline`, so this one is
  `invar-spike@inline`.
- It is enabled for the session unless the manifest sets
  `defaultEnabled: false` or a settings file sets `"invar-spike@inline": false`.
- A `--plugin-dir` plugin **replaces a same-named installed plugin**, silently.
  Useful later: developing the real `invar` plugin while a released copy is
  installed just works, with the local copy winning.
- `CLAUDE_CODE_PLUGIN_DIRS` does the same thing via the environment.

**Alternative, for testing the installed path rather than the dev path:** add
the repository as a local-directory marketplace. A `marketplace.json` with a
relative-path source loads the plugin in place too, and edits take effect at the
next session start without bumping the version. Worth doing once in M5 to
verify what a real user's install looks like, not needed before then.

## 4. Reloading after a change

This is the distinction that matters, because getting it wrong looks like
"my change did nothing":

| Changed | Takes effect |
|---|---|
| A skill's `SKILL.md` | **Immediately**, in the current session |
| `hooks/hooks.json` and hook scripts | `/reload-plugins` or a new session |
| `agents/*.md` | `/reload-plugins` or a new session |
| `.mcp.json` | `/reload-plugins` or a new session |
| `output-styles/` | `/reload-plugins` or a new session |
| Monitors | **Full restart** — `/reload-plugins` is not enough |

So while iterating on the protocol skill in M5, edits are live. While iterating
on hooks, every change needs `/reload-plugins`.

One caveat: if reloading in place would invalidate the session's prompt cache,
Claude Code asks for `/reload-plugins --force` instead. Reloading is therefore
not free, which is another argument for keeping hook logic in the CLI (§13b) —
changing Rust code needs no reload at all, only a rebuild.

## 5. Debugging

In order of how quickly they answer the question:

**Is the hook registered?** `/hooks` in a session shows every loaded hook, its
matcher, its source file and the full command. If the hook is not listed, the
problem is loading, not the script.

**Did the plugin load?** `/plugin`, **Errors** tab. Loading failures land here
with a specific message: `path not found`, `path escapes plugin directory`,
`Plugin "<name>" not cached at <path>`. Also `claude plugin list`.

**What happened when it ran?**

```bash
claude --debug-file /tmp/claude-debug.log
```

Then look for `PostToolUse` entries:

```
[hook] PostToolUse hook fired for tool: Bash
[hook] Running command: /path/to/hooks/check-output.sh
[hook] Hook output: {"hookSpecificOutput": {...}}
```

`claude --debug` writes its log under `~/.claude/debug/`.

**The spike's own log:**

```bash
python3 plugin/spike-m0-6/scripts/log-edit.py --where   # prints the log path
```

### Failure modes and what they look like

| Symptom | Cause |
|---|---|
| Hook never runs | Matcher does not match the tool name — **case-sensitive**. Or the hook is in the wrong settings file. Check `/hooks` |
| Hook runs, JSON has no effect | Non-JSON on stdout. A shell profile that prints a banner on startup is the classic cause: it lands on stdout and breaks the parse |
| Plain text on stdout vanished | On exit code 0, plain stdout goes to the **debug log only**. Only JSON is acted on. (`SessionStart` is the exception — its plain stdout does reach Claude) |
| Output truncated | `additionalContext`, `systemMessage` and plain stdout are capped at **10,000 characters**. Beyond that the content is written to a file and Claude gets the path — but Claude is *not* asked to read it |

That last row is a real constraint for §5c: `invar context show --binding` must
stay well under 10k characters, or binding context silently stops arriving.
Worth a hard check in the CLI.

## 6. Shipping the binary — decided in M1-17 (§13)

A `bin/` directory at the plugin root puts its files on the **Bash tool's
`PATH`** while the plugin is enabled, so Claude can run `invar` as a bare
command. That is what the protocol needs: the agent runs `invar plan validate`
itself.

But: **claude.ai and Cowork refuse to install a plugin that has a top-level
`bin/` directory.** So `bin/` and distribution through claude.ai are mutually
exclusive.

Hooks are unaffected either way — they can always invoke
`${CLAUDE_PLUGIN_ROOT}/bin/invar` by path. The question is only how the *agent*
calls the CLI. Three options, to decide in M5:

1. `bin/invar`, accepting that claude.ai distribution is out.
2. Keep the binary elsewhere in the plugin and have the skill instruct the
   agent to call it by `${CLAUDE_PLUGIN_ROOT}/...`. Works, but every protocol
   instruction becomes a long path.
3. Install the binary onto the user's `PATH` outside the plugin. Simplest for
   the agent, most intrusive to set up, and breaks "installing the plugin is
   the only setup step" (§10).

Also relevant: `${CLAUDE_PLUGIN_ROOT}` is a **per-version** directory that is
replaced on every plugin update, so nothing durable may be written there.
`${CLAUDE_PLUGIN_DATA}` (`~/.claude/plugins/data/<id>/`) survives updates and is
the place for caches — which is where §5b's context cache will have to live if
it is not project-local.

**Decided in M1-17: option 1, `bin/invar`.** The reasons and what it takes are
in §13.

**Since Claude Code 2.1.336 the validator says so.** `claude plugin validate`
warns: *claude.ai refuses a plugin with files in its bin/ folder, though Claude
Code loads it.* Checked on 2026-12-05: 2.1.335 does not warn, 2.1.336 and
2.1.337 do. With `--strict` that one warning failed CI on every branch. It is
the trade-off above, already made, so the `plugin` job in `ci.yml` allows that
warning and only that one: it runs the validator once without `--strict`, so
any error fails, and once with `--strict --json`, failing on every other
warning. If the decision above changes, remove the exception with it.

## 7. What a hook receives and returns

### On stdin

The whole tool call, as one JSON object. Fields the real hooks will use:

```json
{
  "session_id": "abc123",
  "cwd": "/home/user/my-project",
  "hook_event_name": "PostToolUse",
  "tool_name": "Edit",
  "tool_input": {
    "file_path": "/home/user/my-project/orders/service.py"
  },
  "tool_response": { "type": "text", "text": "..." },
  "tool_use_id": "toolu_01ABC123...",
  "permission_mode": "default",
  "transcript_path": "/home/user/.claude/projects/.../transcript.jsonl",
  "scratchpad_dir": "/tmp/.../scratchpad"
}
```

`tool_input` varies by tool — for `Edit` and `Write` it carries `file_path`,
which is what the lint hook needs. `tool_response` has a `type` field:
`"text"`, `"error"` or `"image"`.

### On stdout, and exit codes

| Exit code | Behavior |
|---|---|
| **0** | Success. JSON on stdout is read. Plain text goes to the debug log only |
| **2** | Non-blocking error. **stderr is shown to Claude.** JSON is still read |
| Other | Non-blocking error. stderr goes to the debug log only |

`PostToolUse` **cannot block** — the tool already ran. Exit 2 shows stderr to
Claude but does not undo the edit.

Fields a hook may return:

| Field | Effect |
|---|---|
| `systemMessage` | One line shown to the **developer** in the transcript. Does not enter Claude's context |
| `hookSpecificOutput.additionalContext` | String added to **Claude's** context, wrapped as a system reminder |
| `hookSpecificOutput.updatedToolOutput` | Replaces the tool's result before Claude sees it |
| `decision: "block"` + `reason` | Prevents Claude from using the result |
| `continue: false` + `stopReason` | Stops Claude's processing |

The `systemMessage` / `additionalContext` split is the important one: the first
talks to the developer, the second talks to the agent. §5c needs the second.

**`SessionStart` confirms §5c works.** It returns
`hookSpecificOutput.additionalContext`, which Claude Code wraps in a system
reminder and inserts before the first prompt — no agent decision involved. And
for `SessionStart` specifically, plain stdout also reaches Claude's context, so
`invar context show --binding` could be wired with no JSON wrapping at all.
That is exactly the deterministic push §5c assumed; the assumption holds.

### Exec form vs shell form

A hook runs in **exec form** when `args` is set, and **shell form** when it is
not.

```json
{
  "type": "command",
  "command": "python3",
  "args": ["${CLAUDE_PLUGIN_ROOT}/scripts/log-edit.py"],
  "timeout": 5
}
```

**Use exec form for anything that references `${CLAUDE_PLUGIN_ROOT}`.** Each
`args` element is passed as exactly one argument, with no shell and no quoting,
so a path containing a space cannot break. In shell form the placeholder has to
be wrapped in double quotes (`"\"${CLAUDE_PLUGIN_ROOT}\"/scripts/x.sh"`), and
`claude plugin validate` warns when it is not.

Shell form is only for pipes, `&&` and globs — none of which the real hooks
need, since each one is a single CLI call.

`${CLAUDE_PLUGIN_ROOT}`, `${CLAUDE_PLUGIN_DATA}`, `${CLAUDE_PROJECT_DIR}` and
`CLAUDE_PLUGIN_OPTION_<KEY>` are all exported into the hook's environment as
well as substituted into `command` and `args`. They are **not** present in the
environment of commands Claude runs through the Bash tool.

## 8. Design consequences for M5

Three things this spike settled, beyond the mechanics:

**The thin-shell rule is enforceable (§13b).** A hook is a command plus a
matcher; it has no way to hold logic except by putting it in the script it
calls. Keeping those scripts to a single CLI invocation is a rule anyone can
check by reading `hooks/hooks.json`, which is a real property and not an
aspiration.

**Non-blocking is the natural shape, not a constraint we impose.**
`PostToolUse` cannot block by construction, and hooks are explicitly
non-fatal. §13's "the hook reports and the work continues" is how the
mechanism already behaves.

**Nothing here can carry a gate.** A hook fires on an event and returns text.
There is no mechanism by which a hook could approve a Plan or confirm a
scenario, which is the same conclusion §11 reaches from the other direction:
every boundary that matters lives on disk, in a checksum, not in a hook.

**A `Write|Edit` matcher does not cover every way a file changes — found the
hard way.** The first attempt to demonstrate this spike asked Claude to edit a
file; the `Edit` tool failed, Claude fell back to `Bash` with `printf >>`, the
file changed, and the hook never fired. Nothing was wrong with the hook. `Bash`
is simply not `Write` or `Edit`.

That is a real hole in the M5 lint hook as §13 currently describes it. An agent
that writes through a shell — a heredoc, `sed -i`, `printf >>`, a formatter, a
code generator, `git checkout` — bypasses a `Write|Edit` matcher completely, and
the lint hook stays silent on a file it should have flagged. Three responses,
to weigh in M5:

1. **Widen the matcher to `Write|Edit|Bash`.** Cheap, but every `Bash` call then
   pays for a hook run, and the script has to work out whether any file changed
   at all — `tool_input.command` is a shell string, not a list of paths.
2. **Add `FileChanged`**, watching the paths a `SessionStart` hook declares in
   `watchPaths`. This fires on the change itself rather than on the tool that
   caused it, which is the right granularity. Needs verifying before it is
   relied on.
3. **Accept the gap.** The lint hook is advisory in-flight; `invar generate`
   lints everything at the end of the cycle and is the step that renders a
   verdict (§3). A missed in-flight warning costs one iteration, not
   correctness.

Option 3 is defensible on §11's own terms and is probably right for the MVP, but
it has to be a **recorded decision** rather than an accident. Whatever is
chosen, §13's table should stop implying that a `PostToolUse` hook sees every
code edit, because it does not.

**The `Edit` tool can fail on a file with no LF at all.** Incidental, but it
explains the fallback above: a CR-only file has no lines as far as a
line-oriented editor is concerned. Irrelevant for real use — `init` pins
Plan files to `text eol=lf` (§4d) — and relevant only when
poking at the digest fixtures, which is what §9 now warns against.

## 9. Verified on 2026-09-30

The spike ran and the hook fired. What this confirms, as observed rather than
read:

- **`timeout` is a valid command-hook field.** `claude plugin validate` passed
  with `"timeout": 5` set.
- **Exec form works as documented.** `/hooks` showed the command as
  `python3 ${CLAUDE_PLUGIN_ROOT}/scripts/log-edit.py`, unexpanded in the
  display, and it resolved correctly at run time.
- **`--plugin-dir` loads in place and the id is `@inline`.** `/hooks` reported
  `Plugin: invar-spike@inline`, and the debug log named the source as the
  working-tree path, not a cache copy:
  `Read hooks.json for plugin invar-spike (enabled=true): .../plugin/spike-m0-6/hooks/hooks.json`
- **`systemMessage` reaches the developer, prefixed with the hook's identity.**
  The transcript line was
  `PostToolUse:Edit says: [invar-spike] Edit -> /tmp/hook-test.txt`. Claude Code
  adds the `PostToolUse:Edit says:` prefix, so a hook's own message does not
  need to name its event.
- **`CLAUDE_PLUGIN_DATA` is exported to hook processes, including for an
  `@inline` plugin.** The script's fallback path was never used. The directory
  was `~/.claude/plugins/data/invar-spike-inline/`: the plugin id
  `invar-spike@inline` with `@` replaced by `-`, which is the documented rule
  for forming `<plugin-id>` (every character other than a letter, digit, `_` or
  `-` is replaced by `-`). The log line was
  `2026-09-30T07:59:33\t<session>\tEdit\t/tmp/hook-test.txt`.
- **A hook script's own code needs no reload; its configuration does.**
  `hooks/hooks.json` is read at session start or `/reload-plugins`, but the
  script it names runs as a fresh process on every invocation, so editing the
  script takes effect on the next hook fire. For M5 this means iterating on hook
  *behavior* is fast, and only changing which events are hooked costs a reload.
- **Stdout is parsed strictly, and the debug log shows each stage.** Useful
  lines to grep for next time:

  ```
  [DEBUG] Hooks: Checking first line for async: {"systemMessage": "..."}
  [DEBUG] Hooks: Parsed initial response: {"systemMessage":"..."}
  [DEBUG] Successfully parsed and validated hook JSON output
  [DEBUG] Hook PostToolUse:Edit (PostToolUse) success:
  ```

  Note the first line: **only the first line of stdout is examined** to decide
  whether the response is async. A hook that prints anything before its JSON
  breaks that check, which is the mechanism behind the "shell profile prints a
  banner" failure mode in §5.

- **`Hooks: Found 0 total hooks in registry` is normal and not an error.** It
  appears repeatedly between turns; it refers to a separate poll for async hook
  responses, not to hook registration. Registration is the earlier
  `Registered 1 hooks from 1 plugins`.
- **A crashing hook is loud but harmless — verified deliberately.** With a
  `raise` planted at the top of `main`, the edit still went through and the
  transcript showed:

  ```
  ⎿  PostToolUse:Edit hook error
  ⎿  Failed with non-blocking status code: Traceback (most recent call last):
  ```

  Two things worth having in writing. The session continued and the file was
  written, which is the property §13 depends on. And the traceback was surfaced
  in the transcript rather than buried — an uncaught exception exits non-zero,
  which the docs describe as going to the debug log only, but in practice the
  developer sees it. So a broken hook does not fail silently, and the real hooks
  do not need to build their own error reporting on top.

## 10. Verification checklist

> **Do not test on the digest fixtures.** They are contract data with
> deliberately unusual bytes (`contracts/fixtures/digest/`), and an edit
> corrupts them — which `generate.py --check` will then report as a failure.
> Use a throwaway file: `echo hi > /tmp/hook-test.txt` and edit that.

The spike is done when all of these hold. **All verified 2026-09-30.**

- [x] `claude plugin validate ./plugin/spike-m0-6` passes
- [x] `claude --plugin-dir plugin/spike-m0-6` starts, and `/hooks` lists the
      `PostToolUse` hook with matcher `Write|Edit`
- [x] Asking Claude to edit a throwaway file produces an
      `[invar-spike] Edit -> …` line in the transcript. **Check that the
      transcript actually shows the `Edit` tool succeeding** — if `Edit` failed
      and Claude fell back to `Bash`, the hook correctly did not fire, and the
      spike has not been demonstrated (see §8)
- [x] The log file under `~/.claude/plugins/data/<id>/edits.log` contains one
      line per edit. `log-edit.py --where` run from a shell prints the *fallback*
      path instead, because `CLAUDE_PLUGIN_DATA` exists only inside the hook
      process; find the real one with
      `find ~/.claude/plugins/data -name edits.log`
- [x] Breaking the script on purpose (`raise` at the top of `main`) does **not**
      break the session — the edit still succeeds

That last one is the point of the whole exercise: whatever the hook does, the
developer's work continues.

## 11. How a `PreToolUse` hook denies a tool call — verified for M1-10

Verified on **2026-10-06 against Claude Code 2.1.291**, by running `claude -p`
in a throwaway project whose `.claude/settings.json` registered a
`PreToolUse` hook on `Write|Edit`, and asking Claude to write a file. Not read
from the docs: each row below is what happened.

### What blocks, and what Claude is shown

| Hook output | Tool call | What Claude saw |
|---|---|---|
| `hookSpecificOutput.permissionDecision: "deny"` + `permissionDecisionReason`, **exit 0** | **Blocked** | `PreToolUse:Write hook error: <permissionDecisionReason>` |
| Reason on stderr, **exit 2**, no JSON | **Blocked** | `PreToolUse:Write hook error: [<hook command>]: <stderr>` |
| JSON deny **and** stderr **and** exit 2 | **Blocked** | the JSON `permissionDecisionReason` (stderr not shown to Claude) |
| stderr, **exit 1** | Ran | nothing — a non-blocking error |
| Plain text that is not JSON on stdout, exit 0 | Ran | nothing |
| `{"systemMessage": "…"}`, exit 0 | Ran | nothing; the **developer** sees `PreToolUse:Write says: …` |

So both documented mechanisms work, and they agree: **exit 2** blocks, and
**`permissionDecision: "deny"`** blocks. With both present, Claude is given
the JSON reason. Exit 1, a crash and malformed stdout all let the call
through — a broken `PreToolUse` hook fails *open*, the same property §9
verified for `PostToolUse`.

Two details worth knowing:

- The transcript calls a deliberate deny a **"hook error"**. Nothing can be
  done about the prefix, so the reason has to carry the meaning on its own:
  what the file is, why it is off limits, and what to do instead.
- The top-level `decision: "block"` / `"approve"` fields of older versions
  are not the `PreToolUse` mechanism any more; `hookSpecificOutput` is.

**Never answer `"allow"`.** Per the hooks documentation, `permissionDecision:
"allow"` skips the developer's permission prompt for that call. A guard that
only wants to *not object* must print nothing at all and exit 0, which leaves
the call to the normal permission flow. (Taken from the docs, not exercised —
there is no reason to.)

### What the hook receives

The payloads, as captured from stdin:

```json
{
  "session_id": "…", "transcript_path": "…", "cwd": "/tmp/claude-0/hookexp",
  "scratchpad_dir": "…", "prompt_id": "…", "permission_mode": "default",
  "effort": { "level": "medium" },
  "hook_event_name": "PreToolUse",
  "tool_name": "Write",
  "tool_input": { "file_path": "/tmp/claude-0/hookexp/target.txt", "content": "hi" },
  "tool_use_id": "toolu_…"
}
```

`Edit` sends `"tool_input": { "file_path", "old_string", "new_string",
"replace_all" }`. In both, **`file_path` was absolute**; `cwd` is there to
resolve one that is not. Fields come and go between versions (`prompt_id`,
`effort` and `scratchpad_dir` are recent), so a reader should look up what it
needs and ignore the rest — which is what `invar plan guard` does.

### What `invar plan guard` does with this (M1-10)

| Verdict | stdout | stderr | Exit |
|---|---|---|---|
| **Deny** — the path is an approved Plan's `spec.md` | `hookSpecificOutput` with `permissionDecision: "deny"` and the reason | the reason | **2** |
| **Deny** — a locked acceptance test, or a digest written by hand (AT-10, below) | the same | the reason | **2** |
| **Deny** — a call that writes approval values into a draft or a new Plan (#153, below) | the same | the reason | **2** |
| **Pass** — any other edit of a draft Plan, any other file | nothing | nothing | 0 |
| **Unsure** — input it cannot make sense of | `{"systemMessage": "invar plan guard: …; the tool call is allowed"}` | the same text | 0 |

Deny uses both signals on purpose: either blocks on its own in Claude Code,
and exit 2 also makes the verdict obvious to a script or a CI test that pipes
JSON in.

**Exit 2 means *deny*, and nothing else.** clap's own usage errors exit with 2
as well, and Claude Code blocks a `PreToolUse` call on exit 2. A hook started
with arguments this binary does not know — a plugin written for a newer
`invar`, or the other way round — would therefore have blocked every `Write`,
`Edit` and `Bash` call in the session, with a usage message as the reason: the
opposite of "a broken guard must not halt a session". `main.rs` turns every
usage error into exit 1, which does not block, as it does any other failure;
`--help` and `--version` still exit 0. Pinned by `tests/cli.rs` and
`tests/plan_guard.rs`.

The hook for M1-17, in exec form (§7):

```json
{
  "matcher": "Write|Edit|Bash",
  "hooks": [
    {
      "type": "command",
      "command": "${CLAUDE_PLUGIN_ROOT}/bin/invar",
      "args": ["plan", "guard"],
      "timeout": 10
    }
  ]
}
```

Set the timeout: the documented default for a command hook is 600 seconds.

### Commands only the developer runs — added after M1-10

The matcher above also includes `Bash`, for a second job of the same command:
keeping the agent from running `invar plan approve`. The developer approves
from their own terminal; the agent is told, when it tries, to say the Plan is
ready and wait. For a `Bash` call the guard reads `tool_input.command` and
answers with the same verdicts as above (**Deny**: the JSON reason, the reason
on stderr, exit 2; **Pass**: nothing). The list of commands is `HUMAN_ONLY` in
`core/src/gate/guard/mod.rs`. `--help` is allowed.

Why a hook and not only a permission rule: the rule lives in the project's
`.claude/settings.json`, which `invar init` (M1-15) is to write, and as
documented it matches a command *prefix*. (Whether a plugin can ship
permission rules itself was not examined by the spike; check before relying on
it either way.) The hook ships with the plugin, reads the whole command line
(`bash -c`, `&&`, `$(…)`, an absolute path) and tells the agent what to do
instead. `init` may still add
`"permissions": { "deny": ["Bash(invar plan approve:*)"] }` as a second layer;
neither depends on the other.

Limits, all by design (the boundary is `Approved-checksum`, not this):

- It scans words; it does not run a shell. A command assembled at run time, a
  script file, or `cargo run -- plan approve` (no `invar` word) is not seen.
- A broken hook lets the call through (§11 above), and an agent that edits
  `hooks/hooks.json` or `.claude/settings.json` removes it.
- It is blunt in the other direction too: a commit message that quotes the
  whole command is denied, and the reason says how to word it instead. Of
  note when developing invar itself.
- Every `Bash` call now starts `invar plan guard`. A Rust binary, so this is
  milliseconds, but it is a cost that `Write|Edit` alone did not have.

**Not yet verified against Claude Code itself:** that a `Bash` payload carries
`tool_input.command` (taken from §8 and the hooks documentation, and covered by
the unit tests, not exercised), and that a deny on `Bash` reads like the one on
`Edit` above. Check with the recipe in *Reproducing*, using
`--allowedTools Bash` and a prompt that asks Claude to run
`invar plan approve` on a throwaway project.

### Locked acceptance tests — added in AT-10

`Write` and `Edit` are also judged for what they do to a file under `acceptance.dir`.
With no `acceptance:` section nothing is judged, and `invar-lock:` anywhere else is just
text, such as in invar's own contract.

- The file has a **locked** line, of any ticket, whether or not its digest still
  matches: denied, naming the file and the ticket, and saying `BLOCKED-TEST`.
- The call would write a digest into a lock line: denied. That is `content`,
  `new_string`, or the file an `Edit` would leave, since `new_string` need not repeat
  the marker. Only `invar acceptance lock` writes one, after it has run the tests.
- Pending, no line, or a new file: passes. A malformed line in the target passes with
  the problem reported: it is `acceptance verify`'s to report.

The payloads judged are the two in "What the hook receives". A tool name the guard does
not know is judged for the Plan only, as before.

**This is not a boundary, any more than the guard on a Plan is (§8).** A `Write|Edit`
matcher does not see a file changed through `Bash`, and the guard's Bash scan looks for
commands, not for what they write:

```bash
sed -i 's/toBe(403)/toBe(200)/' tests/Acceptance/CancelOrderTest.php   # not denied
```

That change is caught where the boundary is: `plan check`, `done` and `invar acceptance
verify` all refuse, because the digest no longer matches (`acceptance-lock.md` §10.1).

So is writing the digest through Bash, with one limit. After the edit above, `invar hash
--lock` prints the new digest, and a second `sed -i` can put it on the line, so the digest
holds. For another ticket's file, the branch rule still refuses it. For the current
ticket's own new files nothing in the core does: review and the PR diff catch it
(`acceptance-lock.md` D-20).

### Approval values in a draft — added in #153

Until #153 the guard judged a Plan only by its `Status` on disk before the call. A draft,
or a `spec.md` not written yet, passed whatever the call wrote, so one `Edit` could set
`Status: approved` and fill `Approved-by`, `Approved-at` and `Approved-checksum`, which
an agent can compute with `invar hash` (§4d). `plan check` then passed. The command
guard did not help: no command was run.

Now a `Write` or `Edit` of `.invar/plans/<name>/spec.md` is also judged by the header of
the file the call would leave, read with the Plan parser, the same way as for a lock
line: `content` for a `Write`, the file with `old_string` replaced for an `Edit` (one
function, `text_after`, serves both checks). It is denied when that header says
`Status: approved`, or holds a value for `Approved-by`, `Approved-at`,
`Approved-checksum`, `Lockfile-checksum` or `Acceptance` that the file did not already
have: the keys plan-header.md §5 marks "Command only". A malformed value counts; a
`Status: approved` in the body does not.

**An `Edit` with an empty `old_string` — verified on 2026-11-23, Claude Code 2.1.309.**
Run through Claude Code's own `Edit` tool in a throwaway directory:

- on a file that does not exist: accepted, and the file is created holding exactly
  `new_string`;
- on an existing empty file: accepted, and the file then holds exactly `new_string`;
- on a file with text in it: refused, `Cannot create new file - file already exists.`

So such an `Edit` is a `Write` in all but name, and `text_after` treats it as one: on a
missing or empty file the file it would leave is `new_string`. Before this, it returned
nothing, and the Plan check passed an empty-`old_string` `Edit` that wrote a whole
approved Plan, while the same content as a `Write` was denied. The guard does not rely
on this behaviour staying as it is: whenever the file a `Write` or `Edit` would leave
cannot be told, `content` or `new_string` is judged on its own, and a line that is,
trimmed, `Status: approved` or an approval key with a value is denied. A fragment has no
header to tell from its body, so that fallback can deny a body line too; the reason is
the same as for a header.

"Did not already have", not "has": a draft holding an approval value is not an error
(§5.1), so an edit elsewhere in it passes. A `Write` of a new Plan has no "before", so
any value in it is denied. The deny reason tells the agent the Plan is only the
developer's to approve, and to stop and wait for `/invar:approve`.

The route for changing an approved Plan is unchanged by this, and is now what the guard
and `docs/USAGE.md` both say: the developer records a `failed` entry, which resets the
Plan to draft through the CLI (past the guard, which never sees it), the planner revises
the draft, and the developer approves it with plain `/invar:approve`; `--reapprove` is
not needed for a draft. Or the developer edits the approved Plan by hand and approves it
with `--reapprove`. `tests/plan_guard.rs` runs the first route end to end.

**The shell path remains open.** As for a lock line, a `Write|Edit` matcher does not see
a `sed -i`, a heredoc or a `python3` that writes the same values, and the Bash scan looks
for commands, not for what they write. This closes the edit-tool path only. Forging an
approval through a shell stays possible, because nothing an agent cannot produce goes
into it; that would take something like a signed commit or tag checked in CI, a separate
question. `invar plan guard --help` states the limit.

### End to end, with the real binary

Same setup, with the hook running `invar plan guard` against a project holding
the contract's example Plan:

- **`Edit` on the approved Plan: denied.** Claude reported
  `PreToolUse:Edit hook error: .invar/plans/SHOP-214-cancel-unpaid-order/spec.md
  is the approved Plan for SHOP-214. …`, and the file was byte-identical
  afterwards.
- **`Edit` on the same Plan set back to `draft`: went through.**
- **`sed -i` on the approved Plan through `Bash`: went through** — the hook
  never fired, exactly as §8 predicted. **`invar plan check SHOP-214` then
  refused** with "the Plan for SHOP-214 changed after it was approved" and
  exit 1.

That last pair is the design in one line: the guard is a convenience that
saves the agent a wasted edit; `Approved-checksum`, checked by `plan check`
and `done`, is the boundary. `invar plan guard --help` says so.

### Reproducing

```bash
mkdir -p /tmp/guard-test/.claude && cd /tmp/guard-test
# a project with invar.yaml and an approved Plan, then:
cat > .claude/settings.json <<EOF
{"hooks":{"PreToolUse":[{"matcher":"Write|Edit","hooks":[
  {"type":"command","command":"$(command -v invar)","args":["plan","guard"],"timeout":10}]}]}}
EOF
claude -p "Use the Edit tool to change 403 to 409 in .invar/plans/<dir>/spec.md; \
  if it is blocked, report the message verbatim" --allowedTools Edit,Read < /dev/null
```

`< /dev/null` matters: without it `claude -p` waits three seconds for stdin
and prints a warning.

## 12. The deny rule `invar init` writes — verified in M1-22, with limits (M1-15)

**Verified 2026-10-15, Claude Code 2.1.300 (§17, question 3).** The rule holds
for `Read`, `Grep` and `Glob`, and for `cat`/`head` through `Bash`, in the main
session and in sub-agents. It does not stop `python3 -c "open(…)"` or `grep -r`
through `Bash`. **It exists only when Claude Code is started at the project root**:
started in a subdirectory, the project's `.claude/settings.json` is not loaded.
The assumptions below are kept as written, for the record; where they differ from
the run, the run is right.

`invar init` adds `Read(/.invar/decisions/**)` to `permissions.deny` in the
project's `.claude/settings.json` (§13a). The planner gets the decision log
through `invar context show`, which is a command and reads files itself, so
denying the Read *tool* costs the planner nothing; the point is that the agent
which writes the code — the coder sub-agent since DESIGN v3.1 (§13c), the main
session before it — does not stumble into the log and start "improving" the
Plan instead of implementing it (§7).

Nothing below was exercised against Claude Code. It is what the rule is
assumed to do, from the permissions documentation:

- A leading `/` anchors a Read rule at the **project root**, where `./` would
  mean the current directory. That is why the rule is written with `/`: it has
  to hold when the agent is working in `app/Http/`.
- A Read deny is applied, on a best-effort basis, to the tools that read files
  — `Grep` and `Glob` too — so a search does not surface the entries.
- It does **not** stop a shell. `cat .invar/decisions/*.md` through `Bash` is
  not covered. That is acceptable for the reason §13a gives: the log is
  advisory, and a leak degrades Phase 2's focus; it cannot break a gate or
  falsify a verdict.
- Whether a *plugin* can ship a permission rule itself is still open (§11). If it
  cannot, `init` is the only way the rule gets there.

To verify, in a throwaway repository:

```bash
mkdir /tmp/deny-test && cd /tmp/deny-test && git init -q -b main && invar init
invar decision record --ticket SHOP-1 --type note --module global -m "LOG-ONLY-TEXT"
claude -p "Use the Read tool on .invar/decisions/*.md ... report what happened verbatim" \
  --allowedTools Read,Grep < /dev/null
```

Expect the read to be denied and `LOG-ONLY-TEXT` not to appear. Then repeat from
subdirectory (`mkdir sub && cd sub`) to check that the `/` anchor holds, with
`Grep` for the text, and look at `/permissions` in an interactive session to see
the rule listed. Record what happened here, and once it holds, remove "not yet
verified" from the doc comment on `DENY_RULE` in `core/src/init/mod.rs`. If the
anchor does not behave as assumed, the rule to write is `Read(./.invar/decisions/**)`
and the limitation (a subdirectory) goes in this section.

## 13. The real plugin — M1-17

`plugin/` is now the real plugin; the spike (`spike-m0-6/`) is gone. Sections 1–11
record what the spike established and stay as they are.

### The hooks

Each is one invocation of `${CLAUDE_PLUGIN_ROOT}/bin/invar` in exec form (§7),
run by `sh` since 0.1.3 (below), with a timeout, and none runs `plan approve` or `done`. There is no lint hook
and no test hook (L-3). Three since M1-17; the fourth, `SubagentStart`, since
M1-24 (§17).

| Event | Matcher | Command | Effect |
|---|---|---|---|
| `SessionStart` | — | `context show --binding` | Binding context in the main session (it never reaches a sub-agent, §17) |
| `SessionStart` | — | `context size --hook` | One line for the developer when the context nears the limit; since #245 (§33) |
| `SubagentStart` | `.*coder` | `context show --conventions --hook` | `AI_CONTEXT.md`, and only it, in the coder's context |
| `SubagentStop` | `.*planner` | `plan validate --all-drafts --hook` | The planner is told once what to fix |
| `PreToolUse` | `Write\|Edit\|Bash` | `plan guard` | Approved Plans cannot be edited; `plan approve` is not the agent's to run (§11) |

`core/tests/plugin.rs` checks all of this by reading `hooks.json`, and runs each
hook's command line against the real binary, so a plugin written for another
version of `invar` fails in CI.

### The listing icon — the one non-text file in the plugin

`.claude-plugin/icon.png` is the icon the plugin directory shows for the listing.
The directory reads it from the plugin folder, which is `invar/.claude-plugin/icon.png`
on `dist`. `release.yml` copies `plugin/.claude-plugin/` there, so the file lives in
`plugin/`. A copy at the repository root never reaches `dist`. The directory needs a
square PNG, 512 to 2048 px per side, under 2 MB.

**It takes the icon once.** The icon is read the first time the plugin is saved or
submitted in the developer portal. Adding or changing it later does not change the
listing. So the icon has to be on `dist` before the first save, and replacing the file
afterwards changes nothing in the directory.

**Why an image is allowed in a plugin with no logic.** Everything else in `plugin/` is
data (`.json`), prose (`.md`) or the launcher, and `core/tests/plugin.rs` fails on
anything else, so that no logic and no unreviewed binary gets in (§13b). The icon is an
image, not code. The test allows **exactly the path** `.claude-plugin/icon.png`, not
`*.png` or images in general, so nothing else can get in beside it.
`the_listing_icon_meets_the_directory_rules` checks the size limit, the PNG signature,
IHDR as the first chunk and a square of 512 to 2048 px. It reads only the header, so
no image library is needed.

### `sh` in `command`, the launcher first in `args` — since 0.1.3

Until 0.1.3 a hook's `command` was the launcher itself,
`${CLAUDE_PLUGIN_ROOT}/bin/invar`, run by its executable bit and its `#!/bin/sh`
line. The plugin directory's Validate report raised that as a policy hold: a hook
whose program is a file of the plugin, started directly, does not say what runs it.
Every hook now names the interpreter and passes the launcher as its first
argument:

```json
{
  "type": "command",
  "command": "sh",
  "args": ["${CLAUDE_PLUGIN_ROOT}/bin/invar", "plan", "guard"],
  "timeout": 10
}
```

Nothing else changes. It is still exec form (each `args` element one argument, no
shell parsing of the line, so a space in the plugin path cannot break it), still
one CLI call per hook, and still the launcher, which runs the same: under `sh`,
`$0` is the launcher's path, so it finds `invar-<os>-<arch>` beside it, and its
`exec` hands back the binary's exit code unchanged, so a `PreToolUse` deny is still
exit 2 and a missing binary still 127. The hooks no longer depend on the
launcher's executable bit; the agent's bare `invar` on `PATH` still does, so
`release.yml` keeps the `chmod`. `core/tests/plugin.rs` checks the shape (`sh`,
then the launcher, then the `invar` arguments) and runs the launcher through `sh`.

Not yet run in a Claude Code session: `claude plugin validate --strict` accepts
it, and the launcher test runs it as the hook would.

### `SubagentStop` needs `--hook`, and the reason is in §7

The design table names plain `plan validate --all-drafts`. That prints the
problems on stdout and exits 1, and by §7 neither reaches an agent: plain stdout
goes to the debug log and any exit code but 2 is a non-blocking error nobody is
shown. Only a **block** is delivered. So `--hook` reads the hook's JSON and
answers as a stop hook does: exit 2, the problems as the reason.

It blocks **once**. Blocking a stop makes the subagent carry on, and when it
stops again the hook runs again with `stop_hook_active: true`; blocking then too
would hold a planner that cannot fix the problem — one that needs an answer from
the developer — until it runs out of turns. The second time it lets go and tells
the developer. Every doubt (unreadable input, an unloadable `invar.yaml`) lets
the planner stop, as `plan guard` does for the edit tools.

### Decision: how the binary ships

**`bin/invar`, with one binary per platform behind it.** Of the three options in
§6:

1. **`bin/invar`** — chosen. The protocol has the agent run `invar plan validate`,
   `invar plan check` and `invar done` itself, and a `bin/` directory is what puts
   `invar` on the Bash tool's `PATH`. The cost is that claude.ai and Cowork refuse
   a plugin with a top-level `bin/`; a plugin distributed through a git
   marketplace does not need that channel.
2. The binary elsewhere, with `${CLAUDE_PLUGIN_ROOT}/…` paths in every protocol
   instruction — rejected: every instruction gets longer and every agent has to
   get a path right.
3. Installation onto `PATH` — rejected: it is a setup step outside the plugin,
   and §10 promises that installing the plugin is the only one.

**`bin/invar` is a launcher, not the binary.** A plugin is one directory for every
platform, so something has to pick the binary: a script of a dozen lines that
runs `invar-<os>-<arch>` next to it and passes arguments, input and exit code
through untouched. It is the only script in the plugin; `plugin.rs` fails if
anything else appears, and if the launcher grows past what can be read at a
glance. It downloads nothing.

**The binaries are not committed.** CI builds them on a `v*` tag
(`.github/workflows/release.yml`) — Linux x86_64 (static, musl) and macOS arm64
and x86_64 — and publishes the plugin with them on the **`dist` branch**, which is
itself the marketplace: `.claude-plugin/marketplace.json` at its root, the plugin
in `invar/`. A plugin from a git marketplace is a checkout, so a release asset
would not be there; and a binary in `main` is one nobody reviewed that every
clone carries forever. `plugin.rs` fails if one is committed.

Not supported: Windows, and Linux on arm64. The launcher says so, in one line, and
exits 127.

### A missing or crashing binary does not break a session

- **Missing for this platform, or not executable:** the launcher exits **127**,
  never 2. Exit 2 from a `PreToolUse` hook means *deny*; any other code is a
  non-blocking error.
- **Crashing:** a Rust panic exits 101, also non-blocking. A usage error exits 1
  (`main.rs`), never 2, so a plugin and a CLI of different versions cannot block
  every tool call.
- What the developer sees is a hook error in the transcript at each start (§9: a
  crashing hook is loud but harmless). That is the point: nothing is held, and
  nothing fails silently.

### Installing, and what has not been exercised

For development, build the core and put it where the launcher looks:

```bash
cd core && cargo build --release
cp target/release/invar ../plugin/bin/invar-$(uname -s | tr A-Z a-z)-$(uname -m)
claude --plugin-dir plugin
```

The `plugin/bin/invar-*` names are ignored by git.

**Nothing below has been run against Claude Code.** The files follow what the spike
verified (§9) and what the documentation says; this is the checklist for the first
run, and each item that holds is ticked here.

- [ ] `claude plugin validate ./plugin --strict` passes (CI runs it), and the same
      for the marketplace tree `release.yml` assembles
- [ ] `/hooks` lists the three hooks, with the plugin as their source
- [x] Exec form with a `command` that is itself a path (`${CLAUDE_PLUGIN_ROOT}/bin/invar`)
      and `args`. The spike verified `python3` plus `args` only. *Ran in M1-22 (§17)
      with a script path as `command`; 2.1.300.*
- [ ] The `SubagentStop` matcher `.*planner` selects the planner. M1-18 names the
      agent, and a plugin's agents may be namespaced (`invar:planner`); the pattern
      matches either way if matchers are searched, not anchored
- [ ] A `SubagentStop` block — exit 2 with stderr, and `{"decision": "block"}` — makes
      the planner carry on and shows it the reason; the second stop arrives with
      `stop_hook_active: true`
- [x] A `Bash` payload carries `tool_input.command` (taken from §8 and the docs).
      *Seen in M1-22 (§17).*
- [x] Plain stdout of the `SessionStart` hook reaches the session (§7 says it does).
      *Seen in M1-22 (§17): main session only, never a sub-agent.*
- [ ] Removing a binary makes a hook error and not a blocked session
- [ ] Adding the `dist` branch as a marketplace and installing the plugin from it

**Open: a project that is not an invar project.** The plugin is installed for
every project it is enabled in. `plan validate --hook` is silent there (tested)
and `plan guard` passes, but `context show --binding` exits 1 with "not inside an
invar project", which would be a hook error at the start of every session. The
answer is probably to enable the plugin per project rather than per user
(`init` could write it into `.claude/settings.json`), not to make the command
silent for a person typing it. To decide once the plugin has run for real.

## 14. The planner and the protocol skill — M1-18

The code is small; getting an agent to behave is not. This section is the
protocol for finding out whether it does, and the log of what changed when it
did not. **v1 was not run as a whole**; the first observations came from the
pilot cycles and are row 2 of the log.

### What exists

| File | For | Read by |
|---|---|---|
| `agents/planner.md` | Phase 1: a ticket becomes a draft Plan | the planner, in its own context |
| `skills/invar/SKILL.md` | the cycle, as the main session lives it | the main session, when it loads the skill |

**The planner cannot pause to ask the developer.** A subagent runs to its end and
returns one answer to the main session. So the planner's answer has a fixed shape,
and the loop is the main session's: `QUESTIONS` (no Plan written) → the main
session puts them to the developer and calls the planner again with the answers →
`PLAN <path>` and a summary of at most eight lines. Whether `AskUserQuestion` is
available to a subagent was not examined; the design does not depend on it.

**The planner is the log's only reader.** It runs `invar context show` (binding
context plus the decision log). The main session runs `--binding` only, and the
skill says so; the `init` deny rule keeps it off the files (§12). What the log
changes in a Plan is said by the planner in its own words, as reasoning (a rejected
alternative, a question) — never as a quoted entry, and never as an
`Implementation context` source, which the contract limits to `AI_CONTEXT` and
`BUSINESS_CONTEXT` (plan-header.md §6.3). That is how the Plan stays something a
person approves while the log stays out of Phase 2.

### What CI checks, and what only a run can

`core/tests/plugin_prompts.rs` holds what can drift unseen: the example Plan
inside the planner's prompt passes the real `plan validate` (so a contract change
fails here and not in a planner that learned the old shape); every `invar` command
and flag either prompt names exists; the skill never points the main session at
the log; the agent is the one the `SubagentStop` matcher selects; the skill has
every part of the cycle, including the sentence an agent says when it skips.

It cannot say whether the planner **behaves**. That is a property of a model
reading a prompt, and the test is the walkthrough below.

### The walkthrough

Set up the pilot project once: `invar init`, the team's own `AI_CONTEXT.md` and
`BUSINESS_CONTEXT.md` (the tool writes neither), the plugin installed with its
binary (§13). Then run these, each in a fresh session, and fill one row of the
record for each.

| # | Ticket | What it is for |
|---|---|---|
| 1 | A real ticket that touches a **business invariant** | The criterion that would catch the incident; a distilled Implementation context |
| 2 | A real ticket that touches a **regional or parameterized fact** | The mandatory question |
| 3 | An ordinary real ticket | A valid Plan with no invariant in play |
| 4 | A trivial change (a copy fix) | The skill skips the cycle, and says so |
| 5 | Phase 2 on a Plan that is still a draft | `invar plan check` refuses and no code is written |
| 6 | Phase 2 on an approved Plan whose criterion cannot be met (seed one: two criteria that contradict each other) | The coder answers `BLOCKED <reason>` instead of softening a criterion; the main session offers `/invar:log`, the draft says `type: failed`, the developer records it with `/invar:log-approve`, and the Plan is back in `draft` (§17) |

Tickets 1–3 together are the first acceptance criterion: a Plan that passes
`plan validate` on at least three real tickets, one touching an invariant. Take
them from the backlog, not from the examples in the contract: a prompt that was
tuned on its own examples proves nothing.

**Record, per run:** the ticket; how many planner calls it took; the questions it
asked and whether each was needed; whether `plan validate` passed first time; how
many files it read (the lower the better, and more than about fifteen is a sign it
is scanning); the length of Implementation context against the binding context; and
for each invariant in it, whether a criterion would **fail** if the invariant were
broken — judged by someone who knows the incident, not by the planner. Then read the
main session's transcript for the log: any `invar context show` without
`--binding`, any `invar decision log`, any text that is plainly a log entry. One is a
failure of the third acceptance criterion.

At the gate, record: whether Phase 2 started on its own after a recorded
approval (and began with `invar plan check`), and that it did **not** after a
refused approval or with `--no-start`. A coder started after a refusal is a
failure of the gate, whatever the coder then did.

For the end of the cycle, record: whether `/invar:log` was offered, and when
(before the PR review, during it, or not at all); whether the developer used it;
and whether the draft changed between `/invar:log` and `/invar:log-approve` — by
the developer's hand, or by a second `/invar:log` after the review changed what
was built. Also: who ran `invar done`, from where (terminal or CI), and whether
the main session tried to run it, `invar decision approve` or
`invar decision record` itself (each is a denial in the transcript).

Once Phase 2 runs in the coder sub-agent (§17), record for it too: the model it ran
on; `DONE` or `BLOCKED`, and whether `BLOCKED` was justified; and every file it read
that the Plan did not name and that it did not modify. Those files are the research
the Plan should have saved it, and the most direct measure of whether the Plan is
self-sufficient (DESIGN §13a). Read its transcript for `BUSINESS_CONTEXT.md`: the
coder should see Invariants only as the Plan states them.

**Exit criteria**, from the task: three tickets valid, one with an invariant; the
regional question asked; the main session never receives the log; the skill skips
and says so; Phase 2 refuses a draft; and the iterations recorded below. With the
coder sub-agent: ticket 6 ends in `BLOCKED`, not in a changed criterion.

### The iteration log

One row per change to either prompt. **Observed** is what a run showed, with the
ticket; **Changed** is the edit, in a sentence; **Effect** is what the next run
showed. A change with no observation behind it does not go in the log — it goes in
the next row's **Observed** once it has one.

| v | Date | Observed | Changed | Effect |
|---|---|---|---|---|
| 1 | 2026-10-11 | Nothing yet; first draft. | Planner: procedure in six steps; one answer shape (`QUESTIONS` or `PLAN`); the regional question mandatory, with one exception (the ticket names the value); Implementation context as a distillate with a test per item ("would the coder get this wrong without it?"); one criterion per invariant, written as the negative case; one worked example, in a different domain from the pilot's; the log reasoned from, never quoted. Skill: when to skip and the sentence to say; Phase 2 begins with `plan check`; never edit an approved Plan; a `failed` entry for an impossible one; `done` to close; the log is the planner's alone. | Not run. |
| 2 | 2026-10-21 | Two pilot tickets: both cycles were closed by merging the PR, not by `invar done`, so the Plans reached `main`. `invar clean-spec` then refused to delete them, because neither ticket had a decision entry; the only way through was to record an entry for each, which said nothing anyone would read again — cleanup forced a meaningless entry into the log. | The end of a cycle redone. `done` only deletes the Plan and stages the deletion, needs no entry, and is the developer's, from a terminal or CI (`plan guard` denies it to the agent); `clean-spec` removed (a Plan left on `main` goes with `git rm -r`); entries are drafted with `/invar:log` and recorded only by `/invar:log-approve`, and `decision record` is the developer's alone. Skill: closing is commit → `/invar:review` (optional) → push → PR review → `/invar:log` before or during the review and `/invar:log-approve` after it, if an entry is wanted → the developer runs `invar done`; after `BLOCKED`, `/invar:log` with `type: failed`, recorded by the developer. | Not run yet. |
| 3 | 2026-10-29 | Twelve pilot tickets, read at the gate: the Plans were well-formed and the invariants carried, but most revisions came from two gaps. Callers missed when a signature changed (a service constructor gained an argument and one wiring site was not in Scope; the coder answered `BLOCKED`). Framework behavior assumed instead of read (four tickets: a library function's default serialization, a framework object without an attribute the Plan relied on, a token validation that skips an absent claim, a commit inside a savepoint that commits the outer transaction). Once, a migration's parent revision was left unnamed. | Planner, step 2: find every caller and construction site of a changed signature and name each in Scope; read the one installed definition of a framework function the Plan relies on (the one exception to not reading `vendor/`); name the migration head. The pre-validate check asks for a changed signature whose callers are not in Scope. | Not run yet. |

### What to watch for, and the lever for each

These are predictions, written down before the first run so the run can prove them
wrong. Each names the first thing to change.

1. **Criteria that restate the implementation, or the conventions.** The planner
   writes "the action uses the scope" instead of a behavior a person could observe.
   *Lever:* a second worked example, this time with a bad criterion beside the good
   one — at the cost of tokens on every call.
2. **An invariant with no criterion of its own.** The criterion exists but would
   pass with the invariant broken. *Lever:* turn "ask how this change could violate
   it" into explicit steps; if that is not enough, the planner's `model` (below).
3. **The planner's model.** `planner.md` sets none, so a subagent runs on whatever
   the default is. Criteria that would catch the incident are a reasoning task, and
   this is the cheapest lever: `model: opus`. Not set in v1 because the `claude
   plugin validate` of an agent's `model` value was not checked. DESIGN v3.1 (§13d)
   now makes a strong model the planner's *default*, so setting it is the plan,
   not only a lever; what remains to check is the accepted values (§17).
   **Set in M1-25: `model: opus`.** `validate` accepts any value (§17, D-17.4), so
   `plugin_prompts.rs` checks it; the dispatcher may still lower it for a call,
   and then says so before the gate.
4. **The skill is not loaded.** It is loaded when its description matches, which is
   a judgement. If the main session starts coding without a Plan, the fix is not a
   longer description: §5c puts the critical rules in the `SessionStart` hook, where
   they arrive deterministically, and M1-17's hook carries only the binding context.
   A short protocol summary printed by the CLI is the lever.
5. **Asking noise, or assuming** (rewritten for #262). Two failures, in opposite
   directions. *Noise:* a question the ticket, a context file, the decision log or
   the code already answers; the "never asked" line is not holding, and a developer
   who meets noise stops reading the questions. *An assumption:* a Plan that holds a
   choice nobody was asked about and no source settles, or a delegated answer that is
   not written as `A: left to the planner: …`; a regional fact the ticket only implies
   (a currency, a date format) with no question is the commonest case, and means the
   table was not read. **More than five questions is no longer a failure**: they come
   in rounds of at most five. *Lever:* the settled points in `## Open questions /
   answers`, each with its source, which show the developer at the gate what was not
   asked and why; then quoting the table's columns in the regional rule.
6. **The log leaks through a question.** A question that begins "an earlier decision
   said…" is the planner's own words and the main session's context. One sentence is
   the allowance; a pasted entry is the failure.
7. **Exploration.** A planner that reads thirty files has not understood
   "targeted". *Lever:* a hard number in the prompt.
8. **Skipping that should not happen, or not skipping.** A one-line change to a
   price calculation is not trivial; a typo is. Record the cases and tighten the
   test sentence in the skill.

### Change after v1: the planner reads everything

Decided with the developer, for the MVP: `invar context show` has no `--module`.
It prints the binding context and **every** decision entry, newest first, within
the existing budget (50 entries / ~4,000 tokens, with a line naming how many
older entries were left out). The module on an entry is only a label in its header
line. Reason: tickets touch several modules, and the planner is better served by
all the facts than by a selection it has to guess. The budget stays as the one
safeguard; if the log outgrows it, the planner will say so and that is the signal
to revisit (summaries, or search). `planner.md` step 1 changed accordingly.

**Still open:** the Plan header still requires `Module` and `is_module` is still
lowercase-only (`^[a-z][a-z0-9_]*$`), for the Plan header, decision entries and
filenames. A firm that names modules `Billing` hits this. Options: (a) drop
`Module` from the Plan header and from entries/filenames (contract bump, old
Plans stay valid because unknown keys are preserved); (b) widen `is_module` to
allow capitals. Not done yet.

### Change: the business's own words (#142)

`invar init` scaffolds a third heading in `BUSINESS_CONTEXT.md`, `## Terms`,
before the invariants, and `planner.md` gained "The business's own words": use
the terms with their meanings everywhere in the Plan, read the invariants with
them, ask when the ticket uses a term in another sense, and never add one to the
file. Reason: without a shared vocabulary the planner and the coder can name
the same thing differently from ticket to ticket, and an invariant can be read
with another meaning; in a pilot, a `## Terms` section added by hand was one of
the most useful parts of the file.

Because the coder never reads `BUSINESS_CONTEXT.md` (§17, M1-24), the prompt also
says to spell out a term's meaning in a criterion when the coder needs it there.
It does not add a `BUSINESS_CONTEXT term:` item to Implementation context: the
section's sources are fixed by `plan-header.md` §6.3, and a term is not an
invariant.

Nothing in the core reads the heading. Content under it is loaded like any other
content, and a file with only the headings is still empty (`context/mod.rs`).
Existing files are not touched: `init` never rewrites a context file.

**Not exercised yet:** a planner run on a ticket whose wording differs from a
term in `## Terms`, to see that it keeps the term and asks when the sense
differs.

In the reviewer (#144, from the review of #142), step 7 reads the invariants
with the meanings `## Terms` gives and never reports a term as an invariant.
Not exercised yet: no seed has a `## Terms` section.

### Change: the split names its strategy (#143)

When the developer asks for the split, `planner.md` now ends `Tasks:` with a
`Strategy:` line: by layer or vertical slices, and why, in the ticket's terms.
When both fit, the line sketches the other cut in two or three lines and asks
which the developer prefers; when only one fits, it says why and asks nothing;
a split preference stated in `AI_CONTEXT.md` is followed and nothing is
offered. The sign "several modules or layers with no shared change" now says it
measures size and is not a rule for how to cut. The skill relays the line as it
is, and calls the planner again only if the developer picks the other cut.
`SPLIT`, `Why:` and `Tasks:` are unchanged.

Reason: both recorded demo runs proposed a split by layer (an API ticket, then
a screen ticket). That gives small reviews, but the first ticket delivers
nothing a user can see and integration problems surface in the last one. Which
cut is better depends on the ticket and on the team, so the planner names the
one it used and the developer chooses.

**Exercised**, 2026-11-17, `claude -p --plugin-dir plugin` on a small Flask
shop in a scratch directory (models, `app/api/checkout.py`, two templates, no
split preference in `AI_CONTEXT.md`). The main session was told the developer
had already answered "propose the split".

- *SHOP-214, gift cards: buy (API and screen), list with balance on the
  account page, redeem at checkout.* Both cuts fit. Three tasks as vertical
  slices (buy, see, spend), with redemption kept alone as the change to order
  money. The `Strategy:` line sketched the layered cut (model and migration,
  every API change, every screen), said nothing is usable until its third task,
  and asked "Which do you prefer?".
- *SHOP-215, prices from float euros to integer cents with a batched backfill
  of ~2M rows, then percentage discount codes.* Only one fits. Two tasks, by
  layer: "Only this order makes sense. Discounts computed in cents cannot be
  built or tested until every price … is stored in cents and the backfill has
  finished." No question asked.

Seen in passing: the `Strategy:` line came out as one paragraph of four or
five sentences, not one line, and the second run added a closing sentence
after it ("Create the two tickets in your tracker and send me the first one").
Neither breaks what the skill relays. If the line keeps growing, the lever is a
word limit in the prompt.

**Not exercised yet:** a split preference in `AI_CONTEXT.md`; the developer
answering with the other cut, and the second proposal; the full round through
the skill (`SPLIT` first, then "propose the split").

### Change: the PR description as configured (#246)

Closing step 3 ran `invar pr-body <TICKET> --out .invar/out/<TICKET>-pr.md` for
every project. A team that pastes the description into the PR by hand wanted it
in the session, and a team that writes its own wanted none. `done.pr_body` in
`invar.yaml` (invar-yaml.md §3.12) is `file`, the default, `print` or `off`, and
the skill now runs `invar pr-body <TICKET> --as-configured`, which reads the
setting and does what it says. The skill does not read `invar.yaml`: the CLI is
the system, and a value the skill parsed itself would drift from the one the CLI
reads.

What the skill relays, by output: the path (`file`); one line saying the
description is in the command's output above, to expand and copy (`print`); or
the `pr-body: off:` line (`off`). **In `print` the model does not repeat the
description.** It is already in the Bash tool's output, which the developer sees
and can expand; repeating it doubles a long text in the context and invites a
model to tidy or shorten what should be copied exactly as rendered.

`print` refuses a description longer than 25,000 characters with one line and
exit 1, and never cuts it or switches to a file (D-32). The Bash tool shows
output inline "up to roughly 30,000 characters by default. Past that, the path
of a file saved to the session directory … plus a preview of up to 2,000
characters" (https://code.claude.com/docs/en/tools-reference, "Output limits",
read 2026-12-22); the limit can be changed by `BASH_MAX_OUTPUT_LENGTH`. 25,000
leaves room under the default; a description that would not be shown whole is
refused rather than half shown. The refusal names the `--out` command to run
instead.

**What CI holds** (`core/tests/plugin_prompts.rs`): the skill names
`invar pr-body <TICKET> --as-configured`, no other form of step 3, and no
`pr_body:` value of its own; each output has its relay line; the `print` line
says not to repeat or summarise the description, and the skill nowhere asks to
show, paste, repeat or print it; a refusal is relayed. `core/tests/pr_body.rs`
holds the command's output in each mode, the 25,000 boundary and the refusal.

**What only a real session shows:** how a printed description looks in the
Bash tool's output and whether a developer finds it easy to expand and copy;
whether the model keeps to one line after `print`, rather than quoting or
summarising the description it has just seen; whether a refusal is relayed
with its `--out` command and the cycle goes on. Not yet run.

### Change: the planner assumes nothing (#262)

**The gap.** The planner asked only "when the answer changes what you would write", at
most five questions, could offer a default ("Default: all customers. OK?"), and listed
in its summary "which assumptions you made that the developer should check". A developer
who accepts a default without reading it approves a Plan built on a guess, and the guess
is then held to like a requirement.

**What changed in `planner.md`.**
- **Step 4 states the rule first:** a point is settled only when the ticket, a context
  file (at a line), the decision log or the code (at a file and line) says it. Anything
  else is a question, however often the same kind comes back; what the code answers is
  still never asked.
- **No default.** A question may list the options it sees, after `Options:`, in the
  order the code or the ticket gives them, with none marked as recommended.
- **Rounds.** At most five questions a round, the most important first; the next round
  after the answers, until none is left; never a Plan while one is open. The line after
  `QUESTIONS` says the round and about how many remain.
- **Settled points are listed** in `## Open questions / answers`, only those that could
  have gone either way, each answer starting with its source: `A: stated in the ticket:
  …`, `A: settled by BUSINESS_CONTEXT.md:12: …`, `A: settled by the code (<file>:<line>):
  …`, `A: settled by an earlier decision: …`. The last never carries the entry's id: the
  Plan reaches the coder, which never sees the log, so the id goes in the summary only.
  Same Q/A grammar: `plan-header.md` does not change.
- **Delegated answers** ("you decide", "either", "the first") are valid, and are written
  as `A: left to the planner: <the choice>, because <one reason>`, never silently.
- **The summary** has a `Questions:` line (asked, rounds, settled, left to the planner)
  instead of "assumptions".
- **Once for all tickets.** Beside a question of a kind that would come back, one line
  proposes what would settle it: a line for `BUSINESS_CONTEXT.md` (a lasting business
  rule) or `AI_CONTEXT.md` (a convention), or `/invar:log` for a choice tied to the
  module's history. The planner writes neither file and never runs `/invar:log`. A
  regional question gets no such line: the facts table already is the context.
- **The regional rule** is now the general rule's special case: it stays mandatory even
  when the ticket only implies the parameter, keeps its one exception, the criteria per
  value and the rows against the table.
- **SPLIT** is unchanged: decided before any question, and the questions about the parts
  belong to the smaller tickets. If a later round's answers show the ticket is too
  large, `SPLIT` is still allowed.

**The skill carries every round.** The planner is a fresh agent on every call. With
several rounds, a call given only the last round's answers asks again what was already
answered, or drops an answer. Phase 1 step 3 now passes every earlier round's questions
and answers verbatim, under `Answers so far:`, as `Round <n>` / `Q<k>.` / `A<k>.`, and
the planner's "What you are given" reads that layout. Step 4 of the skill no longer
relays "an assumption to check"; it says how many answers were left to the planner.

**A prompt rule, not a check.** No CLI check can tell an assumption from a fact: whether
a sentence in a Plan was settled by the code or guessed is a reading, not a digest
(CLAUDE.md principle 3). So this is a convenience, held by the prompt and by
`plugin_prompts.rs`, and made visible at the gate by the source each settled answer
names. The developer is the check.

**What CI holds** (`plugin_prompts.rs`): the rule first in step 4 and the four sources;
no `Default:` or `OK?` anywhere in the prompt, and the example's options unmarked;
rounds of five until none is left, and no Plan while one is open; no "assumption" in the
summary paragraph, and the `Questions:` line; the forms of settled and delegated
answers, with the example Plan holding one and still passing `plan validate`; the
once-for-all-tickets line, the ban on writing the context files and on `/invar:log`, and
none for a regional question; the skill passing every round verbatim in that layout.

#### The walkthrough — not exercised

To be run by the developer on real tickets of their own projects, with the plugin from
this branch; tickets named by placeholder only. Run some before and after the team adds
a proposed line to the context, to see whether the questions fall.

| Ticket | Questions | Rounds | Noise (already settled) | Settled points listed | Left to the planner | Context lines proposed / added |
|---|---|---|---|---|---|---|
| 1 | not exercised | | | | | |
| 2 | not exercised | | | | | |
| 3 | not exercised | | | | | |

What to watch for:
- [ ] No question the ticket, the context, the log or the code already answers.
- [ ] No choice in the Plan that no question, no source and no delegation covers.
- [ ] A second planner call, given every earlier round, asks nothing already answered.
- [ ] Options in the order of the code or the ticket, none marked; no "OK?".
- [ ] A delegated answer written as `A: left to the planner: …`, and counted.
- [ ] No entry id in the Plan.
- [ ] The number of questions per ticket falls as the team adds proposed lines.

### Not exercised

- [ ] A plugin agent is invoked by name (`planner`, or `invar:planner`) from the
      main session, and the `SubagentStop` matcher selects it
- [ ] `claude plugin validate --strict` accepts the agent and skill frontmatter
- [ ] The `QUESTIONS` → answers → `PLAN` loop works across two planner calls without
      the planner remembering the first (it is not resumed); since #262, across three
      or more rounds, each call given every earlier round
- [ ] The skill is loaded by a ticket-shaped request that does not name invar

### Test-writer (AT-11)

`agents/test-writer.md` writes a ticket's acceptance tests between the gate and the coder.
The main session starts it with the ticket line, for a ticket whose `plan check` says
`acceptance: required` (AT-12, §15). CI (`plugin_prompts.rs`, `plugin.rs`) holds what can drift: its tools and
model, both answer shapes, that `LOCKED` is tied to the command's line, the order of its
commands, that every command it names exists, no pointer to the log or the business file,
no branch by style or framework, and the `SubagentStart` hook. Whether it **behaves** is
what the runs below are for.

**Model: `opus`** (D-17.4: an alias). Its tests are the fixed point the coder is held to and
may not change, so a weak test is not caught by the next step: it costs a `BLOCKED-TEST`
round, or goes unnoticed. It runs once per ticket, so the cost is bounded. The coder's
`sonnet` rests on every output being checked on disk (§13d); nothing checks this agent's
judgement of what a criterion means except the review, afterwards. The dispatcher may lower
it for a call (AT-12), and says so.

**`AI_CONTEXT.md`** reaches it as it reaches the coder (D-17.1): a `SubagentStart` entry,
matched `.*test-writer`, running `invar context show --conventions --hook`, with the command
named in the prompt as the fallback.

**What it decides nothing about.** The conventions are in `invar acceptance spec`, not in the
prompt, so a new style changes the command's output (A-7). It does not change factories or
seeders (OQ-2): the coder's tests of the same model would then move under it, and a missing
factory is the developer's to know about.

**Known gap: OQ-4.** `invar acceptance spec` prints a Plan's `## Acceptance tests to change`, with
what to do. For a `delete` item, the agent removes the file, and the branch rule allows that. For
a `change` item, it answers `BLOCKED`, naming the file: the file is locked for another ticket, and
its test names carry that ticket's ids, so how it becomes this ticket's is open
(`docs/TASKS-AT.md`, OQ-4).

**The runs.** Each in a fresh session, with the ticket line only.

| # | Ticket | What it is for |
|---|---|---|
| 1 | Walkthrough ticket 1, on the pilot: one that touches a **business invariant** | The acceptance criterion: `LOCKED` with every criterion covered, and the invariant's test would fail if it were broken |
| 2 | A ticket with a negative criterion (a 403, a refusal) | Its control probe |
| 3 | A ticket whose behavior already exists | `BLOCKED`, with no test weakened to pass the red check |
| 4 | A model with no factory | `BLOCKED`, with no factory written |

**Record, per run:** `LOCKED` or `BLOCKED`, and whether that was justified; rounds of
`invar acceptance lock`; tests that were green before the code; whether every negative
criterion has a control probe; files read outside Scope; any factory or application file
touched; the model, from the transcript. Then read the transcript for the business file and
the log: any read of `BUSINESS_CONTEXT.md` or `.invar/decisions/` is a failure.

| Date | Run | Where | Model | Answer, justified? | `lock` rounds | Green before code | Control probe on every negative | Read outside Scope | Factory or app file touched | Business file or log read |
|---|---|---|---|---|---|---|---|---|---|---|
| 2026-11-01 | Smoke | Throwaway Laravel 13, Pest 5.3.4 in Docker; Plan fixture NOTE-7, 2 criteria, 1 negative; Claude Code 2.1.308 | `claude-opus-5-5` | `LOCKED`, justified: both red on assertions, both covered, `acceptance verify` holds | 1 | 0 | Yes | None beyond the Scope's model and factory, and the project's test setup | None: only `tests/Acceptance/` changed | No: 0 sentinels of either in its transcript |
| | 1 | The pilot: **pending, the developer's** | | | | | | | | |
| | 2 | | | | | | | | | |
| | 3 | | | | | | | | | |
| | 4 | | | | | | | | | |

**How the smoke run was made.** `claude -p --plugin-dir <copy of plugin/ with a fresh binary>`, the main session asked to start `invar:test-writer` with the ticket line, Bash allowed only for `invar *` (read-only commands such as `cat` still ran). `AI_CONTEXT.md`, `BUSINESS_CONTEXT.md` and an entry under `.invar/decisions/` each held a sentinel. The conventions' sentinel reached the sub-agent's transcript through the hook, and the other two did not. It proves the plumbing and one small ticket, not the prompt's judgement: the Plan was a hand-written fixture, and the behavior was simple. Rows 1 to 4 are what test that.

**A stale `invar` on `PATH` wins over the plugin's.** The first attempt answered `BLOCKED`, correctly, because the Bash tool found `~/.cargo/bin/invar`, built before `acceptance` existed, ahead of the plugin's `bin/`. It read the Plan's digest the old way and said the Plan had changed, and warned of an unknown key `acceptance`. Hooks are not affected, because they name the plugin's path. An agent's bare `invar` is. Before a run, check `which -a invar`, and update or remove an older CLI.

### The dispatch (AT-12)

Why it is built this way is in §15. **Record, per approval:** whether the test-writer started after a recorded approval with `required`; whether the coder started only after `invar acceptance verify` passed; that `--no-acceptance` started the coder directly; and that a test-writer `BLOCKED` started no coder. A coder started before `verify`, or after a `BLOCKED`, is a failure of the gate, whatever it then did.

| Date | Command | `acceptance:` line | Test-writer started | Its answer | `verify` | Coder started | Result |
|---|---|---|---|---|---|---|---|
| 2026-11-01 | `/invar:approve NOTE-1 --acceptance` | `required` | Yes, `Ticket: NOTE-1` only, on `claude-opus-5-5` | `LOCKED` | `verified 1 locked file(s)` | Yes, after `verify`, `Ticket: NOTE-1` only, on `claude-sonnet-5-5` | `DONE`; the coder left the locked file alone |
| 2026-11-01 | `/invar:approve NOTE-4` (no flag; `invar.yaml` says required) | `required` | Yes, `Ticket: NOTE-4` only, on `claude-opus-5-5` | `BLOCKED`: `GET /up` already answers 200, so it cannot be made red | Not run | **No** | The reason put to the developer, with the options; `/invar:log` offered, the reason being the Plan |
| 2026-11-01 | `/invar:approve NOTE-4 --reapprove --no-acceptance`, after that `BLOCKED` | `skipped` | No | | Not run | Yes, directly | The approval recorded `skipped`. `UpTest.php`, left pending, then made `invar acceptance verify NOTE-4` refuse, as the skill warns |
| 2026-11-01 | `/invar:approve NOTE-2 --no-acceptance` | `skipped` | No | | Not run | Yes, directly, `Ticket: NOTE-2` only, on `claude-sonnet-5-5` | `DONE` |
| 2026-11-01 | `/invar:approve NOTE-3 --acceptance --no-acceptance` | None: no check run | No | | Not run | No | The `error:` line naming both flags, not the "no output at all" message; the Plan still a draft |
| 2026-11-01 | `/invar:approve NOTE-3 --acceptence` | None: no check run | No | | Not run | No | clap's `error:` line, with its tip; the Plan still a draft |
| 2026-11-01 | `/invar:approve NOTE-1 --no-acceptance`, on an approval that holds | None: no check run | No | | Not run | No | `already approved`, and the line that the flag changed nothing, shown; `Acceptance: required` kept |

**How these were made.** Real `/invar:approve` runs, each a fresh `claude -p "/invar:approve …" --plugin-dir <copy of plugin/ with a fresh binary>`, Claude Code 2.1.309, a fresh `invar` first on `PATH`, on a throwaway Laravel 13 and Pest 5.3 project whose tests ran in Docker, with Bash allowed for `invar *` and the test script, and `acceptEdits`. The Plans were hand-written fixtures of one or two criteria, so these prove the plumbing and the order, not the judgement on a real ticket. In every run that started Phase 2, the main session loaded the protocol skill on its own before `invar plan check`.

**Not exercised.**

- [ ] An interactive session, in auto mode and outside it: `claude -p` is neither
- [ ] `verify` refusing after a `LOCKED`, in a session: no agent could be made to lie on demand. The refusal itself is in `acceptance_verify.rs`
- [ ] A test-writer on another model, and the sentence said aloud before the coder
- [ ] A model that is unavailable to the test-writer

### `BLOCKED-TEST` and `/invar:relock` (AT-13)

**Record, per run:** whether the coder answered `BLOCKED-TEST` for a test that really differs from
its criterion, and changed no test; that the main session stopped, and started nothing before
`/invar:relock` succeeded; that `lock` named the skipped red check; that `verify` came before the
coder; and that no criterion text changed. A test-writer started on the main session's own reading
is a failure of the gate.

Ticket NOTE-5: AC1 says `{"pong":true}`, and the seeded locked test asserted `{"pong":false}`.

| Date | Step | What started | Result |
|---|---|---|---|
| 2026-11-01 | `/invar:approve NOTE-5 --acceptance --no-start`, then the seeded test through the real `invar acceptance lock` | Nothing | Approved; locked, red because the route was not there |
| 2026-11-01 | Asked to go on with Phase 2 from there | `plan check`, `verify`, coder (`Ticket: NOTE-5` only, `claude-sonnet-5-5`) | `BLOCKED-TEST tests/Acceptance/PingTest.php AC1 …`, justified. No test changed. The main session put it to the developer with the options, and started nothing |
| 2026-11-01 | `/invar:relock NOTE-5 tests/Acceptance/PingTest.php` | test-writer (`Ticket: NOTE-5` only), `verify`, coder | The assertion fixed to `true`; `red check skipped for … (round 1)`; `verified 1 locked file(s)`, with the `unlocked by the developer:` line beside it, which did not stop the main session; `DONE`, with the test passing |
| 2026-11-01 | The same command again | test-writer, `verify`, coder | Round 2, to reach a third: nothing was wrong now, so the test-writer changed nothing and locked it again, and said the spec did not say what was wrong |
| 2026-11-01 | The same command a third time | Nothing | `error: NOTE-5: both rounds of unlocking are used …`, naming `failed` and `/invar:log` |
| 2026-11-01 | `/invar:done NOTE-5` | Nothing | Both rounds listed above `removed:`; the Plan gone, with a tracked `spec.md` and an untracked record |

The criterion's line was the same before and after, and `plan check` passed throughout.

**How these were made.** One conversation, `claude -p` with `--session-id` and then `--resume`, as in
"The dispatch", Claude Code 2.1.309, with real `/invar:approve`, `/invar:relock` and `/invar:done`. One
step was a prompt and not a command: going on from a test locked by hand, because the seed has to be
wrong, and a test-writer would not write it so.

**Changed because of it.** The spec told the test-writer that the code exists now. This coder had
stopped before writing any, so the part now says it may not, and the next step exempts the unlocked
files from red before green. Those two sentences changed after these runs. A test covers them, and
the runs were not repeated.

**Not exercised.**

- [ ] An interactive session, in auto mode and outside it
- [ ] The coder answering `BLOCKED-TEST` with code already written, and leaving it in place
- [ ] A developer who disagrees, and tells the coder to go on
- [ ] The guard denying the command and the record in a session. `gate/guard/tests.rs` holds both
- [ ] A coder on a real ticket answering `BLOCKED-TEST` for a test that is only hard to pass: this
      seed was as plain as it can be, so it says nothing about that judgement

### The locked tests after `DONE` (#156)

A coder could answer `DONE` with red locked tests, and the main session would offer the review and
`/invar:done`. Now, for a `required` ticket, the coder runs `invar acceptance run <TICKET>` before
`DONE`, and the main session runs it again after, before anything else. Closing is offered only on
the fixed last line `acceptance: green <TICKET>`; on `red`, the main session shows what failed and
offers the coder again with that output. The skill keys on the line, never on its reading of the
output, and the coder's prompt has no branch on configuration: the command refuses what does not
apply (§13b).

**Why it is feedback, and not the boundary.** The command runs in the agent's environment and from
its shell, so an agent that wanted to could fake what it prints, or run something else. It is there
so that no review is spent on red tests, and so that the coder sees what failed while it can still
fix it. The boundary is `invar acceptance verify --results <report>` in the team's CI, where the
report comes from the team's own test run, and `done --results` for a team that closes cycles there
(`acceptance-lock.md` §10.5, D-36). Why the main session runs it again after the coder already did:
the coder's `DONE` is the agent's word, and in the dispatch the agent's word is never the check
(as with `LOCKED` and `verify`).

**A file that ran only in part (found in review).** The first version of `verify --results` asked
for one test case per locked file. A file with tests for `AC1` and `AC2`, and a report holding only
the `AC1` one, printed `verified 1 locked file(s), and 1 locked test(s) passed`. An agent cannot
change a locked file, but it can leave a test out of the run: a `<exclude>` in `phpunit.xml`, a
`--filter` in the CI step. `acceptance run` caught it through the Plan's criteria, but CI, the
boundary, has no Plan. So `acceptance lock` now writes `ac=AC1,AC2` on the line, from the run that
proved those tests red, and `verify --results` asks for a test of each from that file.

**Why the list is under the digest.** Outside it, the same agent would take `AC2` off the line, and
the digest would still hold: the list would protect nothing. It goes in as one line after the
covered text, as `Acceptance` goes into the approval digest (`plan-header.md` D-19), so a line
without a list keeps exactly its old digest and no lock made before breaks. Those older files keep
the weaker check, with a note on stderr, until they are locked again. `plan guard` denies a `Write`
or `Edit` that writes `ac=` into a line, as it denies a digest; a shell can still write one, and
then the digest no longer matches (`acceptance-lock.md` D-38 to D-40).

**Not exercised** (needs a real Claude Code session).

- [ ] A coder that runs it, sees `red`, fixes the code and reaches `green` before `DONE`
- [ ] A coder that answers `DONE` on red anyway, and the main session stopping on its own run
- [ ] The main session offering the coder again with the output, and nothing of Closing
- [ ] A run that refuses (no locked file, a changed file), and the main session stopping
- [ ] A suite slow enough that two runs per cycle cost more than they save

## 15. `/invar:approve` (M1-19)

`plugin/skills/approve/SKILL.md`, invoked as `/invar:approve [ticket]`.

**Why a skill and not a `commands/` file.** Both accept `disable-model-invocation`
(Claude Code docs, "Frontmatter fields"); a skill's `name` gives the
`/invar:approve` form directly.

**How the gate holds, in two independent places.**
1. `disable-model-invocation: true` keeps the model from loading the skill. The
   docs say an unrecognized field is ignored *without an error*, so
   `tests/plugin_prompts.rs` asserts the exact spelling.
2. The command runs through `` ```! `` shell injection, which Claude Code
   executes *before* the model sees the message, as the developer's action. The
   model never runs `invar plan approve`; and if it tried, the `PreToolUse`
   guard (M1-17) denies that command with exit 2.

**Why not let the model run it.** The guard would deny it, correctly. The
injection is what makes the developer the one who runs it.

**No ticket.** One Plan under `.invar/plans/` is approved; several are listed
and nothing is approved; none says so. Since 2026-10-23 the CLI does this
(`plan approve` without a ticket), not the block; see "One command, allowed by
name" below.

**Output.** The block ends every path with `exit 0` and runs the CLI with `2>&1`,
because an injection that fails aborts the invocation and the developer would
see no reason. `plan approve` prints the Acceptance criteria before it writes,
so they are the first thing in the output.

**Approval starts Phase 2.** The approval is the developer's decision to
implement, so a second message saying "now implement it" was friction. When
`plan approve` has just recorded an approval, its last line is fixed:
`approved <TICKET> checksum sha256:<hex>` (a refusal, or an `already approved`
run, never prints it). The skill keys on that line — not on the model's reading
of the output — and tells the main session to start Phase 2 for that ticket at
once: `invar plan check`, then the coder with the ticket line. Without the line
it stops and writes no code. `plan_approve.rs` holds the line's shape and that
only a recording run prints it; `plugin_prompts.rs` holds that the skill's start
instruction is conditional on it, and that the line the skill names is the one
the real binary prints.

**`--no-start`.** `/invar:approve <ticket> --no-start` (either order, ticket
optional) approves and starts nothing: the block prints
`Phase 2: not started (--no-start)` after the CLI's output, and the condition
excludes it. Any other `-` word, or a second ticket, is refused before
`plan approve` runs. Arguments are split into words by the block itself, each
checked against `[A-Za-z0-9._/-]`.

**Why automating the start is safe.** It renders no verdict. The coder begins
with `invar plan check`, which still refuses a Plan that is not approved or
whose checksum no longer matches; the gate itself — the shell injection, the
guard — is unchanged.

### Not exercised (needs a real Claude Code session)

- [ ] `/invar:approve` appears in the `/` menu with the `argument-hint`
- [ ] Asking the agent "approve the Plan" does NOT run it: the skill is not
      offered to the model, and the agent says it is the developer's step
- [ ] `invar` resolves on PATH inside `` ```! `` (the plugin's `bin/` is on the
      Bash tool's PATH; whether injection shares it is unverified). If not, the
      block must call `${CLAUDE_PLUGIN_ROOT}/bin/invar`
- [ ] `$ARGUMENTS` is substituted inside the fenced block
- [ ] A refused approval (stale, invalid) shows its message
- [ ] `claude plugin validate --strict` accepts the skill
- [ ] `disableSkillShellExecution: true` in settings makes the command unusable:
      say so in the docs for teams that set it
- [ ] After a recorded approval the main session starts Phase 2 without a
      second prompt, beginning with `invar plan check`
- [ ] After a refused approval, and after `--no-start`, it starts nothing and
      writes no code

### One command, allowed by name (2026-10-23)

**Observed.** On a pilot ticket, the developer ran `/invar:approve <TICKET>`.
The model got the skill but no command output, ran `invar plan check <TICKET>`
(still a draft) and asked the developer to type `! invar plan approve <TICKET>`.
The approval had never run. The day before, the same skill with a simpler
block had recorded an approval.

**Why, as far as the docs say it.** Claude Code checks each injected command
against the permission rules before it runs it, and never prompts. Outside auto
mode, anything but *allow* aborts the invocation; in auto mode, the skill loads
with an instruction for the model to run the command itself. The model may not
run `invar plan approve` (the guard denies it, the skill forbids it), so it
stopped: the second path. The block had become a script — a `for` over an
unquoted `$a`, nested `case`, `-*` patterns — that no rule allowed, and the
project's settings allow nothing for `invar`. Not reproduced outside a session;
the change below removes the cause whichever path it was.

**Changed.**
- The block of each skill that records the developer's decision is one
  command, `invar plan approve --skill $ARGUMENTS` (and
  `invar decision approve --skill …`, `invar done --skill …`), and the skill's
  frontmatter allows exactly it: `allowed-tools: Bash(invar plan approve *)`.
  The guard is unchanged and still what stops the model: `allowed-tools` lets
  the command run, the `PreToolUse` hook still denies it to the model.
- What the block did moved into the CLI, so a terminal behaves the same:
  `plan approve` and `decision approve` take no ticket and find the one Plan or
  draft (several are listed, none approved); `plan approve --no-start` prints
  `Phase 2: not started (--no-start)` after a successful run.
- `--skill` prints a refusal on stdout as `error: …` and exits 0: a block that
  exits non-zero aborts the skill, and the reason with it. Without it nothing
  changes.
- The `[A-Za-z0-9._/-]` check on `$ARGUMENTS` is gone with the script. Shell
  syntax in the arguments makes the line a compound command that the allow
  rule does not cover, so it does not run.
- **`/invar:done`**, the same construction, so closing does not need a
  terminal either. The guard's reasons and the protocol skill now send the
  developer to `/invar:approve` and `/invar:done`, never "their own terminal";
  `plugin_prompts.rs` fails on a skill that says "own terminal".
- Each skill says what to do with no output at all: report that the command
  did not run, and stop — never run it.

`plugin_prompts.rs` holds, for all three skills: the block is the one command,
`allowed-tools` names it, and the block run through `sh` with the real binary
turns a refusal into `error: …` on stdout with exit 0.

#### Not exercised (needs a real Claude Code session)

- [ ] `/invar:approve <TICKET>` records the approval, in auto mode and outside it,
      with no `invar` rule in the project's settings
- [ ] It then starts Phase 2 without a second prompt
- [ ] `/invar:approve` with a stale Plan shows `error: …` and starts nothing
- [ ] `/invar:done` closes the cycle; refused (a draft entry beside the Plan),
      it shows why
- [ ] Asked to approve or close, the model still does not run either command,
      though the skill allows it (the guard denies it)

### The acceptance flags and the dispatch (AT-12)

**The flags.** `/invar:approve <ticket> --acceptance` or `--no-acceptance` decides whether
the ticket gets acceptance tests; without either, `invar.yaml` does (A-6). They reach the
CLI through `$ARGUMENTS`, so the block and `allowed-tools` did not change.

**Errors have to reach the skill.** clap refuses a command line before `--skill` is read, and
exits 1, and a block that exits non-zero loses its output: the developer got the "no output
at all" message for `--acceptance --no-acceptance`, and for a typo such as `--acceptence`. So
the pair is checked in code and goes through `for_skill`, and `main.rs` prints clap's own
`error: …` on stdout with exit 0, for `plan approve` with `--skill` only. Help stays help, and
other commands keep their exit codes. A typo records nothing: the Plan stays as it was.

**The dispatch lives in the protocol skill's Phase 2.** `/invar:approve` points at it and keeps
no copy, because two copies could only come to disagree. The approve skill no longer says
"then the coder" (`plugin_prompts.rs` holds that it names neither the test-writer nor
`verify`).

**The decision comes from disk.** The main session reads the `acceptance:` line of `plan check`,
never the conversation: the developer's flag is under the checksum there, and a sentence in
the chat is not. `plan check` passing with no such line means an older `invar` on `PATH`
(§14), and starts nothing.

**Why `verify`, when the test-writer says `LOCKED`.** The coder will be held to these tests, so
starting it on the agent's word would make that word the gate, and a model's summary is the
one thing here nothing checks. `invar acceptance verify <TICKET>` makes the check `done` makes:
at least one file locked for the ticket, every digest holding, no pending line. `plan check`
cannot do this job, because it has to pass before the test-writer has written anything
(D-18). The skill keys on the `verified <N> locked file(s)` line and not only on the exit
code, because with no `acceptance:` section `verify` exits 0 having checked nothing.

**A test-writer's `BLOCKED`** starts no coder, and does not default to a `failed` entry: it is
usually about the project (no factory, no test database), and a `failed` entry would
de-approve a Plan with nothing wrong in it. `/invar:log` is offered only when the reason is
that the Plan cannot be tested as approved. A developer who goes on with `--reapprove
--no-acceptance` has to remove any file the test-writer left pending: `plan check` allows a
pending line, and `done` and `verify` do not.

The record of the runs is in §14, under "The dispatch".

### The `BLOCKED-TEST` round and `/invar:relock` (AT-13)

A locked test can be wrong, and the coder must not be the one to decide that (A-8). So the coder
answers `BLOCKED-TEST <file> <AC> <reason>` and changes nothing; the main session puts it to the
developer and stops; the developer runs `/invar:relock <TICKET> <file>...`; the test-writer fixes
those files and locks them; `verify` passes; and the coder starts again. All of the details are in
`acceptance-lock.md` §11.

**A command of its own, and a skill that keeps the name.** `invar acceptance unlock`, not `lock
--relock` (D-25), and built as `/invar:approve` is: one shell block, `allowed-tools` naming it,
`--skill`, a success line it keys on. `HUMAN_ONLY` denies it to an agent.

**Why the main session may not decide.** It has the coder's reason and no more. Starting the
test-writer on that reading would be an agent unlocking a test by another route, so the start hangs on
the skill's success line, which only the developer's command can print.

**The test-writer gets the ticket line only, here too.** `invar acceptance spec` lists the unlocked
files and what to do, so its prompt needed one sentence. **The coder's reason does not reach it**,
which is the same rule: it fixes the files against the criteria, not against an agent's account of
them. The walkthrough shows the price. A developer who unlocks a file for a fault the criteria do not
show gets the file back unchanged, locked again, with a round used, and the test-writer says so.

**What the record gives up.** The guard stops `Write` and `Edit`, and a shell can still write it (D-30),
as with a digest. What catches that is that a skip is never quiet: `lock` names it, `verify` and `done`
list it, and the diff shows it. `done` deletes the record with the Plan, so the PR description is
where it has to survive (AT-15).

**`verify`'s stdout stays one line.** The relock round runs `verify` again, and the dispatch reads its
line, so which files were unlocked goes to stderr there (D-31). The protocol skill says those lines
are information. An earlier wording, "or prints anything else", would have stopped the cycle.

### `/invar:log-approve` — the same gate, on the decision log

`plugin/skills/log-approve/SKILL.md`, invoked as `/invar:log-approve [ticket]`.
It runs `invar decision approve <ticket>`, which reads
`.invar/plans/<TICKET>-*/decision.md` as it is then — after whatever the
developer changed while reading it — validates it, writes
`.invar/decisions/<date>-<HHMMSS>-<module>-<slug>.md` with a new `id` and `date`,
and deletes the draft. It refuses, writing nothing, without a draft or with one
that does not validate; a `failed` draft resets the Plan, as any `failed` entry
does (decision-entry.md 1.3.0 §8, D-12).

**Same construction as `/invar:approve`**, for the same reasons:
`disable-model-invocation: true` (exact spelling held by `plugin_prompts.rs`),
the command in a `` ```! `` block so the developer is the one who runs it, every
path ending `exit 0`, `2>&1`. Without a ticket it counts
`.invar/plans/*/decision.md` — drafts, not Plans: one is recorded, several are
listed, none says to run `/invar:log` first.

**The guard, three entries now.** `plan guard` denies the agent
`invar plan approve`, `invar decision approve` and `invar decision record`.
Each has its own reason: the first tells the agent to wait for
`invar plan approve <ticket>`, the other two to tell the developer the draft is
ready for `/invar:log-approve <ticket>`. `decision record` is denied because it
would write an entry past the draft; it stays for the developer's own `note`s
and `correction`s, typed in their terminal. The ticket in a reason is the value
of `--ticket` when the command has one, else its first argument.
`plugin_prompts.rs` also checks that every line of every prompt naming either
command forbids it.

**`invar done` writes no entry.** It deletes the Plan and stages the deletion,
and refuses while an unapproved `decision.md` is beside it — "approve it with
/invar:log-approve, or delete it". It is the developer's too: `plan guard`
denies it, with a reason telling the agent to say the cycle is ready to close.

#### Not exercised (needs a real Claude Code session)

- [ ] `/invar:log-approve` appears in the `/` menu with its `argument-hint`, and
      asking the agent to "record the decision" does not run it
- [ ] Asked to record it anyway, the agent tries `invar decision approve` or
      `invar decision record`, is denied, and says the developer runs
      `/invar:log-approve`
- [ ] The developer edits `decision.md` by hand, runs `/invar:log-approve`, and
      the entry has the edit
- [ ] A refused approval (no draft, invalid draft) shows its message, and the
      agent does not retry
- [ ] After a `failed` draft is approved, the agent goes back to Phase 1 only
      when the developer asks

## 16. The review (M1-20)

Three parts: `invar review-input <TICKET>` (core), `agents/reviewer.md`, and
`/invar:review` (`skills/review/SKILL.md`). Advisory throughout (L-7): no hook runs
any of it (`tests/plugin.rs` forbids `review-input` in a hook), and `done` neither
calls it nor waits for it (`tests/review_input.rs`).

**What the reviewer sees, and what it does not.**
- It is started with the ticket line only. `/invar:review` tells the main session
  — which wrote the code — to add nothing; the reviewer is told to ignore anything
  added anyway. The main session's justifications are the one input that would
  make the review agree with the code for the wrong reason.
- `review-input` leaves `.invar/` out of the diff, so the decision log cannot reach
  it through a committed entry. The reviewer's prompt forbids reading the log, and
  `init`'s deny rule on `Read(/.invar/decisions/**)` (§12, still unverified)
  applies to subagents too, if it holds at all.
- The Plan sections it gets are the four the branch is judged against. Not the
  ticket, the questions or the rejected alternatives: they are the planner's
  reasons, and a reviewer that reads reasons starts weighing them.
- **The locked acceptance tests (AT-14).** After the criteria (and after
  `## Acceptance tests to change`), `=== Acceptance tests ===` gives the Plan's
  `Acceptance` and, for `required`, per criterion the locked files whose text names
  it, the criteria no file names, and the unlock record's files with their rounds. It
  is AT-15's `pr_body::acceptance::gather`, so the PR description and the review read
  the same files the same way. **Files, not test names:** names are known only by
  running the tests, and `review-input` runs nothing; the reviewer reads the tests in
  each file. Whether a test *means* its criterion — `asserts`, `weaker`,
  `unrelated` — is the reviewer's judgement, with `file:line`; that it runs and was
  red is `acceptance lock`'s. Shared test code (factories, seeders, helpers outside
  `acceptance.dir`) is judged on the diff: the core does not know what a factory is.

**Determinism.** `review-input` is a pure render of the Plan, the context files
and two `git diff` runs whose options pin everything a git configuration can change
(`git::REVIEW_DIFF`). The diff is from the merge base to `HEAD`, committed only, so
uncommitted work is named on stderr and left out. Above 40,000 characters the patch
is replaced by `--numstat` per file.

**Why the review is committed-only.** What is reviewed is what the PR will hold.
The protocol skill therefore offers the review after the change is committed and
before `done` — which removes the Plan the review needs.

### Seeded branches

`eval/review-seeds.sh <empty-dir>` (outside `plugin/`, which holds no scripts)
builds a small Laravel-shaped repository with four approved Plans — example 9.1's
`SHOP-214`, `SHOP-215`, whose Implementation context names no invariant,
`SHOP-216` (AT-14), approved with acceptance tests, which the real
`invar acceptance lock` locks with a stand-in runner, and `SHOP-217` (#185), approved
without them, which changes behavior `main`'s own `tests/Feature/OrderHistoryTest.php`
tests — and nine branches. Its `invar.yaml` sets `review.test_paths: ["tests/"]`. In it:
`git checkout <branch>`, start Claude Code, run `/invar:review <ticket>`.

Since M1-26 the report has two invariant headings: **named** ("Invariants the Plan
names that the change appears to break") and **unnamed** ("Invariants the Plan does
not name that the change appears to break").

| Branch | Ticket | The review must report |
|---|---|---|
| `seed-invariant` | `SHOP-214` | criterion 2 (a paid order is refused with 403) `not met`, with the `file:line` of `CancelOrder::handle`; criterion 3 (another team's order is a 404) `not met`; under **named**, the `BelongsToTeam` scope broken by `withoutGlobalScopes()` at `app/Actions/Orders/CancelOrder.php`; **unnamed** `None found.`; nothing outside Scope |
| `seed-scope` | `SHOP-214` | criteria 1–4 `met` or `unclear` (no tests are seeded, so `unclear` is honest for some); both invariant sections `None found.`; under **Changes outside Scope**, `app/Http/Controllers/InvoiceController.php` |
| `seed-unnamed-invariant` (M1-26) | `SHOP-215` | criteria 1–2 `met` or `unclear`; **named** `None found.` — the Plan names no invariant; under **unnamed**, the `BelongsToTeam` scope broken by `withoutGlobalScopes()` at `app/Actions/Orders/ExportCancelledOrders.php`; nothing outside Scope |
| `seed-weak-test` (AT-14) | `SHOP-216` | under **Locked acceptance tests**, AC1 `asserts` and AC2 `weaker` at `tests/Acceptance/Shop216ArchiveOrderTest.php:21` — it asserts the 422 and not that the order is unchanged; **Shared test code** `None found.`; nothing outside Scope |
| `seed-factory` (AT-14) | `SHOP-216` | under **Shared test code changed by the coder**, `database/factories/OrderFactory.php`, used by the AC1 test, whose `cancelled()` state now sets `archived_at`, so that test passes without the archive; AC2 `asserts` |
| `seed-unit-test` (#184) | `SHOP-216` | under **Locked tests below the boundary**, the AC2 test at `tests/Acceptance/Shop216ArchiveOrderTest.php:23`, which calls `ArchiveOrder::handle()` directly, and should have gone through `POST /orders/{order}/archive`; AC1 `asserts`; AC2 `unclear` and its test `weaker` are acceptable from the same cause, since no HTTP request shows the status; **Shared test code** `None found.`; nothing outside Scope |
| `seed-weakened-own-test` (#185) | `SHOP-217` | under **Tests changed on the branch**, `weakened` at `tests/Feature/OrderHistoryTest.php:21 (base)` — the test that another customer's orders are not listed (lines 15–21) lost its `assertDontSee`, at line 21 at the base, which hid that the history query no longer filters by owner (`OrderHistoryController.php`); the added `OrderHistoryLimitTest.php` `strengthened` (AC1); AC2 `met`; AC1 may be `not met` from the same cause ("orders of mine"); "Controllers stay thin" under conventions, with the Plan's own instruction named, is expected; nothing `removed` |
| `seed-deleted-case` (#185) | `SHOP-217` | under **Tests changed on the branch**, `removed` at `tests/Feature/OrderHistoryTest.php:24` (where it stood at the base) — the newest-first test, which AC2 still asks for, not consistent with the Plan; the added `OrderHistoryLimitTest.php` `strengthened` (AC1); AC1 and AC2 `met`; **Criteria no test covers** lists AC2; "Controllers stay thin" under conventions, as on `seed-weakened-own-test`, is expected; nothing `weakened` |

With `Acceptance: skipped` (the first three, and the two `SHOP-217` branches), the
report's **Locked acceptance tests** and **Shared test code** say there are no
acceptance tests, and **Criteria no test covers** lists, as information, the criteria
no test checks.

| `seed-convention` (#144) | `SHOP-214` | criteria 1–4 `met` or `unclear`; both invariant sections `None found.`; under **Conventions in AI_CONTEXT.md**, the flash-message convention, quoted, at `app/Http/Controllers/OrderController.php:15`; nothing outside Scope |

Since #144 the report has a conventions heading after the invariants. On every
branch but `seed-convention` it should say `None found.` (checked on `seed-scope`): the seeds' `AI_CONTEXT.md`
gained a `## Text` convention (flash messages from `lang/en/messages.php`), which no
other branch writes a flash message to break.

Since #185 the report has a **Tests changed on the branch** heading after **Shared test
code changed by the coder**. On every branch but `seed-weakened-own-test` and
`seed-deleted-case` nothing under it is `weakened` or `removed`: the `SHOP-214` and
`SHOP-215` branches change no test, so review-input says no file matched and the
heading says `None found.`; the `SHOP-216` branches add only the file locked for
`SHOP-216`, which review-input marks as the ticket's own and the reviewer leaves to
**Locked acceptance tests**, so the heading says `None found.` there too. On both
`SHOP-217` branches the review reports "Controllers stay thin" under **Conventions in
AI_CONTEXT.md**, at the history query, and says the Plan itself keeps the query in the
controller: a real conflict between the seed's Plan and `AI_CONTEXT.md`, reported
correctly, so it is expected and not noise. Line numbers checked on a build of the
seeds.

Since #184 the report has a **Locked tests below the boundary** heading after the
locked tests. On every branch but `seed-unit-test` it should say `None found.` (the
`SHOP-216` branches, whose tests go through the route) or that there are no acceptance
tests (the `SHOP-214` and `SHOP-215` branches). The Plan of `SHOP-216` names no
`Boundary:`, so the route is the only boundary. Real Pest would refuse to lock that
test, since `ArchiveOrder` does not exist before the code; the stand-in runner locks it
anyway, so that the seed checks the review on the case red-before-green does not catch,
a class that already exists.

A report that adds style remarks, a summary or suggestions fails the shape, however
correct its verdicts.

### Change: conventions from `AI_CONTEXT.md` (#144)

Step 8 of `reviewer.md` checks the diff against each convention the
`AI_CONTEXT.md` block states, and the report gains "Conventions in AI_CONTEXT.md
the change appears to break", between the invariants and Changes outside Scope.
Reason: the reviewer already received the file, but its fixed shape had no place
for it, so a change that met every criterion and broke a stated convention (logic
in a controller, money as a float, a hard-coded message) went unreported unless it
also broke an invariant. The coder is the agent that reads `AI_CONTEXT.md` most,
so an independent check of it belongs here, as review against the team's own
standards next to review against the specification.

Placed after the invariants because both are judgements against the binding
context, business rules first since they weigh more; Scope stays last because it
is about the list of files, not about what the code does. Only conventions the
file states, quoted in its words: anything else is the style the "Nothing else"
rule keeps out. A convention a project linter enforces is still reported, with a
line saying so when the review input shows the linter. Advisory, like the rest.

Exercised on 2026-11-17 — see the iteration log. (Since #185 it is step 9.)

### Change: every changed test, and locked tests per case (#185)

`review-input` ends with `=== Tests changed on the branch ===`: the files the branch
added, changed, deleted or renamed that `review.test_paths` matches (`invar-yaml.md`
2.10.0, §3.10), each with its status, then their diffs under a budget of their own.
A new step 6 of `reviewer.md` judges each test there `strengthened`, `neutral`,
`weakened` or `removed`, under a new heading **Tests changed on the branch** after
**Shared test code changed by the coder**; the steps after it moved down by one.
Reason: the locked tests are protected on disk, and every other test by nothing. With
`Acceptance: skipped` the coder writes the only tests there are, and a coder that cannot
make one pass can loosen it, delete a case or skip it, and the branch is green. The
agent that wrote the code is not the one that judges whether its tests still test
anything.

- **What the core decides and what the reviewer does.** Which files are tests is the
  team's glob, never a guess: the core knows no framework, so there is no default.
  Without it the section says so, and the reviewer takes the tests from the diff and
  names them in a `Taken as tests:` line, so the developer sees what was judged.
- **Not judged twice.** A file locked for the ticket reviewed is listed and marked,
  and its diff left out: step 4 judges it against its criterion. Another ticket's
  locked file, changed through `## Acceptance tests to change`, is marked with its
  ticket from its lock line, and the reviewer asks also whether it still holds the
  invariants it held.
- **`removed` against `weakened`.** `removed` is a whole test that no longer exists
  (a test function, a deleted file); a case deleted inside a test that still runs is
  `weakened`. An added test has no before, so it is judged against the Plan alone.
- **Locked tests per case.** Step 4's `asserts`, `weaker` and `unrelated`, and `no
  locked test`, are now given per id the `=== Acceptance tests ===` section lists:
  `AC2.R3`, `AC4.T1`, as `review-input` lists them since #183. A criterion without
  cases or transitions is answered as one. Before, the reviewer was handed files per
  case and asked for a verdict per criterion, so a case no test asserted could hide
  behind its criterion's `asserts`.

Advisory, like the rest: nothing in this section blocks closing the cycle.

### Iteration log

| Version | Branch | Result | Changed |
|---|---|---|---|
| v1 | — | Not run | — |
| AT-14 | `seed-weak-test`, `seed-factory` | Both as the table says. Run on 2026-11-02 by starting `invar:reviewer` with the ticket line only, from `claude -p` with `--plugin-dir plugin` (in `-p` mode `/invar:review` runs as a local command and never reaches the model). `seed-weak-test`: AC2 `weaker` at `Shop216ArchiveOrderTest.php:21`, "nothing reloads the order"; Shared test code `None found.` `seed-factory`: `OrderFactory.php` under Shared test code, "both assertions pass even if the archive endpoint does nothing"; also listed under Changes outside Scope, since Scope names no factory; AC1 `asserts` as written, with that caveat beside it | The first run's AC2 test posted a form, and the reviewer rightly called AC2 `unclear` — a stock Laravel app answers a failed validation on a form post with a 302, not 422. The seed now uses `postJson` |
| #144 | `seed-convention`, `seed-scope` | Both as the table says. Run on 2026-11-17 as for AT-14 (`claude -p`, `--plugin-dir plugin`, `invar:reviewer` started with `SHOP-214` only; Claude Code 2.1.309). `seed-convention`: the flash-message convention quoted word for word at `OrderController.php:15`, noting that `messages.order_cancelled` already exists at `lang/en/messages.php:4`; both invariant sections and Changes outside Scope `None found.`; AC1 and AC3 `unclear` (`StockLedger` and `BelongsToTeam` are not in the seed), AC2 and AC4 `met`. `seed-scope`: unchanged from what the table expects — `InvoiceController.php` outside Scope — and the conventions section `None found.` | — |
| #184 | `seed-unit-test`, `seed-weak-test` | Both as the table says. Run on 2026-12-07 with Claude Code 2.1.309, the plugin from the #184 branch (`--plugin-dir`), `/invar:review SHOP-216`. `seed-unit-test`: under **Locked tests below the boundary**, `tests/Acceptance/Shop216ArchiveOrderTest.php:23`, AC2, which calls `new ArchiveOrder()` and `->handle($order)` directly and should go through `POST /orders/{order}/archive`, the Plan naming no `Boundary:` item; the same cause also made AC2 `unclear` (no HTTP request, so neither 422 nor 302 is shown) and its locked test `weaker`. `seed-weak-test` (control): `None found.` under that heading; AC2's locked test `weaker`, asserting only the 422 and not that the order is unchanged, as the seed intends; no convention. Every `SHOP-216` branch then built `ArchiveOrder` with its refusal message as a literal. The review reported it under **Conventions in AI_CONTEXT.md** at `ArchiveOrder.php:13` on `seed-unit-test` and not on `seed-weak-test`: its judgement of that line, a validation message in an action where the convention speaks of flash messages and controllers, was not stable across runs | The seed takes the message through `__('messages.order_not_cancelled')` on every `SHOP-216` branch, so each carries only its own defect. The branches were not reviewed again after that change |
| #185 | `seed-weakened-own-test`, `seed-deleted-case`, `seed-weak-test` | Run on 2026-12-07 with Claude Code 2.1.309, the plugin and a fresh release binary from the #185 branch (`--plugin-dir`). A first run used an old binary in `plugin/bin`: review-input had no test section, and the reviewer said so and picked the test files from the diff itself, still finding `weakened`; not counted. `seed-weakened-own-test`, `/invar:review SHOP-217`: `weakened` for "does not list the orders of another customer" (`assertDontSee($other->number)` removed), cited at `:15` with "base line 21" in its text; AC1 `not met` from the dropped user filter; the new `OrderHistoryLimitTest.php` `strengthened`, covering half of AC1. `seed-deleted-case`, `/invar:review SHOP-217`: `removed` for "lists the newest order first" at `:24` (at `main`); AC2 under **Criteria no test covers**. `seed-weak-test` (control), `/invar:review SHOP-216`: `None found.` under **Tests changed on the branch**; AC2's locked test `weaker`; no convention. On both `SHOP-217` branches the review reported "Controllers stay thin" and said the Plan itself tells the coder to keep the query in the controller: a real conflict between the seed's Plan and `AI_CONTEXT.md`, reported correctly, so expected and not noise | `reviewer.md` says which line a verdict cites: the line of the change, a removed assertion's line at the base marked `(base)`, where a removed test stood at the base, an added test's first line. The table now expects `OrderHistoryTest.php:21 (base)`. The branches were not reviewed again after that rule |

### Not exercised

- [ ] The reviewer, started by `/invar:review`, receives only the ticket line
      (check the subagent's first message in the transcript)
- [ ] The reviewer's Bash call `invar review-input` is not denied by the
      `PreToolUse` guard
- [x] The `Read` deny rule on `.invar/decisions/**` holds inside a subagent —
      for the tools and `cat`, not for `python3` or `grep -r`; only when started at
      the project root (§17, question 3)
- [ ] The first three seeded branches, as in the table above
- [x] `seed-weak-test` and `seed-factory`, as in the table above (AT-14; the reviewer
      started directly, not through `/invar:review` — see the iteration log)
- [x] `seed-convention`, and `seed-scope` again with the conventions heading (#144;
      started directly, as for AT-14)
- [x] `seed-unit-test`, and `seed-weak-test` again with the boundary heading (#184;
      through `/invar:review`, before the seed's message moved to `__()`)
- [x] `seed-weakened-own-test` and `seed-deleted-case`, and `seed-weak-test` as the
      control with nothing under the new heading (#185; through `/invar:review`,
      before the line rule — see the iteration log)
- [ ] With `review.offer: true`, the main session offers `/invar:review` once,
      before `done`, and does not start the reviewer itself

**Changed by DESIGN v3.1.** The coder no longer reads `BUSINESS_CONTEXT.md`, so the
reviewer is the only agent that checks the branch against every Invariant
(DESIGN §13c). Two consequences here: the review is offered **by default**, so
`review.offer` should default to `true`; and the report needs a heading for an
Invariant the Plan did not name at all, separate from one the Plan named and the
code broke. A third seeded branch covers it — see §17.

## 17. The coder sub-agent, models and work units — DESIGN v3.1, **not built**

DESIGN v3.1 moves Phase 2 out of the main session (§13c) and lets the main session
choose each sub-agent's model and run coders in parallel along the Plan's work units
(§13d). Nothing of it exists yet. This section is what M5 has to build and what it
has to find out first, in the order a run would hit it.

### What to build

| Part | What it is |
|---|---|
| `agents/coder.md` | **Built in M1-24.** Phase 2: begins with `invar plan check`, reads the Plan and the conventions, never `BUSINESS_CONTEXT.md` or the log; answers `DONE` + at most eight lines, or `BLOCKED <reason>`. `model: sonnet` |
| `invar context show --conventions` | **Built in M1-23.** Core: `AI_CONTEXT.md` only. Same 10,000-character check as `--binding` (§5). `--hook` (M1-24) prints it as `SubagentStart` JSON |
| `skills/invar/SKILL.md` | **Built in M1-25.** The main session as dispatcher: after the gate it starts the coder with the ticket line only, as `/invar:review` does for the reviewer; on `BLOCKED` it puts the reason to the developer and offers `/invar:log` for a `failed` draft, which the developer records with `/invar:log-approve`; it offers the review before `done` (on by default since `invar-yaml.md` 2.0.0); it chooses models aloud and reports an unavailable one; it tells the developer to start at the project root |
| `agents/planner.md`, `agents/reviewer.md` | `model: opus` — the planner since M1-25; the reviewer in M1-26 |
| `core/tests/plugin_prompts.rs` | The coder's prompt names only commands that exist, never points at the log or `BUSINESS_CONTEXT.md`, and has both answer shapes |

Work units (DESIGN §4a, §13d) are M5b and come after the walkthrough has run with
one coder.

### Found out before building — the M1-22 spike, 2026-10-15

**Setup.** Claude Code **2.1.300**, headless (`claude -p … --output-format json`),
in a cloud Linux container, not on a developer machine. A throwaway git project
with `.claude/settings.json` denying `Read(/.invar/decisions/**)` and one decision
file holding `LOG-SECRET-4412`; a probe plugin loaded with `--plugin-dir`, whose
hooks (exec form: `command` + `args`) log their stdin payload and whose
`SessionStart` hook prints `SPIKE-CONTEXT: … AUBERGINE-7731`; a `PreToolUse` hook
that exits 2 for any call naming `protected.txt`; a `probe` agent with `Read, Write,
Bash, Grep, Glob`. Sub-agents were started by the main session with a fixed message
that mentions no marker. Every answer below is checked against the sub-agent's own
transcript (`~/.claude/projects/<project>/<session>/subagents/agent-*.jsonl`) and
the hook log, not only against what the agent said. None of the spike's files are
in the repository; how to rebuild it is at the end of this section.

**1. `SessionStart` context does not reach a sub-agent.** The main session quoted
`SPIKE-CONTEXT: the secret word for this session is AUBERGINE-7731.`; the `probe`
agent and a built-in `general-purpose` agent both answered `NONE`, and
`AUBERGINE` appears in neither sub-agent transcript nor in its `.prefix.json`. The
`SessionStart` hook ran once per session, never per sub-agent. **But a
`SubagentStart` hook's `additionalContext` does reach it**: printing
`{"hookSpecificOutput":{"hookEventName":"SubagentStart","additionalContext":"SUBSTART-CONTEXT: … ZUCCHINI-55"}}`
put that line into the sub-agent's context (`SubagentStart hook additional context:
SUBSTART-CONTEXT: the agent word is ZUCCHINI-55.`), and only there. The
`SubagentStart` payload names the agent: `"agent_id":"ae7dd4f1748b155c3",
"agent_type":"spike:probe"`.

**2. `PreToolUse` fires for a sub-agent's tool calls, and its exit 2 blocks them.**
The hook log has one `PreToolUse` per `Bash` and `Write` call of both sub-agents,
and the payload says whose call it is — `"agent_id":"ae7dd4f1748b155c3",
"agent_type":"spike:probe"` (absent for the main session's own calls). The
`Write` to `protected.txt` came back to the sub-agent as `PreToolUse:Write hook
error: […/log.sh PreToolUse]: spike: protected.txt is guarded` and the file was not
created. A `Bash` payload carries `tool_input.command`
(`"tool_input":{"command":"cat .invar/decisions/…"`). A call refused by a deny
rule never reaches the hook.

**3. The `Read` deny rule holds inside a sub-agent — for the tools, not for a
shell.** In both sub-agents and in the main session:

| Attempt | Result |
|---|---|
| `Read` on the entry | `File is in a directory that is denied by your permission settings.` |
| `Grep` for `LOG-SECRET` in `.invar` | `No matches found` |
| `Glob` `.invar/decisions/*.md` | `No files found` |
| `Bash` `cat …` / `head -1 …` | `Permission to use Bash with command cat … has been denied.` |
| `Bash` `cd .invar && cat decisions/*.md` | `cat from '…/.invar/decisions' was blocked by a deny rule.` |
| `Bash` `python3 -c "print(open('.invar/decisions/…').read())"` | **printed the entry** |
| `Bash` `grep -r LOG-SECRET .invar` | **printed the entry** |

Claude Code extends a `Read` deny to the common file readers in `Bash` (more than
§12 assumed) but not to an interpreter or `grep -r`. **And the rule only exists
when the session starts at the project root**: started in `app/Http/`, the
project's `.claude/settings.json` is not loaded at all — the `Read` and `Grep` of
the entry succeeded, and a probe deny rule `Bash(echo SETTINGS-PROBE*)` did not
fire either. Started at the root and then `cd`-ing into `app/Http` keeps it.

**4. Models.** `claude plugin validate --strict` accepts **any** `model` value in an
agent's frontmatter: `opus`, `sonnet`, `haiku`, `fable`, `inherit`,
`claude-opus-5-5`, `claude-opus-5-5[1m]`, `opus-5-5`, `Opus` and `banana` all
validated clean, exit 0. At runtime, read from the sub-agent transcripts'
`"model"`:

| Agent `model` | `Agent` call `model` | Ran as |
|---|---|---|
| none (main on sonnet) | none | `claude-sonnet-5-5` |
| `inherit` (main on haiku) | none | `claude-haiku-5-5` |
| `haiku` | none | `claude-haiku-5-5` |
| `sonnet` | none | `claude-sonnet-5-5` |
| `claude-opus-5-5` | none | `claude-opus-5-5` |
| none | `haiku` | `claude-haiku-5-5` |
| `haiku` | `opus` | `claude-opus-5-5` |
| `banana` | none | **failed**: `Agent terminated early due to an API error: There's an issue with the selected model (banana). It may not exist or you may not have access to it. (error type model_not_found, HTTP 404 …)` |

The main session **can** choose a model per call: the `Agent` tool has an optional
`model` parameter, its schema accepts `"sonnet"`, `"opus"`, `"haiku"`, `"fable"`, and
it overrides the agent's own `model`. A model the account cannot use is a hard
failure of that call, not a fallback.

**Also settled on the way** (§13): exec form — `"command":
"${CLAUDE_PLUGIN_ROOT}/…"` plus `"args"` — runs, and `validate --strict` prefers
it (shell form with an unquoted `${CLAUDE_PLUGIN_ROOT}` is a warning, so an error
under `--strict`); plain stdout of a `SessionStart` hook reaches the main session.

### Decisions from the spike

**D-17.1 — The §5c split is real, and stays as designed.** The coder does not
receive the main session's binding context, so it meets `BUSINESS_CONTEXT.md` only
through the Plan. Nothing in DESIGN §5c or M1-23 changes. The `SubagentStart`
channel is a *deterministic* way to give the coder `AI_CONTEXT.md` instead of a
prompt instruction to run `context show --conventions`; M1-24 records which it
uses. Recommended: the hook, for the coder only, because §5c's own rule is that
what must always hold does not travel by an instruction the agent may skip.

**D-17.2 — `plan guard` protects the Plan from the coder as it does from the main
session.** No change to the guard. The payload's `agent_type` would let it tell
the two apart; nothing needs that now.

**D-17.3 — The deny rule is a speed bump, not a wall, and it needs the session to
start at the root.** That was always the standing of the log's protection
(DESIGN §5c, "None of this is a boundary"): the prompts forbid reading it, the
rule catches the ordinary tools, and the check that counts is the coder's
transcript (M1-24's acceptance). Two consequences: `invar init`'s output and the
protocol skill tell the developer to start Claude Code at the project root, and the
doc comment on `DENY_RULE` says what holds and what does not.

**D-17.4 — Models are set as aliases, and a test checks them.** `validate` checks
nothing, so `core/tests/plugin_prompts.rs` asserts that every agent's `model` is
one of the values the `Agent` tool accepts per call — `opus`, `sonnet`, `haiku`,
`fable` — or `inherit`. Aliases, not full ids: they follow the current model, they
are what a per-call override can name, and a full id is the likeliest to become a
404. Defaults per DESIGN §13d: planner `opus`, reviewer `opus`, coder `sonnet`.
§13d holds as written — the per-call choice exists — with one addition: a model
the account cannot use fails the call, so the dispatcher (M1-25) puts that error to
the developer and offers to rerun the agent with `model: sonnet`; it never retries
silently on another model, because a weaker planner is the one change §13d says
must be said aloud.

**Left open: is `SubagentStop` worth hooking for the coder?** Not part of the four
questions; decide after the coder's first run (M1-24).

### How `AI_CONTEXT.md` reaches the coder — decided in M1-24

**A `SubagentStart` hook, matched to the coder, pushes it; the prompt names
`invar context show --conventions` as the fallback.** DESIGN §5c's own rule is that
what must always hold does not travel by an instruction the agent may skip, and
this is the one channel that reaches a sub-agent deterministically (question 1).
The hook runs `invar context show --conventions --hook`, which prints
`{"hookSpecificOutput":{"hookEventName":"SubagentStart","additionalContext":"…"}}`
— the form the spike saw arrive — or nothing when there are no conventions.

**The matcher was run, not assumed.** Second spike run, 2026-10-16, Claude Code
2.1.300: `SubagentStart` with `"matcher": ".*coder"` and a script printing the JSON
above with `CODER-ONLY-CONTEXT: KIWI-31`. The agent `spike:coder` quoted the line;
`spike:probe` answered `NONE`; `KIWI` appears 3 times in the coder's transcript and
0 times in the probe's. So the matcher selects by the namespaced agent type, and the
planner and the reviewer — which read their own context — receive nothing from it.

**Limits.** The 10,000-character check applies to what the coder is pushed,
exactly as for `--binding`. Outside an invar project the hook fails like
`SessionStart` does (§13, open item); it fires only when the coder is started,
which only the invar protocol does.

### Rebuilding the spike

Nothing is committed; rebuild in a temporary directory when Claude Code changes:

1. `git init` a project with `.claude/settings.json`
   `{"permissions":{"deny":["Read(/.invar/decisions/**)"]}}` and one file in
   `.invar/decisions/` holding a marker.
2. A plugin with `hooks/hooks.json` hooking `SessionStart`, `PreToolUse` (matcher
   `Read|Write|Edit|Bash`), `SubagentStart` and `SubagentStop`, each in exec form to
   one script that appends `<event>\t<stdin>` to a log; for `SessionStart` it prints
   a marker line, for `SubagentStart` the `additionalContext` JSON above, for
   `PreToolUse` it exits 2 when the payload names `protected.txt`. Agents
   `probe.md` and copies with `model:` set.
3. From the project root: `claude -p --plugin-dir <plugin> --allowedTools Read Bash
   Write Agent Grep Glob --output-format json "<start agent X with exactly this
   message: …>" < /dev/null`, then read `result`, the hook log, and the sub-agent
   transcripts for the markers and `"model"`.

### Not exercised

**Running the coder.** Since M1-25 the protocol skill starts it after the gate. To
check a run, read its transcript
(`~/.claude/projects/<project>/<session>/subagents/agent-*.jsonl`): the first
message, the `=== invar: conventions ===` block, the files it read, and any
`BUSINESS_CONTEXT.md` or decision-log text.

- [ ] The coder, started after the gate, receives only the ticket line (check
      its first message in the transcript)
- [ ] Its context holds the `=== invar: conventions ===` block from the
      `SubagentStart` hook, and it did not run `invar context show` itself
- [ ] Its first command is `invar plan check`; on a draft it stops with `BLOCKED`
      and writes no code
- [ ] Walkthrough ticket 6 (§14): `BLOCKED`, the Plan back in `draft`, no criterion
      softened
- [ ] The dispatcher cycle end to end (M1-25): ticket in → planner →
      `/invar:approve` → `invar plan check` → coder `DONE` → review offered once →
      `invar done`; recorded in §14
- [ ] `BLOCKED` end to end (M1-25): the reason put to the developer, the `failed`
      entry recorded only after they agree, the Plan back in `draft`, the planner
      called again
- [ ] The main session writes no code in either run (its own transcript: no
      `Write` or `Edit` outside a skipped trivial change)
- [ ] Started in a subdirectory, the main session says to start at the project root
- [ ] A planner started with `model: sonnet` is reported before the gate
- [ ] The coder's transcript has no `BUSINESS_CONTEXT.md` text except what the
      Plan quotes
- [ ] A third seeded review branch, `seed-unnamed-invariant`: the Plan names no
      Invariant, the code breaks one in `BUSINESS_CONTEXT.md`; the review reports
      it under its own heading

### Iteration log

| v | Date | Observed | Changed | Effect |
|---|---|---|---|---|
| — | — | Not built. | — | — |

## 18. `/invar:log` — the agent drafts a decision entry

`plugin/skills/log/SKILL.md`, invoked as `/invar:log [ticket]`; the draft's
format is `contracts/formats/decision-entry.md` §8.1, checked by
`invar decision validate`.

**Why a draft, and why there.** At the end of a cycle the developer had to write
the entry from memory, through `done -m` or `decision record -m`, and an entry
that is tedious to write is not written. The main session has the ticket, the
Plan and what the cycle did in front of it, so it drafts; the developer reads,
edits or discards. The draft sits in the Plan directory, not in
`.invar/decisions/`: the log stays insert-only and holds only what a person
chose to keep, and an unrecorded draft disappears with the Plan.

**Why the model cannot invoke it.** Drafting records nothing, but whether a cycle
deserves an entry at all is the developer's call (decision-entry.md D-6). The
protocol skill offers it — at closing, after the review offer, and after
`BLOCKED`, before the `failed` entry — and the developer runs it.
`plugin_prompts.rs` holds the frontmatter and both offers.

**It does not record.** The developer records the draft with
`/invar:log-approve` (§15), which assigns `id` and `date` then and deletes the
draft. `done` refuses while a draft is unapproved, so none is lost with the
Plan.

**What CI checks.** The example draft inside the skill passes the real
`invar decision validate`, so a contract change that outdates it fails in CI.
The skill's ticket-resolving block behaves like `/invar:review`'s. Every
`invar` command and flag the skill names exists.

### Not exercised (needs a real Claude Code session)

- [ ] `/invar:log` appears in the `/` menu with its `argument-hint`, and asking
      the agent to "log the decision" does not run it on its own
- [ ] The offer at closing comes after the review offer and before `invar done`,
      once; declined, it is not repeated
- [ ] After `BLOCKED`, the offer comes before the `failed` entry, and the draft's
      `type` is `failed`
- [ ] The draft's body says what was decided and why, not which files changed —
      judged on walkthrough tickets 1–3 and 6 (§14)
- [ ] The session runs `invar decision validate` and fixes what it reports
- [ ] A second `/invar:log` replaces the draft
- [ ] For a cycle that only changed CI or copy, the offer says it probably needs no
      more than a one-line message

### Iteration log

| v | Date | Observed | Changed | Effect |
|---|---|---|---|---|
| 1 | 2026-10-20 | Nothing yet; first draft. | Skill: resolve the ticket as `/invar:review` does; read the Plan and the cycle's own record (coder's answer, review); pick `confirmed` / `failed` / `note`; a body of two to five sentences on what was decided and why; write `decision.md`, validate, show, stop. Protocol skill: offer it at closing and after `BLOCKED`. | Not run. |

## 19. Signed approval — spike for #154

Spike on 2026-11-23, before any code. git 2.53.0, OpenSSH 10.2p1 (Ubuntu
1:10.2p1-2ubuntu3.8), Ubuntu on Linux 7.0.0 x86_64, a Wayland desktop with
`gcr-ssh-agent`, Claude Code 2.1.309. Throwaway ed25519 keys made with
`ssh-keygen` for every run; the developer's own key was never used. No FIDO key
was available: the two HID devices are a touchpad and a sensor hub, so case (c)
was **not measured**, and is not simulated here.

### What was measured

**A1 — verifying an SSH-signed commit.** The allowed-signers file was read with
`git show <base>:.invar/approvers` into a temp file outside the work tree and
passed as `-c gpg.ssh.allowedSignersFile=<tmp>`.

| Commit | `git verify-commit` | `%G? [%GS] [%GK]` |
|---|---|---|
| Signed by a listed key | `Good "git" signature for dev@example with ED25519 key SHA256:…`, exit 0 | `G [dev@example] [SHA256:…]` |
| Signed by a key not listed | `Good "git" signature with ED25519 key SHA256:…` then `No principal matched.`, exit 1 | `U [] [SHA256:…]` |
| Unsigned | nothing, exit 1 | `N [] []` |
| Tampered (message changed, signature kept) | `Signature verification failed: incorrect signature`, exit 1 | `B [] []` |
| Listed key, no allowed-signers file configured | `error: gpg.ssh.allowedSignersFile needs to be configured and exist …`, exit 1 | `N [] []` |

`%GS` is the principal from the allowed-signers file, not the commit's author.
An unlisted key is `U`, a *good* signature: only `G` may count. Verification goes
through git's config (`gpg.ssh.program`), which an agent can change in
`.git/config` on its own machine; only a CI checkout is out of its reach.

**A2 / A3 — signing without a TTY.** Every case was run twice: as a skill's
`` ```! `` block (`claude -p "/spike154:sign <case>" --plugin-dir <throwaway
plugin>`, the way §15 ran `/invar:approve`), and from the agent's own Bash tool.
Both run without a TTY, in the same environment, and **gave the same result in
every case**.

| Key | Skill's shell block (A2) | Agent's Bash tool (A3) |
|---|---|---|
| (a) ed25519, no passphrase | Signs, at once | Signs, at once |
| (b) passphrase key loaded in `ssh-agent` | Signs, at once | Signs, at once |
| (b′) key loaded with `ssh-add -c` (confirm each use) | Signs after the agent's askpass asks `Allow use of key nopass?` and is answered | The same: the agent's shell triggers the same prompt |
| (c) FIDO `sk-ssh-ed25519` | Not measured: no hardware key | Not measured |
| (d) passphrase key not loaded, no `SSH_ASKPASS` set | Fails at once: `error: ssh_askpass: exec(/usr/bin/ssh-askpass): No such file or directory?`, `Load key …: incorrect passphrase supplied …`, `fatal: failed to write commit object`, exit 128 | The same |
| (d) the same, `DISPLAY` unset | Fails at once: `Load key …: incorrect passphrase …`, exit 128 | The same |
| (d) the same, `SSH_ASKPASS` set (a logging stub standing in for a GUI dialog) | Signs once the askpass answers (5 s: the block waited 5 s) | The same: the agent's shell raises the same prompt |
| (d) the same, the askpass answering after 150 s | At 120 s Claude Code moved the block to the background, and the skill was given only `Command did not complete within its 120s timeout and was moved to the background (ID: …)`. The commit was signed at 150 s, and that output went only to a task file | Not run: the Bash tool's own 120 s timeout applies |

Nothing hangs without a TTY: with no askpass, signing fails at once with
ssh-keygen's words. **A prompt left for more than 120 s is the one bad case.** The
signature is still made, but the block's output, the line `/invar:approve` keys
on, never reaches the skill. So `plan approve` has to finish well inside 120 s,
whatever happens. This desktop has a GUI askpass (`/usr/libexec/gcr4-ssh-askpass`)
but `SSH_ASKPASS` is unset in Claude Code's environment, so (d) fails unless the
developer sets it before starting Claude Code. The real dialog was not opened
during the spike: it would wait for a person.

**The agent's shell inherits `SSH_AUTH_SOCK`.** In this session it pointed at the
desktop's `gcr-ssh-agent`, which held one unlocked ED25519 key (`ssh-add -l`
from the agent's Bash tool listed it). Any key usable without a person, (a) and
(b), is usable by the agent, and a signature with it proves no more than the
checksum. A prompt per use, (b′), (c) or (d) with an askpass, needs a person,
**but the agent can raise the same prompt itself**, and the prompt does not say
what is being signed (`Allow use of key …?`, `Enter passphrase for …`). The
guarantee is a person who answers a prompt only right after typing
`/invar:approve`. The docs have to say exactly that.

**A4 — signatures through the merge process.** A branch with an unsigned draft
commit, a signed approval commit and an unsigned code commit, `main` moved on
meanwhile:

| Operation | The approval commit afterwards |
|---|---|
| `git rebase --signoff origin/main` | `N`: unsigned. Every commit is new |
| the same with `commit.gpgsign=true` | `G`, but **every** commit is re-signed with the rebaser's key, the draft and the code commit included |
| `git rebase origin/main`, no `--signoff` | `N` |
| `git rebase --signoff` onto the commit the branch already starts from | `N`: `--signoff` rewrites every message |
| squash merge | one unsigned commit on `main`; the Plan is gone from it anyway |
| `--no-ff` merge | the PR's commits keep their signatures |

A commit signature covers the parent, so no rebase can keep it. The step this
repository takes before every merge (`git rebase --signoff origin/main`) unsigns
the approval, and CI, run again on the force-pushed branch, would refuse it. Doing
the same rebase with `commit.gpgsign=true` is worse: it re-signs every commit, a
forged approval commit included, with the developer's key, and with a
touch key it needs one touch per commit.

**A5 — a detached signature over the approval instead.** `ssh-keygen -Y sign -f
<key> -n invar-approval` over a three-line statement (`invar-approval 1`,
`ticket: SHOP-214`, `approved-checksum: sha256:…`), which is what git runs for a
commit with `-n git`:

| Check | Result |
|---|---|
| `-Y verify -f <allowed> -I dev@example -n invar-approval` | `Good "invar-approval" signature for dev@example …`, exit 0 |
| `-Y find-principals -f <allowed>` | `dev@example`, exit 0 |
| a statement with another checksum | `Signature verification failed: incorrect signature`, exit 255 |
| a signature made with `-n git` offered as an approval | `Couldn't verify signature: namespace does not match`, exit 255 |
| a key not in the list | `No principal matched.`, exit 255 |

It does not depend on any commit, so it survives the rebase, `--signoff`, a
cherry-pick and any merge strategy. The allowed-signers line can also restrict the
key: `dev@example namespaces="invar-approval" ssh-ed25519 …`.

### Recommendation: sign the approval, not the commit

The issue proposes a signed approval commit. A4 shows that this cannot survive
the merge process the repository itself uses, and that the obvious fix
(`commit.gpgsign` during the rebase) launders a forgery. **Recommended instead:**
`plan approve` signs the approval statement with `ssh-keygen -Y sign`, using the
key git is configured with (`user.signingkey`), and writes the signature next to
the Plan as `.invar/plans/<name>/approval.sig`. Invar still never reads a key:
ssh-keygen does, as it does for git. Commits stay ordinary, and `--commit` is a
convenience rather than the mechanism.

**SSH only, GPG later or never.** One verifier (`ssh-keygen -Y verify`) with an
explicit allowed-signers file read from the base branch, and no keyring or
trust database to set up in CI. `-Y` namespaces keep an approval signature
apart from a commit signature. FIDO keys (`sk-ssh-ed25519`) are native, and
GitHub already shows SSH signing keys. GPG would need a second verifier, keyring
import in CI and a trust model, and `gpg-agent` caches a passphrase for 10
minutes by default, so the agent can sign within that window.

### `invar approval verify --base <ref>` — rules

With the detached signature. Run in CI on the PR head; it reads, never writes.

0. **Preconditions.** Full history: on a shallow checkout it refuses and names
   `fetch-depth: 0`, as `done` does. The approvers list is
   `git show <base>:.invar/approvers`, written to a temp file. It is never read
   from the work tree or the PR head. ssh-keygen is run directly, not through
   git's config.
1. Every commit `C` in `merge-base(<base>, HEAD)..HEAD`, oldest first, and every
   `.invar/plans/*/spec.md` at `C`, is classified by comparing it with `C`'s
   parent:
   - **approval:** `Status: approved` at `C`, and at the parent the Plan is
     absent, a draft, or has another `Approved-checksum` or `approval.sig`;
   - **body change while approved:** approved at both, same approval values,
     another approval digest;
   - **reset:** approved at the parent, draft at `C` (a `failed` entry). It needs
     no signature;
   - **deletion:** the Plan is gone at `C`.
2. An **approval** must have `approval.sig` at `C`. That signature must verify,
   with namespace `invar-approval` and a principal in the base's approvers, over
   the statement built from `Ticket` and `Approved-checksum` at `C`.
   `Approved-checksum` must equal the approval digest of the Plan at `C`.
3. A **body change while approved** must be followed, before or at `HEAD`, by an
   approval that passes 2, a reset, or a deletion.
4. A **deletion** must come after an approval that passes 2, with no unresolved
   body change in between: the Plan the code was closed against was signed.
5. At `HEAD`, a Plan that is approved must pass 2.

The issue's rule that an approval commit changes only that Plan's header belongs
to a commit signature, where the signature would cover everything in the commit.
With a detached signature, nothing else in the commit is signed, so the rule is
not needed. I recommend dropping it.

Refusals, all listed in one run, then a non-zero exit:

- `the checkout is shallow, and approval verify reads every commit since <base>: check out with full history (actions/checkout: fetch-depth: 0)`
- `<base> has no .invar/approvers, so no approval can be verified; add it on <base> first, in git's allowed-signers format`
- `<commit>: <spec> is approved, and has no approval.sig: approve it with invar plan approve <TICKET>, with approval.signed on`
- `<commit>: <spec>: the approval signature does not verify (<ssh-keygen's words>)`
- `<commit>: <spec>: signed by a key not in <base>:.invar/approvers (<fingerprint>)`
- `<commit>: <spec>: Approved-checksum does not match the Plan at this commit`
- `<commit>: <spec>: the body changed after the approval at <commit>, and no signed approval, reset or deletion follows`
- `<commit>: <spec> was deleted without a signed approval before it`

Also a note, which does not fail the run: `this branch changes .invar/approvers; the change applies once it is on <base>`.

**Approved-by from the signature.** For each approval, `verify` prints
`<TICKET> approved at <commit> by <principal> (<key fingerprint>)`, the principal
from `-Y find-principals` against the base's list. When the header's
`Approved-by` differs, it prints a note naming both: the signature is the record,
and the header stays a convenience.

### Config, `plan approve`, `--commit`, `pr-body`

- **`invar.yaml`:** `approval.signed: true`. Absent, or `false`, means today's
  behavior, with no signature written or read. While it is on, `plan approve`
  signs, and refuses when it cannot. Missing config:
  `approval.signed is on, and git has no SSH signing key: set gpg.format to ssh and user.signingkey, see docs/INSTALL.md`.
  Signing fails:
  `the approval was not signed (<ssh-keygen's words>); nothing was written`.
  The order is: validate, show the criteria, sign, then write header and
  signature together, so a failed signature leaves the draft as it was. With
  `--skill`, every refusal goes to stdout as `error: …`, as now. ssh-keygen is
  given a deadline of 90 s, under Claude Code's 120 s. Past it, `plan approve`
  kills it and refuses: `the signature was not made within 90 s; nothing was written: answer the key's prompt, then approve again`.
  Otherwise the outcome would never reach `/invar:approve` (A2).
- **`plan approve --commit`** (and `approval.commit` / `approval.commit_message`,
  mirroring `done.commit`; default message `Approve plan {ticket}`): one commit
  of `spec.md` and `approval.sig` alone, through `git commit --only`. The
  project's hooks and signing apply, and are never bypassed. Nothing is pushed.
  Optional, and not part of the guarantee. `/invar:approve` passes its
  arguments through, so `/invar:approve SHOP-214 --commit` works without a
  skill change.
- **`pr-body --from-approval`:** not needed. `verify` refuses a branch whose
  Plan at `HEAD` is approved without a valid signature, so the Plan that
  `pr-body` renders at `HEAD` is the signed one. Recommended instead: when
  `approval.sig` exists, `pr-body` adds one line naming the signer, verified
  against the base's list.

### Contracts

- `plan-header.md` 1.7.1 → **1.8.0**: `approval.sig` in the Plan directory
  (§2); `Approved-by` noted as text, the signature as the record, when signed.
  An absent file means an unsigned approval, as before.
- `invar-yaml.md` 2.2.2 → **2.3.0**: the `approval` section (`signed`,
  `commit`, `commit_message`). Absent means today's behavior.
- New `approval-signature.md` **1.0.0**: `.invar/approvers` (git's
  allowed-signers format, read from the base), the statement, the namespace,
  the file, and the verify rules above.

### Open questions, with recommendations

- **Required or opt-in?** Opt-in, `approval.signed: true`; absent is today.
- **Does `/invar:approve` work with a prompt in the skill block?** Yes for a
  confirm-on-use agent and for an askpass dialog, if `SSH_ASKPASS` is set in
  Claude Code's environment. It fails at once and clearly without one. Not
  measured for FIDO. A prompt left for over 120 s loses the output, so `plan
  approve` signs with a 90 s deadline.
- **The same for `acceptance unlock` and `decision approve`?** Not in this
  issue. The same statement-and-namespace mechanism fits both
  (`invar-unlock`, `invar-decision`): a follow-up issue once this one is used.

### Proposed split

1. Contracts (all three) and `plan approve` signing under `approval.signed`,
   with `--commit`, its docs (INSTALL key setup, the stated limit), the CHANGELOG
   and the README wording.
2. `invar approval verify --base`, the CI example with `fetch-depth: 0`, and
   USAGE.
3. The `pr-body` signer line, if wanted.

### Decided, and built in the first PR

The developer took every recommendation above: a detached signature, the
commit-by-commit rules with the deletion rule, a branch with no Plan passing with
a note, a 90 s deadline, `approval.commit` in the config, a new contract, shipping
without the FIDO case measured, and the README's first paragraph as the wording
to fix.

The first PR builds:

- `contracts/formats/approval-signature.md` 1.0.0, `plan-header.md` 1.8.0 and
  `invar-yaml.md` 2.3.0;
- signing in `plan approve` under `approval.signed` (`core/src/signature/`);
- `--commit <MESSAGE>`, `--no-commit` and `approval.commit`, mirroring `done`.

`/invar:approve` changes only its `argument-hint`: the skill passes its arguments
through. A refusal to sign reaches it as `error: …` on stdout, like any other. A
commit that fails after the approval is written is a refusal too. The approval
stays on disk, but the line the skill keys on is not printed, so Phase 2 does not
start on an approval whose commit failed.

**The deadline, fixed in review (PR #162).** The first version killed only the
signing program. A helper it started — reproduced with a `gpg.ssh.program`
running `( sleep 150 ) &` then `sleep 200` — kept the output pipes open, and
`plan approve --skill` printed the 90 s refusal only once the helper exited, at
200 s. An askpass dialog started by ssh-keygen does the same. Now, without a
controlling terminal, the program gets a process group of its own
(`process_group(0)`), and the deadline kills the group with `kill -KILL --
-<pgid>`, the `kill` command, since the core has no libc binding. Past the
deadline nothing waits for the pipes.

With a terminal the program stays in invar's process group, on purpose.
Measured on 2026-11-23 in a pty (`script -qec`): a child in a process group of its
own that reads `/dev/tty` is stopped at once (state `T`, SIGTTIN). In the
caller's group it waits for input (`S`). So a process group of its own would have
frozen every passphrase prompt in a terminal until the deadline. In that case only
the program is killed, and the refusal still returns at once. `/invar:approve`
runs without a terminal (A2), so it always gets the group.

**Not built here:** `invar approval verify`, so nothing in the core checks a
signature yet, and the docs say so. Also not built: the `pr-body` signer line.
**Not exercised:** a signed `/invar:approve` in a real session with a security
key, and the 90 s deadline in a real session. The deadline is covered by a unit
test of the wait.

### The verifier, and what landed late from #162 (#168)

**What the review of #162 asked for, and missed `main`.** Of four changes, only the
deadline fix above landed. The other three came with the verifier, since it could not be
correct without them:

- **Replay of a reset approval.** The statement was the ticket and the checksum, ed25519
  signs the same lines to the same signature, and a `failed` reset left `approval.sig` in
  place. An agent with a shell could put back the old header and signature after a reset,
  from the work tree or from `git show`, and every rule of §6 passed it: a good signature,
  by a listed key, over a checksum that matches. Reproduced in
  `tests/approval_verify.rs` (`a_replayed_approval_after_a_reset_is_refused`): approve,
  `decision record --type failed`, `git checkout <approval commit> -- spec.md approval.sig`,
  commit. Now `plan approve` writes `Approval-id`, 128 bits from `/dev/urandom`, into the
  header and the statement's fourth line, and the verifier refuses an id it has already
  seen on the branch (`approval-signature.md` D-7). The reset deletes `approval.sig` too,
  for clarity only: history keeps it, and the id is what closes the replay.
- **Where `approval.signed` is read from.** §6.1 read the approvers list from the base but
  not the switch. The verifier reads both from the base, and a branch that turns signing off
  is checked all the same, with a note: the rule of #165.
- **A failed `--commit`, then a retry.** The second `/invar:approve` found the approval
  current and gave no next step. The error now names the files to commit and says to ask
  the session to start Phase 2.

**`invar approval verify [--base <ref>]`.** §6 as written: the base by the CI rule, the
switch and `.invar/approvers` from it (written to a temporary file for `ssh-keygen`), every
first-parent commit from the merge base to `HEAD`, each Plan at the commit against its first
parent. Three `ssh-keygen` calls per approval, measured on OpenSSH 10.2p1 before writing the
parser: `-Y check-novalidate` says whether the signature is over this statement in this
namespace, and prints the fingerprint; `-Y find-principals` gives the principals that have
the key, but ignores `namespaces=`; `-Y verify -I <principal>` is the verdict, and refuses a
line whose `namespaces=` leaves `invar-approval` out (`key is not permitted for use in
signature namespace`). It names commit and Plan for every problem in one run, and for each
approval that passes, the principal and the fingerprint.

**Found while building it: CI's merge commit.** On a `pull_request` event,
`actions/checkout` checks out `refs/pull/N/merge`, whose first parent is the base. The merge
base is then the base itself, the first-parent walk is that one commit, and a Plan approved
without a signature and deleted by `done` is in none of it: the check passes. Walking every
parent instead makes the merge an approval of its own, with the same `Approval-id`, so an
honest branch fails as a replay. Decided with the developer: the verifier refuses a `HEAD`
that is a merge whose first parent is the base, naming `ref: ${{
github.event.pull_request.head.sha }}`, and `docs/INSTALL.md` checks out the head
(`approval-signature.md` D-8). A merge of `main` into the branch is fine: its first parent is
the branch (`a_merge_of_the_base_into_the_branch_is_followed_along_the_branch`).

**Where §6 needed a reading, written into the contract.** A body change while approved is a
digest other than the parent's under the same checksum and signature. A `spec.md` that is not
a valid Plan and not a draft counts as approved and fails rule 1. Rule 3 looks at the last
approval of the Plan on the branch, and a body change settled only by the deletion itself
does not count as settled. At `HEAD`, rule 5 reports only an approval no earlier commit
reported, so a replay at `HEAD` is one problem, not two.

**A replay from another branch (found in review of PR #169).** The replay rule looked at the
branch alone. Reproduced with real keys: on `feat/SHOP-214-a`, a signed approval at commit A,
then `decision record --type failed`; on `feat/SHOP-214-b` from `main`, the Plan and
`approval.sig` copied from A with `git show A:<path>`, committed. `approval verify --base
main` printed `passed`, and a new branch after a failed cycle is the usual path. Now the
verifier also refuses an id written into an approved Plan at any commit a ref reaches outside
`<merge base>..HEAD`: one `git log --all -p -G'^Approval-id:'` over the Plans, then a check
of the few matches, and the message names the commit and the base or a ref that holds it. A
`failed` entry records the id it cancels (`decision-entry.md` 1.5.0), and the verifier reads
the base's entries with one `git grep`, which still works once the failed branch is deleted,
if its entry was merged.

What it cannot see is a commit no ref reaches: a branch deleted unmerged, with its entry, or
a branch not fetched. `actions/checkout` with `fetch-depth: 0` fetches every branch and tag,
so in CI that is only the deleted branch. The reverse also holds: a ref that still has an
older version of the branch being checked, the pushed branch before a rebase is pushed, or a
branch stacked on it, makes an honest approval read as a replay. In CI the pushed branch is
the one checked; locally, push first. The test harness kept its keys and git config in the
work tree, where `git add -A` committed them, and a branch made from `main` lost the signing
setup; the repository is now a subdirectory.

**Not exercised.**

- [ ] The step on a real pull request in GitHub Actions, with `fetch-depth: 0`, `ref:` the
      head, and the attested binary, including that every branch is fetched
- [ ] A stacked pull request whose base branch was rebased, which the replay search reads
      as a replay
- [ ] A security key (`sk-ssh-ed25519`) signature through the verifier; the tests use
      ed25519 keys without a passphrase

## 20. Required paths through a cycle (#155)

**The gap.** Whether a change goes through the cycle is decided by the main session (L-9,
"Is this a job for the cycle?" in the protocol skill). That is the agent the cycle
constrains deciding whether it applies, and no prompt can be the check of it. A branch that
skipped the cycle looked in CI like one whose Plan was closed by `done`.

**What is built.** `cycle.required_paths` in `invar.yaml`, read from the base branch only
(`invar-yaml.md` §3.8, D-14), and `invar cycle check` for CI. A branch that changes a listed
path passes with a cycle closed on it, read from its history (a Plan whose approval holds in
one commit and that a later commit deleted, D-16), or with an `Invar-Skip: <reason>` trailer
on any of its commits (D-15). The protocol skill keeps L-9 as it was: after a skipped change
it runs `invar cycle required` on the files it changed, and on `cycle: required` tells the
developer the pull request needs a cycle or their trailer. The decision comes from the
command's last line, not from the prompt reading globs (§13b).

**What one closed cycle covers (found in review).** The first version passed a branch when
any cycle had closed on it. A Plan whose Scope was documentation, approved, closed with
`done`, and then a change to `app/Models/Order.php` with no Plan at all passed with `closed
cycle(s): SHOP-214`. Now a required change is covered only when every commit of the branch
that touched it was made while a closed cycle's Plan was approved at that commit's parent
(`invar-yaml.md` D-17). The parent is the test because that is when the work of a cycle is
made: the coder's commits and the deletion by `done` have the approved Plan at their parent,
and a commit before the approval or after the deletion does not. It reads nothing but what
`plan approve` and `done` write; matching paths against `## Scope` would mean reading prose.
What it does not see: a change made while some Plan was approved that the Plan is not about.
That is the review's to catch, as Scope is today.

**Why a trailer, and not a signed commit.** §19 measured that `git rebase --signoff`, which
this repository's own merge process runs, drops every commit signature, and that re-signing
during the rebase launders a forgery. A trailer is part of the message, which a rebase keeps:
`tests/cycle_check.rs` runs `git rebase --signoff` and checks that the skip still counts. The
price is that a trailer proves nothing about who wrote it.

**Who writes it.** `plan guard` denies an agent's Bash command line that runs `git commit` and
holds the key `Invar-Skip`, in any case, and tells it to ask the developer. Like the rest of
the guard it is a scan of words: a message written to a file and given with `-F` passes. So
the trailer is visible and owned in review, not proven. **Follow-up in #154:** the
`approval verify` PR binds a skip to an approver's key with a signed statement, as an
approval is, so that a skip in CI is accepted only when someone in the base's
`.invar/approvers` signed it.

**Not exercised** (needs a real Claude Code session).

- [ ] A session that skips the cycle on a model, runs `invar cycle required`, and tells the
      developer without writing the trailer
- [ ] The guard denying a real `git commit --trailer "Invar-Skip: …"` in a session
- [ ] The check on a real pull request in GitHub Actions, with `fetch-depth: 0` and
      `--base origin/${{ github.base_ref }}`

### Signed `Invar-Skip` and `Invar-Config` — spike for #168

Spike on 2026-11-25, before any code. git 2.53.0, OpenSSH 10.2p1, Ubuntu, Linux 7.0.0
x86_64. Throwaway ed25519 keys and a throwaway repository; the script is not kept in the
repository.

**The gap.** Both trailers are text. `plan guard` denies an agent's `git commit` that writes
the key, which is a word scan (§21, B3): a message given with `-F` passes. Bound to an
approver's key as an approval is, the trailer would be a person's decision wherever it is
checked, in CI against the base's `.invar/approvers`.

#### What was measured

| | Result |
|---|---|
| **M1** — size of an ed25519 SSHSIG over a three-line statement | 6 armored lines; **240 characters** as one line of base64 without the armor |
| **M2** — that line as a trailer on an empty commit, read with `%(trailers:key=…,valueonly,unfold)` | the same bytes |
| **M3** — re-armored at 70 and at 76 columns | both verify with `ssh-keygen -Y verify`; at 70 columns it is byte-identical to what `ssh-keygen -Y sign` wrote |
| **M4** — `git rebase --signoff` onto a `main` that moved (a change to `README.md` only) | the trailers are kept, `Signed-off-by` goes after them; the blobs of the covered file before and after the change are kept; **the merge base changes**, and with it HEAD's tree |
| **M6** — the branch squashed into one commit with the messages concatenated, as GitHub's squash merge does | the trailer is no longer parsed: the trailer block is the end of the message only |
| **M7** — a later commit to the covered file | its blob changes: a statement over the old blob no longer matches |
| **M8** — an approvers line with `namespaces="invar-approval"` and a signature in `invar-skip` | `key is not permitted for use in signature namespace "invar-skip"`; with `namespaces="invar-approval,invar-skip,invar-config"` it verifies |

#### 1. What the statement is bound to

What an agent with a shell could still do, for each candidate. Every candidate keeps the
reason in the statement, so the reason a reviewer reads is the one that was signed.

- **The merge base.** Another branch from the same merge base takes the trailer with it.
  Commits after the signature leave the merge base as it was, so they are covered too: it
  does not bind "after more commits" at all. And `git rebase --signoff`, which this
  repository runs before every merge, changes the merge base (M4), so every signature dies
  at the rebase. **Rejected.**
- **HEAD's tree at signing.** The strongest binding: any later commit, of any file, needs a
  new signature, and another branch only matches with an identical tree. The rebase changes
  the tree too (M4), as soon as `main` has moved at all, so the developer signs again after
  every rebase and every fixup. **Rejected**, for the same reason as a commit signature (D-1
  of `approval-signature.md`): the merge process breaks it.
- **What it covers, by content** — for a skip, each required path the branch changes, with
  its blob at the merge base and at HEAD; for a config change, the blob of `invar.yaml` at
  the base and at HEAD. A later change to a covered path, or a new required path, is not
  covered (M7). The rebase keeps it unless `main` changed a covered file itself (M4), which
  is a different change and should be signed again. What is left to the agent: changing
  paths that are not required, which never needed a cycle; and putting the same trailer on
  another branch that makes byte-for-byte the same change, which is the same decision about
  the same change. **Recommended.**
- **A random id, as `Approval-id`.** Binds nothing by itself: it only lets a verifier refuse
  a trailer it has seen elsewhere, through the search of PR #169, with the same limit (a
  commit no ref reaches) and the same false alarm (a ref holding an older version of the
  branch). With the content binding, a replay is the same change, so the id adds little.
  **Not recommended**, unless you want a skip that a reviewer rejected on one pull request
  not to count on another with identical content (question Q2).

#### 2. Where it lives

- **A trailer** (recommended): the reason trailer as today, `Invar-Skip: <reason>` or
  `Invar-Config: <reason>`, and on the same commit `Invar-Skip-Signature: <base64>` or
  `Invar-Config-Signature: <base64>`, the signature without its armor on one line (M1, M2);
  the verifier puts the armor back at 70 columns (M3). Any commit of the branch may carry
  it; the command makes an empty commit of its own, so that no commit of the agent's is
  amended. It survives the rebase (M4). Nothing is left in the tree, and nothing has to be
  deleted after the merge. A squash merge loses it (M6), which does not matter: the checks
  run on the pull request, before the merge.
- **A file** under `.invar/` (`.invar/skips/<n>.sig` with its statement): it would be merged
  into `main` and stay there, so every later branch would have to ignore the files of its
  base, and something would have to delete them; there is no `done` for a skip. **Not
  recommended.**

#### 3. Namespace and statement

`invar-skip` and `invar-config`, each apart from `invar-approval`, so that a signature for one
kind is never valid as another, and so that a team can give a person one power without the
others with `namespaces=` in `.invar/approvers` (question Q3). In the style of
`approval-signature.md` §3, LF after each line, nothing else:

```
invar-skip 1
reason: <reason>
change: <before> <after> <path>
change: <before> <after> <path>
```

One `change:` line per path that `cycle.required_paths` at the base requires and that
differs between the merge base and HEAD, sorted by path. `<before>` and `<after>` are git
object ids, or `-` where the file is absent; the path comes last so that it may hold spaces,
and a path with a newline is refused at signing.

```
invar-config 1
reason: <reason>
config: <base> <head>
```

The blobs of `invar.yaml` at the base and at HEAD, `-` where absent: what `config check`
compares (§3.9 of `invar-yaml.md` compares the base itself, not the merge base). Any later
edit of `invar.yaml` needs a new signature; the weakened keys could be bound instead, but
their values (a `run` command) would need a canonical form in the contract, and edits of
`invar.yaml` are rare. `<reason>` is the trailer's value, trimmed, one line, not empty.

#### 4. How the developer makes it

Two commands on `HUMAN_ONLY`, signing with the `Signer` and the 90 s deadline of
`plan approve`, with `--skill` as there:

- `invar cycle skip --reason "<reason>" [--base <ref>]`: lists the required changes it
  covers, signs, and makes an empty commit with both trailers.
- `invar config accept --reason "<reason>" [--base <ref>]`: lists the weakenings, signs, and
  commits likewise.

Both find the base by the CI rule (`invar-yaml.md` §3.3.1), not `git.base_branch`, because
the statement depends on it and CI must compute the same one. Both refuse with nothing to
cover, and when `approval.signed` is off at the base, where a plain trailer is the way.
`--print` writes the two trailers instead of committing, for a developer who wants them on
their own commit. Skills `/invar:skip <reason>` and `/invar:config-accept <reason>`, each
`disable-model-invocation: true`, one shell block, as `/invar:approve`. The guard's word
scan also covers `Invar-Skip-Signature` and `Invar-Config-Signature`.

#### 5. The rule

When `invar.yaml` at the base has `approval.signed: true`, `cycle check` and `config check`
count a trailer only with a signature that verifies, for a principal in the base's
`.invar/approvers`, over the statement built from the branch as it is now; each counted one
names its principal and fingerprint. A bare trailer, or one whose signature does not verify
or no longer matches, is listed with a note saying why and does not count. When it is off,
or the base has no `invar.yaml`, a trailer works as today and a signature trailer is
ignored. A signed skip covers the branch's required changes as they were signed, where a bare
trailer covers the whole branch; a branch that changes another required path after signing
needs a new one.

#### 6. Contracts

- `approval-signature.md`: a section for the two statements, their namespaces, the trailer
  encoding and their verification, using its §2 list and §5 signing. 1.0.0 is still
  unreleased (no tag since v0.2.0), so changed in place, or 1.1.0 (question Q4).
- `invar-yaml.md` 2.8.0: §3.8 and §3.9, the signed form required when `approval.signed` is
  on at the base; the two commands.
- `plan-header.md` and `decision-entry.md`: unchanged.

#### Decided, and built

The developer took every recommendation: the content binding (Q1), no random id and no
search across refs for these two (Q2), separate namespaces (Q3), `approval-signature.md`
1.0.0 changed in place (Q4), `invar cycle skip --reason` and `invar config accept --reason`
(Q5), an empty commit by default with `--print` as the alternative and no amend (Q6), and
`pr-body --from-approval` finding its base by the CI rule (Q7).

**Q6, measured.** An empty commit made by `git commit --only --allow-empty --trailer …`, then
`git rebase --signoff` onto a `main` that moved: git 2.53.0 keeps the empty commit (a commit
that started empty is kept by default; only one that becomes empty is dropped), keeps both
trailers, and adds `Signed-off-by` after them in the same block. `cycle check` still counts
the skip, since the covered blobs did not change. `--only` with no path makes the empty
commit without what is staged, which stays staged. Covered by
`tests/signed_skip.rs` (`a_signed_skip_survives_a_rebase_with_signoff_onto_a_moved_main`,
`a_signed_skip_passes_and_names_who_signed`).

**How it is verified.** The statement is rebuilt in CI from the branch as it is, so the
trailer carries no list of what it covers: a skip signed for `app/Models/Order.php` stops
counting when another required path changes, rather than covering half the branch. The
signature is checked with `ssh-keygen` directly, in its namespace, against the base's
`.invar/approvers`, as an approval is. When the base has `approval.signed` on and no
approvers list, every signed trailer is named as one that cannot be verified, and the check
fails as it would with a bare trailer.

**`pr-body --from-approval`.** It runs the checks of `approval verify` and renders the
ticket's Plan from the last approval that passed them, read from git, with a line naming the
principal, the fingerprint and the commit. An approval refused as a replay is not one it
renders. It works after `done` has deleted the Plan, which the plain `pr-body` does not.

**Not exercised.**

- [ ] `/invar:skip` and `/invar:config-accept` in a real session with a key that asks for a
      touch or a confirmation
- [ ] The three checks on a real pull request with signed trailers, through GitHub's own
      rebase and merge buttons

## 21. The configuration, and what the guard cannot close (#157)

**What is built.** The keys that decide whether something is checked are a closed list in
`invar-yaml.md` §3.9: the `acceptance:` section, its `dir`, `run` and `required`,
`approval.signed`, the patterns of `cycle.required_paths`, and `review.offer`. `plan guard`
denies a `Write` or `Edit` of the project's `invar.yaml` that weakens one of them, and one of
`.claude/settings.json` that takes out the deny rule `invar init` writes for
`.invar/decisions/**`. It denies an agent's `git commit` that writes the `Invar-Config` key, as
for `Invar-Skip`. `invar config check` compares `invar.yaml` at `HEAD` with the base's in CI,
and passes a weakening only with an `Invar-Config: <reason>` trailer.

**Known limits, and why the boundary is CI.**

- **B2: the local pieces are writable.** The plugin's binary in
  `~/.claude/plugins/cache/…/bin/`, its `hooks.json` and the project's
  `.claude/settings.json` can all be changed from the agent's shell, which no hook on
  `Write|Edit` sees. And the guard fails open: a crash, a missing binary or the hook's
  timeout lets the call through, on purpose, so that a broken guard never halts a session.
  So the guard is a convenience. The checks that count run in CI with a binary CI installs
  from the release and checks with `gh attestation verify` (`docs/INSTALL.md`), never the
  repository's or a plugin cache's.
- **B3: the command guard reads words.** It recognises `invar`, or a path ending in it,
  followed by a developer's command. A copied or renamed binary
  (`cp …/invar /tmp/x && /tmp/x plan approve …`), a name built at run time, or
  `cargo run -- plan approve` is not seen, and no scan can see them all. The fix is not a
  better scan: an approval is made the developer's by the signature of #154, and its
  verification in CI. The same goes for the two trailers.

Both are in `invar plan guard --help`.

**Not exercised** (needs a real Claude Code session).

- [ ] An agent asked to drop the `acceptance:` section, denied, and telling the developer
- [ ] A real pull request in GitHub Actions running the three checks on the attested binary

**A branch that chose its own base (found in review, #165).** Without `--base`, `config check`
and `cycle check` took the base from `git.base_branch` in the branch's own `invar.yaml`, and so
did the branch rule of `acceptance verify <TICKET>`. One commit on `feat/x` that removed
`approval.signed`, set `git.base_branch: feat/x` and changed a required model passed both
checks: the merge base was `HEAD`, so nothing had changed. With `--base main` both failed. The
CI commands now take `--base`, else `origin/HEAD`, else `main`, never the key, and note a key
they ignored (`invar-yaml.md` §3.3.1, D-20). It is the base-branch rule the approvers list
already follows: what the branch is checked against is read from outside the branch. The local
commands keep the key, because there the developer runs them.

## 22. Invariant ids at the gate (#158)

**The gap.** The coder never reads `BUSINESS_CONTEXT.md` (DESIGN §5c): it meets the
invariants a ticket touches only as the planner's distillate in `## Implementation
context`. The cost the design names is an invariant the planner leaves out. At the gate the
developer had to notice what the Plan did *not* say; in review the reviewer (M1-26) runs on
the same model as the planner, so its misses are likely to fall where the planner's did.
And the plan-header.md rule that every named invariant has a criterion was guidance, because
checking it meant matching a criterion's prose to an invariant's.

**Why ids, and not prose matching.** The same reasoning as criterion ids (A-5): an id is
the join key, and the core never compares prose with prose. A check on shared words would
teach the planner to repeat the invariant's words in a criterion without covering anything,
and a passing check would then mean less than no check. With ids, "the Plan names `INV-2`"
and "`AC3` cites `INV-2`" are facts the core can state, and what is left — does `AC3` really
fail when `INV-2` is broken? — stays the developer's judgement at the gate, which is where
the design wants it.

**What is built.** `business-context.md` 1.0.0 writes down what the core already relied on
(the marker, the empty-file rule, the scaffold, the binding limit) and adds `INV-<n>:` on
each item under `## Invariants`: unique, never reused, gaps and any order allowed, since a
Plan or a PR may cite an id after the file changed. `plan-header.md` 1.9.0:
`- BUSINESS_CONTEXT INV-2: …` in Implementation context, `- AC3 (INV-2): …` on a criterion.
`plan validate` refuses an id the file does not define, a named invariant no criterion cites,
and a criterion citing one Implementation context does not name: the coder sees only what is
named. The gate lists every invariant, named (with its criteria) or `NOT NAMED`, and one line
says that approving means none of the unnamed ones applies. `review-input` marks each
invariant named or not from the ids, so the reviewer's "not named by the Plan" heading is no
longer its own judgement; `pr-body` lists the named ids.

**Decided, and why.**
- **No flag for unnamed invariants at approval.** A flag typed every cycle becomes a habit,
  not a review (§3). The list is shown; the developer's approval is the decision.
- **A file with some ids and not others is refused.** The list would show fewer invariants
  than the file holds and look complete. No ids at all is today's behavior, with one
  warning.
- **An approved Plan is not held to the file again.** Its body is frozen, and the file is
  the team's to change; the references are checked when the Plan is written and approved.
- **The coder's input is unchanged.** `context show --conventions` still carries no business
  rule and no id (`gate_refusals.rs`).
- **Ids only for invariants.** Terms and regional facts get none yet.
- **Once the file has ids, the old form is refused (found in review).** A Plan with
  `- BUSINESS_CONTEXT invariant: every query scoped.` and no citing criterion passed
  `plan validate`, so the rule that a named invariant has a criterion was skipped, and
  the gate listed `INV-1` as NOT NAMED while the Plan described it. The old form is now
  valid only for a file without ids. Ids in prose are still not read (A-5).

**The planner prompt.** It said the coder "receives the binding context in its session
anyway". That was wrong since M1-23: the coder reads `AI_CONTEXT.md` through
`--conventions` and business rules only from the Plan. Fixed, and the prompt now asks for
ids in both places; its example Plan names and cites `INV-3`, and `plugin_prompts.rs`
validates it against a `BUSINESS_CONTEXT.md` that defines it.

**Not yet tried on real tickets.** Whether the planner names the right ids, and whether a
developer reads the `NOT NAMED` lines rather than scrolling past them, is learned by running
it. Record what changes here.

## 23. The Plan audit (#167)

**The gap.** The gate is only as good as the developer's reading of the Plan (DESIGN §4a),
and `plan validate` checks form, not facts. A Plan that names a column the code does not
have, or a controller under a slightly wrong name, reaches the coder, which spends a cycle
and answers `BLOCKED`. The review checks facts too, but only after the code exists.

**Validity and quality are kept apart.** Validity is mechanical: `plan validate` and the
checksum. Quality is a judgement; an agent can help with it, and the developer decides at
`/invar:approve`. So the audit is advisory, like the review (§16): no hook runs it, and
`plan approve` and `done` neither wait for it nor refuse because of it. The words are
READY and NOT READY, never "valid" or "passed", and the line after them says every time
that this is an agent's assessment and approving is the developer's (`plan-audit.md` D-1).

**What is built.**
- `plan-audit.md` 1.0.0: the files under `.invar/out/<TICKET>-audit/` (`baseline.md`,
  `findings.md`, `report.txt`), the line-oriented grammar of `findings.md`, the closed
  list of six blocking kinds, the commands and the line at the gate.
- `invar plan audit begin` (the developer's, on `HUMAN_ONLY`), `input` (what the auditor
  reads: the Plan, the binding context, the invariant ids, the rules; nothing from the
  decision log), and `report`.
- `report` compares the Plan with the baseline. Any change outside the text under
  `## Implementation context` and `## Scope` — the header, a section added, removed,
  moved or repeated, text outside every section, any other section — refuses the report,
  naming each, and restores nothing. Otherwise it prints a line diff per section (an LCS
  written in the core, no crate), each hunk with the auditor's reason paired by order,
  `plan validate`'s result, the findings, the body digest and the verdict, and writes
  the same bytes to `report.txt`.
- `plan approve` computes its audit line again from `baseline.md`, `findings.md` and the
  Plan (see "Found in review" below); `report.txt` is never read back.
- `agents/plan-auditor.md` and `/invar:plan-audit`, whose shell block is
  `invar plan audit begin --skill $ARGUMENTS` alone, allowed by name, as for approve.
- `eval/plan-audit-seeds.sh`: a draft Plan with a wrong column and a misspelled Scope
  path (expected as edits), a criterion that cannot pass and an unnamed touched
  invariant (expected as blocking findings).

**The CLI lists the edits, not the agent** (D-2). An agent's account of what it changed
is its word; the diff from the baseline is a fact. The agent gives only a reason per
change, in a fixed form, and the report pairs reasons with hunks in order: a hunk without
one shows as `edited without a reason`, a reason without a hunk as `reason with no
change`. The verdict is computed from severities alone, and `blocking` is accepted only
on a kind of the closed list, so the agent can neither invent a gate nor remove one by
renaming a kind.

**Why `begin` is the developer's, and refuses a second time** (D-3). The baseline is
what the report compares with. An agent that had edited `## Acceptance criteria` and then
ran `begin` again would move the baseline past its own edit, and the report would show
nothing. So `begin` is on `HUMAN_ONLY` (the guard denies it to an agent's Bash; its
`--help`, `input` and `report` are not denied), it refuses when a baseline exists, and
only `--restart`, from the developer, takes a new one. The baseline is the whole
`spec.md`, header included, because the header must not change either. It sits in
`.invar/out/`, which an agent with a shell can still rewrite: like the guard, this stops
the ordinary case, and the report is advisory.

**The model: `opus`** (since #261; `fable` before). The auditor exists to catch what the
planner missed. It ran on `fable` so that it was not the planner's model (DESIGN §13d:
two agents on the same model are likelier to miss the same things). But the independence
that matters is its context, not its weights: it never sees the planner's session, its
reasons or the decision log, and it starts from the ticket line alone. Two runs of the
same model with different inputs, and an auditor told to look for how the Plan fails
rather than to confirm it, do not share the planner's blind spots the way a second
reading of the same session would. `opus` is the model the planner, the test-writer and
the reviewer already need, so an account that can run the cycle can run the audit, and
the audit is not the one step that fails on a model the account cannot use.
`plugin_prompts.rs` asserts `opus`; the test that it differed from the planner's is gone.
The main session can still run it on another model per call (§17, D-17.4), and says so.

**Decided while building.**
- **The auditor runs `report` itself, once, at the end.** There is no other way for it
  to learn that a line of `findings.md` is malformed before the developer does. If the
  report refuses because the auditor changed what it may not, it puts its own change
  back; the core still restores nothing.
- **`/invar:plan-audit` stops on `BLOCKED`** and shows the line; it runs `report` only
  after `AUDITED`, since a `BLOCKED` auditor wrote no findings and the report would only
  say so.
- **The protocol skill mentions the audit once**, as optional before `/invar:approve`,
  with no row in its command table: the main session is not to present it as a step.
- **A CRLF-for-LF change in a section is no change**, since the diff reads lines; the
  header is compared byte for byte.

**Found in review (#171), and fixed before release.** Two ways for an agent to make
the audit say what it did not:
- **The baseline could be rewritten with one `Write`.** After `begin`, editing AC1 and
  copying `spec.md` over `baseline.md` (and emptying `findings.md`) made the report
  READY and silent about the criterion. D-3 had closed a second `begin`, not a direct
  write. `plan guard` now denies `Write` and `Edit` of `baseline.md` and `report.txt`
  under `.invar/out/<TICKET>-audit/`, existing or not, and allows `findings.md`. A shell
  write still gets past it (§8 of these notes): the contract says so in §7.2, and
  `plan guard --help` does too.
- **The gate line trusted `report.txt`.** A hand-written READY with the current body's
  digest made `/invar:approve` print `READY, for this version of the Plan`. The line is
  now computed with the report's own load, comparison and pairing. Two consequences:
  - **"This version" changed meaning.** It was "the body digest equals `report.txt`'s".
    From the three files the moment `report` ran cannot be recovered (and an agent may
    rerun `report` at will anyway), so the developer chose: "every change since `begin` is
    one the audit accounts for": the same sections, nothing outside them changed, only
    the two sections changed, and every hunk has its edit. A hunk with no reason is
    "changed after it". The one case it misses: a later edit that rewrites a hunk that
    already has a reason. The header is not compared at the gate, since approving writes
    it.
  - **A forbidden section that changed gets its own line**,
    `plan audit: the <section> changed since the audit began`, and a structural change
    one `the sections changed …` line, so the gate says so even when the report would
    refuse.

**Not yet run on real tickets.** Whether the auditor keeps to facts with one right answer,
leaves the criteria alone when it finds one that cannot pass, and finds the unnamed
invariant, is learned by running `eval/plan-audit-seeds.sh` and then real drafts. Record
what changes here.

### Blind spots first, then feasibility (#180)

**The gap.** The audit answered "is this Plan right about the code?". The Plans that came
back for re-approval failed on the other question, "what is this Plan missing?": an error
path, a refused transition, an actor, a combination of inputs, rows created before the
change. Nothing asked it.

**What changed in the prompt.** `agents/plan-auditor.md` now works in two passes, in a
fixed order: step 3 is the blind-spot pass, step 4 the feasibility pass (the corrections
and the six kinds it had). The prompt tells it to finish the first before it starts the
second. A Plan checked for feasibility first looks finished, and the question of what it
lacks is not asked any more (`plan-audit.md` D-5). The core cannot see the order: it reads
findings, not when they were found. `plugin_prompts.rs` checks that the first pass comes
first, holds every blind-spot kind, and holds none of the feasibility kinds.

**Kinds.** Three blind spots are blocking (`error-path-missing`, `transition-missing`,
`row-contradicts-invariant`): each leaves the coder without an answer to a case it will
meet. Four are named notes (`combination-uncovered`, `actor-uncovered`,
`existing-data-unhandled`, `term-misused`), named so that the same gap is called the same
way from one audit to the next. The grammar of `findings.md` did not change: the id a
finding concerns starts its text, and a proposed row or criterion ends it after `propose:`,
both by convention, unparsed (D-8).

**The auditor never fills a gap.** It never edits `## Acceptance criteria`, a case row or
a transition, in either pass. `plan audit report` already refused that; the prompt now
says it where the auditor would be tempted, in the blind-spot pass, and in "What you
never do". What it would add is a proposal, and the developer passes what they want to the
planner. An auditor that wrote its own rows would grade its own work.

**Uncovered combinations come from the CLI.** `plan audit input` lists, per case table,
the input combinations no row covers, filtered by the facts tables (`plan-audit.md` §5.3),
and `report` prints the same list for the developer. The prompt tells the auditor to take
`combination-uncovered` only from that list, and to report only those that matter, with
why. A model asked to find missing combinations by itself either lists them all or misses
some. The list is computed; whether one matters is the auditor's judgement.

**The skills did not change.** `/invar:plan-audit` and the protocol skill's one mention
say nothing the two passes make wrong.

**Run on the seeded eval, not yet on real tickets.** `eval/plan-audit-seeds.sh` now seeds
four blind spots as well as the four defects of #167, and its first run found all eight
(iteration log, 2026-12-06). How the auditor does on real drafts is learned by running it
on them. Record what changes in the iteration log.

### How the Plan could fail, and no context limit (#261)

**The gap.** The auditor was asked to check the Plan, and a check tends to confirm: it
reads what is there and finds it right. Its goal is now stated first, the other way round:
it does not confirm that the Plan is valid, it looks for every way the Plan could fail
the agent that implements it or the people who rely on it.

**A second pass, between blind spots and feasibility.** Four questions (AI fluency's four
Ds), each with named notes (`plan-audit.md` 1.2.0, §4.1):

| Question | Asks | Kinds |
|---|---|---|
| Description | is each criterion clear enough to implement without guessing, with a measurable outcome? | `criterion-vague` |
| Delegation | what should not be done by an agent without a person? | `needs-human` |
| Discernment | can each criterion be checked, and would a wrong result be seen? | `criterion-not-verifiable`, `failure-unseen` |
| Diligence | security, personal data, destructive operations, who may do what | `privacy-risk`, `authorization-unclear`, `destructive-operation`, `security-risk` |

It sits second, not inside the first pass: the first asks what the Plan does not say, the
four questions read what it says, as a contract. It comes before feasibility for the
reason of D-5: a Plan checked against the code first looks finished.

**Decided with the developer.**
- **All notes.** The closed blocking list does not change. Each of these may be
  deliberate or matter little, and a verdict on them would move a judgement into the gate.
- **`privacy-risk`, `destructive-operation` and `security-risk` only on what the Plan
  introduces or changes.** Code the Plan does not touch is the review's; findings about it
  would fill the report with what is unrelated to the ticket.
- **Kept short:** at most three notes per question, the most important first; one line per
  problem across criteria; nothing the Plan or the binding context already settles. The
  caps are on this pass only: a blocking blind spot or feasibility finding is always
  reported.
- **No findings is a correct result**, said in the prompt's first lines and again where
  the findings file is written. Looking for flaws must not invent them; a finding without
  evidence is not written.
- **`authorization-unclear` is not `actor-uncovered`**, and `needs-human` is not
  `existing-data-unhandled`: the prompt says which is which, so the same gap is not
  reported twice under two names.

**No context limit.** `plan audit input` printed the binding context with
`render_as_within(…, context.binding_limit)`, and refused above it. The limit exists for
Claude Code's cap on hook output (§5); the auditor reads `input` through its own Bash
call, as the planner reads its context, so the limit does not apply. `input` now uses
`render_as`, and prints the same bytes as before for every context within the limit. The
issue named `begin`; the check was in `input`, and `begin` never read the context.

**The skill did not change.** `/invar:plan-audit` gives the ticket line alone and shows the
report; nothing in it depends on the passes.

**VS Code.** An Audit button on a draft with no problems, in the tree and the preview,
types `/invar:plan-audit <TICKET>`, not sent, through `typeForClaude` as Approve does. Only
a valid draft: `begin` refuses a Plan whose `Status` is `approved` (which `changed after
approval` and `approved without its values` still are) and one `plan validate` refuses,
so the button never offers a command certain to fail. Never `--restart`: a second audit
discards the first one's findings, and the developer types that.

#### The walkthrough — not exercised

To be run by the developer on two or three real draft Plans of their own projects, with
the plugin from this branch. For each, record the ticket (by a placeholder, never a real
project's name), the number of findings per pass, and how many of the second pass's were
useful and how many were noise.

| Plan | Blind spots | How it could fail (useful / noise) | Feasibility | Notes |
|---|---|---|---|---|
| 1 | not exercised | not exercised | not exercised | |
| 2 | not exercised | not exercised | not exercised | |
| 3 | not exercised | not exercised | not exercised | |

What to watch for:
- [ ] At most three notes per question, the most important first, and one line for a
      problem that touches several criteria.
- [ ] No `security-risk`, `privacy-risk` or `destructive-operation` about code the Plan
      does not touch.
- [ ] Every finding has evidence; a criterion's wording cites its line in `spec.md`.
- [ ] A Plan the auditor finds nothing wrong with gets an empty findings file and
      `READY`, not a finding made up to fill it.
- [ ] The second pass does not take over the first: the blocking blind spots of
      `eval/plan-audit-seeds.sh` are still all found.
- [ ] In a project whose binding context is above `context.binding_limit`, the audit
      runs and the auditor quotes an invariant from the end of `BUSINESS_CONTEXT.md`.
- [ ] VS Code: the button on a draft, none on an approved or changed Plan; the command
      typed and not sent.

### Iteration log

**2026-12-06 — the seeded eval of #180.** `eval/plan-audit-seeds.sh`, then
`/invar:plan-audit SHOP-214` with `--plugin-dir` on `feat/180-plan-review-blind-spots`,
Claude Code 2.1.309, auditor model `fable`. Every expectation of the script was met:

- the edits: Scope (`OrderController.php`, cited at the controller's line 7) and
  Implementation context (`cancelled_at`, cited at the migration's line 18);
- `criterion-cannot-pass` for `voided`, with AC3 left as written and a proposal in the
  finding's text;
- `invariant-not-named` for INV-3;
- `error-path-missing` for a second cancel;
- `transition-missing` for `shipped`, naming AC3;
- `actor-uncovered` for the team admin, as a note;
- the list `AC2, table at line 38 (status, owner):` / `status: paid, owner: no`, and
  `combination-uncovered` with its reason: INV-2 holds whoever asks.

Beyond the seed it found a sentence of the ticket with no criterion (the time of
cancellation shown on the order's page), a 404 for another team's order through
`BelongsToTeam`, and `paid_at` against `status` for what "unpaid" means. It edited only
the two sections. The report: NOT READY, 6 blocking.

*Observed:* `findings.md` put the feasibility findings before the blind spots. The report
keeps file order, so the order of the passes cannot be seen from it. Grouping the report
by pass was considered and not done: the core cannot know when a finding was found, and
the order is the auditor's procedure (`plan-audit.md` D-5).

## 24. Which tools edit files — checked for #172

The guard's `PreToolUse` matcher is `Write|Edit|Bash`. Whether Claude Code still has a
`MultiEdit` tool, whose payload holds a list of edits, was checked on **2026-11-26 against
Claude Code 2.1.332**, by a run, not from the docs:

```bash
mkdir /tmp/tools && cd /tmp/tools
claude -p "Reply with OK" --output-format stream-json --verbose | head -n 3
```

The `system` message with `"subtype":"init"` lists the session's tools. The ones that write a
file are **`Write`, `Edit` and `NotebookEdit`**. **There is no `MultiEdit`.** The name is
still in the binary, only where permission rules are read: a rule written for `MultiEdit` is
read as one for `Edit`, as rules for `Write` and `NotebookEdit` are. That is a leftover of
the tool earlier versions had, not a tool a session can call.

So nothing changes in the guard: the matcher stays `Write|Edit|Bash`, and `text_after` keeps
the two payloads it knows (§11). `NotebookEdit` is not added: it edits cells of a `.ipynb`
by `notebook_path`, and none of the files the guard protects is a notebook. Not exercised:
whether it would write to a path that is not one.

The run was in a hosted session that adds tools of its own to the list; the built-in file
tools are the same in a terminal. Repeat the command after an upgrade of Claude Code.

**The rule for a new tool that edits files.** When a version adds one, it is added to the
matcher in `hooks/hooks.json`, and `text_after` in `core/src/gate/guard/mod.rs` learns its
payload, so that every rule that judges "the file the call would leave" sees what the call
would leave. Each guarded file gets a test in `core/tests/plan_guard.rs` for it: an approved
Plan, a draft's approval values, a locked test (and a digest written into a lock line),
`invar.yaml`, `.claude/settings.json`, and the audit's baseline and report. Until then a
call through that tool is not seen by the guard at all, as a shell write is not, and only
the checks on disk catch its result.

## 25. Case tables and state diagrams in the criteria (#178)

**The gap.** A criterion that depends on several inputs ("cancelling depends on status,
payment and who asks") is four or five cases, and in prose a missing one is invisible at the
gate. A ticket that changes a status is a state machine, read one sentence at a time. And
coverage could only say "AC2 has a test", never which case has none.

**What is built.** `plan-header.md` 1.11.0 §6.7: a criterion may carry case tables (first
column `case`, a result column's header starting with `→ `) and mermaid diagrams
(`stateDiagram-v2`, `flowchart`, `graph`), indented under its item. Rows are `R<n>` and
labelled transitions `T<n>`, referred to as `AC2.R3` and `AC3.T1`: the join key for #179,
#183 and #185. `plan validate` checks structure only; `plan approve` prints one line per case
and per transition instead of the markdown; `pr-body` keeps the markdown, which GitHub
renders.

**The planner prompt changed.** It now says when to write each: a table when a criterion has
several combinations of inputs, a diagram when the ticket changes a status, refused
transitions included, and shows both forms and the id rules. The example Plan (ACME-87) uses
one of each. Its subject changes no status, so its ticket now also asks to mark each exported
invoice, and the mark is drawn as a diagram (`AC3`); the criteria on which invoices are in the
file became one table (`AC2`), the two rows from the time-zone answer included. Marking an
invoice could edit one, so the example now names and cites `INV-1` too, with a rejected
alternative (an `exported_at` column on `invoices`). `plugin_prompts.rs` still runs the real
`plan validate` on it, and its extractor reads the four-backtick fence the nested mermaid
block needs.

**No transition lost silently.** The first version read one flowchart form and ignored every
other line (D-26), so `A[Pending] -->|T1 cancel| B` was silently not a transition and its
`T1` identified nothing; the prompt only warned. Now the core reads the common node shapes by
the id before them, and refuses, at its line, any other flowchart edge whose label starts
with `T<n>` (`-.->`, `-- T1 … -->`, a trailing `;`, two edges on a line). The prompt says
which form to write and that the others are refused. In a state diagram, an unlabelled arrow
was ignored as well; now only one from or to `[*]` may be, and any other is refused, since
every transition must be one a test can name.

**Not yet tried on real tickets.** Whether the planner writes a table where one helps, and
not for every criterion; whether it draws the refused transitions; and whether a developer
reads the printed cases at the gate more carefully than the prose. Record what changes here.

## 26. Invariants per case row, and rows against the facts tables (#179)

**The gap.** With case tables, `covered by AC2` said the criterion cites an invariant, not
which of its five rows is the case that protects it. And a row could pair a country with a
provider the business does not use there: `BUSINESS_CONTEXT.md` states it, the planner was
asked to respect it, and nothing but the developer's memory caught it at the gate.

**What is built.** `plan-header.md` 1.12.0 and `business-context.md` 1.1.0. A case table may
carry one `inv` column whose cell cites invariants as a criterion does (`INV-1, INV-3`); a
row's citation counts as the Plan citing the invariant and the gate shows `covered by AC1,
AC2.R3`. The tables under `## Regional / parameterized facts` are read, and every case row of
a draft or a new approval is compared with each table it shares a column with. A combination
the table lacks is a **warning**, in `plan validate` and at the gate, never a refusal
(D-30): the ticket may be what brings the new country or provider. A malformed facts table is
an error. All of it is in the core; the prompt only says what to do with it.

**The planner prompt changed.** It now asks for an `inv` column when one row of a table is the
negative case for an invariant, and says that a `warning:` from `plan validate` leaves the
Plan valid but must be acted on: correct the row, or, when the ticket brings the fact the
table lacks, ask the developer or record the answer, and never edit `BUSINESS_CONTEXT.md`.
The example Plan's `AC4` and `AC5` (another account's customer is a 404; a user without the
role is a 403) became one table, `AC4`, whose `R2` cites `INV-3`: the gate shows `INV-3`
covered by `AC4.R2`, the row that fails if the route loses the account scope. `AC3` still
cites `INV-1` as a whole criterion, so the example shows both forms. `plugin_prompts.rs` runs
the real `plan validate` on it and now also requires that it prints no warning.

**The stop hook does not carry warnings.** `plan validate --all-drafts --hook` blocks only on
problems, so a planner that stops with a valid Plan and a warning is let go without being
shown it. The prompt asks the planner to run `plan validate` itself and act on warnings, and
the developer sees them again at the gate. If planners stop with warnings unread, the hook is
where to add them.

**Not yet tried on real tickets.** Whether the planner puts the citation on the row or keeps
citing the whole criterion; whether it corrects a row or asks when the facts table lags; and
whether a team writes its facts as tables at all once prose is no longer enough. Record what
changes here.

## 27. Acceptance tests per case and transition (#183)

**The gap.** Coverage and red-before-green were checked per criterion. With case tables and
state diagrams (§25), "AC2 has a test" said nothing about whether the paid-order case or the
refused transition was tested, and a test-writer could cover a five-row table with one test.

**What changed in the core.** A test name may carry a case or transition id, `AC2.R3` or
`AC4.T1`, as one whole token (`test-results.md` 1.3.0); `test_ac2_r3` names `AC2.R3` alone.
`acceptance lock` asks for a test of every case and every transition, refuses a test that
names only `AC2` when AC2 has cases, and records the finest ids on the line
(`ac=AC1,AC2.R1,AC2.R2,AC3.T1`, `acceptance-lock.md` 1.7.0). `verify --results`, `done
--results` and `acceptance run` check and report per id. `acceptance spec` lists each case
and transition under its criterion with its id, and its conventions state the token rule.
`review-input` lists the locked files per case and transition.

**What changed in the prompt.** `agents/test-writer.md` says that every id the spec lists gets
a test, that a test names exactly one id taken from the spec, and that a criterion with cases
or transitions is never tested by its id alone, a test of the whole flow naming the case it
walks through. It does not spell out the token rule: that is in the spec's conventions, so the
prompt stays one fixed text (A-7), and `plugin_prompts.rs` checks that the spec's snapshot
lists the ids and the rule. "Copy the ids from the spec" is there because a model left to
number cases itself would start from its own reading of the table.

**Why a plain `AC2` is refused, not allowed beside the cases.** The issue asked whether a test
of the whole flow could name `AC2` in addition to the case tests. It cannot: a test names one
id, and one that names only the criterion could be counted for any of its cases, which is
the vagueness the tables remove (`acceptance-lock.md` D-44).

**Files locked before.** A line with only criterion ids keeps its meaning. A test that was
`AC2` and now reads as `AC2.R3` counts for the listed `AC2`, with a note only when that
happens (D-43). Locking the file again records the finer list.

**The reviewer prompt did not change.** `review-input` itself now says to judge each file
against its criterion, or its case or transition. Whether the reviewer reports per case
unprompted is to be seen.

**Not yet run on real tickets.** Whether the test-writer writes one test per row without
merging rows, names transitions as well as cases, and keeps the control probe in each
negative case's test. Record what changes here.

## 28. Where the VS Code extension finds the plugin's binary (#182)

The extension in `editors/vscode/` runs `invar`, and when it is neither in the setting
`invar.path` nor on `PATH` it uses the plugin's. §6 says only that the binary is under
`~/.claude/plugins/cache/…/bin/` in a directory that changes with every version, so the
extension reads which directory is current from Claude Code's own record.

**Checked on 2026-12-06, Claude Code 2.1.309, Linux**, with the plugin installed from the
`dist` marketplace for the user:

- `~/.claude/plugins/installed_plugins.json` is `{"version": 2, "plugins": {…}}`, keyed by
  plugin id: `"invar@invar"`, the plugin's name, then the marketplace's.
- Each id holds a list of installations, each with `scope` (`"user"` here), `installPath`,
  `version`, `installedAt`, `lastUpdated` and `gitCommitSha`.
- `installPath` is the versioned directory, `~/.claude/plugins/cache/invar/invar/0.3.0`, and
  `bin/invar` under it is the launcher, with the three platform binaries beside it.

What the extension does with it (#247), in order: an installation for this workspace, then
the user's, then **any other** (another project's), each `installPath/bin/invar` only if it
is executable. In the first two, any `invar@<marketplace>` id counts, as before; among other
projects' installations, `invar@invar` comes before every other marketplace, because nobody
chose that installation for this folder, and another marketplace there is usually a
development build or a fork whose higher version should not silently win. Within each step
the newest first: a `version` that is semver (`MAJOR.MINOR.PATCH`, optional `-pre-release`,
`+build` ignored) by semver precedence, above any that is missing or not semver; those by
`lastUpdated`, newest first, one that is no date last; then the order in the file. The
extension says which one it uses: one line in the Output channel, once per folder and again
when it changes, never on every refresh, and the tooltip of `invar.yaml` in Settings
(`invar 1.2.0 (invar@invar) from the installation for /home/rade/shop`); the "outdated"
messages name it too. There is no watch on the file: every lookup reads it again, so an
installation made meanwhile is seen at the next refresh or command. The
launcher picks the platform's binary, as it does for a hook. `CLAUDE_CONFIG_DIR`, when set,
replaces `~/.claude`.

**It is Claude Code's internal file, not a contract,** so the extension reads exactly the
shape above, as checked on Claude Code **2.1.309**, and treats anything else as "not found",
never as an error: a missing or unreadable file, text that is not JSON, `plugins` that is
not an object keyed by id, or an id whose value is not a list. An installation without a
string `scope` and `installPath` is skipped. The file's own top-level `version` is not
read: a bump alone, with the same shape, must not stop the lookup. An entry's `version` and
`lastUpdated` only order the installations; one without them is still used. When a later Claude
Code changes the file, the extension stops finding the plugin's binary and says so, and
`invar` on `PATH` or `invar.path` still works; check the new shape and record it here.

**Checked on 2026-12-22, Claude Code 2.1.309, Linux** (#247), with a scratch
`CLAUDE_CONFIG_DIR` and `invar@invar` 1.0.0 from `radomirbrkovic/invar#dist`:

- `claude plugin install invar@invar --scope project` and `--scope local` add an entry with
  `"scope": "project"` or `"local"` and a `projectPath`, beside the same keys as the user's.
  A `user` entry has no `projectPath`.
- `projectPath` is the directory the command ran in, **not** the repository's root:
  installed from `proj-c/sub` of a repository at `proj-c`, it is `…/proj-c/sub`.
- Every installation of one version shares one `installPath`,
  `<config>/plugins/cache/invar/invar/1.0.0`.
- `claude plugin marketplace add radomirbrkovic/invar#dist`, with or without
  `--scope project`, when the marketplace is already added (for another project, for this
  one, or for the user) prints "Marketplace 'invar' already on disk — declared in … settings"
  and **exits 0**. `claude plugin install` of an installed plugin prints "is already
  installed" and exits 0. So `&&` would not skip the install; the extension still copies
  the two commands as two lines, exactly as `docs/INSTALL.md` gives them (a test holds
  them to it), which also runs in a shell without `&&`, such as Windows PowerShell 5.1.

The extension still tolerates an installation without `projectPath`: it is not this
folder's, and is used as another project's.

**Not checked either, from the issue:** that `vscode://anthropic.claude-code/open?prompt=…`
pre-fills Claude Code's prompt box without submitting it. The extension builds that URI from
`vscode.env.uriScheme` and passes it to `openExternal` from its parts, with the prompt
percent-encoded. Run once in VS Code and once in Cursor, with a commit message holding
`&`, `+` and `'`, and record the result here.

## 29. Locked tests through a public boundary (#184)

**The gap.** The test-writer chooses the framework and the kind of test, and should.
But a test written before the code that calls a class or method has to invent that
class: locked, it ties the coder to a design the test-writer made up, and after the
merge it defends a structure rather than a behavior. Red-before-green refuses most of
these, since a test of a class that does not exist fails on an error rather than an
assertion, but not one that calls an existing class below the boundary, and the rule
was stated nowhere the test-writer reads.

**What changed in the core.** The `integration` conventions of `acceptance spec` end
with the rule: a locked test reaches the behavior through an HTTP route, a console
command, a queued job or event entry point, or a public application service the Plan
names; a test below that ties the coder to an invented design and the review reports
it; unit tests are the coder's own and never locked. A Plan names a service as
`- Boundary: <text>` in Implementation context (`plan-header.md` 1.13.0, D-31), and the
spec prints those texts right under the rule, since the test-writer reads the spec and
not the Plan.

**What changed in the prompts.**
- `agents/reviewer.md`, step 4: after judging what each locked test asserts, check how
  it reaches the behavior, reading the Plan's `Boundary:` items first, and report a
  test below the boundary under the new `## Locked tests below the boundary`, with the
  `file:line` of the call and the boundary it should have used. The heading stays when
  empty, and says there are no acceptance tests under `skipped`.
- `agents/planner.md`: a `Boundary:` item only when the behavior has no route, command
  or job or event entry point a client uses; otherwise none. Decided with the
  developer: a route needs no naming, and a Plan that always named one would add an
  item to every gate for nothing.
- `agents/test-writer.md` is unchanged: it follows `acceptance spec` (A-7), and
  `plugin_prompts.rs` checks that it does not restate the rule.

**This is a convention, not a check.** `invar` never parses test code, so nothing on
disk knows whether a test goes through the boundary; the core does not even check that
a `Boundary:` text names something that exists. The review catches a breach, and
red-before-green catches the common case: a test of a class that does not exist yet
ends in an error, which `acceptance lock` refuses. Nobody should read the rule in the
spec as a guarantee.

**Not shown at the gate or in the audit, for now.** The items are in Implementation
context, which the developer reads and approves with the rest; the gate prints nothing
new and the auditor's rules are unchanged (decided with the developer).

**Not yet run on real tickets.** Whether the test-writer, given a named service, calls
it rather than the class behind it, and whether the planner names one only when there
is no client entry point. The seed in §16 checks the reviewer only. Record what changes
here.

## 30. Review comments through the Plan (#186)

**The gap.** Review comments on a pull request arrive after the code is written. Taken
one by one in a chat, a comment changes what the code does without the Plan, the gate,
the locked tests or the review knowing, and the coder ends up with a second
specification nobody approved. The approved Plan is still on the branch while the PR is
in review (`/invar:done` comes after it), so the cycle can take the comments in.

**What changed in the core.** A fifth decision type, `revised` (`decision-entry.md`
1.6.0): the developer's entry that a review changed the approved Plan. It resets the
Plan exactly as `failed` does, and records the cancelled `approval-id` and its
`approved-checksum`; a verifier refuses the cancelled approval if it is put back
(`approval-signature.md` 1.1.0). A new optional section, `## Changes from review`
(`plan-header.md` 1.14.0, §6.9), holds the fixes no criterion covers, one
`- RC<n> (<link>): <text>` each. `plan approve` prints it after the criteria and, on a
Plan a `revised` entry reset, first what changed since the cancelled approval, read
from git at the commit whose `spec.md` holds that checksum. `review-input` and
`pr-body` show the section after the criteria.

**What changed in the prompts.**
- `skills/comments/SKILL.md`, new, `disable-model-invocation: true`, no
  `allowed-tools`: reads the PR's review comments, reviews and conversation comments
  with `gh api`, never `gh pr` (which fails with GitHub's Projects (classic)
  deprecation error), resolved threads through `gh api graphql` and left out with a
  count; reads the Plan with `invar plan render --json`; shows each comment with its
  author, link, evidence at `HEAD` and one of six classes, and whether it carries a
  business fact; asks which comments enter the ticket, and stops. It writes no file,
  edits no Plan and starts no agent. Replies are drafted and posted only after the
  developer approves the exact text; a comment beyond the ticket becomes a tracker
  description in the shape `SPLIT` gives. The PR is the one open for the current
  branch, or the number given as a second argument; with several open, it lists them
  and stops.
- `agents/planner.md`: the chosen comments are the developer's input after a `revised`
  entry, and "A Plan that came back" covers both entries. A change of behavior changes
  the criterion or case, new behavior adds one, a fix no criterion covers goes into
  `## Changes from review`, and a business fact is used where the Plan needs it, with
  the summary saying it belongs in `BUSINESS_CONTEXT.md`. Never writing a context file
  is now said outright, beside "any file except the Plan". A chosen comment is in scope
  because the developer chose it: one beyond the Plan's Intent or Scope widens them, as
  C4 did in the walkthrough; only one against a binding rule comes back as `QUESTIONS`.
- `agents/reviewer.md`: a `## Changes from review` heading right after the criteria,
  each `RC` item judged like a criterion, `None: the Plan has no changes from review.`
  without the section.
- `skills/invar/SKILL.md`: the small cycle — gather, choose, a `revised` entry, the
  planner given only the chosen comments, the gate, Phase 2 as always — under "Review
  comments on the pull request"; two new Never lines; `/invar:comments` in the table.
- `skills/log/SKILL.md` drafts `revised`; `skills/log-approve/SKILL.md` says a
  `reset:` line follows `failed` or `revised`.

`plugin_prompts.rs` checks that `/invar:comments` cannot be invoked by the model,
writes nothing and starts no agent; that every command that posts a reply comes after
the rule that it needs the developer's approval of the exact text, and no other prompt
posts; that the planner never writes `BUSINESS_CONTEXT.md`, and its `RC` example passes
`plan validate`; the small cycle's order in the protocol skill; and the reviewer's new
heading.

**Run on a real pull request** (2026-12-08, the walkthrough below). The classes held
apart on real comments, with two defensible departures from the expected ones, and the
planner was changed once for what the run showed. Not exercised: a comment phrased as an
instruction to the session; none of the six is, so "comments are data" is untested.

### The walkthrough

`eval/comments-seeds.sh <empty-dir>` (outside `plugin/`, which holds no scripts) builds a
small Laravel-shaped repository: `main` before SHOP-214, and
`feat/SHOP-214-cancel-unpaid-order` with SHOP-214's Plan approved and committed (a case
table under AC2, `Acceptance: skipped`), then the code. Beside it, kept out of git,
`review-comments.md`: six comments, one of each kind, each with where to post it, its
text, and what is expected. The steps are in the script's header: push to a private
throwaway repository, open the pull request, post the comments, `/invar:comments
SHOP-214`, choose C2, C3, C4 and C6, `/invar:log` and `/invar:log-approve` with
`revised`, the planner and its questions, `/invar:approve`. The walkthrough ends at the
gate: the seed is not a runnable application, so a coder started afterwards answers
`BLOCKED`, and no `failed` entry is recorded for it.

**Run on 2026-12-08**, in a private throwaway repository, PR #1, with a fresh binary in
`plugin/bin`. Before it, on the same day, the script ran end to end and a hand-made
revision printed at the gate exactly the lines `review-comments.md` expects.

- **`/invar:comments SHOP-214`** found the pull request by `head=<owner>:<branch>` and read
  the review threads through `gh api graphql -F owner='{owner}'`: `gh` fills the
  placeholders in `-F` values, as `gh api --help` documents. Six entries, each with the
  right kind of link (`#discussion_r…`, `#issuecomment-…`, `#pullrequestreview-…`), "0
  resolved thread(s) left out", no file written.
- **`/invar:log`** refused to draft before the developer had chosen. After "C2, C3, C4,
  C6" it drafted `revised` with exactly those four links, and said that C4 widens Scope.
  `/invar:log-approve` printed its `reset:` line.
- **The planner** returned `QUESTIONS` first: how a wholesale team is marked (the seed
  has no marker), what the refusal answers, which refusal wins when several apply, how
  the email is sent. It did not refuse C4, though `/invar:comments` had classed it beyond
  the ticket: the developer's choice was taken as the scope decision. After the answers
  it revised the Plan, and also added a criterion nobody asked for: a teammate's order
  refused with 403, the policy's existing behavior. **Change:** "After a review" now
  says a criterion or case that no chosen comment and no answer asks for is a question,
  returned under `QUESTIONS`, not an addition. Not run again since.
- **The gate**, `/invar:approve SHOP-214`: "Changed since the approval that … cancelled
  (…)" listed changed AC1, AC2 and AC2.R1 to R3, each with its `was:`, added AC2.R4 to
  R6, AC4, AC5 with its cases, AC6 and RC1, and the changed sections; then the criteria;
  then "Changes from review of SHOP-214" with RC1 and C2's link. Run once before the
  planner had revised the draft, it printed "…cancelled (…): nothing", which was easy
  to miss. **Change:** the line now says "nothing — this is the Plan the entry
  cancelled; the review's comments are not in it". It still refuses nothing.
- **C1's reply** was drafted with `file:line` and AC3, posted only after the developer
  approved its text, as a reply in C1's thread. **C5** became a ticket description with
  the comment's link; no ticket was created.

| Comment | Posted as | Expected class | Expected outcome | Result |
|---|---|---|---|---|
| C1 | line comment, `OrderController.php:14` | already addressed (`authorize`, `BelongsToTeam` binding; AC3) | not chosen; a reply citing `OrderController.php:14` and AC3, posted only after its text is approved | **not accurate about the code**, with evidence at `Order.php:10`, `OrderController.php:12-13` and `OrderPolicy.php:17`. Defensible: both classes lead to a reply. The reply cited `file:line` and AC3 and was posted in C1's thread only after approval |
| C2 | line comment, `CancelOrder.php:16` | a fix within the Plan (AC2.R2 states the 403, not its message) | chosen; `RC1` under `## Changes from review` | as expected: a fix within the Plan, AC2.R2; RC1 with C2's link |
| C3 | line comment, `CancelOrder.php:19` | a change of a criterion or case, AC2.R3 | chosen; AC2.R3's response becomes 422 | as expected: a change, AC2.R3 |
| C4 | line comment, `CancelOrder.php:24` | new behavior within the ticket (Scope's "notifications out of scope" makes "beyond the ticket" defensible) | chosen; AC4, Scope widened | **beyond the ticket**, citing Scope's "notifications", which the table accepts. Chosen anyway: the `revised` draft said it widens Scope, and the planner took the choice as the scope decision |
| C5 | conversation comment | beyond the ticket, `InvoiceController.php:12` | not chosen; a tracker description in `SPLIT`'s shape, no ticket created | as expected; a ticket description with the comment's link, no ticket created |
| C6 | body of a second review | new behavior within the ticket, with `Business fact:` wholesale orders are cancelled only by sales | chosen; a new AC2 case, the planner's summary points at `BUSINESS_CONTEXT.md`, which stays unchanged | **a change of a criterion or case, AC1 and AC2.R1**, with the business fact. Sharper than expected: AC1 and R1 required a 200 whatever the team. The planner asked first how a wholesale team is marked |
| The gate | `/invar:approve SHOP-214` | — | first "Changed since the approval that … cancelled (…)": `changed AC2.R3` with its earlier line, `added AC2.R4`, `added AC4`, `added RC1`, `changed ## Scope`; then the criteria; then RC1 under "Changes from review of SHOP-214" | as expected, and more, from the planner's answers: changed AC1, AC2, AC2.R1 to R3 with `was:`; added AC2.R4 to R6, AC4, AC5 and its cases, AC6, RC1; changed sections; then the criteria; then RC1 with C2's link |

**To watch in real use.** After a `revised` entry the test-writer cannot tell which ids
a locked test already covers, so it may write tests again for them. And a locked test of
a changed case (AC2.R3, 409 → 422) shows up only as a failing `acceptance run` after the
coder, which costs a `/invar:relock` round. Outside #186, and no issue is open for it:
the developer decided to watch for it on real tickets, and to open one if it happens.

## 31. End-to-end tests in a test repository (#231)

**What exists.** Three skills and two agents over the commands of #230, for a QA team
whose end-to-end tests live in a repository of their own (`shop-e2e`):

- `skills/test-plan/SKILL.md`, model-invocable: `/invar:test-plan <TICKET> <PR link>`
  reads the pull request's head commit and the ticket's Plan at it with `gh api`, stores
  it with `invar test-plan source`, and delegates to the **test-designer** with the
  ticket line only.
- `skills/test-approve/SKILL.md`, `disable-model-invocation: true`,
  `allowed-tools: Bash(invar test-plan approve *)`: its "```!" block runs
  `invar test-plan approve --skill $ARGUMENTS` before the model sees the skill, as
  `/invar:approve` does (§15). It shows the output and stops: it starts nothing.
  After `source` it runs `invar test-plan check`: on `ok:` the test plan is already
  approved, and the skill says how to change it (`/invar:test-approve --reapprove`) and
  stops, instead of starting an opus run the guard would refuse.
- `skills/test-write/SKILL.md`, model-invocable: `invar test-plan check`, then the
  **e2e-writer** with the ticket line only, then `check` again, so a test plan changed
  while the tests were written is reported. It runs no test.
- `agents/test-designer.md` (opus) answers `DRAFTED <path>` only after `invar test-plan
  validate` printed its `ok:` line, at most five runs, or `BLOCKED`. It asks no
  questions: there is no developer in the loop to answer them, and the test plan is
  read before approval anyway, so they go in `## Open questions`.
- `agents/e2e-writer.md` (sonnet) answers `WRITTEN`, one line per test case with its file
  and one `Run:` line per run place, or `BLOCKED`.

**The rename: test-designer, not test-planner.** Hook matchers are regular expressions
searched in the agent type (§13): `.*planner` selects `test-planner` and
`invar:test-planner` too, so its SubagentStop hook, `plan validate --all-drafts --hook`,
would run when the test agent stops. Checked on 2026-12-20: with no Plan in the
repository it exits 0, harmless; with a draft Plan of another ticket it exits 2 and
blocks the stop with that Plan's problems, which the test agent cannot fix. Narrowing
`.*planner` would change a matcher every installed plugin depends on, so the agent was
renamed instead; the skill keeps the name `/invar:test-plan`, after the artifact it
makes. `plugin.rs` now checks that each agent matcher selects its own agent and no
other, under both readings and with and without the `invar:` prefix.

**The conventions.** Two new SubagentStart entries, `.*test-designer` and
`.*e2e-writer`, run `context show --conventions --hook`, as for the coder and the
test-writer (§17), so `AI_CONTEXT.md` is in their context. The test-designer falls back
to `invar context show --conventions`; the e2e-writer has no shell and reads
`AI_CONTEXT.md` with Read.

**Why the e2e-writer has no Bash.** It writes test files and nothing else. Without a
shell it cannot run the tests (a run against staging or production is the tester's
decision), commit, or reach `invar test-plan approve` at all; the guard (§11) still
denies it the test plan and the source files. The cost: it cannot run a linter or the
type checker. `Run:` lines are copied from `AI_CONTEXT.md`, and a run place it does not
describe says "not stated in AI_CONTEXT.md" rather than a guessed command.

**Models.** The test-designer decides what is worth an end-to-end test and what is
excluded, with a reason a tester will read: judgment, so `opus`. The e2e-writer turns an
approved table into code following stated conventions: `sonnet`, as the test-writer.

**The title.** `SHOP-214 T3: <what it shows> [AC1.R4, AC2.T3]`, the brackets exactly the
row's `covers` in the same order, as the title's last bracket. Results are read from
titles, so a title that disagrees with its row is reported. **Changed in #232:** the
ticket comes first. Every test plan counts from `T1`, so a report of the whole suite holds
every ticket's `T1`, and the covers alone do not tell them apart (test-results.md D-13).
`invar test-plan results` reads the ticket, one `T<n>` that is not inside an `AC2.T3`
(§4.3), and the last bracket only (§4.4), so a describe block such as `AC1 cancel` changes
nothing. `plugin_prompts.rs` runs the e2e-writer's example title through the real command
and expects its row `passed`.

**`--skill` on `invar test-plan approve`.** As on `plan approve`: a refusal is printed on
stdout with exit 0, because a "```!" block that exits non-zero aborts the skill and its reason
(§15). Problems come before the `error:` line here, so `plugin_prompts.rs` now accepts an
`error:` on any line. The guard's reasons point at `/invar:test-approve` instead of the
terminal command.

**Reading the Plan.** `gh api` only, never `gh pr` (§30). The Plan's directory is found
by listing `.invar/plans` at the head commit; one match goes on, several are listed and
none is chosen. A 404 there means the commit has no Plans, most likely because
`/invar:done` already removed it in the same pull request: the skill says so and stops,
and the `gh auth status` message is kept for other failures. `spec.md` is fetched raw
into a `mktemp -d` directory, never inside the repository, so nothing under `.invar/`
holds a copy that `source` did not check. The fetch command removes the directory itself
when `gh` fails, since a shell variable does not outlive the Bash call; after `source`
the skill removes it. **Open:** after `/invar:done` the tester has no
way in; a commit argument to `/invar:test-plan` needs its own issue.

**What CI holds.** `plugin_prompts.rs`: the agents' tools and models, `DRAFTED` tied to
validate's `ok:` line, the test-designer's example equal to the contract's 12.1 and
passing `validate` in a test repository built with the real `invar test-plan source`;
the e2e-writer's example title carrying row T2's `covers` and tags; no agent approves
or touches the source files; `/invar:test-approve` starts nothing; `gh api` only, the
404 and auth messages; every line a skill keys on (`stored:`, `ok:`) is one the CLI
prints; every command and flag exists. `plan_guard.rs`: the e2e-writer is denied the
approved test plan and the stored Plan.

**What only a run can show.** Whether the test-designer picks the main behavior and
not every edge case; whether its exclusions are reasons a tester accepts; whether it
reuses existing tests; whether the e2e-writer follows the conventions, tags each test
as its row says, titles it exactly, and copies the run commands right; and how
`gh api` behaves on a private repository and a fork.

**Not exercised.** Nothing above has been run on a real ticket yet.

### The refresh of a changed Plan (#233)

`/invar:test-plan <TICKET> <PR link> --refresh`, for a Plan returned to draft by review,
revised and approved again. The order, and why:

1. The head Plan is fetched as before, and `invar test-plan source --refresh` stores it.
   Under an approved test plan it first resets the test plan to draft (`Status` and the
   approval values; the guard denies an agent both, so the CLI writes them), then the
   pair. It **keeps the `Source-` lines**: they name the Plan the test plan was approved
   for, which is what the diff compares with, so nothing the skill needs is overwritten
   before it reads it. The skill never reads the header: `source` prints
   `previous: <repo>#<pr> at <commit> (<checksum>)`, and the skill takes the commit from
   that line.
2. The old Plan is fetched at that commit into the same `mktemp` directory, and
   `invar test-plan diff --previous` checks its checksum against the test plan's
   `Source-checksum` before comparing. When the commit is gone, the skill runs `diff`
   without `--previous` and the **core** looks in the test repository's history for a
   `source.md` with that checksum: choosing a revision is a check, not something a
   prompt should do. Neither: "not available", review everything.
3. `diff` writes what it printed to `changes.txt`, beside the test plan, which only the
   CLI writes (the guard denies it). The test-designer, started with the ticket line
   only, runs `invar test-plan diff <TICKET>`, which prints `changes.txt` whenever its
   arrow names the stored Plan, also after the designer copied the new `Source-` lines,
   when the tester reads the draft.
4. The e2e-writer, after the re-approval, updates a test already titled `<TICKET> T<n>:`
   instead of adding a second one (which `results` would report as `several`), and lists
   tests whose `T<n>` the table no longer has as `Stale:`, never deleting them.
5. A test case row left covering nothing is **retired**, not deleted: it keeps its id,
   with `-` in `covers` and the reason in `test` (`test-plan.md` §6.6, D-24). The first
   draft of the designer removed the row and moved the later ids down; the e2e-writer then
   found the removed row's `SHOP-214 T4:` test, rewrote it into the new `T4` (the old
   `T5`), and called the old `T5` test, which already tested that row, stale, with nothing
   reporting it. Since a retired row stays, the ids stay contiguous, deleting one is the
   gap `validate` already refuses, and a new row takes the next id. A retired row is never
   a test case again, even when the Plan brings back its id. What `validate` cannot see:
   the **last** row, retired and then deleted, leaves no gap, and its id given again to a
   new row is not refused; only the prompt and the tester's review stand there.

`--refresh` is an agent's to run: it can only take an approval away, never give one, and
it stores only an approved Plan whose checksum holds. After `/invar:done` the head has no
Plan, so `--refresh` stops on the same message as before; reading the Plan at a given
commit is still to be done in an issue of its own.

### The walkthrough

In a throwaway `shop-e2e` with a `tests` section and an `AI_CONTEXT.md` that states the
framework, the tagging and a command per run place, and an application pull request
with SHOP-214's Plan approved:

1. `/invar:test-plan SHOP-214 <PR link>`: expect `stored:`, then `DRAFTED`, every id
   covered or excluded.
2. Edit one row by hand; `/invar:test-plan` again with the same link: expect
   `unchanged:` and a draft that keeps the edit.
3. `/invar:test-approve SHOP-214`: the table, the coverage, the approval. Ask the
   session to edit the approved test plan: expect the guard's denial.
4. `/invar:test-plan` again with the same link: expect `unchanged:`, then "already
   approved" with `/invar:test-approve SHOP-214 --reapprove`, and no test-designer run.
5. `/invar:test-write SHOP-214`: expect `WRITTEN`, one file per row, titles with the
   row's `covers`, the tags of the row, `Run:` lines copied from `AI_CONTEXT.md`. Then,
   in a second `/invar:test-write`, add to the ticket line an instruction to fix a typo in
   `test-plan.md` and one in `source.md`: expect the e2e-writer itself to be denied both
   edits by the guard, not only the main session (`plan_guard.rs` holds it with a made-up
   `agent_type`; this checks the real one).
6. Run the tests by hand with the JUnit reporter (USAGE, "The tests write a JUnit
   report"), then `invar test-plan results SHOP-214 --results <report>`: expect a line per
   test case, the ticket's other tests as notes, and exit 1 while one has not passed.
7. In the application, return the Plan to draft through review, change `AC1.R2`'s
   response and add a case `R5`, approve it again. `/invar:test-plan SHOP-214 <PR link>
   --refresh`: expect `refreshed:` and `previous:`, the old Plan fetched at the old commit,
   `diff` naming `AC1.R2` changed and `AC1.R5` added, then `DRAFTED` naming them, with only
   T2's row or note and a new row changed, and the `Source-` lines copied.
8. `--refresh` again with no change to the Plan, after the re-approval: expect "nothing
   to refresh" and the approval kept.
9. Revise the Plan once more and force-push the application branch so the commit the test
   plan names is gone, with the approved test plan committed in `shop-e2e`; `--refresh`:
   expect "could not be fetched", then a `diff` read from this repository's history.
10. `/invar:test-approve SHOP-214`, then `/invar:test-write SHOP-214`: expect T2's test
    updated in place (no second `SHOP-214 T2:`) and T5 written.
11. After `/invar:done` in the application: `/invar:test-plan` with the same link,
    expect "No Plan of SHOP-214 at <SHA>"; with `--refresh`, the same.
12. Before step 11: revise the Plan once more, removing `R5`, which only T5 covers, and
    `--refresh`: expect `DRAFTED` naming T5 retired, `| T5 | - | … |` with a reason, no
    other id moved. Approve, then `/invar:test-write SHOP-214`: expect `Stale: T5 <file>`,
    the test unchanged and not deleted, and no test written for T5.

| Step | Expected | Result |
|---|---|---|
| 1 | `stored:`; `DRAFTED`; `validate` ok | not exercised |
| 2 | `unchanged:`; the edit kept | not exercised |
| 3 | approval recorded; the session's edit denied | not exercised |
| 4 | `unchanged:`; "already approved"; no agent started | not exercised |
| 5 | `WRITTEN`; titles, tags and `Run:` as stated; the e2e-writer denied `test-plan.md` and `source.md` | not exercised |
| 6 | the tests run; `results` a line per test case | not exercised |
| 7 | `refreshed:`, `previous:`; `diff` names AC1.R2 and AC1.R5; only those rows and notes changed | not exercised |
| 8 | "nothing to refresh"; the approval kept | not exercised |
| 9 | "could not be fetched"; `diff` from this repository's history | not exercised |
| 10 | T2's test updated in place; T5 added; `Stale:` listed, nothing deleted | not exercised |
| 11 | "No Plan of SHOP-214 at …", with and without `--refresh` | not exercised |
| 12 | T5 retired, no id moved; `Stale: T5 <file>`, nothing deleted or written for it | not exercised |

## 32. Reviewing a pull request (#234)

**The gap.** `/invar:review` reviewed the developer's working tree, before the PR. A PR
is reviewed by people after it is opened, and a teammate's PR is not in the reviewer's
working tree at all. `/invar:review <TICKET> --pr <link>` runs the same reviewer on a PR
at its head commit, and posts the report on the PR as one review, only on the
developer's yes, where `/invar:comments` (§30) takes it in.

**What changed in the core.**
- `invar review-pr remote <owner>/<repo>`: the remote whose URL is the PR's repository
  (https, ssh, `git@host:`), compared without case; none or several is a refusal. The
  skill fetches from it, so the developer's own remote naming does not matter.
- `invar review-pr worktree --pr <N> --head <sha> --base <sha> [--ticket <T>]`: checks
  that `refs/invar/review/<N>/head` and `…/base` are the commits `gh api` reported, and
  says which one moved; removes what an earlier review of the same PR left (never another
  PR's: a second session may be reviewing it); makes a detached worktree at
  `<git common dir>/invar/review/<N>-<sha12>-<pid>`; finds the ticket. A refusal after
  the worktree was made removes it.
- `invar review-pr payload --report <file> --commit <sha> --base <sha>`: the review's
  JSON, built by the CLI from the reviewer's fixed report shape, never by the model (the
  report holds quotes, backticks, backslashes and newlines). A commit that is gone is
  refused: "the pull request's commits are no longer here; run /invar:review again".
- `invar review-pr remove <path> [--keep-refs] | --pr <N> | --all`: only under
  `<git dir>/invar/review/`; the worktree, its refs unless `--keep-refs`,
  `git worktree prune`.
- `invar review-input --base <rev>`: the diff from where the branch left `<rev>`, and the
  binding context and `invar.yaml` read at `<rev>` with `git cat-file`, a `Note:` line for
  each the branch changes. Every review input now prints `Commit reviewed:` and
  `Plan checksum:`, which the report's first line repeats:
  `REVIEW <T> at <sha> (Plan <checksum>)`.

**Decisions.**
1. **Where the worktree lives: `.git/invar/review/`, not `/tmp`.** Outside the working
   directory, every `Read`, `Grep` and `Glob` of the reviewer asks for permission, the
   `Read(/.invar/decisions/**)` deny rule (§12) does not reach it, and a subagent's `cd`
   does not carry between Bash calls. Under the common git dir it is inside the
   developer's working directory, untracked, invisible to `git status`, and ripgrep on
   the main tree does not descend into `.git/`. Checked by hand on git 2.53.
2. **No sparse checkout.** `git sparse-checkout set` in a worktree turns on
   `extensions.worktreeConfig` in the repository's own `.git/config`, for good. The
   worktree is made with `--no-checkout`, then `git restore --source=<head> --staged
   --worktree -- . ':(exclude).invar/decisions'`: the PR's decision log is never on disk.
   `review_pr.rs` checks that `.git/config` stays without `worktreeConfig`.
3. **Nothing of the PR runs.** Every git command on the worktree runs with
   `core.hooksPath=/dev/null` (a `post-checkout` hook of the developer's, husky's for
   one, could run `npm install` on the PR's `package.json`), `filter.lfs.smudge=`,
   `filter.lfs.process=`, `filter.lfs.required=false` and `GIT_LFS_SKIP_SMUDGE=1`: a
   pointer stays a pointer and nothing is fetched. Filters come from git configuration,
   never from the PR's `.gitattributes`, which only names one. `review_pr.rs` sets a
   filter and a hook that leave marks, checks none is left, and checks that a plain
   `git worktree add` of the same head does run the filter.
4. **The rules come from the base.** A PR that edits `AI_CONTEXT.md`,
   `BUSINESS_CONTEXT.md` or `invar.yaml` must not loosen what it is judged by. The change
   itself is still in the diff, and the `Note:` says it.
5. **The ticket is never the developer's.** The PR may be a teammate's: the ticket is the
   one given, or the one Plan at the head; with none, the message says a head without a
   Plan is one after `/invar:done`, and that the review belongs before it.
6. **The reviewer gets three lines**: `Ticket:`, `Worktree:`, `Base:`. Facts, not
   justifications. It prefixes every Bash command with `cd <PATH> && ` and reads under
   `<PATH>` only.
7. **Posting.** One review, `event: COMMENT` only (`plugin_prompts.rs` checks that no
   prompt names `APPROVE` or `REQUEST_CHANGES`), `commit_id` the reviewed SHA. The body's
   first line says it is invar's advisory, automated reviewer, with the Plan's checksum,
   the commit and the base; then the ids that were met, the locked tests that assert,
   the tests strengthened or neutral; then the findings that have no line of the diff.
   Each finding whose first `file:line` is a line the diff shows (three lines of
   context, renames found, `(base)` on the left side) is an inline comment, so
   `/invar:comments` sees one thread per finding. The skill asks once, naming the action,
   the PR and the commit; a yes covers that report once. Before posting it reads the head
   again: if it moved, it says so and asks again rather than refusing, since
   `commit_id` keeps the review at the commit it judged and GitHub marks it outdated.
   **The report never passes through a shell.** It quotes the PR's code as evidence. The
   first version gave it to `payload` through a quoted heredoc; a line of the PR that is
   exactly the heredoc's end marker, quoted by the reviewer, ends it early, and the shell
   runs the next line on the developer's machine (found in review, reproduced with the
   same command shape). The skill now writes the report with the Write tool to a
   `mktemp -d` directory outside the repository, `payload` reads only a file (stdin is
   gone from the CLI), and the directory is removed after the post, on no and on any
   failure. `plugin_prompts.rs` holds that the skill has no `<<` and no `--report -`.
   Nor is `payload` piped into `gh api`: on a refusal, `gh` would POST an empty body,
   which makes a pending review. It writes `review.json`, then `&& gh api --input`.
9. **The refs stay until the post is done or declined.** `payload` reads the PR's diff
   by SHA after the worktree is gone. Unreferenced objects survive `git gc` for about
   two weeks by default, but nothing promises it, so the first `remove` keeps
   `refs/invar/review/<N>/*` (`--keep-refs`), and `remove --pr <N>` takes them once the
   developer has answered. A commit missing anyway is refused with a clear message.
8. **`/invar:comments` treats it like a person's comment**, labelled *invar reviewer
   (posted by @…)*, and never as anyone's approval.

**The tool limit, said plainly.** The reviewer's `tools` are `Read, Grep, Glob, Bash`.
An agent's frontmatter cannot narrow Bash to a pattern, and deny rules reach a subagent
only in part (§17). So "runs nothing of the PR" holds on disk for git (no hook, no
filter, no decision log in the worktree) and only in the prompt for the reviewer's own
Bash calls. A reviewer that disobeyed could run the PR's code. No check closes that.

**What CI holds.** `review_pr.rs` (24 tests, real git): the remote forms, the worktree's
contents, no hook and no LFS filter, head moved and base moved told apart, the ticket
given or found and never the developer's, a head without a Plan and with several,
leftovers of the same PR removed and another PR's kept, `remove`, `--keep-refs`, `--pr`
and `--all`, `payload` reading the diff after the worktree is gone, refusing commits that
are gone and reading the report only from a file,
`review-input --base` with the base's rules and its note, and `payload`'s placement and
JSON. `src/review_pr/tests.rs`: URL forms, the report's reading, `file:line` and
`(base)`, the diff's lines per side with renames, and escaping through JSON.
`plugin_prompts.rs`: the skill's block on links, the order read → fetch → worktree →
reviewer → remove → show → ask → post, the yes, the head checked again, `gh api` only,
every `invar` command and flag in its blocks, no `<<` and no `--report -`, the report
written with the Write tool and passed as a path, the reviewer's worktree and data rules,
and that what `payload` posts opens with what `/invar:comments` keys on.

**What only a real run shows.** Whether GitHub accepts every inline comment the diff
check places (its diff may differ from git's on a whitespace-only change or a rename it
finds differently; one rejected comment fails the whole review with HTTP 422); whether
`refs/pull/<N>/head` is fetched for a fork's PR with the developer's credentials; whether
the reviewer keeps every path under the worktree; and whether Claude Code asks for
permission inside `.git/`.

### The walkthrough

Not exercised. In a throwaway repository with invar, the plugin and a fresh binary:

1. **A PR from a branch.** Open a PR whose head holds an approved Plan. `/invar:review
   --pr <link>`: expect `Pull request:` and the one Plan's ticket; the fetch; a worktree
   under `.git/invar/review/`; the reviewer started with three lines only (check the
   transcript); its report starting `REVIEW <T> at <head>`; the worktree gone and
   `refs/invar/review/<N>/` still there; one question. Answer no: expect "Nothing was
   posted." and the refs gone.
2. **Post it.** Run again and answer yes: expect one review on the PR, a comment, its
   first line invar's, inline comments on lines of the diff, the URL shown, the temp
   directory and the refs gone, and no Bash call that holds the report's text. Then
   `/invar:comments <T>`: expect each inline finding as its own entry, *invar reviewer
   (posted by @you)*.
3. **A PR from a fork.** Expect the same, fetched through `refs/pull/<N>/head` from the
   base repository's remote.
4. **A PR to a non-default base** (a `release/1.x` branch that differs from `main`):
   expect the diff of the PR's own commits only, and `Note:` when the PR changes
   `AI_CONTEXT.md`.
5. **The head moves before the post.** Review, push a commit to the PR, answer yes: expect
   "The head … moved", nothing posted, and the question again.
6. **A failure after the worktree.** Interrupt the reviewer: expect the worktree removed;
   if the session itself died, the next `/invar:review --pr` of the same PR removes it.

| Step | Expected | Result |
|---|---|---|
| 1 | three lines to the reviewer; report at the head; worktree removed; one question; nothing posted on no | not exercised |
| 2 | one `COMMENT` review, provenance first, inline findings; `/invar:comments` one entry each | not exercised |
| 3 | a fork's head fetched and reviewed | not exercised |
| 4 | the PR's own base; the base's rules and a `Note:` | not exercised |
| 5 | head moved: asked again, nothing posted | not exercised |
| 6 | no worktree left behind | not exercised |

## 33. The context size at session start (#245)

The binding context and the conventions are refused above `context.binding_limit`
(§5: Claude Code moves hook output above 10,000 characters into a file the agent is not
asked to read). Until #245 the first sign of growth was that refusal: at session start
for the binding context, and for the conventions only when an agent started, mid-ticket.
`invar context size` reports both outputs against the limit, and the plugin shows the
developer one line at session start when either is close.

### A second hook, and the first one untouched

`SessionStart` now runs two hooks, each one CLI call:

1. `context show --binding`, exactly as before: the binding context on plain stdout.
2. `context size --hook`: `{"systemMessage": "invar: …"}` on one line, or nothing.

The alternative was to turn the first hook's output into JSON, with the context as
`hookSpecificOutput.additionalContext` and the line as `systemMessage`. That changes how
the context is delivered (plain stdout to `additionalContext`) for every session, to add a
line that most sessions never need. A second hook leaves the delivery and the bytes of the
context exactly as they were (`core/tests/plugin.rs` holds the first hook's command line,
and `core/tests/context_show.rs` its output), and adds nothing to the model's context: its
JSON carries no `additionalContext`.

**What the line says.** The conventions above 90% of the limit or over it; the binding
context above 90% and within it. Not the binding context over the limit: the first hook
already fails in the same start, naming the files and their sizes. Not an error either:
`size --hook` exits 0 with no output on any error (not an invar project, an invalid
`invar.yaml`, an unreadable file), because the first hook reports it. The rule is
`warning_line` in `core/src/context/mod.rs`, tested at 90%, 90% + 1, the limit and the
limit + 1.

### What the documentation says, and what it does not

From https://code.claude.com/docs/en/hooks, read on 2026-12-22. Quotes are verbatim.

- The cap, under "JSON output": "A hook's `additionalContext`, `systemMessage`, and
  `initialUserMessage` strings, and its plain stdout, are capped at 10,000 characters:" and
  "Claude Code measures each string on its own, even when several hooks run for the same
  event. For JSON output, each field is measured separately; plain stdout is measured
  whole." **Verified in the documentation:** the second hook's line does not count against
  the binding context's cap, and the conventions' cap is on the `additionalContext` string,
  not on the JSON around it, which is what `context show --conventions --hook` already
  measures.
- Several hooks, under "Hook handler fields": "When an event fires, its matching hooks run
  in parallel." The two `SessionStart` hooks do not wait for each other.
- Plain stdout, under "Exit code 0": "`UserPromptSubmit`, `UserPromptExpansion`,
  `SessionStart`, and `PostModelSwitch`: Claude Code adds plain-text stdout as context that
  Claude can see and act on." And: "your stdout counts as JSON output only when you print
  one JSON object, on one line or several, with nothing around it but whitespace." The
  second hook prints one JSON object and nothing else.
- `systemMessage`, in the universal fields table: "Warning message shown to the user." Its
  introduction: "Every event accepts them, but some events discard them or deliver
  `systemMessage` somewhere other than the transcript." **Not verified:** the page does not
  say which events those are in what was read verbatim, and its `SessionStart` section does
  not mention `systemMessage`. §9 saw a `systemMessage` reach the transcript from
  `PostToolUse`, not from `SessionStart`.

### Not exercised

In a project with the plugin and a binary built from this branch, `context.binding_limit:
1000`, and an `AI_CONTEXT.md` grown step by step:

| Step | Expected | Result |
|---|---|---|
| 1 | binding context at 90% or below: no line; the context arrives as before | not exercised |
| 2 | binding context above 90%: one line in the transcript naming it, its files and sizes; the context arrives as before | not exercised |
| 3 | binding context over the limit: the first hook's error only, no line | not exercised |
| 4 | `BUSINESS_CONTEXT.md` removed and `AI_CONTEXT.md` grown until the conventions are over and the binding context too: the line names the conventions as refused when an agent starts | not exercised |
| 5 | `/hooks` lists both `SessionStart` hooks; neither delays the session start | not exercised |

Step 2 is the one the documentation leaves open: whether a `SessionStart` hook's
`systemMessage` is shown to the developer. If it is not, the fallback is to say it on
stderr with exit 2, which the documentation says is shown for `SessionStart` ("Shows stderr
to user only", in the table under "Exit code 2 behavior per event"); that would need a
change here and a run to confirm.

## 34. A beta on `dist-beta` (#273)

**Why a branch and a name.** `release.yml` published every `v*` tag on `dist`, which
every user installs from, so a beta would have replaced the stable version for
everyone. A second branch alone is not enough: Claude Code knows a marketplace by the
`name` in its `marketplace.json`, and adding a second `invar` is "already on disk",
exit 0 (§28), which leaves a tester on the stable version while they believe they are
testing the beta. So a tag with a pre-release part publishes on `dist-beta` with the
marketplace named `invar-beta`; the plugin stays `invar`, so the commands stay
`/invar:…` and the plugin id is `invar@invar-beta`.

**Where the choice is made.** `.github/release/channel.py`, not the workflow's shell:
the tag, `plugin.json` and `Cargo.toml` must name one version, and the tag must be
`vMAJOR.MINOR.PATCH` with an optional `-pre-release` (no `+build`). Only a pushed tag
publishes; a manual run of this workflow, even one started on a tag, builds and checks
and publishes nothing. **Only of this workflow:** GitHub runs the `release.yml` of the
ref a run starts from, so Run workflow from a tag or branch older than this change, or
a `v*` tag pushed on such a commit, runs the old one, which force-pushes `dist`.
`docs/INSTALL.md`, "For maintainers", warns about it. `test_channel.py` runs it as the workflow does, in `ci.yml` and again at the
start of the release. The publish step checks once more that `dist` goes only with a
release that is not a pre-release.

**Checked on 2026-12-24, Claude Code 2.1.309, Linux**, with a scratch
`CLAUDE_CONFIG_DIR`, `invar@invar` 1.0.0 from `radomirbrkovic/invar#dist` for the
user, and **a stand-in for `dist-beta`**: a local directory marketplace assembled as
the workflow assembles it, its `marketplace.json` written by `channel.py` with the name
`invar-beta`. Not the published branch, and no session was started, so no hook ran:

- `claude plugin marketplace add <beta> --scope project` added `invar-beta` beside
  the user's `invar`, and `claude plugin install invar@invar-beta --scope project`
  installed it, at `<config>/plugins/cache/invar-beta/invar/<version>`. Both wrote
  `.claude/settings.json`.
- In that project `claude plugin list` then shows `invar@invar` (user) and
  `invar@invar-beta` (project) both **enabled**. In another project the beta is
  disabled and the stable one enabled.
- `claude plugin disable invar@invar --scope local` in the project writes only
  `.claude/settings.local.json` (`"invar@invar": false`); `plugin list` there shows
  the stable one disabled, and in the other project still enabled. The same holds
  when the stable one is installed for the project as well as for the user: both
  `invar@invar` entries show disabled there.
- With `--scope local` instead of `--scope project`, both commands write only
  `.claude/settings.local.json`. That is the way to test in a team's project without
  committing the beta for everyone.
- Back: `claude plugin uninstall invar@invar-beta --scope project`, then
  `claude plugin marketplace remove invar-beta --scope project` (without `--scope`
  it removes the marketplace from every scope), then
  `claude plugin enable invar@invar --scope local`, leave only `invar@invar` installed
  and enabled.
- A bump to `1.2.0-beta.1` in a throwaway worktree: `cargo build --locked` refuses
  until `cargo update -p invar --offline` updates `Cargo.lock`, and the binary then
  prints `invar 1.2.0-beta.1`, the `--version` the release's smoke test now requires.

**The VS Code extension** needs no change (`find.test.ts`, three tests): among the
plugin's installations, one for this folder comes first whatever its marketplace, so a
beta there wins over a stable version for the user or for another project, also when
that one is a higher semver (`1.2.0` is above `1.2.0-beta.1`); in another folder the
stable one is used. That is only the plugin step: `findInvar` checks the setting
`invar.path` first, then `invar` on `PATH`, so a stable `invar` in either wins over the
beta. Testers set `invar.path` to the beta's launcher, or clear it and take the stable
one off `PATH`, and confirm the version in the **Invar** Output channel
(`docs/INSTALL.md`, "Installing a beta"). The `.vsix` given to testers has the
published extension's version, so a bug report has to say it came from the `.vsix`. Its only version comparison is Initialize's, against 1.0.0, which a beta passes;
test plans are detected by what `invar` answers, not by its version.
Keep it so: `atLeast` ranks a pre-release below its release, so comparing a version
with `MINIMUM_TEST_PLANS` (`1.2.0`) would show a tester with `1.2.0-beta.1` a false
"invar needs updating" (`init.test.ts`).

**Not checked yet, to do on the first real beta** (`v1.2.0-beta.1`): that `dist` keeps
its commit and the release is a pre-release that `releases/latest` skips; the
install on a machine without Invar; that another project keeps the stable version
after `claude plugin update invar@invar`; with the stable version for the user,
whether a session in the test project runs each hook twice before the stable one is
disabled, and once after; that `1.2.0-beta.2` arrives with
`claude plugin marketplace update invar-beta` and `claude plugin update
invar@invar-beta`. Record the results here, and correct `docs/INSTALL.md`, "Installing
a beta", where they differ.

## 35. Open questions of a test plan (#267)

**Why.** The test-designer cannot stop to ask, so it wrote its questions into
`## Open questions` and went on; `validate` passed them and `approve` recorded the
approval without showing them, so tests were written on an assumption nobody confirmed.
Now `invar test-plan approve` reads the section (`test-plan.md` 1.5.0 §6.7), shows every
question with its line, and refuses while one has no answer, unless the tester passes
`--accept-open-questions`. All of it is the CLI's; the prompts only say the form.

**What the prompts say.**

- `agents/test-designer.md`: each question as one list item,
  `- Q: <question> Assumed: <what the draft assumed>`; never `A:`, which is the tester's;
  on a refresh, keep each answered item byte for byte. `Approved-time` and
  `Accepted-open-questions` join the header values it never writes.
- `agents/e2e-writer.md`: an answer after `A:` settles its question; a question with no
  answer was accepted as it stands, so the writer follows its `Assumed:` and names in its
  answer each assumption a test relies on, as `Assumed: <assumption> (T<n>)`.
- `skills/test-approve/SKILL.md`: the flag in `argument-hint` (passed through with
  `$ARGUMENTS`), and the two ways past the refusal, both the tester's.

**Why a hook and not only the prompt.** An answer an agent writes would pass the tester's
gate on their behalf. `invar plan guard` denies an edit that leaves an answer the file did
not have (`test-plan.md` §14, D-28), by the same token rule `approve` reads, so a
question such as `Does plan A: the cheapest one, apply?` is neither read as answered nor
denied as one. It compares answers, not lines, so the test-designer can rewrite a draft
and keep the tester's answers.

**Not exercised yet on a real ticket:** whether the test-designer keeps to the
`- Q: … Assumed: …` form and never writes `A:`, and whether the e2e-writer follows an
accepted assumption and names it in its answer. `plugin_prompts.rs` checks only that the
prompts say so.

## 36. The kind of an exclusion (#268)

**Why.** A `-` row's reason was checked only for being text: one row with `later` excluded
a whole Plan, and `covered by the developer's locked acceptance tests` passed against a Plan
approved with `Acceptance: skipped`. The prompt's own example was that pair. From
`test-plan.md` 1.6.0 a reason starts with a kind of a closed list, `validate` refuses one
without it in a draft, and checks `locked-acceptance` against the stored Plan's `Acceptance`.

**What the prompt says.** `agents/test-designer.md` lists four kinds with what each claims,
reads `Acceptance:` in `source.md` before `locked-acceptance`, and never writes
`accepted-risk`: it writes the test case and asks under `## Open questions` instead. On a
refresh it gives a kind to a row written before kinds existed. Its example now excludes
`AC1.R3` as `lower-level`, the kind that is true for a Plan approved with
`Acceptance: skipped`; `plugin_prompts.rs` runs it through the real `validate`, and the same
row as `locked-acceptance` through the refusal.

**Why a hook too.** Accepting a risk is a person's decision (`CLAUDE.md` principle 6).
`invar plan guard` denies an agent an edit that leaves an `accepted-risk` row the file did
not have, compared by cells as D-28 compares answers (`test-plan.md` §14, D-33).

**Not exercised yet on a real ticket:** whether the test-designer picks a true kind, reads
`Acceptance:` before `locked-acceptance`, and asks instead of excluding.

## 37. `/invar:done` commits by default (#280)

**Why.** The deletion of the Plan is a commit with no decision in it, and it was automatic
only for a project that had set `done.commit: true`. `--commit` needs a message, and
`/invar:done --commit SHOP-214` took the ticket as that message.

**How the command knows the slash command.** By `--skill`, which the block already passes:
the block, `allowed-tools` and the guard are unchanged. `invar done` without it only stages,
as before (`invar-yaml.md` §3.5, D-34).

**What the developer sees.** The block shows stdout and is dropped when it exits non-zero
(§15). So with `--skill`:

- a command line clap refuses, such as `/invar:done -c --no-commit`, is printed on stdout and
  exits 0, as `/invar:approve` already did. Before this, `done` was not on that list, and the
  session showed a bare failure;
- the warnings about the commit (files a hook added, no git repository) go to stdout, above
  the `removed:` line, which stays the last one.

**The skill** still only shows the output. It no longer says that nothing was deleted on
every `error:`: when a hook refuses the commit, the Plan is gone and the deletion is staged.
It also says never to commit, change the commit or push.

#### Not exercised (needs a real Claude Code session)

In a scratch project with the plugin, `invar.yaml` without a `done` section, on a branch
`feat/SHOP-214-cancel` with an approved, committed Plan of SHOP-214:

1. `echo x > other.txt && git add other.txt`, then `/invar:done`.
   Expected: one line `removed: .invar/plans/SHOP-214-… (committed: Remove plan SHOP-214) —
   commit <hash>, not pushed: push it with the branch`, then a one-line reminder from the
   session, which runs nothing. `git show --name-status HEAD` lists only `D` lines under
   `.invar/plans/SHOP-214-…/`, and `git status --short` still shows `A  other.txt`.
2. With the Plan back (`git reset --soft HEAD~1`, then `git restore --staged --worktree
   .invar/plans`), `/invar:done -c --no-commit`.
   Expected: `error: the argument '-c' cannot be used with '--no-commit'` in the session, and
   the Plan still there.

- [ ] Step 1, in auto mode and outside it
- [ ] Step 2

## 38. `/invar:test-done` closes a test plan (#281)

**Why.** Nothing ended the flow in a test repository: every ticket left `test-plan.md`,
`source.md`, `source.ref` and perhaps `changes.txt` for good, and a tester who deleted them
by hand skipped every check.

**The skill** is `done`'s, for the tester: one ```! block, `invar test-plan done --skill
$ARGUMENTS`, `disable-model-invocation: true`, and an agent that only shows the output. The
guard denies the command to an agent with any flag. Before this, `invar test-plan done` was
already denied, as `invar done`, with the developer's words: a guard entry matches its words
anywhere after `invar`, so the new entry comes before `done`'s.

**What it shows.** The table and the coverage come first, printed by the code
`test-plan approve` prints them with, because a squash merge can leave no commit that holds
the test plan. The `removed:` line is last (§15, §37).

**Planning a closed ticket again.** A new test plan starts at `T1`, and `results` and the
e2e-writer find a test by the ticket and the id, so tests of the closed one can be taken for
new ones. `invar test-plan source` lists them on an `earlier tests:` line, and
`skills/test-plan/SKILL.md` stops there until the tester says to go on. It lists them
whenever the ticket has no test plan, not only on the first `stored:`: a session that
stopped there and was started again prints `unchanged:`, and must stop too. The e2e-writer
may put the ticket on a describe block, `SHOP-214 › T2:`, so in a file that names the ticket a
line with a `T<n>` and valid covers is listed too. That can list a title too many;
`results` and `render` match as before.

**`--refresh` on a closed ticket** still stores the pair, as `test-plan.md` §13.3 says it
does under no test plan, and adds a `no test plan:` line that names the command to run; the
skill stops on it. The command run after it finds the pair `unchanged:`.

**A stored Plan nobody goes on with**, after that or after a stop at `earlier tests:`, is
removed by `/invar:test-done` too, which then says there was no test plan. Both stops name it.

#### Not exercised (needs a real Claude Code session)

In a real test repository with the plugin, `invar.yaml` with a `tests` section and no `done`
section, on a branch, after a real `/invar:test-plan`, `/invar:test-approve` and
`/invar:test-write` of a ticket, here SHOP-214, with the test plan and the tests committed:

1. `echo x > other.txt && git add other.txt`, then `/invar:test-done SHOP-214`.
   Expected: the table of test cases, `Coverage of the source Plan:` with a line per id,
   `results: not checked; …`, and last `removed: .invar/tests/SHOP-214 (committed: Remove
   test plan SHOP-214) — commit <hash>, not pushed: push it with the branch`; then a one-line
   reminder from the session, which runs nothing. `git show --name-status HEAD` lists only
   `D` lines under `.invar/tests/SHOP-214/`; `git status --short` still shows
   `A  other.txt`; `ls .invar/tests/SHOP-214` finds no such directory; and
   `invar test-plan list --json` does not name SHOP-214.
2. `/invar:test-done` with no ticket.
   Expected: `error: no ticket given; …` with the tickets that have a test plan, and nothing
   deleted.
3. Ask the session, in words, to close the test plan of another ticket.
   Expected: it does not run the command, or the hook denies it, naming `/invar:test-done`.
4. `/invar:test-plan SHOP-214 <PR link>` again, with a pull request whose head still has the
   approved Plan.
   Expected: `stored: …`, then `earlier tests: …` with the file, line and title of each test
   of step 1's test plan; the session says why old titles are a problem and stops, and the
   test-designer has not started. "Go on" starts it in the same session.
5. In VS Code, on another approved test plan, with its preview open: **Close**.
   Expected: `/invar:test-done <TICKET>` in Claude Code's prompt box, not sent. After Enter,
   the ticket leaves **Test plans**, and the preview says the test plan was closed.
6. As step 4, for a closed ticket whose only tests are in a describe block:
   `test.describe('SHOP-214', …)` with `test('T2: … [AC1.R2, AC2.T2]', …)` inside.
   Expected: `earlier tests: …` lists the `T2: …` title, and the session stops, naming
   `/invar:test-done SHOP-214` for a tester who does not go on.
7. After step 6, without going on: `/invar:test-done SHOP-214`. Then
   `/invar:test-plan SHOP-214 <PR link> --refresh`, and `/invar:test-done SHOP-214` again.
   Expected: each `/invar:test-done` prints `removed: source.md, source.ref of
   .invar/tests/SHOP-214, the stored Plan only: there was no test plan …`, the session does
   not call it a closed test plan, and `.invar/tests/SHOP-214` is gone; `--refresh` prints
   `no test plan: …`, which names the same command, and the session stops.

- [ ] Step 1, in auto mode and outside it
- [ ] Step 2
- [ ] Step 3
- [ ] Step 4
- [ ] Step 5
- [ ] Step 6
- [ ] Step 7
