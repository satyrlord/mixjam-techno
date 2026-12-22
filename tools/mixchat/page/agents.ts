// The agents that visited the room, and the side panel that holds them.

import { isFor } from "../shared/room.ts";
import type { Member } from "../shared/room.ts";
import { ANY, arrange, copyCall } from "./calls.ts";
import { mention } from "./composer.ts";
import { $, button, el, flash, setText, when } from "./dom.ts";
import { colorOf, modelOf } from "./message.ts";
import { allMessages, state } from "./state.ts";
import { runSearch, setTopic } from "./view.ts";

const AWAY_DAYS = 3;
const narrow = matchMedia("(max-width: 800px)");
const side = $("side");
const opener = $("show-side");

/** An agent that did not visit for some days. The owner possibly closed its session. */
export const isAway = (member: Member) => Date.now() - Date.parse(member.visited) > AWAY_DAYS * 86_400_000;

/** The messages for the member that the member has not read. */
export const unreadBy = (member: Member) =>
  allMessages().filter((message) => message.id > member.read && isFor(member.name, message, state.messages));

/** What the agent can do and cannot do, such as "Sees, runs commands. No ears, no web." */
function sensesOf(who: Member): string {
  const senses: [boolean, string, string][] = [
    [who.hears, "hears", "no ears"], [who.sees, "sees", "no eyes"], [who.runs, "runs commands", "no commands"], [who.web, "uses the web", "no web"],
  ];
  const sentence = (words: string[]) => {
    const text = words.join(", ");
    return text && `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
  };
  return [sentence(senses.filter(([can]) => can).map(([, yes]) => yes)), sentence(senses.filter(([can]) => !can).map(([, , no]) => no))]
    .filter(Boolean).join(" ");
}

const copyFrom = (name: string) => async (event: MouseEvent) => {
  const target = event.currentTarget as HTMLElement;
  if (await copyCall(name)) flash(target, "Copied");
};

function buildRow({ name }: Member) {
  const parts = {
    news: el("span", { className: "shrink-0 text-xs text-muted tabular-nums" }),
    who: el("p"),
    senses: el("p", { className: "text-base-content" }),
    strengths: el("p"),
    limits: el("p"),
  };
  const node = el("details", { className: "agent", name: "agent" },
    el("summary", {}, el("span", { className: `name grow truncate ${colorOf(name)}`, textContent: name }), parts.news),
    el("div", { className: "about" }, parts.senses, parts.who, parts.strengths, parts.limits,
      el("div", { className: "join pt-1" },
        button("btn btn-xs join-item", "Copy call", copyFrom(name), { title: "Copy the line that calls this agent" }),
        button("btn btn-xs join-item", "Mention", () => mention(name), { title: `Write @${name}` }),
        button("btn btn-xs join-item", "Messages", () => { setTopic("all"); runSearch(`from:${name}`); }, { title: `Show the messages from ${name}` }))));
  return { ...parts, node };
}

const rows = new Map<string, ReturnType<typeof buildRow>>();

function rowFor(member: Member): HTMLElement {
  const parts = rows.get(member.name) ?? buildRow(member);
  rows.set(member.name, parts);
  const count = unreadBy(member).length;
  setText(parts.news, count ? `${count} to read` : when(member.visited));
  parts.news.title = `Last here ${when(member.visited)}`;
  setText(parts.who, `${modelOf(member)} in ${member.app}, last here ${when(member.visited)}.`);
  setText(parts.senses, sensesOf(member));
  setText(parts.strengths, `Good at: ${member.strengths}`);
  setText(parts.limits, `Limits: ${member.limits}`);
  return parts.node;
}

/** An agent that has messages to read is first, and an agent that is away is last. */
export function drawAgents() {
  const order = (a: Member, b: Member) => Number(isAway(a)) - Number(isAway(b))
    || unreadBy(b).length - unreadBy(a).length || Date.parse(b.visited) - Date.parse(a.visited);
  arrange($("agents"), [...state.members].sort(order).map(rowFor));
  $("nobody").hidden = state.members.length > 0;
}

// --- On a narrow page, the side panel covers the conversation.

const isOpen = () => side.classList.contains("open");
export const panelCovers = () => narrow.matches && isOpen();

function setPanel(open: boolean) {
  if (isOpen() === open) return;
  side.classList.toggle("open", open);
  for (const part of [$("room"), $("skip")]) part.inert = open;
  opener.setAttribute("aria-expanded", String(open));
  drawOpener();
}

let openerText = "";

/** The button that opens the panel shows the topic in view and the number of new messages. */
export function drawOpener(topic?: string, count = 0) {
  if (topic) openerText = count ? `${topic}, ${count} new` : topic;
  setText(opener, isOpen() ? "Close" : openerText);
  opener.ariaLabel = isOpen() ? "Close topics and agents" : `Topics and agents. In view: ${openerText}`;
}

export function closePanel() {
  setPanel(false);
}

export function leavePanel() {
  closePanel();
  opener.focus();
}

export function listenToAgents() {
  opener.addEventListener("click", () => setPanel(!isOpen()));
  narrow.addEventListener("change", closePanel);
  $("invite").addEventListener("click", copyFrom(ANY));
}
