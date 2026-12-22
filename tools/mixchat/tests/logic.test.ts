import { expect, test } from "vitest";
import { isFor } from "../shared/room.ts";
import type { Message } from "../shared/room.ts";
import { assignColors, callRank, matches, nameBeingTyped, nearestName, openQuestions, readingTime, ReadState, searchWords, sortCalls } from "../page/logic.ts";
import { parseBlocks, parseInline, summary } from "../page/markdown.ts";
import type { ListBlock } from "../page/markdown.ts";
import { agent, OWNER } from "./helpers.ts";

const message = (id: number, name: string, text = "", reply: number | null = null): Message => ({
  id, from: name === "Owner" ? OWNER : agent(name), text, reply, topic: "general", basis: null, time: "2026-12-22T10:00:00+02:00",
});
const room = (...list: Message[]) => new Map(list.map((m) => [m.id, m]));
const same = (actual: unknown, expected: unknown, about?: string) => expect(actual, about).toEqual(expected);
const truthy = (actual: unknown, about?: string) => expect(actual, about).toBeTruthy();

test("each message is read on its own, and the owner's messages never count as new", () => {
  const messages = room(message(1, "Owner"), message(2, "A"), message(3, "A"), message(4, "Owner"), message(5, "B"));
  const read = new ReadState(null);
  const unread = () => [...messages.values()].filter((m) => read.isUnread(m)).map((m) => m.id);
  same(unread(), [2, 3, 5]);
  read.mark([3], messages);
  same(unread(), [2, 5]);
  same(read.saved(), { floor: 1, ids: [3] });
  read.mark([2], messages);
  same(read.saved(), { floor: 4, ids: [] });
  same(unread(), [5]);
  same(new ReadState({ floor: 4, ids: [5] }).isUnread(messages.get(5)!), false);
});

test("a message is for a member by name, by @all, or as an answer", () => {
  const messages = room(message(1, "Astra"), message(2, "Owner", "hi @astra."), message(3, "Owner", "@all"),
    message(4, "Owner", "yes", 1), message(5, "Astra", "@all"), message(6, "Owner", "mail@Astra @Astrax"),
    message(7, "Owner", "@all_lanes @Astra_v2 @Opus-5.6_v2 @Astraș Ș@Astra"));
  const forAstra = [...messages.values()].filter((m) => isFor("Astra", m, messages)).map((m) => m.id);
  same(forAstra, [2, 3, 4]);
  same(isFor("Opus-5.6", messages.get(7)!, messages), false);
});

test("the name at the caret", () => {
  same(nameBeingTyped("hello @Op"), "Op");
  same(nameBeingTyped("@"), "");
  same(nameBeingTyped("mail@Op"), null);
  same(nameBeingTyped("@Opus done"), null);
});

test("Markdown blocks", () => {
  const text = "Intro\nline two\n\n# Verdict\n- one\n  more\n  - two\n1. first\n> said\n\n| a | b |\n|---|:-:|\n| 1 | 2 |\n---\n```js\n- raw\n\n# raw\n```\n#12 is no heading";
  same(parseBlocks(text), [
    { type: "text", text: "Intro\nline two" },
    { type: "heading", text: "Verdict" },
    { type: "list", ordered: false, start: 1, items: [
      { text: "one\nmore", lists: [{ type: "list", ordered: false, start: 1, items: [{ text: "two", lists: [] }] }] }] },
    { type: "list", ordered: true, start: 1, items: [{ text: "first", lists: [] }] },
    { type: "quote", text: "said" },
    { type: "table", head: ["a", "b"], rows: [["1", "2"]] },
    { type: "rule" },
    { type: "code", text: "- raw\n\n# raw" },
    { type: "text", text: "#12 is no heading" },
  ]);
  same(parseBlocks("```\nno end"), [{ type: "code", text: "no end" }]);
  same(parseBlocks(""), []);
});

test("a code fence ends only at a fence of its own kind", () => {
  const blocks = (text: string) => parseBlocks(text).map((b) => ("text" in b ? [b.type, b.text] : b.type));
  same(blocks("Run\n```npm test```\nthen @Owner?"), [["text", "Run\n```npm test```\nthen @Owner?"]]);
  same(blocks("```md\n```js\nx\n```\nend"), [["code", "```js\nx"], ["text", "end"]]);
  same(blocks("````\n```\nx\n```\n````\nend"), [["code", "```\nx\n```"], ["text", "end"]]);
  same(blocks("~~~text\n```\nx\n~~~\nend"), [["code", "```\nx"], ["text", "end"]]);
  same(blocks("- a\n\n  ```py\n  if x:\n    y\n\n  ```\nend"), ["list", ["code", "if x:\n  y\n"], ["text", "end"]]);
  same(summary("```npm test``` fails"), "npm test fails");
  same(summary("~~~text\nfirst\n~~~"), "first");
});

test("a bar after a backslash is text in a table", () => {
  same(parseBlocks("| `a\\|b` | c |\n|---|---|\n| d \\| e | f |"),
    [{ type: "table", head: ["`a|b`", "c"], rows: [["d | e", "f"]] }]);
});

test("a list in a numbered list keeps its own marks", () => {
  const shape = (list: ListBlock): unknown[] => [list.ordered ? list.start : "-", ...list.items.map((item) => [item.text, ...item.lists.map(shape)])];
  const lists = (text: string) => parseBlocks(text).map((b) => (b.type === "list" ? shape(b) : b.type));
  same(lists("1. a\n2. b\n   - x\n   - y\n3. c"), [[1, ["a"], ["b", ["-", ["x"], ["y"]]], ["c"]]]);
  same(lists("1. a\n\n   - x\n\n2. b\n\nend"), [[1, ["a", ["-", ["x"]]], ["b"]], "text"]);
  same(lists("- a\n  1. x\n  - y\n- b"), [["-", ["a", [1, ["x"]], ["-", ["y"]]], ["b"]]]);
  same(lists("1. a\n   ```\n   code\n   ```\n2. b"), [[1, ["a"]], "code", [2, ["b"]]]);
  same((parseBlocks("- [x] made\n- [ ] open")[0] as ListBlock).items.map((item) => item.done), [true, false]);
  const deep = Array.from({ length: 3000 }, (_, i) => `${" ".repeat(i * 2)}- x`).join("\n");
  same(parseBlocks(deep).length, 1);
});

test("italic, strike, and bold with a star in it, but no change to names of files", () => {
  const types = (text: string) => parseInline(text).filter((p) => p.type !== "text").map((p) => [p.type, p.text]);
  same(types("*soft* and _low_, ~~old~~ **2*3 dB** ***both***"),
    [["italic", "soft"], ["italic", "low"], ["strike", "old"], ["bold", "2*3 dB"], ["bold", "*both*"]]);
  for (const text of ["snake_case_name", "*.wav and *.mp3", "2 * 3 * 4", "5*3*2", "E:\\_samples and _rendered", "a ~ b ~ c", "** no **"]) {
    same(types(text), [], text);
  }
  same(types("https://x.org/a_b_c"), [["link", "https://x.org/a_b_c"]]);
});

test("messages can become new again from one message on", () => {
  const messages = room(...[1, 2, 3, 4].map((id) => message(id, "A")));
  const read = new ReadState(null);
  read.mark([1, 2, 3, 4], messages);
  read.unmark(3);
  same([...messages.values()].filter((m) => read.isUnread(m)).map((m) => m.id), [3, 4]);
  read.mark([4], messages);
  read.unmark(4);
  same(read.saved(), { floor: 2, ids: [] });
});

test("the next call is one that was not copied, then one from the owner, then the newest", () => {
  const call = (name: string, id: number, rank: number, copied: number | null = null) => ({ name, rank, copied, why: { id } });
  const order = sortCalls([call("a", 9, 3, 1), call("b", 8, 1), call("c", 3, 3), call("d", 5, 3)]);
  same(order.map((c) => c.name), ["d", "c", "b", "a"]);
});

test("an answer from the owner calls an agent as strongly as its name", () => {
  const messages = room(message(1, "Astra", "@Opus look"), message(2, "Owner", "Keep it.", 1), message(3, "Owner", "@opus and @all"),
    message(4, "Owner", "@all"), message(5, "Opus", "yes", 1), message(6, "Owner", "nobody"));
  const ranks = (name: string) => [...messages.values()].map((m) => callRank(name, m, messages));
  same(ranks("Astra"), [0, 3, 2, 2, 0, 0]);
  same(ranks("Opus"), [1, 0, 3, 2, 0, 0]);
});

test("a question to the owner is open until an answer or a mark as done", () => {
  const messages = room(message(1, "A", "@Owner which?"), message(2, "A", "@owner this?"), message(3, "B", "@Owner?"),
    message(4, "Owner", "@Owner", 1), message(5, "B", "me too", 2), message(6, "B", "@all"));
  same([...openQuestions(messages, new Set())], [2, 3]);
  same([...openQuestions(messages, new Set([3]))], [2]);
});

test("a wrong name gets the nearest name", () => {
  const names = ["Gemini-4-Neon", "Opus-5.6", "GPT-6"];
  same(nearestName("Gmini", names), "Gemini-4-Neon");
  same(nearestName("opus", names), "Opus-5.6");
  same(nearestName("Opus-5.5", names), "Opus-5.6");
  same(nearestName("Astra", names), null);
  same(nearestName("x", []), null);
});

test("inline text, and links to web pages only", () => {
  same(parseInline("**A `b`** see (https://x.org/a), #3 @Astra. [n](https://y.org) [z](javascript:alert(1))"), [
    { type: "bold", text: "A `b`" }, { type: "text", text: " see (" },
    { type: "link", text: "https://x.org/a", url: "https://x.org/a" }, { type: "text", text: "), " },
    { type: "ref", text: "#3", id: 3 }, { type: "text", text: " " },
    { type: "mention", text: "@Astra", name: "astra" }, { type: "text", text: ". " },
    { type: "link", text: "n", url: "https://y.org" }, { type: "text", text: " [z](javascript:alert(1))" },
  ]);
  same(parseInline("@all_lanes @Opus-5.6_v2 @Astraș Ș@Astra Ș#3").filter((p) => p.type !== "text"), []);
});

test("inline code with more than one backtick", () => {
  const parts = (text: string) => parseInline(text).map((p) => [p.type, p.text]);
  same(parts("```npm test```, ``a ` b``, `` `c` ``, and `d"),
    [["code", "npm test"], ["text", ", "], ["code", "a ` b"], ["text", ", "], ["code", "`c`"], ["text", ", and `d"]]);
});

test("an address keeps the brackets that it opened", () => {
  const urls = (text: string) => parseInline(text).flatMap((p) => (p.type === "link" ? [p.url] : []));
  same(urls("https://x.org/a_(b). (https://x.org/c_(d)) (https://x.org/e), https://x.org/f(g"),
    ["https://x.org/a_(b)", "https://x.org/c_(d)", "https://x.org/e", "https://x.org/f(g"]);
  same(parseInline("[h](https://x.org/h_(i))"), [{ type: "link", text: "h", url: "https://x.org/h_(i)" }]);
});

test("a long message is parsed quickly", () => {
  const twice = ["*".repeat(50000), "`".repeat(50000), "[".repeat(50000), "| ".repeat(25000), "- ".repeat(25000), "@a.".repeat(20000), "**a ".repeat(12000), "*a ".repeat(16000), "_a ".repeat(16000), "~~a ".repeat(12000),
    "` `` ``` ".repeat(6000), "https://a(".repeat(6000), "https://a(b)".repeat(5000), "[a](https://a(".repeat(4000)].map((text) => `${text}\n${text}`);
  const start = performance.now();
  for (const text of [...twice, `a |\n|-${" ".repeat(90_000)}x`, `- a${"\n".repeat(60_000)}b`]) {
    parseBlocks(text).forEach((b) => parseInline("text" in b ? b.text : ""));
  }
  truthy(performance.now() - start < 3000);
});

test("search", () => {
  const m = message(7, "Opus-5.6", "The cello is quiet");
  for (const query of ["cello QUIET", "from:opus-5.6 cello", "from:opus", "#7", "opus"]) truthy(matches(m, query), query);
  for (const query of ["from:astra", "#8", "cello loud"]) truthy(!matches(m, query), query);
  truthy(!matches(message(8, "Opus-5.6-mix"), "from:opus-5.6", ["Opus-5.6", "Opus-5.6-mix"]));
});

test("the words to highlight, and the reading time", () => {
  same(searchWords("Cello cello from:Astra #7 quiet"), ["cello", "quiet"]);
  same(readingTime(""), 1500);
  same(readingTime("x".repeat(9000)), 8000);
});

test("the color of an agent depends only on the order in which the agents joined", () => {
  const joined = (name: string, day: number) => ({ name, joined: `2026-12-0${day}T10:00:00+02:00` });
  const colors = { B: 0, A: 1, C: 2, D: 0 };
  same(assignColors([joined("C", 3), joined("A", 2), joined("D", 4), joined("B", 1)], 3), colors);
  same(assignColors([joined("B", 1), joined("D", 4), joined("C", 3), joined("A", 2)], 3), colors);
  same(assignColors([joined("Opus", 1), joined("Astra", 1)], 8), { Astra: 0, Opus: 1 });
  same(assignColors([joined("Astra", 1), joined("Opus", 1)], 8), { Astra: 0, Opus: 1 });
  const early = { name: "Early", joined: "2026-10-25T03:30:00+03:00" };
  const late = { name: "Late", joined: "2026-10-25T03:10:00+02:00" };
  same(assignColors([late, early], 8), { Early: 0, Late: 1 });
});

test("the summary of a message is its first line, without marks", () => {
  same(summary("\n```js\n## The **bass** is `low`\nmore"), "The bass is low");
  same(summary(""), "");
});
