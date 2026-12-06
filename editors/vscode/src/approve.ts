// What the Approve button puts in front of the developer: `/invar:approve`
// with the flags they ticked, for Claude Code, or the CLI's own command for a
// terminal. It is always typed and never sent: approving a Plan is the
// developer's decision, and pressing Enter is how they make it. Nothing here
// uses `vscode`, so the preview's script builds the same text.

/** The flags `/invar:approve` takes (plugin/skills/approve), as ticked in the preview. */
export interface Flags {
  /** As invar.yaml says, `--acceptance`, or `--no-acceptance`. */
  acceptance: "default" | "required" | "skipped";
  /** As invar.yaml says, `--no-commit`, or `--commit <message>`. */
  commit: "default" | "none" | "message";
  message: string;
  /** `--no-start`: approve without starting Phase 2. The skill's own flag. */
  noStart: boolean;
}

export const DEFAULT_FLAGS: Flags = { acceptance: "default", commit: "default", message: "", noStart: false };

/** Flags from the preview's message, each value one the preview offers or its default. */
export function readFlags(value: unknown): Flags {
  const v = (typeof value === "object" && value !== null ? value : {}) as Record<string, unknown>;
  const pick = <T extends string>(x: unknown, allowed: readonly T[], fallback: T): T =>
    allowed.includes(x as T) ? (x as T) : fallback;
  return {
    acceptance: pick(v.acceptance, ["default", "required", "skipped"], "default"),
    commit: pick(v.commit, ["default", "none", "message"], "default"),
    message: typeof v.message === "string" ? v.message : "",
    noStart: v.noStart === true,
  };
}

/** A word for a POSIX shell: as it is when nothing in it is special, quoted otherwise. */
export function shellQuote(word: string): string {
  if (/^[A-Za-z0-9_@%+=:,./-]+$/.test(word)) return word;
  return `'${word.replace(/'/g, `'\\''`)}'`;
}

/** The flags `invar plan approve` takes itself: all but `--no-start`. */
function cliFlags(flags: Flags): string[] {
  const words: string[] = [];
  if (flags.acceptance === "required") words.push("--acceptance");
  if (flags.acceptance === "skipped") words.push("--no-acceptance");
  if (flags.commit === "none") words.push("--no-commit");
  if (flags.commit === "message") words.push("--commit", shellQuote(flags.message));
  return words;
}

/**
 * `/invar:approve <TICKET>` and the flags. The skill hands its arguments to a
 * shell (`invar plan approve --skill $ARGUMENTS`), so they are quoted for one.
 */
export function skillCommand(ticket: string, flags: Flags): string {
  return ["/invar:approve", shellQuote(ticket), ...cliFlags(flags), ...(flags.noStart ? ["--no-start"] : [])].join(" ");
}

/** The CLI's command, for a terminal without Claude Code: `invar` as found. */
export function cliCommand(binary: string, ticket: string, flags: Flags): string {
  return [shellQuote(binary), "plan", "approve", shellQuote(ticket), ...cliFlags(flags)].join(" ");
}

export interface ClaudeCodeUri {
  scheme: string;
  authority: string;
  path: string;
  /** Already encoded: `prompt=<text, percent-encoded>`. */
  query: string;
}

/**
 * Claude Code's VS Code extension opens a new conversation with `prompt` in
 * its prompt box, not submitted. No `session`: a fresh conversation is enough,
 * since Phase 2 reads everything it needs from disk. The scheme is the
 * editor's own (`vscode.env.uriScheme`), so Cursor and other forks work.
 */
export function claudeCodeUri(uriScheme: string, text: string): ClaudeCodeUri {
  return { scheme: uriScheme, authority: "anthropic.claude-code", path: "/open", query: `prompt=${encodeURIComponent(text)}` };
}

export function uriString(uri: ClaudeCodeUri): string {
  return `${uri.scheme}://${uri.authority}${uri.path}?${uri.query}`;
}

export interface TypingTarget {
  sendText(text: string, shouldExecute?: boolean): void;
}

/**
 * Refuses text with a line break: typed into a terminal or a prompt, the break
 * would submit what comes before it.
 */
export function assertOneLine(text: string): void {
  if (/[\r\n]/.test(text)) throw new Error("A line break would submit the command, so nothing was typed.");
}

/** Types the text into a terminal without pressing Enter. */
export function typeInto(terminal: TypingTarget, text: string): void {
  assertOneLine(text);
  terminal.sendText(text, false);
}

/** Whether a command line, as shell integration saw it, starts Claude Code. */
export function startsClaude(commandLine: string): boolean {
  const first = commandLine.trim().split(/\s+/)[0] ?? "";
  return /(^|[/\\])claude(\.exe|\.cmd)?$/.test(first);
}
