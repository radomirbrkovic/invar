# Contract: the context size

**Version:** 1.0.0 — initial version; see §7
**Status:** stable
**Stability:** a change only adds, under "an absent key means the previous behavior" ([the rule](README.md#stability-from-invar-10)).
**Implements:** #245 (warn early when the context nears its limit); builds on
`invar-yaml.md` §3.4 (`context.binding_limit`) and `business-context.md` (the marker and the
states of a context file)
**Read by:** the VS Code extension's Settings view; written by the core
(`invar context size --json`)

> Changing this file is a **public-contract change** (§14.3). It is made deliberately, in
> its own PR, with the reason recorded, the version bumped, and every reader updated in the
> same PR. An absent key or file means the previous behavior.

---

## 1. Scope

The binding context (`invar context show --binding`, delivered by the `SessionStart` hook)
and the conventions (`invar context show --conventions`, delivered by the `SubagentStart`
hooks) are each refused above `context.binding_limit` characters. The first sign that they
grow should not be that refusal, in the middle of a ticket.

**`invar context size --json`** says, for both outputs, how long it is as printed, what it is
made of, and how close it is to the limit. It is counted by the very function `context show`
prints with, so the `total` here is always the number of characters `context show` prints for
the same files (D-1). It decides nothing and refuses nothing for being over the limit (D-2).

## 2. The command

```
invar context size --json
```

On success it prints the document on stdout and exits 0, **whatever the sizes**. It is
refused, non-zero, with the reason on stderr and no JSON, only when it is not run inside an
invar project, when `invar.yaml` is not valid, or when a context file cannot be read or is
not UTF-8: the cases where `context show` is refused for a reason other than the limit.

## 3. The document

UTF-8 JSON, pretty-printed with two spaces of indentation and LF line endings, ending with
one newline. The top-level object has exactly these keys, in this order:

| Key | Type | Holds |
|---|---|---|
| `size` | string | The version of this contract the document follows: `"1.0.0"`. A reader that does not know the major version reads nothing else |
| `limit` | integer | `context.binding_limit` as configured (`invar-yaml.md` §3.4): 9000 when absent. Not the 10,000-character cap |
| `outputs` | array | The two outputs, binding first, then conventions (§4) |

## 4. An output

| Key | Type | Holds |
|---|---|---|
| `kind` | string | `"binding"` (`context show --binding`) or `"conventions"` (`context show --conventions`) |
| `total` | integer | The characters of the output, as printed: labels and framing included. Counted in Unicode scalar values, which is what the hook's cap counts. 0 when no file of the output is loaded: the output is then empty |
| `framing` | integer | `total` less the files' `characters`: the header and the labels around each file |
| `level` | string | `"ok"`, `"near"` or `"over"` (§5) |
| `files` | array | Every file the output carries, in the order it prints them: `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md` for the binding context, `AI_CONTEXT.md` alone for the conventions |

A file:

| Key | Type | Holds |
|---|---|---|
| `name` | string | `"AI_CONTEXT.md"` or `"BUSINESS_CONTEXT.md"` |
| `state` | string | `"absent"`, `"unrecognized"` (there, without the marker: not loaded), `"empty"` (the marker, headings and comments only) or `"loaded"` |
| `characters` | integer | Its text in the output, after the marker, as printed. 0 unless `loaded` |

## 5. The level

In integers, against `limit`:

- **`over`**: `total > limit`. `context show` refuses the output.
- **`near`**: not over, and `total * 10 > limit * 9`: above 90% of the limit.
- **`ok`**: anything else, 90% exactly included.

## 6. Example

`context.binding_limit: 1000`, an `AI_CONTEXT.md` of 630 characters under the marker, and a
`BUSINESS_CONTEXT.md` without the marker:

```json
{
  "size": "1.0.0",
  "limit": 1000,
  "outputs": [
    {
      "kind": "binding",
      "total": 906,
      "framing": 276,
      "level": "near",
      "files": [
        {
          "name": "AI_CONTEXT.md",
          "state": "loaded",
          "characters": 630
        },
        {
          "name": "BUSINESS_CONTEXT.md",
          "state": "unrecognized",
          "characters": 0
        }
      ]
    },
    {
      "kind": "conventions",
      "total": 899,
      "framing": 269,
      "level": "ok",
      "files": [
        {
          "name": "AI_CONTEXT.md",
          "state": "loaded",
          "characters": 630
        }
      ]
    }
  ]
}
```

## 7. Decisions and their reasons

**D-1 — One measurement.** `context show` and `context size` build the output with the same
function and count it there. A size that a viewer shows is the size the hook delivers or the
refusal names.

**D-2 — Over the limit is reported, not refused.** It is the command to fix the context
with. The refusal stays where it is, in `context show`.

**D-3 — The limit as configured.** A team that set a lower limit is warned against its own
limit, not against Claude Code's cap.

## 8. Version history

**1.0.0** — initial version (#245): `invar context size --json`.

What may change in a later minor version: a key added to an object, a new `kind`, `state` or
`level`, announced here first. A key is never renamed or removed, and a value never changes
type, before a major version. A viewer ignores keys it does not know, and shows a value it
does not know as given.
