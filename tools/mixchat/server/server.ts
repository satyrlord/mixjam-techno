import { readdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import type { IncomingMessage, Server, ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { extname, join, relative, sep } from "node:path";
import { OWNER } from "../shared/room.ts";
import type { RoomState } from "../shared/room.ts";
import { ChatError, errorCode } from "./room.ts";
import type { Room } from "./room.ts";

const JSON_TYPE = "application/json; charset=utf-8";
const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".ttf": "font/ttf",
};
const MAX_BODY = 1_000_000;

export type Files = ReadonlyMap<string, { body: Buffer; type: string }>;

/** Read the built page. The server then answers only with these files. */
export async function loadPage(folder: string): Promise<Files> {
  const files = new Map<string, { body: Buffer; type: string }>();
  const entries = await readdir(folder, { recursive: true, withFileTypes: true }).catch((error: unknown) => {
    if (errorCode(error) === "ENOENT") return [];
    throw error;
  });
  for (const entry of entries.filter((item) => item.isFile())) {
    const path = join(entry.parentPath, entry.name);
    const url = `/${relative(folder, path).split(sep).join("/")}`;
    files.set(url, { body: await readFile(path), type: TYPES[extname(path)] ?? "application/octet-stream" });
  }
  const index = files.get("/index.html");
  if (!index) throw new ChatError("The page is not built. Run npm start in tools/mixchat.");
  return files.set("/", index);
}

/** An answer that is not a success. */
class Refusal extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/** Refuse other websites, which could otherwise read or post here. */
function checkLocal(request: IncomingMessage) {
  const port = request.socket.localPort;
  const hosts = [`127.0.0.1:${port}`, `localhost:${port}`];
  const { host, origin } = request.headers;
  if (!hosts.includes(host ?? "") || (origin !== undefined && !hosts.some((name) => origin === `http://${name}`))) {
    throw new Refusal(403, "MixChat answers only on this computer.");
  }
}

async function readBody(request: IncomingMessage): Promise<string> {
  const parts: Buffer[] = [];
  let size = 0;
  for await (const part of request as AsyncIterable<Buffer>) {
    size += part.length;
    // Keep reading, so that the browser gets the answer and not a broken connection.
    if (size <= MAX_BODY) parts.push(part);
  }
  if (size > MAX_BODY) throw new Refusal(413, "The message is too long.");
  return Buffer.concat(parts).toString("utf8");
}

async function say(room: Room, request: IncomingMessage) {
  const body = await readBody(request);
  if (request.headers["content-type"]?.split(";")[0]!.trim().toLowerCase() !== "application/json") {
    throw new Refusal(415, "Send JSON.");
  }
  const unreadable = new Refusal(400, "The message could not be read.");
  let data: unknown;
  try {
    data = JSON.parse(body);
  } catch {
    throw unreadable;
  }
  const { topic, text, reply = null } = (data ?? {}) as Record<string, unknown>;
  if (typeof topic !== "string" || typeof text !== "string" || !(reply === null || Number.isSafeInteger(reply))) throw unreadable;
  return { id: await room.add({ name: OWNER }, topic, text, reply as number | null) };
}

async function readState(room: Room, url: URL): Promise<RoomState> {
  const raw = url.searchParams.get("after");
  const after = raw === null ? 0 : Number(raw);
  if ((raw !== null && !raw.trim()) || !Number.isSafeInteger(after) || after < 0) {
    throw new Refusal(400, "The value of after must be a whole number.");
  }
  const [messages, members] = await Promise.all([room.messages(after), room.members()]);
  return { messages, members };
}

async function answer(room: Room, files: Files, request: IncomingMessage) {
  checkLocal(request);
  const address = `http://localhost${request.url}`;
  if (!URL.canParse(address)) throw new Refusal(404, "Not found.");
  const url = new URL(address);
  const route = `${request.method} ${url.pathname}`;
  if (route === "POST /api/say") return say(room, request);
  if (route === "GET /api/state") return readState(room, url);
  const file = request.method === "GET" ? files.get(url.pathname) : undefined;
  if (!file) throw new Refusal(404, "Not found.");
  return file;
}

function send(response: ServerResponse, status: number, body: Buffer | string, type: string) {
  response.writeHead(status, {
    "Content-Type": type,
    "Content-Length": Buffer.byteLength(body),
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    "Content-Security-Policy": "default-src 'self'; img-src data:; base-uri 'none'",
  });
  response.end(body);
}

export function createPageServer(room: Room, files: Files): Server {
  return createServer(async (request, response) => {
    try {
      const result = await answer(room, files, request);
      if ("body" in result) send(response, 200, result.body, result.type);
      else send(response, 200, JSON.stringify(result), JSON_TYPE);
    } catch (error) {
      const status = error instanceof Refusal ? error.status : error instanceof ChatError ? 400 : 500;
      if (status === 500) console.error(error);
      const text = status === 500 ? "MixChat could not use the room files." : (error as Error).message;
      send(response, status, JSON.stringify({ error: text }), JSON_TYPE);
    }
  });
}

/** Listen on this computer only. The result is the address of the page. */
export function listen(server: Server, port: number): Promise<string> {
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => {
      server.off("error", reject);
      resolve(`http://127.0.0.1:${(server.address() as AddressInfo).port}/`);
    });
  });
}
