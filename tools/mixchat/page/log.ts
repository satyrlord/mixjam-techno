// The conversation: what it holds, where it is, and what a search found in it.

import { isAgent } from "../shared/room.ts";
import type { Message } from "../shared/room.ts";
import { ANY, copyCall } from "./calls.ts";
import { $, button, el, messageNodeOf, setText, title } from "./dom.ts";
import { searchWords } from "./logic.ts";
import { nodesFor } from "./message.ts";
import { drawStates, firstNewId, isUnread } from "./reading.ts";
import { allMessages, drawnMessages, inView, isFound, memberNames, state } from "./state.ts";
import type { View } from "./state.ts";
import { clearSearch, runSearch, setTopic } from "./view.ts";

const PAGE_OF_MESSAGES = 200;

const log = $("log");
const areaOfLog = () => log.getBoundingClientRect();
const maxScroll = () => log.scrollHeight - log.clientHeight;
const boxOf = (id: number | null) => messageNodeOf(id)?.getBoundingClientRect();

let stuck = true; // The log stays at its end when its height changes.
let hiddenNew: Message[] = [];
const places = new Map<View, { id: number; offset: number; end: boolean; last: number }>();

export const atEnd = () => maxScroll() - log.scrollTop < 60;

export function toEnd() {
  stuck = true;
  log.scrollTop = maxScroll();
}

export function endVisible(id: number): boolean {
  const area = areaOfLog();
  const bottom = boxOf(id)?.bottom;
  return bottom !== undefined && bottom > area.top && bottom <= area.bottom + 2;
}

function onScreen(id: number | null): boolean {
  const area = areaOfLog();
  const box = boxOf(id);
  return Boolean(box && box.bottom > area.top + 40 && box.top < area.bottom - 20);
}

// --- Draw

/** Put the line above the first message that was new when it arrived. */
export function placeDivider() {
  document.getElementById("divider")?.remove();
  const id = firstNewId();
  if (state.query || id === null) return;
  const first = state.shown.find((message) => message.id >= id && isAgent(message.from));
  if (first) messageNodeOf(first.id)?.before(el("div", { className: "divider", id: "divider", textContent: "New" }));
}

const foundInAll = () => allMessages().filter(isFound).length;

function emptyNode() {
  const lines = (head: string, text: string, ...more: HTMLElement[]) =>
    el("div", { className: "empty" }, el("h2", { textContent: head }), el("p", { textContent: text }), ...more);
  if (state.query) {
    const from = state.query.match(/(?:^|\s)from:(\S+)/i)?.[1]!.toLowerCase();
    const names = ["Owner", ...memberNames()];
    if (from && !names.some((name) => name.toLowerCase().includes(from))) {
      return lines("No agent has that name", "Choose a name to search for.",
        ...names.map((name) => button("btn btn-sm", name, () => runSearch(state.query.replace(/from:\S+/i, `from:${name}`)))));
    }
    const elsewhere = state.topic === "all" ? 0 : foundInAll();
    if (!elsewhere) return lines("No message matches", "Change the search, or press Esc to clear it.");
    return lines(`No match in ${title(state.topic)}`, `All topics have ${elsewhere} ${elsewhere === 1 ? "match" : "matches"}.`,
      button("btn btn-sm", "Search all topics", () => setTopic("all")));
  }
  if (state.messages.size) return lines(`No ${state.topic} messages yet`, "Write one below, or choose a different topic.");
  return lines("The room is empty", "Write the first message below. Then copy the call and paste it into an open Claude, Codex, Gemini or Copilot session.",
    button("btn btn-sm", "Copy the call", () => void copyCall(ANY)));
}

function drawEarlier() {
  document.getElementById("earlier")?.remove();
  if (!state.shownFrom) return;
  log.prepend(button("btn btn-sm", `Show ${Math.min(PAGE_OF_MESSAGES, state.shownFrom)} earlier messages`, () => {
    const height = log.scrollHeight;
    drawMoreFrom(state.shownFrom - PAGE_OF_MESSAGES);
    log.scrollTop = log.scrollHeight - height;
    log.focus({ preventScroll: true });
  }, { id: "earlier" }));
}

function drawFrom(index: number) {
  state.shownFrom = index;
  log.replaceChildren(...(state.shown.length ? nodesFor(drawnMessages()) : [emptyNode()]));
  drawEarlier();
  placeDivider();
  drawFound();
  drawStates();
}

/** Draw also the messages from an earlier index. A search keeps its current match, which gets a higher number. */
function drawMoreFrom(index: number) {
  const later = hits.length - hit;
  drawFrom(Math.max(0, index));
  if (hit < 0) return;
  hit = hits.length - later;
  drawHit();
}

/** Draw the view again. It starts at the last position, at the first new message, or at the end. */
export function drawLog() {
  state.shown = allMessages().filter(inView);
  const firstNew = state.shown.findIndex(isUnread);
  const from = Math.max(0, state.shown.length - PAGE_OF_MESSAGES);
  drawFrom(firstNew < 0 ? from : Math.min(from, Math.max(0, firstNew - 5)));
  if (state.query || !returnToPlace()) showNew();
  else drawJump();
}

/** Add messages that arrived. */
export function appendMessages(fresh: Message[]) {
  const follow = !state.query && atEnd();
  const visible = fresh.filter(inView);
  if (visible.length) {
    const hadHits = hits.length > 0;
    if (!state.shown.length) log.replaceChildren();
    const previous = state.shown.at(-1);
    state.shown.push(...visible);
    log.append(...nodesFor(visible, previous));
    placeDivider();
    drawFound();
    if (state.query && !hadHits && hits.length) goToNewestHit();
    // New messages can arrive in parts. The first one that was in view must stay in view.
    const { top } = areaOfLog();
    const first = drawnMessages().find((message) => isUnread(message) && boxOf(message.id)!.top >= top - 1);
    if (follow && first) scrollToMessage(first.id);
    else if (follow) toEnd();
  }
  drawJump();
}

// --- Position

export function savePlace() {
  const { top } = areaOfLog();
  const first = drawnMessages().find((message) => boxOf(message.id)!.bottom > top);
  if (first) places.set(state.topic, { id: first.id, offset: boxOf(first.id)!.top - top, end: atEnd(), last: state.last });
}

/** Go back to the reading position, unless something new arrived after it. */
function returnToPlace(): boolean {
  const place = places.get(state.topic);
  places.delete(state.topic);
  const index = state.shown.findIndex((message) => message.id === place?.id);
  if (!place || index < 0 || state.shown.some((message) => message.id > place.last && isUnread(message))) return false;
  if (place.end) toEnd();
  else {
    if (index < state.shownFrom) drawFrom(Math.max(0, index - 20));
    log.scrollTop += boxOf(place.id)!.top - areaOfLog().top - place.offset;
    stuck = false;
  }
  return true;
}

function showNew() {
  if (state.query && hits.length) { goToNewestHit(); return; }
  const first = state.shown.find(isUnread);
  if (first && !state.query) scrollToMessage(first.id);
  else toEnd();
  drawJump();
}

function scrollToMessage(id: number) {
  const node = messageNodeOf(id)!;
  const before = node.previousElementSibling;
  const line = before?.id === "divider" ? before : node;
  log.scrollTop = Math.min(maxScroll(), line.getBoundingClientRect().top - areaOfLog().top + log.scrollTop - 8);
  stuck = atEnd();
}

/** The current message has an outline. R answers it. */
export function setCurrent(id: number) {
  messageNodeOf(state.current)?.classList.remove("current");
  state.current = id;
  messageNodeOf(id)?.classList.add("current");
}

function bringIntoView(id: number, block: ScrollLogicalPosition) {
  const node = messageNodeOf(id)!;
  node.scrollIntoView({ block: node.offsetHeight > log.clientHeight ? "start" : block });
  stuck = atEnd();
  setCurrent(id);
  drawJump();
  return node;
}

export function goTo(id: number) {
  const target = state.messages.get(id);
  if (!target) return;
  if (state.query) clearSearch();
  if (!inView(target)) setTopic("all");
  const index = state.shown.findIndex((message) => message.id === id);
  if (index < state.shownFrom) drawFrom(Math.max(0, index - 20));
  const node = bringIntoView(id, "center");
  node.classList.add("found");
  setTimeout(() => node.classList.remove("found"), 1600);
}

/** The current message, or else the last agent message in view. */
function messageInView(): number | undefined {
  if (state.current !== null && onScreen(state.current)) return state.current;
  return drawnMessages().filter((message) => isAgent(message.from) && onScreen(message.id)).at(-1)?.id;
}

/** Move the outline to the next or the previous message. */
export function step(by: number) {
  const indexOf = (id?: number | null) => state.shown.findIndex((message) => message.id === id);
  const at = onScreen(state.current) ? indexOf(state.current) + by
    : indexOf(messageInView() ?? state.shown.find((message) => onScreen(message.id))?.id);
  const target = state.shown[at];
  if (!target) return;
  if (at < state.shownFrom) drawMoreFrom(at - 20);
  bringIntoView(target.id, "nearest");
}

/**
 * Use the outlined message. If there is none, only outline one, so that the
 * owner sees which one it is. The result is the message to use.
 */
export function outlined(): { id: number; isNew: boolean } | null {
  if (state.current !== null && onScreen(state.current)) return { id: state.current, isNew: false };
  const id = messageInView();
  if (id === undefined) return null;
  setCurrent(id);
  return { id, isNew: true };
}

/** The button goes to the first new message out of view, and says in which direction that is. */
export function drawJump() {
  const area = areaOfLog();
  const sideOf = (message: Message) => {
    const box = boxOf(message.id);
    if (!box || box.bottom <= area.top) return "above";
    return box.top >= area.bottom ? "below" : "";
  };
  const hidden = state.shown.filter((message) => isUnread(message) && sideOf(message));
  const side = hidden[0] ? sideOf(hidden[0]) : "";
  hiddenNew = hidden.filter((message) => sideOf(message) === side);
  $("jump").hidden = !hiddenNew.length && atEnd();
  setText($("jump"), hiddenNew.length ? `${hiddenNew.length} new ${side}` : "Latest");
  $("jump").title = hiddenNew.length ? "Go to the first of them (N)" : "Go to the latest message";
}

// --- Search

type Place = Range | HTMLElement;

let hits: Place[] = []; // The places that the search found: ranges of text, or full messages.
let hit = -1; // The place in view.

/** The places of the words in the text of one message, from the top. */
function rangesIn(body: Element, words: string[]): Range[] {
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
  while (words.length && walker.nextNode()) {
    const node = walker.currentNode as Text;
    const text = node.data.toLowerCase();
    if (text.length !== node.data.length) continue;
    const found = words.flatMap((word) => {
      const list: [number, number][] = [];
      for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + word.length)) list.push([at, at + word.length]);
      return list;
    });
    for (const [from, to] of found.sort((a, b) => a[0] - b[0])) {
      const range = new Range();
      range.setStart(node, from);
      range.setEnd(node, to);
      ranges.push(range);
    }
  }
  return ranges;
}

const isRange = (place: Place | undefined) => place instanceof Range;

/** Give these places the color of this name. An old browser shows no color. */
function paint(name: string, places: Place[], priority: number) {
  if (!("highlights" in CSS)) return;
  const mark = new Highlight();
  mark.priority = priority;
  for (const place of places) if (isRange(place)) mark.add(place);
  CSS.highlights.set(name, mark);
}

/** Find and highlight the words of the search. A message with the word only in its name is one place. */
function drawFound() {
  const words = searchWords(state.query);
  hits = !state.query ? [] : drawnMessages().flatMap((message): Place[] => {
    const node = messageNodeOf(message.id)!;
    const ranges = rangesIn(node.querySelector(".body")!, words);
    return ranges.length ? ranges : [node];
  });
  hit = Math.min(hit, hits.length - 1);
  paint("found", hits, 0);
  drawHit();
}

const messageOf = (place: Place) =>
  (place instanceof Range ? place.startContainer.parentElement! : place).closest<HTMLElement>(".message")!;

function drawHit() {
  const place = hits[hit];
  setText($("hits"), place ? `${hit + 1} of ${hits.length}` : "");
  paint("hit", place ? [place] : [], 1);
}

/** Show one place that the search found. After the last one, the first one follows. */
function goToHit(index: number) {
  if (!hits.length) return;
  hit = (index + hits.length) % hits.length;
  const place = hits[hit]!;
  const area = areaOfLog();
  log.scrollTop += place.getBoundingClientRect().top - area.top - (isRange(place) ? area.height / 3 : 8);
  stuck = atEnd();
  setCurrent(Number(messageOf(place).id.slice(1)));
  drawHit();
  drawJump();
}

export const stepHit = (by: number) => goToHit(hit + by);
export const resetHit = () => { hit = -1; };

/** Start at the first place in the newest message. */
function goToNewestHit() {
  const newest = messageOf(hits.at(-1)!);
  goToHit(hits.findIndex((place) => messageOf(place) === newest));
}

// --- Input

export function listenToLog() {
  $("jump").addEventListener("click", () => {
    if (hiddenNew[0]) goTo(hiddenNew[0].id);
    else toEnd();
    log.focus({ preventScroll: true });
  });
  // This comes before the action of a button, because a link moves the outline to its target.
  for (const type of ["click", "focusin"]) {
    log.addEventListener(type, (event) => {
      const node = (event.target as Element).closest(".message");
      if (node) setCurrent(Number(node.id.slice(1)));
    }, { capture: true });
  }
  log.addEventListener("scroll", () => { stuck = atEnd(); drawJump(); });
  new ResizeObserver(() => { if (stuck) toEnd(); drawJump(); }).observe(log);
  void document.fonts.ready.then(() => { if (stuck) toEnd(); });
}
