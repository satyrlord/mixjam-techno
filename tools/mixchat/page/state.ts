import type { Member, Message, Topic } from "../shared/room.ts";
import { matches } from "./logic.ts";

export type View = "all" | Topic;

/** What more than one part of the page uses. Each part keeps the rest to itself. */
export const state = {
  messages: new Map<number, Message>(),
  members: [] as Member[],
  /** The number of the last message that the page has. */
  last: 0,
  /** The topic in view. */
  topic: "all" as View,
  query: "",
  /** The messages of this view. The log holds shown.slice(shownFrom). */
  shown: [] as Message[],
  shownFrom: 0,
  /** The message with the outline, which R answers. */
  current: null as number | null,
  colors: {} as Record<string, number>,
};

export const allMessages = () => [...state.messages.values()];
export const drawnMessages = () => state.shown.slice(state.shownFrom);
export const quotedBy = (message: Message) => (message.reply === null ? undefined : state.messages.get(message.reply));
export const memberNames = () => state.members.map((member) => member.name);
export const isFound = (message: Message) => matches(message, state.query, memberNames());
export const inTopic = (message: Message) => state.topic === "all" || message.topic === state.topic;
export const inView = (message: Message) => inTopic(message) && (!state.query || isFound(message));
export const isKnown = (name: string) =>
  ["all", "owner", ...memberNames().map((member) => member.toLowerCase())].includes(name.toLowerCase());
