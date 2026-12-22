import { mkdir, writeFile } from "node:fs/promises";
import { request } from "node:http";
import type { IncomingHttpHeaders, Server } from "node:http";
import { join } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";
import type { Room } from "../server/room.ts";
import { createPageServer, listen, loadPage } from "../server/server.ts";
import type { RoomState } from "../shared/room.ts";
import { makeRoom, member, OWNER } from "./helpers.ts";

let folder: string;
let room: Room;
let remove: () => Promise<void>;
let server: Server;
let port: number;

beforeEach(async () => {
  ({ folder, room, remove } = await makeRoom());
  await mkdir(join(folder, "page", "assets"), { recursive: true });
  await writeFile(join(folder, "page", "index.html"), "<title>MixChat</title>");
  await writeFile(join(folder, "page", "assets", "app.js"), "1;");
  server = createPageServer(room, await loadPage(join(folder, "page")));
  port = Number(new URL(await listen(server, 0)).port);
});

afterEach(async () => {
  server.closeAllConnections();
  await new Promise((resolve) => server.close(resolve));
  await remove();
});

/** fetch does not permit a wrong Host header or a path with dots, so this uses the lower level. */
function ask(method: string, path: string, body = "", headers: Record<string, string> = {}) {
  return new Promise<{ status: number; headers: IncomingHttpHeaders; body: string }>((resolve, reject) => {
    const call = request({ host: "127.0.0.1", port, method, path, headers }, (response) => {
      let text = "";
      response.setEncoding("utf8").on("data", (part) => { text += part; });
      response.on("end", () => resolve({ status: response.statusCode!, headers: response.headers, body: text }));
    });
    call.on("error", reject);
    call.end(body);
  });
}

const post = (data: unknown, headers: Record<string, string> = {}) =>
  ask("POST", "/api/say", JSON.stringify(data), { "Content-Type": "application/json", ...headers });

const state = async (path: string) => JSON.parse((await ask("GET", path)).body) as RoomState;

test("a message from the owner reaches the room and the page", async () => {
  await room.saveMember(member("Astra"));
  expect((await post({ topic: "album", text: "Hello" })).body).toBe('{"id":1}');
  expect((await post({ topic: "album", text: "Again", reply: 1 })).body).toBe('{"id":2}');
  const all = await state("/api/state");
  expect(all.messages.map((message) => [message.id, message.from, message.reply])).toEqual([[1, OWNER, null], [2, OWNER, 1]]);
  expect(all.members.map((one) => one.name)).toEqual(["Astra"]);
  expect((await state("/api/state?after=2")).messages).toEqual([]);
});

test("bad messages are refused", async () => {
  const bad = [{ topic: "album", text: " " }, { topic: "x", text: "a" }, { text: "a" }, [], null,
    { topic: "album", text: "a", reply: 7 }, { topic: "album", text: "a", reply: "../1" }, { topic: "album", text: 5 }];
  for (const data of bad) expect((await post(data)).status, JSON.stringify(data)).toBe(400);
  expect((await ask("POST", "/api/say", "{", { "Content-Type": "application/json" })).status).toBe(400);
  expect((await post({ topic: "album", text: "x".repeat(1_100_000) })).status).toBe(413);
  expect((await ask("GET", "/api/state?after=x")).status).toBe(400);
  expect((await ask("GET", "/api/state?after=-1")).status).toBe(400);
  expect((await ask("GET", "/api/state?after=%20")).status).toBe(400);
  expect(await room.lastId()).toBe(0);
});

test("other websites are refused", async () => {
  const data = { topic: "album", text: "x" };
  expect((await post(data, { Origin: "https://example.com" })).status).toBe(403);
  expect((await post(data, { Origin: "null" })).status).toBe(403);
  expect((await post(data, { Host: "example.com" })).status).toBe(403);
  expect((await post(data, { "Content-Type": "text/plain" })).status).toBe(415);
  expect((await ask("GET", "/api/state", "", { Host: "example.com" })).status).toBe(403);
  expect(await room.lastId()).toBe(0);
  expect((await post(data, { Origin: `http://localhost:${port}`, Host: `localhost:${port}` })).status).toBe(200);
});

test("the files of the page, and only those", async () => {
  const index = await ask("GET", "/");
  expect([index.status, index.headers["content-type"]]).toEqual([200, "text/html; charset=utf-8"]);
  expect(index.headers["content-security-policy"]).toContain("default-src 'self'");
  expect((await ask("GET", "/assets/app.js")).headers["content-type"]).toBe("text/javascript; charset=utf-8");
  for (const path of ["/../members/astra.json", "/%2e%2e/messages", "/assets", "//example.com/", "http://[/"]) {
    expect((await ask("GET", path)).status, path).toBe(404);
  }
  expect((await ask("PUT", "/")).status).toBe(404);
  expect((await loadPage(`${join(folder, "page")}/`)).has("/index.html")).toBe(true);
  await expect(loadPage(join(folder, "missing"))).rejects.toThrow("npm start");
});

test("a second server cannot take the same port", async () => {
  await expect(listen(createPageServer(room, new Map()), port)).rejects.toMatchObject({ code: "EADDRINUSE" });
});
