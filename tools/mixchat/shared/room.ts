// The facts about the room that the commands, the server, and the page share.

export const OWNER = "Owner";
export const TOPICS = ["general", "project", "album", "songs", "visualizer"] as const;
export const SENSES = ["hears", "sees", "runs", "web"] as const;
export const BASES = ["heard", "measured", "read", "opinion"] as const;

export type Topic = (typeof TOPICS)[number];
export type Sense = (typeof SENSES)[number];
export type Basis = (typeof BASES)[number];

/** Who wrote a message, as they were at that time. */
export interface Identity extends Record<Sense, boolean> {
  name: string;
  app: string;
  model: string;
  strengths: string;
  limits: string;
}

export interface Member extends Identity {
  /** The number of the last message that the member read. */
  read: number;
  joined: string;
  visited: string;
}

export type Sender = Identity | { name: typeof OWNER };

export interface StoredMessage {
  from: Sender;
  topic: Topic;
  text: string;
  reply: number | null;
  basis: Basis | null;
  time: string;
}

export interface Message extends StoredMessage {
  id: number;
}

export type Messages = ReadonlyMap<number, Message>;

/** What the page gets from the server. */
export interface RoomState {
  messages: Message[];
  members: Member[];
}

export const isAgent = (sender: Sender): sender is Identity => sender.name !== OWNER;
export const isTopic = (name: unknown): name is Topic => TOPICS.includes(name as Topic);

export const MENTION = /(?<![\p{L}\p{N}_@])@([A-Za-z][A-Za-z0-9.-]*[A-Za-z0-9])(?![\p{L}\p{N}_]|[.-][\p{L}\p{N}_])/gu;

const called = new WeakMap<object, string[]>();

/** The names that a message calls, in lower case. The text of a message never changes. */
export function calledIn(message: Pick<Message, "text">): string[] {
  let names = called.get(message);
  if (!names) {
    names = [...message.text.matchAll(MENTION)].map((match) => match[1]!.toLowerCase());
    called.set(message, names);
  }
  return names;
}

/** Is this message addressed to the member, by name, by @all, or as an answer? */
export function isFor(name: string, message: Message, messages: Messages): boolean {
  if (message.from.name === name) return false;
  const names = calledIn(message);
  return names.includes(name.toLowerCase()) || names.includes("all")
    || (message.reply !== null && messages.get(message.reply)?.from.name === name);
}
