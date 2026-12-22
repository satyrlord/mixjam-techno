// The news from the server.

import type { RoomState } from "../shared/room.ts";
import { drawAgents } from "./agents.ts";
import { drawCalls } from "./calls.ts";
import { startComposer } from "./composer.ts";
import { $, setText } from "./dom.ts";
import { appendMessages, drawLog } from "./log.ts";
import { assignColors } from "./logic.ts";
import { drawDays } from "./message.ts";
import { note, notedName, noteKind } from "./note.ts";
import { drawCounts, isUnread, noteArrival, noteRoom, startReading } from "./reading.ts";
import { allMessages, isKnown, state } from "./state.ts";

const REFRESH_MS = 2000;
const HIDDEN_REFRESH_MS = 10_000;
const COLORS = 8;
const LOST = "The page lost its connection. Start MixChat again.";

let started = false;
let active: Promise<void> | null = null;
let problem = ""; // Why the page cannot get the news.

export function refresh(): Promise<void> {
  active ??= load().finally(() => { active = null; });
  return active;
}

function setProblem(text: string) {
  if (text === problem) return;
  problem = text;
  setText($("status"), text);
  if (!text && noteKind() === "error") note("");
}

/** The news, or the text of the problem. */
async function fetchState(): Promise<RoomState | string> {
  try {
    const response = await fetch(`api/state?after=${state.last}`);
    const result = await response.json() as RoomState & { error?: string };
    return response.ok ? result : result.error ?? LOST;
  } catch {
    return LOST;
  }
}

async function load() {
  const news = await fetchState();
  setProblem(typeof news === "string" ? news : "");
  if (typeof news === "string") return;
  const fresh = news.messages.filter((message) => !state.messages.has(message.id));
  const hadNew = allMessages().some(isUnread);
  for (const message of fresh) state.messages.set(message.id, message);
  state.last = fresh.at(-1)?.id ?? state.last;
  state.members = news.members;
  state.colors = assignColors(state.members, COLORS);
  const about = notedName();
  if (about && isKnown(about)) note("");
  if (!started) {
    const changed = startReading();
    startComposer(changed);
  }
  noteRoom();
  drawAgents();
  drawCalls(); // The row changes the height of the log, so it comes first.
  if (!started) drawLog();
  else if (fresh.length) {
    noteArrival(fresh, hadNew);
    appendMessages(fresh);
  }
  started = true;
  drawDays();
  drawCounts();
}

/** An error in one refresh does not stop the next one. */
export function keepRefreshing() {
  setTimeout(() => void refresh().finally(keepRefreshing), document.hidden ? HIDDEN_REFRESH_MS : REFRESH_MS);
}
