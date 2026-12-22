// The rules of the page that do not touch the document.

import { calledIn, isAgent, OWNER } from "../shared/room.ts";
import type { Member, Message, Messages } from "../shared/room.ts";

/** The name that the writer is typing after @ at the end of the text, or null. */
export function nameBeingTyped(before: string): string | null {
  return before.match(/(?:^|[\s(])@([A-Za-z0-9.-]*)$/)?.[1] ?? null;
}

export interface SavedRead {
  floor: number;
  ids: number[];
}

/** Remembers which messages were on screen, one by one. */
export class ReadState {
  /** Each message up to this number is read. */
  floor: number;
  ids: Set<number>;

  constructor(saved: SavedRead | null) {
    this.floor = saved?.floor ?? 0;
    this.ids = new Set(saved?.ids);
  }

  isUnread(message: Message): boolean {
    return isAgent(message.from) && message.id > this.floor && !this.ids.has(message.id);
  }

  /** Messages are numbered without gaps, so the floor can rise over read ones. */
  mark(ids: number[], messages: Messages) {
    for (const id of ids) this.ids.add(id);
    for (let next = messages.get(this.floor + 1); next && !this.isUnread(next); next = messages.get(this.floor + 1)) {
      this.floor += 1;
      this.ids.delete(this.floor);
    }
  }

  /** Make a message and all later ones new again. */
  unmark(id: number) {
    this.floor = Math.min(this.floor, id - 1);
    this.ids = new Set([...this.ids].filter((read) => read < id));
  }

  saved(): SavedRead {
    return { floor: this.floor, ids: [...this.ids] };
  }
}

const authorOfQuoted = (message: Message, messages: Messages) =>
  (message.reply === null ? undefined : messages.get(message.reply)?.from.name);

/**
 * How strongly a message calls a member: 3 for the owner by name or in an answer,
 * 2 for the owner to all, 1 for an agent by name, and 0 for no call.
 */
export function callRank(name: string, message: Message, messages: Messages): number {
  if (message.from.name === name) return 0;
  const byName = calledIn(message).includes(name.toLowerCase());
  if (isAgent(message.from)) return byName ? 1 : 0;
  if (byName || authorOfQuoted(message, messages) === name) return 3;
  return calledIn(message).includes("all") ? 2 : 0;
}

export const asksOwner = (message: Message) => calledIn(message).includes(OWNER.toLowerCase());

/** Is this message for the owner: an answer to them, or a call to them? */
export function isForOwner(message: Message, messages: Messages): boolean {
  return isAgent(message.from) && (asksOwner(message) || authorOfQuoted(message, messages) === OWNER);
}

/** The numbers of the messages that ask the owner, and that have no answer and no mark as done. */
export function openQuestions(messages: Messages, done: ReadonlySet<number>): Set<number> {
  const open = new Set<number>();
  for (const message of messages.values()) {
    if (!isAgent(message.from)) {
      if (message.reply !== null) open.delete(message.reply);
    } else if (asksOwner(message) && !done.has(message.id)) open.add(message.id);
  }
  return open;
}

/** The number of letters to change to get from a to b. */
function distance(a: string, b: string): number {
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i += 1) {
    const next = [i];
    for (let j = 1; j <= b.length; j += 1) {
      next.push(Math.min(row[j]! + 1, next[j - 1]! + 1, row[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1)));
    }
    row = next;
  }
  return row[b.length]!;
}

/** The name that the writer probably meant, or null. The start of a name is sufficient. */
export function nearestName(typed: string, names: string[]): string | null {
  const word = typed.toLowerCase();
  const limit = Math.max(1, Math.floor(word.length / 3));
  const far = (name: string) =>
    Math.min(...[-1, 0, 1, name.length].map((more) => distance(word, name.toLowerCase().slice(0, word.length + more))));
  const best = names.map((name) => ({ name, far: far(name) })).sort((a, b) => a.far - b.far)[0];
  return best && best.far <= limit ? best.name : null;
}

/** The time on screen after which a message counts as read. */
export const readingTime = (text: string) => Math.min(8000, 1500 + text.length * 12);

const words = (query: string) => query.toLowerCase().split(/\s+/).filter(Boolean);

/** The plain words of a search, without from:name and #number. */
export const searchWords = (query: string) =>
  [...new Set(words(query).filter((word) => !word.startsWith("from:") && !/^#\d+$/.test(word)))];

export interface Call {
  /** The agent to call. An empty name is any agent. */
  name: string;
  rank: number;
  count: number;
  /** The message that is the reason for the call. */
  why: Message;
  /** The time of the last copy of this call, or null. */
  copied: number | null;
}

/**
 * The order of the calls that the owner still has to paste. A call that was not
 * copied is first, then a call from the owner, then the newest message.
 */
export function sortCalls<T extends { copied: number | null; rank: number; why: { id: number } }>(calls: T[]): T[] {
  return [...calls].sort((a, b) => Number(Boolean(a.copied)) - Number(Boolean(b.copied))
    || b.rank - a.rank || b.why.id - a.why.id);
}

/** Search: words in the text or name, from:name, or #number. A part of a name is sufficient, if it is not a full name. */
export function matches(message: Message, query: string, names: string[] = []): boolean {
  const from = message.from.name.toLowerCase();
  return words(query).every((word) => {
    if (word.startsWith("from:")) {
      const wanted = word.slice(5);
      return names.some((name) => name.toLowerCase() === wanted) ? from === wanted : from.includes(wanted);
    }
    if (/^#\d+$/.test(word)) return message.id === Number(word.slice(1));
    return `${from}\n${message.text.toLowerCase()}`.includes(word);
  });
}

/** One color for each agent, in the order in which they joined, so each browser shows the same. */
export function assignColors(members: Pick<Member, "name" | "joined">[], count: number): Record<string, number> {
  const order = [...members].sort((a, b) => Date.parse(a.joined) - Date.parse(b.joined) || a.name.localeCompare(b.name));
  return Object.fromEntries(order.map((member, index) => [member.name, index % count]));
}
