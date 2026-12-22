// The row of agents that the owner still has to call, because nothing starts them.

import { calledIn, isAgent } from "../shared/room.ts";
import type { Member, Message } from "../shared/room.ts";
import { closePanel, isAway, unreadBy } from "./agents.ts";
import { $, button, copyText, el, plural, setText, store, timeOf } from "./dom.ts";
import { callRank, sortCalls } from "./logic.ts";
import type { Call } from "./logic.ts";
import { summary } from "./markdown.ts";
import { note } from "./note.ts";
import { allMessages, isKnown, state } from "./state.ts";

const CALLS_SHOWN = 3;
export const ANY = ""; // The name of a call that any agent can take.

const loadDismissed = () => store.get<Record<string, number>>("dismissed", {});
const loadCopied = () => store.get<Record<string, { time: number; id: number }>>("copied", {});

let dismissed = loadDismissed();
let copied = loadCopied();
let expanded = false;
let strip: string[] = []; // The names in the row, in their order.

export const highestCallId = () =>
  Math.max(0, ...Object.values(dismissed), ...Object.values(copied).map((mark) => mark.id));

export function resetCalls() {
  dismissed = {};
  copied = {};
  store.set("dismissed", dismissed);
  store.set("copied", copied);
}

const callLine = (name: string) => (name ? `Use the ask-chat skill as ${name}.` : "Use the ask-chat skill.");

/** Copy the line that calls an agent, and remember it. */
export async function copyCall(name: string): Promise<boolean> {
  const done = await copyText(callLine(name));
  if (done) rememberCall(name);
  else offerLine(name);
  return done;
}

function rememberCall(name: string) {
  const member = state.members.find((other) => other.name === name);
  copied[name] = { time: Date.now(), id: state.last };
  store.set("copied", copied);
  drawCalls();
  note(`Copied. Paste it into ${member ? `the ${member.app} session of ${name}` : "an open agent session"}.`, "done");
}

/** Show the line for a copy by hand, because the browser blocked the copy. */
function offerLine(name: string) {
  const line = el("input", {
    readOnly: true, value: callLine(name), className: "input input-sm ml-2 w-72", ariaLabel: "Line to copy",
    oncopy: () => { setTimeout(() => rememberCall(name)); },
  });
  closePanel(); // It covers the note on a narrow page.
  note("The browser blocked the copy. Press Ctrl+C.", "error");
  $("note").append(line);
  line.focus();
  line.select();
}

function callFor(member: Member): Call | null {
  const rankOf = (message: Message) => callRank(member.name, message, state.messages);
  const unread = unreadBy(member);
  const waiting = unread.filter((message) => message.id > (dismissed[member.name] ?? 0) && rankOf(message) > 0
    && !(rankOf(message) === 2 && isAway(member)));
  const rank = Math.max(0, ...waiting.map(rankOf));
  const why = waiting.findLast((message) => rankOf(message) === rank);
  if (!why) return null;
  const mark = copied[member.name];
  const valid = mark && mark.id >= waiting.at(-1)!.id && Date.parse(member.visited) < mark.time;
  return { name: member.name, rank, count: unread.length, why, copied: valid ? mark.time : null };
}

/** The owner's messages that call nobody, and that nobody has read. */
function callForAny(): Call | null {
  const waiting = allMessages().filter((message) => !isAgent(message.from) && message.id > (dismissed[ANY] ?? 0)
    && !message.reply && !calledIn(message).some((name) => isKnown(name) && !["all", "owner"].includes(name))
    && !state.members.some((member) => member.read >= message.id));
  const why = waiting.at(-1);
  const mark = copied[ANY];
  return why ? { name: ANY, rank: 2, count: waiting.length, why, copied: mark && mark.id >= why.id ? mark.time : null } : null;
}

export function callsToMake(): Call[] {
  const calls = state.members.map(callFor).filter((call) => call !== null);
  const any = calls.length ? null : callForAny();
  return any ? [any] : sortCalls(calls);
}

const items = new Map<string, { node: HTMLElement; copy: HTMLButtonElement }>();

function itemFor(call: Call): HTMLElement {
  let parts = items.get(call.name);
  if (!parts) {
    const label = call.name || "Any agent";
    const copy = button("btn btn-xs join-item", "", () => void copyCall(call.name), { ariaLabel: `Copy the call for ${label}` });
    const hide = button("btn btn-xs join-item hide", "", () => dismiss(call.name),
      { title: "Hide this call until there is a new message for the agent", ariaLabel: `Hide the call for ${label}` });
    parts = { copy, node: el("span", { className: "join" }, copy, hide) };
    items.set(call.name, parts);
  }
  const { why, count } = call;
  setText(parts.copy, `${call.name || "Any agent"}${call.copied ? `, copied ${timeOf(call.copied)}` : ""}`);
  parts.copy.classList.toggle("text-muted", call.copied !== null);
  parts.copy.title = `#${why.id} from ${why.from.name}: ${summary(why.text)}\n${plural(count, "message")} to read`;
  return parts.node;
}

/** Put the nodes in the list. Nothing moves while the owner uses the list, and the focus stays. */
export function arrange(list: HTMLElement, nodes: HTMLElement[]) {
  const same = nodes.length === list.children.length && nodes.every((node, i) => list.children[i] === node);
  const focused = list.contains(document.activeElement) ? document.activeElement as HTMLElement : null;
  if (same || (focused && list.children.length === nodes.length && nodes.every((node) => node.parentNode === list))) return;
  list.replaceChildren(...nodes);
  if (focused?.isConnected) focused.focus({ preventScroll: true });
}

const inUse = () => $("calls").matches(":hover") || Boolean($("calls").querySelector(":focus-visible"));

/**
 * Draw the row. While the owner uses it, each call keeps its place, so that a
 * second click cannot reach a different agent.
 */
export function drawCalls(again = false) {
  const calls = callsToMake();
  if (again || !strip.length || !inUse()) strip = calls.slice(0, expanded ? undefined : CALLS_SHOWN).map((call) => call.name);
  $("calls").hidden = !strip.length;
  arrange($("calls-list"), strip.map((name) => {
    const call = calls.find((other) => other.name === name);
    const node = call ? itemFor(call) : items.get(name)!.node;
    node.classList.toggle("invisible", !call);
    return node;
  }));
  const rest = calls.filter((call) => !strip.includes(call.name));
  const waiting = rest.filter((call) => call.copied).length;
  const more = [rest.length - waiting && `${rest.length - waiting} more`, waiting && `${waiting} copied`].filter(Boolean).join(", ");
  const canShrink = expanded && calls.length > CALLS_SHOWN;
  $("calls-more").hidden = !more && !canShrink;
  setText($("calls-more"), more || "Show fewer");
}

/** Hide the call for an agent until there is a new message for it. */
function dismiss(name: string) {
  const before = dismissed[name] ?? 0;
  const save = (id: number, again = false) => {
    dismissed = { ...dismissed, [name]: id };
    store.set("dismissed", dismissed);
    drawCalls(again);
  };
  save(state.last);
  note(`Call for ${name || "any agent"} hidden until there is a new message.`, "done", ["Undo", () => { save(before, true); note(""); }]);
}

export function copyNextCall() {
  const call = callsToMake().find((other) => !other.copied);
  if (call) void copyCall(call.name);
  else note("No agent has to be called.", "done");
}

export function listenToCalls() {
  $("calls-more").addEventListener("click", () => { expanded = !expanded; drawCalls(true); });
  // The order waited for the owner.
  for (const type of ["focusout", "pointerleave"]) $("calls").addEventListener(type, () => setTimeout(drawCalls));
  addEventListener("storage", (event) => { // A second MixChat page copied or hid a call.
    if (event.key === "mixchat.dismissed") dismissed = loadDismissed();
    else if (event.key === "mixchat.copied") copied = loadCopied();
    else return;
    drawCalls();
  });
}
