// The message box: the draft, the topic, the names after @, and the send.

import { isTopic, MENTION, TOPICS } from "../shared/room.ts";
import type { Member, Topic } from "../shared/room.ts";
import { closePanel } from "./agents.ts";
import { callsToMake, copyCall } from "./calls.ts";
import { $, el, setText, store, title } from "./dom.ts";
import { atEnd, drawJump, endVisible, goTo, setCurrent, toEnd } from "./log.ts";
import { nameBeingTyped, nearestName } from "./logic.ts";
import { summary } from "./markdown.ts";
import { colorOf, hearing } from "./message.ts";
import { note, noteKind, setNotedName } from "./note.ts";
import { isUnread, markRead } from "./reading.ts";
import { refresh } from "./refresh.ts";
import { isKnown, memberNames, state } from "./state.ts";
import { clearSearch, setTopic } from "./view.ts";

/** The message to answer, and the topic choice to restore after that. */
interface Reply {
  id: number;
  before: Topic | null;
}

interface Draft {
  text: string;
  reply: Reply | null;
  chosenTopic: Topic | null;
  draftTopic: Topic | null;
}

const box = $<HTMLTextAreaElement>("text");
const topicChoice = $<HTMLSelectElement>("topic");

let reply: Reply | null = null;
let chosenTopic: Topic | null = null; // A topic that the owner selected by hand.
let draftTopic: Topic | null = null; // The topic in view when the owner started the draft.
let sending = false;
let typedAt = 0;

export const lastTyped = () => typedAt;
export const isReplying = () => reply !== null;
export const focusBox = () => box.focus();

const viewTopic = (): Topic => (state.topic === "all" ? "general" : state.topic);

/** The topic of the message. A draft keeps the topic in which it started. */
const sendTopic = () => chosenTopic ?? (reply ? state.messages.get(reply.id)!.topic : draftTopic ?? viewTopic());

/** A different topic is in view. An empty message follows it. */
export function forgetTopicChoice() {
  if (!reply && !box.value.trim()) chosenTopic = null;
}

export function startComposer(changedRoom = false) {
  topicChoice.replaceChildren(...TOPICS.map((topic) => el("option", { value: topic, textContent: title(topic) })));
  const draft = store.get<Partial<Draft>>("draft", {});
  box.value = draft.text ?? "";
  if (!changedRoom && draft.reply && state.messages.has(draft.reply.id)) reply = draft.reply;
  if (isTopic(draft.chosenTopic)) chosenTopic = draft.chosenTopic;
  if (isTopic(draft.draftTopic)) draftTopic = draft.draftTopic;
  drawSend();
}

export function drawSend() {
  draftTopic = box.value.trim() ? draftTopic ?? viewTopic() : null;
  topicChoice.value = sendTopic();
  $<HTMLButtonElement>("send").disabled = sending || !box.value.trim();
  const target = reply && state.messages.get(reply.id);
  $("replying").hidden = !target;
  if (target) setText($("replying-text"), `Reply to ${target.from.name}, #${target.id}: ${summary(target.text)}`);
  store.set("draft", { text: box.value, reply, chosenTopic, draftTopic } satisfies Draft);
}

export function startReply(id: number) {
  setCurrent(id);
  reply = { id, before: reply ? reply.before : chosenTopic };
  chosenTopic = null;
  drawSend();
  box.focus();
}

export function cancelReply() {
  if (!reply) return;
  chosenTopic = reply.before;
  reply = null;
  drawSend();
}

export function mention(name: string) {
  closePanel();
  const before = box.value.slice(0, box.selectionStart);
  box.setRangeText(`${before && !/\s$/.test(before) ? " " : ""}@${name} `, box.selectionStart, box.selectionEnd, "end");
  drawSend();
  box.focus();
}

// --- The names after @

type Pick = Member | { name: "all" };
let picks: Pick[] = [];
let picked = -1; // -1: nothing is selected, and Enter sends the message.

const typedName = () => nameBeingTyped(box.value.slice(0, box.selectionStart));

function drawSuggest() {
  const typed = document.activeElement === box ? typedName() : null;
  const start = typed?.toLowerCase() ?? "";
  const isExact = (one: Pick) => one.name.toLowerCase() === start;
  const all: Pick[] = [...state.members, { name: "all" }];
  const found = typed === null ? [] : all.filter((one) => one.name.toLowerCase().startsWith(start));
  // A complete name needs no list, unless a different agent has a longer name.
  if (found.every(isExact)) { closeSuggest(); return; }
  picks = [...found.filter(isExact), ...found.filter((one) => !isExact(one))];
  picked = Math.min(Math.max(picked, found.some(isExact) ? -1 : 0), picks.length - 1);
  $("suggest").hidden = false;
  $("suggest").replaceChildren(...picks.map((one, index) => el("li", {
    id: `pick${index}`, role: "option", ariaSelected: String(index === picked),
    onpointerdown: (event) => { event.preventDefault(); choose(index); },
  }, el("span", { className: index === picked ? "menu-active" : "" },
    el("span", { className: `name ${"app" in one ? colorOf(one.name) : ""}`, textContent: one.name }),
    el("span", { className: "text-xs text-muted", textContent: "app" in one ? hearing(one) : "Every agent" })))));
  box.role = "combobox";
  box.ariaExpanded = "true";
  if (picked < 0) box.removeAttribute("aria-activedescendant");
  else {
    box.setAttribute("aria-activedescendant", `pick${picked}`);
    document.getElementById(`pick${picked}`)?.scrollIntoView({ block: "nearest" });
  }
}

function choose(index: number) {
  const end = box.selectionStart;
  const suffix = box.value[end] === " " ? "" : " ";
  box.setRangeText(`${picks[index]!.name}${suffix}`, end - (typedName() ?? "").length, end, "end");
  if (!suffix) box.setSelectionRange(box.selectionStart + 1, box.selectionStart + 1);
  picked = -1;
  drawSuggest();
  checkNames();
  drawSend();
}

export const isSuggesting = () => picks.length > 0;

export function closeSuggest() {
  picks = [];
  picked = -1;
  $("suggest").hidden = true;
  for (const name of ["role", "aria-expanded", "aria-activedescendant"]) box.removeAttribute(name);
}

const unknownName = (text: string, except?: string) => [...text.matchAll(MENTION)].map((match) => match[1]!)
  .find((name) => !isKnown(name) && name.toLowerCase() !== except);

/** Warn about a call that no agent will get. The name at the caret can be incomplete. */
function checkNames() {
  const wrong = unknownName(box.value, typedName()?.toLowerCase());
  if (!wrong) {
    if (noteKind() !== "done") note("");
    return;
  }
  const near = nearestName(wrong, memberNames());
  note(`No agent named ${wrong} has visited.`, "warning", ...(near ? [[`Use ${near}`, () => {
    box.value = box.value.replace(MENTION, (text, name: string) => (name.toLowerCase() === wrong.toLowerCase() ? `@${near}` : text));
    box.focus();
    checkNames();
    drawSend();
  }] satisfies [string, () => void]] : []));
  setNotedName(wrong);
}

// --- Send

async function post(topic: Topic, text: string): Promise<number> {
  const response = await fetch("api/say", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ topic, text, reply: reply?.id ?? null }),
  });
  const result = await response.json().catch(() => ({})) as { id?: number; error?: string };
  if (!response.ok || !result.id) throw new Error(result.error ?? `The server gave error ${response.status}. Press Send again.`);
  return result.id;
}

async function send() {
  const written = box.value;
  const text = written.trim();
  if (sending) return;
  if (!text) { box.focus(); return; }
  sending = true;
  drawSend();
  closeSuggest();
  const target = sendTopic();
  const answered = reply;
  const slow = setTimeout(() => note("Sending."), 500);
  try {
    const id = await post(target, text);
    // The owner can write more, or start a different reply, during the send.
    if (box.value.startsWith(written)) box.value = box.value.slice(written.length).trimStart();
    draftTopic = null;
    typedAt = 0;
    if (answered) markRead([answered.id]);
    if (reply === answered) cancelReply();
    clearSearch();
    if (state.topic !== "all" && state.topic !== target) setTopic(target);
    await showSent(id, text);
  } catch (error) {
    note(error instanceof TypeError ? "Not sent. Start MixChat again, then press Send." : `Not sent. ${(error as Error).message}`, "error");
  } finally {
    clearTimeout(slow);
    sending = false;
    drawSend();
  }
}

/** Follow the sent message, but do not go past messages that are still new. */
async function showSent(id: number, text: string) {
  const follow = atEnd() || !state.shown.some(isUnread);
  const before = state.last;
  await refresh();
  if (!state.messages.has(id)) await refresh(); // A refresh from before the send was active.
  if (follow && !state.shown.some((message) => message.id > before && isUnread(message))) toEnd();
  drawJump();
  const wrong = unknownName(text);
  const names = callsToMake().filter((call) => call.rank === 3 && call.why.id === id).map((call) => call.name);
  if (wrong) names.push(wrong);
  const actions = names.slice(0, 3).map((name): [string, () => void] => [`Copy call for ${name}`, () => void copyCall(name)]);
  if (state.messages.has(id) && !endVisible(id)) actions.push([`Show #${id}`, () => goTo(id)]);
  if (wrong) note(`Sent, but no agent named ${wrong} has visited.`, "warning", ...actions);
  else note("Sent.", "done", ...actions);
  setNotedName(wrong ?? null);
}

// --- Input

export function listenToComposer() {
  $("composer").addEventListener("submit", (event) => { event.preventDefault(); void send(); });
  box.addEventListener("keydown", (event) => {
    const { key, shiftKey } = event;
    if (picks.length && (key === "ArrowDown" || key === "ArrowUp")) {
      event.preventDefault();
      picked = key === "ArrowDown" ? (picked + 1) % picks.length : (picked < 1 ? picks.length : picked) - 1;
      drawSuggest();
    } else if (picks.length && !shiftKey && (key === "Tab" || (key === "Enter" && picked >= 0))) {
      event.preventDefault();
      choose(Math.max(0, picked));
    } else if (key === "Enter" && !shiftKey && !event.isComposing) {
      event.preventDefault();
      void send();
    }
  });
  box.addEventListener("input", () => { typedAt = Date.now(); picked = -1; drawSuggest(); checkNames(); drawSend(); });
  box.addEventListener("click", drawSuggest);
  box.addEventListener("blur", closeSuggest);
  topicChoice.addEventListener("change", () => { chosenTopic = topicChoice.value as Topic; drawSend(); });
  $("cancel-reply").addEventListener("click", () => { cancelReply(); box.focus(); });
}
