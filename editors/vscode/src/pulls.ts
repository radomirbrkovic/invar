// What the Comments and Review buttons put in front of the developer:
// `/invar:comments <TICKET> <NUMBER>` and `/invar:review <TICKET> [--pr <link>]`,
// typed and never sent. `/invar:comments` takes a pull request's number, not
// its link, and reads the pull request from the folder's own repository, so a
// link is reduced to its number; `/invar:review --pr` takes the link. Both are
// checked against the folder's remotes. Nothing here uses `vscode`, so that it
// can be tested.

import { shellQuote } from "./approve";

export interface Repository {
  host: string;
  owner: string;
  repo: string;
}

export interface PullRequest {
  number: number;
  /** Absent when only a number was given. */
  repository?: Repository;
}

/**
 * A pull request from what the developer pasted: its link
 * (`https://github.com/<owner>/<repo>/pull/<N>`, with anything after the
 * number), `#N` or `N`. A string says why it is not one.
 */
export function parsePullRequest(text: string): PullRequest | string {
  const t = text.trim();
  const bare = /^#?(\d+)$/.exec(t);
  if (bare !== null) return checked(bare[1]) ?? { number: Number(bare[1]) };
  let url: URL;
  try {
    url = new URL(t);
  } catch {
    return "Paste the pull request's link, such as https://github.com/acme/shop/pull/123, or its number.";
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") return "The link must be an https link to the pull request.";
  const parts = url.pathname.split("/").filter((p) => p !== "");
  if (parts.length < 4 || parts[2] !== "pull" || !/^\d+$/.test(parts[3])) {
    return "That is not a link to a pull request: it should end in /pull/<number>.";
  }
  const error = checked(parts[3]);
  if (error !== undefined) return error;
  return {
    number: Number(parts[3]),
    repository: { host: url.hostname.toLowerCase(), owner: parts[0], repo: parts[1] },
  };
}

function checked(digits: string): string | undefined {
  const n = Number(digits);
  return Number.isSafeInteger(n) && n > 0 ? undefined : "A pull request's number is a whole number above 0.";
}

/** The repositories `git remote -v` names, each once: GitHub-style https, ssh and scp-like URLs. */
export function remoteRepositories(remoteOutput: string): Repository[] {
  const found = new Map<string, Repository>();
  for (const line of remoteOutput.split(/\r?\n/)) {
    const url = line.split(/\s+/)[1];
    if (url === undefined) continue;
    const repo = repositoryOf(url);
    if (repo !== undefined) found.set(key(repo), repo);
  }
  return [...found.values()];
}

function repositoryOf(url: string): Repository | undefined {
  // scp-like: git@github.com:owner/repo.git
  const scp = /^(?:[^@/\s]+@)?([^:/\s]+):([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?$/.exec(url);
  if (scp !== null && !url.includes("://")) return { host: scp[1].toLowerCase(), owner: scp[2], repo: scp[3] };
  try {
    const u = new URL(url);
    const parts = u.pathname.split("/").filter((p) => p !== "");
    if (parts.length < 2) return undefined;
    return { host: u.hostname.toLowerCase(), owner: parts[0], repo: parts[1].replace(/\.git$/, "") };
  } catch {
    return undefined;
  }
}

function key(r: Repository): string {
  return `${r.host}/${r.owner}/${r.repo}`.toLowerCase();
}

/**
 * Why the pull request cannot be read from this folder, or undefined when it
 * can: its link names a repository none of the folder's remotes are. With no
 * remotes known, or no link, there is nothing to compare, and the skill says.
 */
export function wrongRepository(
  pr: PullRequest,
  remotes: readonly Repository[],
  skill = "/invar:comments",
): string | undefined {
  if (pr.repository === undefined || remotes.length === 0) return undefined;
  const wanted = key(pr.repository);
  if (remotes.some((r) => key(r) === wanted)) return undefined;
  const names = remotes.map((r) => `${r.owner}/${r.repo}`).join(", ");
  return (
    `The pull request is in ${pr.repository.owner}/${pr.repository.repo}, but this folder's remotes are ${names}. ` +
    `${skill} reads the pull request from this folder's repository: open that repository's folder.`
  );
}

export function commentsCommand(ticket: string, pr: PullRequest): string {
  return ["/invar:comments", shellQuote(ticket), String(pr.number)].join(" ");
}

/**
 * `/invar:review <TICKET>`, of the code here; with a pull request,
 * `/invar:review <TICKET> --pr <link>`, of that pull request at its head.
 */
export function reviewCommand(ticket: string, pr?: PullRequest): string {
  const words = ["/invar:review", shellQuote(ticket)];
  if (pr?.repository !== undefined) words.push("--pr", pullRequestLink(pr.repository, pr.number));
  return words.join(" ");
}

/** The link `/invar:review --pr` takes: always `https://github.com/<owner>/<repo>/pull/<N>`. */
export function pullRequestLink(repository: Repository, number: number): string {
  return `https://github.com/${repository.owner}/${repository.repo}/pull/${number}`;
}

/**
 * Why `/invar:review --pr` cannot take this pull request, or undefined when it can:
 * it needs the link, not the number alone, and reads GitHub only.
 */
export function notReviewable(pr: PullRequest): string | undefined {
  if (pr.repository === undefined) {
    return "Paste the pull request's link, such as https://github.com/acme/shop/pull/123: the review fetches it from its repository.";
  }
  if (pr.repository.host !== "github.com") return "Only a pull request on github.com can be reviewed.";
  return undefined;
}

/** For a terminal without Claude Code running: start it with the command as its prompt. */
export function claudeWith(prompt: string): string {
  return ["claude", shellQuote(prompt)].join(" ");
}
