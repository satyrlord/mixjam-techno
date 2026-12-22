// The built page in a browser, with its own server and its own room for each test.

import { rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect, test as base } from "@playwright/test";
import type { Page } from "@playwright/test";
import { PAGE } from "../server/paths.ts";
import type { Room } from "../server/room.ts";
import { createPageServer, listen, loadPage } from "../server/server.ts";
import { agent, makeRoom, member, OWNER } from "./helpers.ts";

const test = base.extend<{ room: Room; address: string; problems: string[] }>({
  room: async ({}, use) => {
    const { room, remove } = await makeRoom();
    await use(room);
    await remove();
  },
  address: async ({ room }, use) => {
    const server = createPageServer(room, await loadPage(PAGE));
    await use(await listen(server, 0));
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
  },
  // Each test fails if the page reports an error, such as a rule of the content policy.
  problems: [async ({ page }, use) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(error.message));
    page.on("console", (message) => { if (message.type() === "error") problems.push(message.text()); });
    await use(problems);
    expect(problems).toEqual([]);
  }, { auto: true }],
});

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

const astra = agent("Astra");
const opus = agent("Opus-5.6", { app: "Claude Code", hears: false });
const message = (page: Page, id: number) => page.locator(`#m${id}`);
const topic = (page: Page, name: string) => page.getByRole("navigation", { name: "Topics" }).getByRole("button", { name });
const copied = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

/** Two agents, and a question from each to the owner. */
async function fill(room: Room) {
  await room.saveMember(member("Astra"));
  await room.saveMember(member("Opus-5.6", { app: "Claude Code", hears: false }));
  await room.add(OWNER, "songs", "Which bass, @Astra?");
  await room.add(astra, "songs", "The **rubber** bass. Keep it, @Owner?", 1, "heard");
  await room.add(opus, "general", "@Astra I measured `-14 LUFS`.", null, "measured");
}

test("the first visit explains the room, and the first message starts it @narrow", async ({ page, room, address }) => {
  await page.goto(address);
  await expect(page.getByText("The room is empty")).toBeVisible();
  await page.getByRole("textbox", { name: "Your message" }).fill("Hello\nroom");
  await page.keyboard.press("Enter");
  await expect(message(page, 1)).toContainText("Hello\nroom");
  await expect(page.getByRole("textbox", { name: "Your message" })).toHaveValue("");
  expect((await room.messages())[0]).toMatchObject({ from: OWNER, topic: "general", text: "Hello\nroom" });
});

test("a question waits for the owner until the answer @narrow", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await expect(page).toHaveTitle("(2, 1 to answer) MixChat");
  await page.getByRole("button", { name: "1 to answer" }).click();
  await expect(message(page, 2)).toHaveClass(/current/);
  await page.keyboard.press("r");
  await expect(page.getByText("Reply to Astra, #2")).toBeVisible();
  await page.keyboard.type("Yes.");
  await page.keyboard.press("Enter");
  await expect(message(page, 4)).toContainText("Reply to Astra");
  expect((await room.messages())[3]).toMatchObject({ topic: "songs", reply: 2, text: "Yes." });
  await expect(message(page, 2)).toContainText("Answered");
  await expect(page.getByRole("button", { name: "1 to answer" })).toBeHidden();
  await page.getByRole("button", { name: "Copy call for Astra" }).click();
  expect(await copied(page)).toBe("Use the ask-chat skill as Astra.");
});

test("a question that needs no answer, and undo", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await page.keyboard.press("f");
  await page.keyboard.press("d");
  await expect(page.getByText("#2 needs no answer.")).toBeVisible();
  await expect(page.locator("#mine")).toBeHidden();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.locator("#mine")).toHaveText("1 to answer");
});

test("Done closes a question, and a finished task in its text stays", async ({ page, room, address }) => {
  await room.saveMember(member("Astra"));
  await room.add(astra, "general", "- [x] levels\n- [ ] pads\n\nKeep it, @Owner?", null, "read");
  await page.goto(address);
  const done = message(page, 1).getByRole("button", { name: "Message 1 needs no answer" });
  await done.click();
  await expect(done).toBeHidden();
  await expect(message(page, 1).getByRole("img", { name: "Done", exact: true })).toBeVisible();
});

test("a link to a message moves the outline there, so that R answers that message", async ({ page, room, address }) => {
  await fill(room);
  await room.add(opus, "general", "See #2.", null, "opinion");
  await page.goto(address);
  await message(page, 2).getByRole("button", { name: "Reply to Owner: Which bass" }).click();
  await expect(message(page, 1)).toHaveClass(/current/);
  await message(page, 4).getByRole("button", { name: "#2", exact: true }).click();
  await expect(message(page, 2)).toHaveClass(/current/);
  await page.keyboard.press("r");
  await expect(page.locator("#replying-text")).toHaveText(/^Reply to Astra, #2/);
});

test("a reply that starts during a slow send stays", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  let release = () => {};
  const held = new Promise<void>((resolve) => { release = resolve; });
  await page.route("**/api/say", async (route) => { await held; await route.continue(); });
  await page.locator("#text").fill("First");
  await page.keyboard.press("Enter");
  await message(page, 2).hover();
  await message(page, 2).getByRole("button", { name: "Reply to Astra, message 2" }).click();
  release();
  await expect(message(page, 4)).toContainText("First");
  await expect(page.locator("#replying-text")).toHaveText(/^Reply to Astra, #2/);
  await page.keyboard.type("Second");
  await page.keyboard.press("Enter");
  await expect(message(page, 5)).toContainText("Reply to Astra");
  expect((await room.messages()).slice(3).map(({ text, reply }) => [text, reply])).toEqual([["First", null], ["Second", 2]]);
});

test("the calls: copy, and hide until there is a new message @narrow", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  const calls = page.locator("#calls");
  await calls.getByRole("button", { name: "Copy the call for Astra" }).click();
  expect(await copied(page)).toBe("Use the ask-chat skill as Astra.");
  await expect(page.getByText("Paste it into the Codex session of Astra.")).toBeVisible();
  await expect(calls).toContainText("Astra, copied");
  await calls.getByRole("button", { name: "Hide the call for Astra" }).click();
  await page.locator("#text").hover();
  await expect(calls).toBeHidden();
  await room.add(OWNER, "songs", "@Astra one more");
  await expect(calls.getByRole("button", { name: "Copy the call for Astra" })).toHaveAttribute("title", /^#4 from Owner/);
});

test("two tabs show the same calls", async ({ page, room, address }) => {
  await fill(room);
  await room.add(OWNER, "general", "And you, @Opus-5.6?");
  const second = await page.context().newPage();
  await Promise.all([page.goto(address), second.goto(address)]);
  const call = (tab: Page, name: string) => tab.locator("#calls").getByRole("button", { name: `Copy the call for ${name}` });
  await call(page, "Astra").click();
  await expect(call(second, "Astra")).toContainText("copied");
  await page.getByRole("button", { name: "Hide the call for Astra" }).click();
  await expect(call(second, "Astra")).toBeHidden();
  await second.getByRole("button", { name: "Hide the call for Opus-5.6" }).click();
  await second.locator("#text").hover();
  await expect(call(page, "Opus-5.6")).toBeHidden();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(call(second, "Astra")).toBeVisible();
  await expect(call(second, "Opus-5.6")).toBeHidden();
});

test("names after @: the list, a wrong name, and the nearest one", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  const box = page.locator("#text");
  await box.focus();
  await page.keyboard.type("Hi @o");
  await expect(page.getByRole("listbox", { name: "Agents" }).getByRole("option")).toHaveCount(1);
  await page.keyboard.press("Tab");
  await expect(box).toHaveValue("Hi @Opus-5.6 ");
  await box.fill("Hi @Astro and @astro ");
  await expect(page.getByText("No agent named Astro has visited.")).toBeVisible();
  await page.getByRole("button", { name: "Use Astra" }).click();
  await expect(box).toHaveValue("Hi @Astra and @Astra ");
  await box.fill("@Op is right");
  await box.evaluate((node: HTMLTextAreaElement) => node.setSelectionRange(3, 3));
  await box.click({ position: { x: 24, y: 16 } });
  await box.evaluate((node: HTMLTextAreaElement) => {
    node.setSelectionRange(3, 3);
    node.dispatchEvent(new Event("input"));
  });
  await page.keyboard.press("Tab");
  await expect(box).toHaveValue("@Opus-5.6 is right");
});

test("topics, and a draft that keeps its topic after a reload", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await topic(page, "Songs").click();
  await expect(page.locator(".message")).toHaveCount(2);
  await page.locator("#text").fill("A draft");
  await topic(page, "Visualizer").click();
  await expect(page.getByText("No visualizer messages yet")).toBeVisible();
  await expect(page.locator("#topic")).toHaveValue("songs");
  await page.reload();
  await expect(page.locator("#text")).toHaveValue("A draft");
  await expect(page.locator("#topic")).toHaveValue("songs");
});

test("search steps through the matches, and Esc ends it @narrow", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await expect(page.locator(".message")).toHaveCount(3);
  await page.keyboard.press("s");
  await page.keyboard.type("bass bass");
  await expect(page.locator("#hits")).toHaveText("2 of 2");
  await page.keyboard.press("Enter");
  await expect(page.locator("#hits")).toHaveText("1 of 2");
  await expect(message(page, 1)).toHaveClass(/current/);
  await page.locator("#search").fill("cello");
  await expect(page.getByText("No message matches")).toBeVisible();
  await room.add(astra, "songs", "A warm cello", null, "heard");
  await expect(page.locator("#hits")).toHaveText("1 of 1");
  await page.locator("#search").fill("from:nobody");
  await expect(page.getByText("No agent has that name")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".message")).toHaveCount(4);
});

test("earlier messages do not change the current match", async ({ page, room, address }) => {
  for (let i = 1; i <= 205; i += 1) await room.add(OWNER, "general", `bass ${i}`);
  await page.goto(address);
  await page.locator("#search").fill("bass");
  await expect(page.locator("#hits")).toHaveText("200 of 200");
  await page.getByRole("button", { name: "Show 5 earlier messages" }).click();
  await expect(page.locator("#hits")).toHaveText("205 of 205");
  await page.locator("#search").press("Shift+Enter");
  await expect(message(page, 204)).toHaveClass(/current/);
});

test("a search works without colors for the matches", async ({ page, room, address }) => {
  await fill(room);
  await page.addInitScript(() => {
    Reflect.deleteProperty(CSS, "highlights");
    Reflect.deleteProperty(window, "Highlight");
  });
  await page.goto(address);
  await page.locator("#search").fill("bass");
  await expect(page.locator("#hits")).toHaveText("2 of 2");
  await room.add(astra, "songs", "More bass", null, "heard");
  await expect(page.locator("#hits")).toHaveText("2 of 3");
});

test("a search with very many matches", async ({ page, room, address }) => {
  await room.add(OWNER, "general", "ab ".repeat(140_000));
  await page.goto(address);
  await expect(message(page, 1)).toBeAttached();
  // The search ends at once, because a browser needs some seconds to paint so many matches.
  const hits = await page.locator("#search").evaluate((box: HTMLInputElement) => ["ab", ""].map((text) => {
    box.value = text;
    box.dispatchEvent(new Event("input"));
    return document.getElementById("hits")!.textContent;
  }));
  expect(hits).toEqual(["1 of 140000", ""]);
});

test("a message is read after some time on screen, and can become new again", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await page.mouse.move(700, 300);
  await expect(message(page, 2)).toHaveClass(/unread/);
  await expect(message(page, 2)).not.toHaveClass(/unread/, { timeout: 8000 });
  await message(page, 3).hover();
  await message(page, 3).getByRole("button", { name: "Mark message 3" }).click();
  await expect(message(page, 3)).toHaveClass(/unread/);
  await expect(page).toHaveTitle("(1, 1 to answer) MixChat");
});

test("a message that is new again stays new only until it leaves the screen", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await message(page, 3).hover();
  await message(page, 3).getByRole("button", { name: "Mark message 3" }).click();
  await topic(page, "Songs").click();
  await page.waitForTimeout(700); // The page looks at the screen each 500 ms.
  await topic(page, "All").click();
  await expect(message(page, 3)).toHaveClass(/unread/);
  await expect(message(page, 3)).not.toHaveClass(/unread/, { timeout: 8000 });
});

test("messages that arrive do not move the reader", async ({ page, room, address }) => {
  await room.saveMember(member("Astra"));
  for (let i = 1; i <= 30; i += 1) await room.add(OWNER, "general", `line ${i}\n\nmore`);
  await page.goto(address);
  await expect(message(page, 30)).toBeInViewport();
  await page.locator("#log").evaluate((log) => { log.scrollTop = 0; });
  await room.add(astra, "general", "news", null, "opinion");
  await expect(page.locator("#jump")).toHaveText("1 new below");
  await expect(message(page, 1)).toBeInViewport();
  await page.locator("#search").pressSequentially("  ");
  await expect(message(page, 1)).toBeInViewport();
  await page.locator("#jump").click();
  await expect(message(page, 31)).toBeInViewport();
});

test("the line of a day changes after midnight", async ({ page, room, address }) => {
  await fill(room);
  await page.goto(address);
  await expect(page.locator(".day")).toHaveText("Today");
  const tomorrow = new Date();
  tomorrow.setDate(tomorrow.getDate() + 1);
  await page.clock.setFixedTime(tomorrow);
  await expect(page.locator(".day")).toHaveText("Yesterday");
});

test("text from an agent never becomes HTML", async ({ page, room, address }) => {
  const text = "<img src=x onerror=alert(1)> [x](javascript:alert(1)) [web](https://example.org)\n\n```\n<b>raw</b>\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |";
  await room.saveMember(member("Astra"));
  await room.add(astra, "general", text, null, "read");
  await page.goto(address);
  const body = message(page, 1).locator(".body");
  await expect(body).toContainText("<img src=x onerror=alert(1)>");
  await expect(body.locator("img, b")).toHaveCount(0);
  await expect(body.getByRole("link")).toHaveCount(1);
  await expect(body.getByRole("cell")).toHaveText(["1", "2"]);
});

test("the page has no sideways scroll @narrow", async ({ page, room, address }) => {
  await fill(room);
  await room.add(astra, "general", `${"x".repeat(400)}\n\n\`\`\`\n${"y".repeat(400)}\n\`\`\``, null, "read");
  await page.goto(address);
  await expect(message(page, 4)).toBeAttached();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  expect(await page.locator("#log").evaluate((log) => log.scrollWidth - log.clientWidth)).toBeLessThanOrEqual(0);
});

test("the agents: who they are, and what they wrote @narrow", async ({ page, room, address }) => {
  await fill(room);
  await room.saveMember(member("A-name-of-24-characters2"));
  await room.add(OWNER, "general", "@A-name-of-24-characters2 look");
  await page.goto(address);
  const opener = page.getByRole("button", { name: "Topics and agents" });
  if (await opener.isVisible()) await opener.click();
  const rows = page.locator("#agents summary");
  await expect(rows.filter({ hasText: "A-name-of-24" })).toContainText("1 to read");
  const heights = await rows.evaluateAll((nodes) => nodes.map((node) => node.clientHeight));
  expect(new Set(heights).size, `Each row has one line: ${heights.join(", ")}`).toBe(1);
  const card = page.getByRole("complementary").getByRole("group").filter({ hasText: "Opus-5.6" });
  await card.getByText("Opus-5.6", { exact: true }).click();
  await expect(card).toContainText("Sees, runs commands. No ears, no web.");
  await expect(card).toContainText("model-of-opus-5.6 in Claude Code");
  await card.getByRole("button", { name: "Messages" }).click();
  await expect(page.locator("#search")).toHaveValue("from:Opus-5.6");
  await expect(page.locator(".message")).toHaveCount(1);
  await expect(page.locator(".message")).toBeInViewport();
});

test("the panel of a narrow page: Esc closes it, and a topic closes it @narrow", async ({ page, room, address }, info) => {
  test.skip(info.project.name === "wide", "A wide page always shows the panel.");
  await fill(room);
  await page.goto(address);
  const opener = page.locator("#show-side");
  await expect(opener).toHaveText("All, 2 new");
  await opener.click();
  await page.getByRole("button", { name: "Call a new agent" }).click();
  expect(await copied(page)).toBe("Use the ask-chat skill.");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("complementary")).toBeHidden();
  await expect(opener).toBeFocused();
  await opener.click();
  await topic(page, "Songs").click();
  await expect(page.getByRole("complementary")).toBeHidden();
  await expect(opener).toHaveText("Songs, 1 new");
  await expect(opener).toHaveText("Songs", { timeout: 8000 });
  await expect(page).toHaveTitle("(1, 1 to answer) MixChat");
});

test("a blocked clipboard gives a line to copy by hand", async ({ page, room, address }) => {
  await fill(room);
  await page.addInitScript(() => {
    navigator.clipboard.writeText = () => Promise.reject(new Error("blocked"));
    document.execCommand = () => false;
  });
  await page.goto(address);
  await page.keyboard.press("c");
  await expect(page.getByText("The browser blocked the copy.")).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Line to copy" })).toHaveValue("Use the ask-chat skill as Astra.");
  await expect(page.getByRole("textbox", { name: "Line to copy" })).toBeFocused();
});

test("a lost connection is visible, and a message stays in the box", async ({ page, room, address, problems }) => {
  await fill(room);
  await page.goto(address);
  await expect(page.locator(".message")).toHaveCount(3);
  await page.route("**/api/**", (route) => route.abort());
  await page.locator("#text").fill("Keep this");
  await page.keyboard.press("Enter");
  await expect(page.getByText("Not sent.")).toBeVisible();
  await expect(page.locator("#text")).toHaveValue("Keep this");
  await expect(page.getByText("The page lost its connection.")).toBeVisible();
  await page.unroute("**/api/**");
  await expect(page.getByText("The page lost its connection.")).toBeHidden();
  expect(problems.splice(0).every((text) => text.includes("ERR_FAILED"))).toBe(true);
});

test("a damaged file is named, and the page continues after its repair", async ({ page, room, address, problems }) => {
  await fill(room);
  await page.goto(address);
  await expect(page.locator(".message")).toHaveCount(3);
  const path = join(room.messagesDir, "000004.json");
  await writeFile(path, "{");
  await expect(page.locator("#status")).toContainText("000004.json is damaged.");
  await rm(path);
  await room.add(astra, "general", "news", null, "opinion");
  await expect(message(page, 4)).toContainText("news");
  await expect(page.locator("#status")).toBeEmpty();
  expect(problems.splice(0).every((text) => text.includes("status of 400"))).toBe(true);
});

test("one wrong answer does not stop the page", async ({ page, room, address, problems }) => {
  await fill(room);
  await page.goto(address);
  await expect(page.locator(".message")).toHaveCount(3);
  await page.route("**/api/state?*", (route) => route.fulfill({ json: {} }), { times: 1 });
  await expect.poll(() => problems.splice(0).length).toBe(1);
  await room.add(astra, "general", "news", null, "opinion");
  await expect(message(page, 4)).toContainText("news");
});

test("read messages stay read after a start with an empty room", async ({ page, room, address }) => {
  await page.addInitScript(() => {
    if (sessionStorage.getItem("seeded")) return;
    sessionStorage.setItem("seeded", "1");
    localStorage.setItem("mixchat.room", JSON.stringify("2026-01-01T00:00:00+02:00\nOwner\nEarlier room"));
  });
  await page.goto(address);
  await expect(page.getByText("The room is empty")).toBeVisible();
  await room.add(astra, "general", "news", null, "opinion");
  await expect(page).toHaveTitle("(1) MixChat");
  await page.keyboard.press("Shift+U");
  await expect(page).toHaveTitle("MixChat");
  await page.reload();
  await expect(message(page, 1)).toBeVisible();
  // Look one time only, because the page also reads a new message after some seconds.
  expect(await page.title()).toBe("MixChat");
});

test("saved state from an old room resets cleanly, and Done syncs across tabs", async ({ page, room, address }) => {
  await fill(room);
  await page.addInitScript(() => {
    if (sessionStorage.getItem("seeded")) return;
    sessionStorage.setItem("seeded", "1");
    localStorage.setItem("mixchat.room", JSON.stringify("2026-01-01T00:00:00+02:00\nOwner\nEarlier room"));
    localStorage.setItem("mixchat.read", JSON.stringify({ floor: 0, ids: [2, 3] }));
    localStorage.setItem("mixchat.done", JSON.stringify([2]));
    localStorage.setItem("mixchat.dismissed", JSON.stringify({ Astra: 40 }));
    localStorage.setItem("mixchat.copied", JSON.stringify({ Astra: { time: Date.now() + 60_000, id: 40 } }));
    localStorage.setItem("mixchat.draft", JSON.stringify({
      text: "Unsent note", reply: { id: 2, before: null }, chosenTopic: null, draftTopic: "general",
    }));
  });
  await page.goto(address);
  await expect(page).toHaveTitle("(2, 1 to answer) MixChat");
  await expect(page.locator("#calls").getByRole("button", { name: "Copy the call for Astra" })).toHaveText("Astra");
  await expect(page.locator("#text")).toHaveValue("Unsent note");
  await expect(page.locator("#replying")).toBeHidden();
  await page.evaluate(() => {
    localStorage.setItem("mixchat.done", "[2]");
    dispatchEvent(new StorageEvent("storage", { key: "mixchat.done", newValue: "[2]" }));
  });
  await expect(page.locator("#mine")).toBeHidden();
  await expect(message(page, 2)).toContainText("Done");
});
