import { open, readdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";
import { clean, now, Room } from "../server/room.ts";
import { makeRoom, member, OWNER } from "./helpers.ts";

let folder: string;
let room: Room;
let remove: () => Promise<void>;

beforeEach(async () => { ({ folder, room, remove } = await makeRoom()); });
afterEach(() => remove());

test("messages that arrive at the same time from different readers are all kept", async () => {
  const second = await Room.open(folder);
  await Promise.all(Array.from({ length: 24 }, (_, i) => (i % 2 ? room : second).add(OWNER, "general", `t${i}`)));
  const messages = await room.messages();
  expect(messages.map((message) => message.id)).toEqual(Array.from({ length: 24 }, (_, i) => i + 1));
  expect(new Set(messages.map((message) => message.text)).size).toBe(24);
  expect((await readdir(folder)).sort()).toEqual(["members", "messages"]);
});

test("a refused message leaves no file", async () => {
  await expect(room.add(OWNER, "general", " \n")).rejects.toThrow("empty");
  await expect(room.add(OWNER, "nowhere", "a")).rejects.toThrow("Unknown topic");
  await expect(room.add(OWNER, "general", "a", 7)).rejects.toThrow("no message #7");
  expect(await room.lastId()).toBe(0);
  expect((await readdir(folder)).sort()).toEqual(["members", "messages"]);
});

test("only the messages after a number", async () => {
  for (const text of ["a", "b", "c"]) await room.add(OWNER, "general", text);
  expect((await room.messages(1)).map((message) => message.text)).toEqual(["b", "c"]);
  expect(await room.messages(3)).toEqual([]);
});

test("a room that starts again has only its new messages", async () => {
  await room.add(OWNER, "general", "old");
  expect(await room.messages()).toHaveLength(1);
  await rm(folder, { recursive: true });
  await (await Room.open(folder)).add(OWNER, "general", "new");
  expect((await room.messages()).map((message) => message.text)).toEqual(["new"]);
});

test("a member file that is open elsewhere does not break a visit", async () => {
  await room.saveMember(member("Astra"));
  const file = await open(join(room.membersDir, "astra.json"), "r");
  const timer = setTimeout(() => void file.close(), 200);
  try {
    await room.saveMember(member("Astra", { read: 4 }));
    expect((await room.member("ASTRA"))?.read).toBe(4);
  } finally {
    clearTimeout(timer);
    await file.close().catch(() => {});
  }
});

test("the last visitor is first, also after a change of the time zone", async () => {
  await room.saveMember(member("Early", { visited: "2026-10-25T03:30:00+03:00" }));
  await room.saveMember(member("Late", { visited: "2026-10-25T03:10:00+02:00" }));
  expect((await room.members()).map((one) => one.name)).toEqual(["Late", "Early"]);
});

test("text loses its control characters, and time keeps its offset", () => {
  expect(clean("\ufeffa\r\nb\rc\x1b[2J\t.\u0085 ")).toBe("a\nb\nc[2J\t.");
  expect(clean("a\u2028b\u2029c")).toBe("a\nb\nc");
  expect(clean("\ud800")).toBe("\ufffd");
  const date = new Date(1_800_000_000_000);
  expect(now(date)).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$/);
  expect(Date.parse(now(date))).toBe(date.getTime());
});
