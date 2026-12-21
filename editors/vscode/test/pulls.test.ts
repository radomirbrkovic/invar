import assert from "node:assert/strict";
import { test } from "node:test";
import {
  claudeWith,
  commentsCommand,
  notReviewable,
  parsePullRequest,
  pullRequestLink,
  remoteRepositories,
  reviewCommand,
  wrongRepository,
} from "../src/pulls";

test("a pull request's link gives its number and its repository", () => {
  assert.deepEqual(parsePullRequest("https://github.com/acme/shop/pull/123"), {
    number: 123,
    repository: { host: "github.com", owner: "acme", repo: "shop" },
  });
});

test("anything after the number in the link is ignored", () => {
  for (const link of [
    "https://github.com/acme/shop/pull/123/files",
    "https://github.com/acme/shop/pull/123#discussion_r1",
    "  https://github.com/acme/shop/pull/123?w=1  ",
  ]) {
    const pr = parsePullRequest(link);
    assert.ok(typeof pr !== "string", link);
    assert.equal(pr.number, 123);
  }
});

test("a number or #number is a pull request of this repository", () => {
  assert.deepEqual(parsePullRequest("42"), { number: 42 });
  assert.deepEqual(parsePullRequest("#42"), { number: 42 });
});

test("what is not a pull request says why", () => {
  for (const text of ["", "SHOP-214", "https://github.com/acme/shop/issues/5", "https://github.com/acme/shop", "0", "ftp://x/a/b/pull/1"]) {
    assert.equal(typeof parsePullRequest(text), "string", text);
  }
});

test("the remotes are read from git remote -v, each once", () => {
  const output = [
    "origin\tgit@github.com:acme/shop.git (fetch)",
    "origin\tgit@github.com:acme/shop.git (push)",
    "fork\thttps://github.com/dev/shop (fetch)",
    "old\tssh://git@github.com/acme/legacy.git (fetch)",
    "",
  ].join("\n");
  assert.deepEqual(remoteRepositories(output), [
    { host: "github.com", owner: "acme", repo: "shop" },
    { host: "github.com", owner: "dev", repo: "shop" },
    { host: "github.com", owner: "acme", repo: "legacy" },
  ]);
});

test("a link to another repository than the folder's is refused", () => {
  const remotes = remoteRepositories("origin\tgit@github.com:acme/shop.git (fetch)");
  const here = parsePullRequest("https://github.com/Acme/Shop/pull/7");
  const there = parsePullRequest("https://github.com/acme/other/pull/7");
  assert.ok(typeof here !== "string" && typeof there !== "string");
  assert.equal(wrongRepository(here, remotes), undefined);
  assert.match(wrongRepository(there, remotes) ?? "", /acme\/other.*acme\/shop/);
});

test("without remotes or without a link there is nothing to compare", () => {
  const link = parsePullRequest("https://github.com/acme/other/pull/7");
  assert.ok(typeof link !== "string");
  assert.equal(wrongRepository(link, []), undefined);
  assert.equal(wrongRepository({ number: 7 }, remoteRepositories("origin\tgit@github.com:acme/shop.git (fetch)")), undefined);
});

test("the commands are the skills' own, with the ticket and the number", () => {
  assert.equal(commentsCommand("SHOP-214", { number: 123 }), "/invar:comments SHOP-214 123");
  assert.equal(reviewCommand("SHOP-214"), "/invar:review SHOP-214");
  assert.equal(claudeWith("/invar:review SHOP-214"), "claude '/invar:review SHOP-214'");
});

test("a review of a pull request names it by its link, and of the code here by the ticket alone", () => {
  const pr = parsePullRequest("https://github.com/acme/shop/pull/123/files");
  assert.ok(typeof pr !== "string");
  assert.equal(reviewCommand("SHOP-214", pr), "/invar:review SHOP-214 --pr https://github.com/acme/shop/pull/123");
  assert.equal(reviewCommand("SHOP-214"), "/invar:review SHOP-214");
  assert.equal(reviewCommand("SHOP-214", { number: 123 }), "/invar:review SHOP-214");
  assert.equal(
    pullRequestLink({ host: "github.com", owner: "acme", repo: "shop" }, 7),
    "https://github.com/acme/shop/pull/7",
  );
  assert.equal(
    claudeWith(reviewCommand("SHOP-214", pr)),
    "claude '/invar:review SHOP-214 --pr https://github.com/acme/shop/pull/123'",
  );
});

test("a review needs the pull request's link, on github.com", () => {
  const bare = parsePullRequest("#123");
  assert.ok(typeof bare !== "string");
  assert.match(notReviewable(bare) ?? "", /Paste the pull request's link/);
  const elsewhere = parsePullRequest("https://git.example.org/acme/shop/pull/123");
  assert.ok(typeof elsewhere !== "string");
  assert.equal(notReviewable(elsewhere), "Only a pull request on github.com can be reviewed.");
  const link = parsePullRequest("https://github.com/acme/shop/pull/123");
  assert.ok(typeof link !== "string");
  assert.equal(notReviewable(link), undefined);
});

test("a review of a pull request in another repository names the review's skill", () => {
  const pr = parsePullRequest("https://github.com/acme/other/pull/1");
  assert.ok(typeof pr !== "string");
  const remotes = remoteRepositories("origin\tgit@github.com:acme/shop.git (fetch)\n");
  assert.match(wrongRepository(pr, remotes, "/invar:review") ?? "", /^The pull request is in acme\/other.*\/invar:review reads/);
  assert.match(wrongRepository(pr, remotes) ?? "", /\/invar:comments reads/);
});
