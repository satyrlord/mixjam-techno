// What the owner has read, and what still waits for the owner.

import { isAgent } from "../shared/room.ts";
import type { Message } from "../shared/room.ts";
import { drawOpener, panelCovers } from "./agents.ts";
import { highestCallId, resetCalls } from "./calls.ts";
import { lastTyped } from "./composer.ts";
import { $, el, messageNodeOf, plural, setText, store, title } from "./dom.ts";
import { drawJump, endVisible, goTo, placeDivider, setCurrent } from "./log.ts";
import { asksOwner, isForOwner, openQuestions, readingTime, ReadState } from "./logic.ts";
import type { SavedRead } from "./logic.ts";
import { note } from "./note.ts";
import { allMessages, drawnMessages, inTopic, state } from "./state.ts";

const ACTIVE_MS = 60_000; // After this time without input, the owner is possibly not here.
const UNFOCUSED_ACTIVE_MS = 10_000;
const READ_CHECK_MS = 500;
const TYPING_MS = 3000; // The owner does not read while they type.

const loadRead = () => new ReadState(store.get<SavedRead | null>("read", null));
const loadDone = () => new Set(store.get<number[]>("done", []));

let read = loadRead();
let done = loadDone(); // Questions that need no answer.
let open = new Set<number>(); // Questions that wait for the owner.
let seenFor = new Map<number, number>(); // Milliseconds on screen of each new message.
let heldNew = new Set<number>(); // Made new by hand. They stay new until they leave the screen.
let dividerId: number | null = null; // The first message that was new when it arrived.
let lastActive = Date.now(); // The last input of the owner on this page.

export const isUnread = (message: Message) => read.isUnread(message);
export const firstNewId = () => dividerId;

const roomSignature = () => {
  const first = state.messages.get(1);
  return first ? `${first.time}\n${first.from.name}\n${first.text}` : "";
};

export function noteRoom() {
  const current = roomSignature();
  if (current && !store.get("room", "")) store.set("room", current);
}

/** Use the saved state with the messages of this room. */
export function startReading(): boolean {
  const current = roomSignature();
  const saved = store.get("room", "");
  const highest = Math.max(read.floor, ...read.ids, ...done, highestCallId());
  const changed = Boolean((saved && current && saved !== current) || highest > state.last);
  if (changed) { // This is a different room.
    read = new ReadState(null);
    done = new Set();
    store.set("read", read.saved());
    store.set("done", []);
    resetCalls();
  }
  store.set("room", current);
  read.mark([], state.messages);
  dividerId = allMessages().find(isUnread)?.id ?? null;
  return changed;
}

/** The first of the new messages gets the line, if no other message was new. */
export function noteArrival(fresh: Message[], hadNew: boolean) {
  read.mark([], state.messages); // The owner's own messages can raise the floor.
  if (!hadNew) dividerId = fresh.find(isUnread)?.id ?? dividerId;
}

export function markRead(ids: number[]) {
  read.mark(ids, state.messages);
  store.set("read", read.saved());
  drawCounts();
  drawJump();
}

const present = () => !document.hidden
  && Date.now() - lastActive < (document.hasFocus() ? ACTIVE_MS : UNFOCUSED_ACTIVE_MS);

/** A message is read when its end was on screen long enough while the owner was here and did not type. */
function checkRead() {
  if (!present() || panelCovers() || Date.now() - lastTyped() < TYPING_MS) return;
  for (const id of heldNew) if (!endVisible(id)) heldNew.delete(id);
  const finished: number[] = [];
  for (const { id, text } of drawnMessages().filter(isUnread)) {
    if (heldNew.has(id) || !endVisible(id)) continue;
    const time = (seenFor.get(id) ?? 0) + READ_CHECK_MS;
    seenFor.set(id, time);
    if (time >= readingTime(text)) finished.push(id);
  }
  if (finished.length) markRead(finished);
}

/** Mark each new message of this topic as read. */
export function markAllRead() {
  const list = allMessages().filter((message) => isUnread(message) && inTopic(message));
  if (!list.length) { note("No new messages.", "done"); return; }
  const before = read.saved();
  markRead(list.map((message) => message.id));
  note(`${plural(list.length, "message")} marked as read.`, "done", ["Undo", () => {
    read = new ReadState(before);
    markRead([]);
    note("");
  }]);
}

/** Make a message and the later ones new again. */
export function markNew(id: number) {
  read.unmark(id);
  seenFor = new Map([...seenFor].filter(([key]) => key < id));
  heldNew = new Set([...state.messages.keys()].filter((key) => key >= id));
  dividerId = id;
  placeDivider();
  setCurrent(id);
  markRead([]);
}

/** A question waits until the owner answers it or marks it as done, not until the owner has read it. */
const waitsForOwner = (message: Message) => open.has(message.id)
  || (isUnread(message) && isForOwner(message, state.messages) && !asksOwner(message));

export function markDone(id: number) {
  if (!open.has(id)) { note(`#${id} does not wait for an answer.`, "done"); return; }
  const save = () => { store.set("done", [...done]); drawCounts(); };
  done.add(id);
  markRead([id]);
  save();
  note(`#${id} needs no answer.`, "done", ["Undo", () => { done.delete(id); save(); note(""); }]);
}

/** Go to the next new message. The owner is then done with the current one, if its end was visible. */
export function nextNew(mine = false) {
  const current = state.current === null ? undefined : state.messages.get(state.current);
  if (current && isUnread(current) && !heldNew.has(current.id) && endVisible(current.id)) markRead([current.id]);
  const wanted = mine ? waitsForOwner : isUnread;
  const pool = [state.shown, allMessages()].map((list) => list.filter(wanted)).find((list) => list.length);
  if (!pool) note(mine ? "No message waits for you." : "No new messages.", "done");
  else goTo((pool.find((message) => message.id > (state.current ?? 0)) ?? pool[0]!).id);
}

/** Show on each message if it is new, and if it waits for the owner. */
export function drawStates() {
  for (const message of drawnMessages().filter(({ from }) => isAgent(from))) {
    const node = messageNodeOf(message.id)!;
    node.classList.toggle("unread", isUnread(message));
    const isOpen = open.has(message.id);
    node.classList.toggle("asks", isOpen);
    const badge = node.querySelector(".for-you");
    if (!badge) continue;
    const closed = done.has(message.id) ? "Done" : "Answered";
    setText(badge, isOpen ? "To answer" : asksOwner(message) ? closed : "For you");
    badge.classList.toggle("waits", waitsForOwner(message));
    const doneButton = node.querySelector<HTMLElement>(".actions .done"); // The text can hold a finished task.
    if (doneButton) doneButton.hidden = !isOpen;
  }
}

export function drawCounts() {
  open = openQuestions(state.messages, done);
  drawStates();
  const fresh = allMessages().filter(isUnread);
  for (const node of $("topics").querySelectorAll("button")) {
    const topic = node.dataset.topic;
    const count = topic === "all" ? fresh.length : fresh.filter((message) => message.topic === topic).length;
    node.setAttribute("aria-current", String(topic === state.topic));
    node.classList.toggle("menu-active", topic === state.topic);
    setText(node.querySelector(".count")!, count ? String(count) : "");
  }
  const mine = fresh.filter((message) => waitsForOwner(message) && !open.has(message.id)).length;
  const waiting = [open.size && `${open.size} to answer`, mine && `${mine} for you`].filter(Boolean).join(", ");
  const news = [fresh.length, waiting].filter(Boolean).join(", ");
  document.title = news ? `(${news}) MixChat` : "MixChat";
  drawIcon(fresh.length > 0);
  $("mine").hidden = !waiting;
  $("mine").classList.toggle("btn-outline", !fresh.some(waitsForOwner));
  setText($("mine"), waiting);
  const here = fresh.filter(inTopic).length;
  $("all-read").hidden = Boolean(state.query) || here < 2;
  drawOpener(title(state.topic), here);
}

let iconLit: boolean | null = null;
function drawIcon(lit: boolean) {
  if (lit === iconLit) return;
  iconLit = lit;
  const canvas = el("canvas", { width: 32, height: 32 });
  const pen = canvas.getContext("2d")!;
  pen.fillStyle = "#282c31";
  pen.fillRect(1, 1, 30, 30);
  pen.fillStyle = lit ? "#bee860" : "#a4aeb6";
  pen.fillRect(6, lit ? 8 : 13, 20, lit ? 16 : 6);
  $<HTMLLinkElement & HTMLElement>("icon").href = canvas.toDataURL("image/png");
}

export function listenToReading() {
  for (const type of ["pointermove", "pointerdown", "keydown", "wheel", "focus"]) {
    addEventListener(type, () => { lastActive = Date.now(); }, { capture: true, passive: true });
  }
  addEventListener("storage", (event) => { // A second MixChat page read or closed some messages.
    if (event.key === "mixchat.read") read = loadRead();
    else if (event.key === "mixchat.done") done = loadDone();
    else return;
    drawCounts();
    drawJump();
  });
  $("mine").addEventListener("click", () => nextNew(true));
  $("all-read").addEventListener("click", markAllRead);
  setInterval(checkRead, READ_CHECK_MS);
}
