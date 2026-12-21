---
name: review
description: The advisory review. Runs the reviewer agent on the approved Plan of a ticket and shows its report, for the code here or, with --pr, for a pull request at its head commit in a worktree that leaves your branch alone; a pull request's report is posted on it as one review only when you say so. Only the developer can run it.
argument-hint: "[ticket] [--pr <pull request link>]"
disable-model-invocation: true
---

The developer ran `/invar:review $ARGUMENTS`. Claude Code read the arguments before you
saw this message:

```!
a="$ARGUMENTS"
case "$a" in
  *[!A-Za-z0-9._/:\ -]*) echo "invar: \`$a\` is not a ticket and a pull request link"; exit 0 ;;
esac
usage="usage: /invar:review [ticket] [--pr https://github.com/<owner>/<repo>/pull/<N>]"
set -- $a
t=""; link=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --pr) link="${2:-}"; [ -n "$link" ] || { echo "invar: --pr needs the pull request's link; $usage"; exit 0; }; shift 2 ;;
    -*) echo "invar: \`$1\` is not a flag of /invar:review; $usage"; exit 0 ;;
    *) [ -z "$t" ] || { echo "invar: one ticket only; $usage"; exit 0; }; t="$1"; shift ;;
  esac
done
if [ -n "$link" ]; then
  rest="${link#https://github.com/}"
  o="${rest%%/*}"; rest="${rest#*/}"; r="${rest%%/*}"; rest="${rest#*/}"; n="${rest#pull/}"; n="${n%%/*}"
  case "$link:$rest:$n" in
    https://github.com/*:pull/*:*[!0-9]*|https://github.com/*:pull/*:) echo "invar: \`$link\` is not a pull request's link; $usage"; exit 0 ;;
    https://github.com/*:pull/*) ;;
    *) echo "invar: \`$link\` is not a pull request's link; $usage"; exit 0 ;;
  esac
  [ -n "$o" ] && [ -n "$r" ] || { echo "invar: \`$link\` is not a pull request's link; $usage"; exit 0; }
  echo "Pull request: $o/$r#$n"
  echo "Ticket: ${t:-the one Plan at the pull request's head}"
  exit 0
fi
if [ -z "$t" ]; then
  set -- .invar/plans/*/spec.md
  if [ ! -f "$1" ]; then
    echo "invar: there is no Plan in .invar/plans/ to review against"; exit 0
  fi
  if [ "$#" -gt 1 ]; then
    echo "invar: $# Plans exist; say which: /invar:review <ticket>"
    for p in "$@"; do d="${p%/spec.md}"; echo "  ${d##*/}"; done
    exit 0
  fi
  d="${1%/spec.md}"; t="${d##*/}"
fi
echo "Ticket: $t"
```

- **The first line above starts with `Pull request:`**: review that pull request, as
  "A pull request" says below.
- **It starts with `Ticket:`**: review the code here, as "The code here" says.
- **Otherwise**: show it to the developer and stop.

## The code here

Delegate to the **reviewer** agent (`reviewer`; `invar:reviewer` if your agent list shows
it namespaced). **Give it the ticket line and nothing else**: not what you built, not
why, not which tests pass, not what you expect it to find. The reviewer is independent of
the session that wrote the code, and every sentence you add is one of your justifications
it would inherit.

Show its report to the developer **exactly as it returns it**. Then stop.

## A pull request

The pull request is reviewed at its head commit, in a worktree `invar` makes and removes:
the developer's branch and working tree are never touched. Every check is `invar`'s; you
fetch, pass on and show. Read GitHub with `gh api` only, **never `gh pr`** (it can fail with
GitHub's Projects (classic) deprecation error). Take `<owner>`, `<repo>` and `<N>` from
the `Pull request:` line, and nothing else. Run each command as it is written, with the
values filled in.

### 1. Read and fetch it

1. **The remote**: `invar review-pr remote <owner>/<repo>`. Its output is `<remote>`. If
   it refuses, show its message and stop.
2. **The pull request**:

   ```
   gh api repos/<owner>/<repo>/pulls/<N> --jq '[.state, .head.sha, .base.ref, .base.sha] | @tsv'
   ```

   Its four fields are `<state>`, `<HEAD>`, `<BASEREF>` and `<BASE>`. If `gh` fails,
   show its message as it is, say *"`gh` could not read the pull request: check `gh auth
   status`, and that you can read `<owner>/<repo>`."* and stop. If `<state>` is not
   `open`, say *"`<owner>/<repo>#<N>` is `<state>`; a review is for an open pull
   request."* and stop.
3. **Fetch** its head and its base, a fork's included:

   ```
   git fetch --no-tags <remote> +refs/pull/<N>/head:refs/invar/review/<N>/head +refs/heads/<BASEREF>:refs/invar/review/<N>/base
   ```

   If it fails, show git's message and stop.

### 2. The worktree

```
invar review-pr worktree --pr <N> --head <HEAD> --base <BASE> --ticket <TICKET>
```

Leave out `--ticket <TICKET>` when the `Ticket:` line above says "the one Plan at the pull
request's head": the ticket is then the pull request's own, never one from this working
tree. If it refuses (the head or the base moved, no Plan at the head, several), show its
message as it is and stop: it made no worktree, or removed the one it made, and the next
review of the pull request replaces what was fetched. Otherwise it prints
`Worktree: <PATH>` and `Ticket: <TICKET>`.

**From here, the worktree is removed whatever happens**: after the reviewer answers,
after it fails, after anything else goes wrong. Never leave it behind. The refs the pull
request was fetched to stay until the review is posted or declined, so that `invar` can
still read its diff then; `invar review-pr remove --pr <N>` removes them, and it too runs
whatever happens.

### 3. The review

Delegate to the **reviewer** agent. **Give it exactly these three lines and nothing
else**:

```
Ticket: <TICKET>
Worktree: <PATH>
Base: <BASE>
```

Not what the pull request is about, not who wrote it, not what you expect it to find:
every sentence you add is a justification it would inherit.

When it answers, run `invar review-pr remove <PATH> --keep-refs`, then show its report to
the developer **exactly as it returns it**.

If the report does not start with `REVIEW <TICKET> at <HEAD>`, it is a refusal or a
failure: run `invar review-pr remove --pr <N>` and stop there.

### 4. Ask, once

Ask the developer, in one line, and nothing else:

*"Post this report on `<owner>/<repo>#<N>` as one review, at commit `<HEAD>`? It is
posted from your GitHub account, marked as invar's advisory reviewer. (yes / no)"*

Then stop and wait. **Post nothing unless the developer answers yes to that question.**
A yes covers this report, on this pull request, at this commit, once: not a later report,
not another pull request.

On no, run `invar review-pr remove --pr <N>`, say *"Nothing was posted."* and stop.

### 5. On yes: post it

1. **Has the head moved?**

   ```
   gh api repos/<owner>/<repo>/pulls/<N> --jq .head.sha
   ```

   If it is not `<HEAD>`, post nothing yet. Say *"The head of `<owner>/<repo>#<N>` moved
   from `<HEAD>` to `<NEW>` since this review. Posted now, the review stays at `<HEAD>`,
   and GitHub shows it as outdated. Post it anyway, or run `/invar:review` again?"*, and
   wait. Post only on a yes to that question; on anything else, run `invar review-pr
   remove --pr <N>`, say *"Nothing was posted."* and stop.
2. **A directory for the report**, outside this repository:

   ```
   mktemp -d
   ```

   Its output is `<TMP>`.
3. **Write the report** to `<TMP>/report.md` **with the Write tool**, exactly as the
   reviewer returned it. Never put the report in a shell command: it quotes the pull
   request's code, and a line of that code could end a heredoc or a quoted string and be
   run as a command on this machine.
4. **Build the review, then post it.** `invar` builds it from the file: never write the
   JSON yourself, and never pipe `invar` into `gh`, which would post an empty review if
   `invar` refused.

   ```
   invar review-pr payload --report <TMP>/report.md --commit <HEAD> --base <BASE> > <TMP>/review.json && gh api repos/<owner>/<repo>/pulls/<N>/reviews --method POST --input <TMP>/review.json --jq .html_url
   ```

   If `invar` refuses, show its message: nothing was posted. Otherwise show the review's
   URL that `gh` printed.
5. **Clean up, whatever happened in 2 to 4:**

   ```
   rm -rf <TMP>
   ```

   then `invar review-pr remove --pr <N>`.

## Never

- Argue with the report, explain it away, or re-check its findings.
- Change code because of it, unless the developer asks you to.
- Post a review without the developer's yes to the question of step 4, or of step 5.1.
- Post with any `event` but `COMMENT`, or build the review's JSON yourself: `invar
  review-pr payload` builds it, and approving or requesting changes is a person's.
- Pass the report through a shell: no heredoc, no `echo`, no quoted argument. It reaches
  `invar` only as the file the Write tool wrote.
- Use `gh pr`, check out the pull request in this working tree, or run anything in the
  worktree: no install, no build, no tests.

It is advisory. `invar done` does not depend on it, and nothing blocks on it.
