import { randomUUID } from "node:crypto";
import { access, link, mkdir, readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { isTopic, TOPICS } from "../shared/room.ts";
import type { Basis, Member, Message, Sender, StoredMessage } from "../shared/room.ts";

/** A mistake that the caller can correct. */
export class ChatError extends Error {}

const LINE_END = /\r\n?|[\u2028\u2029]/g;
const CONTROL = /[\x00-\x08\x0b-\x1f\x7f-\x9f]/g;
const NAME = /^[A-Za-z][A-Za-z0-9.-]{0,22}[A-Za-z0-9]$/;
const DEVICE_NAME = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i;
const READS_AT_ONCE = 32;

/** The name of a member is also the name of a file, so it cannot be a path or a Windows device. */
export const isName = (name: string) => NAME.test(name) && !DEVICE_NAME.test(name);

export const errorCode = (error: unknown) => (error as NodeJS.ErrnoException | null)?.code;

/** The local time with its offset, such as 2026-12-22T19:35:48+02:00. */
export function now(date = new Date()): string {
  const offset = -date.getTimezoneOffset();
  const local = new Date(date.getTime() + offset * 60_000).toISOString().slice(0, 19);
  const two = (value: number) => String(value).padStart(2, "0");
  const size = Math.abs(offset);
  return `${local}${offset < 0 ? "-" : "+"}${two(Math.floor(size / 60))}:${two(size % 60)}`;
}

export function clean(text: string): string {
  return text.toWellFormed().replace(LINE_END, "\n").replace(CONTROL, "").trim();
}

/** Repeat a file action while another process has the file open. Only Windows refuses that. */
async function patiently<T>(action: () => Promise<T>): Promise<T> {
  for (let attempt = 0; ; attempt += 1) {
    try {
      return await action();
    } catch (error) {
      if (attempt >= 100 || !["EPERM", "EACCES", "EBUSY"].includes(errorCode(error) ?? "")) throw error;
      await sleep(20);
    }
  }
}

async function load<T>(path: string): Promise<T> {
  const text = await patiently(() => readFile(path, "utf8"));
  try {
    return JSON.parse(text) as T;
  } catch {
    throw new ChatError(`The room file ${path} is damaged. The owner must repair it or move it out of the room.`);
  }
}

const exists = (path: string) => access(path).then(() => true, () => false);

/**
 * One JSON file for each message and each member.
 *
 * A message file never changes after it appears, so readers need no lock.
 */
export class Room {
  readonly folder: string;
  readonly messagesDir: string;
  readonly membersDir: string;

  private constructor(folder: string) {
    this.folder = folder;
    this.messagesDir = join(folder, "messages");
    this.membersDir = join(folder, "members");
  }

  static async open(folder: string): Promise<Room> {
    const room = new Room(folder);
    await mkdir(room.messagesDir, { recursive: true });
    await mkdir(room.membersDir, { recursive: true });
    return room;
  }

  #messagePath(id: number) {
    return join(this.messagesDir, `${String(id).padStart(6, "0")}.json`);
  }

  #memberPath(name: string) {
    return join(this.membersDir, `${name.toLowerCase()}.json`);
  }

  /** Write a complete file under a temporary name, and let the action put it in its place. */
  async #place<T>(data: object, action: (temp: string) => Promise<T>): Promise<T> {
    const temp = join(this.folder, `.${randomUUID()}.tmp`);
    try {
      await writeFile(temp, JSON.stringify(data, null, 1), "utf8");
      return await action(temp);
    } finally {
      await patiently(() => rm(temp, { force: true }));
    }
  }

  async #ids(): Promise<number[]> {
    const names = await readdir(this.messagesDir);
    return names.filter((name) => /^\d+\.json$/.test(name)).map((name) => parseInt(name, 10)).sort((a, b) => a - b);
  }

  async lastId(): Promise<number> {
    return (await this.#ids()).at(-1) ?? 0;
  }

  async messages(after = 0): Promise<Message[]> {
    const wanted = (await this.#ids()).filter((id) => id > after);
    const messages: Message[] = [];
    // A long history can have more files than one process can open.
    for (let i = 0; i < wanted.length; i += READS_AT_ONCE) {
      messages.push(...await Promise.all(wanted.slice(i, i + READS_AT_ONCE)
        .map(async (id) => ({ ...await load<StoredMessage>(this.#messagePath(id)), id }))));
    }
    return messages;
  }

  async add(from: Sender, topic: string, written: string, reply: number | null = null, basis: Basis | null = null): Promise<number> {
    const text = clean(written);
    if (!text) throw new ChatError("The message is empty.");
    if (!isTopic(topic)) throw new ChatError(`Unknown topic "${topic}". Use one of: ${TOPICS.join(", ")}.`);
    if (reply !== null && !await exists(this.#messagePath(reply))) {
      throw new ChatError(`There is no message #${reply} to reply to.`);
    }
    const message: StoredMessage = { from, topic, text, reply, basis, time: now() };
    return this.#place(message, async (temp) => {
      for (let id = await this.lastId() + 1; ; id += 1) {
        try {
          // On each platform, a hard link fails if a different process took the number.
          // A rename replaces that file on Linux and macOS.
          await patiently(() => link(temp, this.#messagePath(id)));
          return id;
        } catch (error) {
          if (errorCode(error) !== "EEXIST") throw error;
        }
      }
    });
  }

  async member(name: string): Promise<Member | null> {
    const path = this.#memberPath(name);
    return isName(name) && await exists(path) ? load<Member>(path) : null;
  }

  async needMember(name: string): Promise<Member> {
    const member = await this.member(name);
    if (!member) throw new ChatError(`"${name}" has not joined. Run the join command first.`);
    return member;
  }

  /** The members, with the last visitor first. */
  async members(): Promise<Member[]> {
    const names = (await readdir(this.membersDir)).filter((name) => name.endsWith(".json"));
    const members = await Promise.all(names.map((name) => load<Member>(join(this.membersDir, name))));
    return members.sort((a, b) => Date.parse(b.visited) - Date.parse(a.visited));
  }

  async saveMember(member: Member): Promise<void> {
    await this.#place(member, (temp) => patiently(() => rename(temp, this.#memberPath(member.name))));
  }
}
