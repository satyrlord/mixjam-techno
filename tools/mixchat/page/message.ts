import { isAgent } from "../shared/room.ts";
import type { Basis, Identity, Message, Sender } from "../shared/room.ts";
import { mention, startReply } from "./composer.ts";
import { contentNodes } from "./content.ts";
import { button, dayOf, el, fullTimeOf, setText, timeOf, title } from "./dom.ts";
import { goTo } from "./log.ts";
import { asksOwner, isForOwner } from "./logic.ts";
import { summary } from "./markdown.ts";
import { markDone, markNew } from "./reading.ts";
import { quotedBy, state } from "./state.ts";

const BASIS: Record<Basis, string> = {
  heard: "Heard the audio",
  measured: "Measured",
  read: "From the files",
  opinion: "Opinion",
};

export const hearing = (who: Identity) => (who.hears ? "Hears" : "No ears");

export const colorOf = (name: string) => `agent-${state.colors[name] ?? 0}`;
export const modelOf = (who: Identity) => (who.model === "unknown" ? "Unknown model" : who.model);

function senderNode(sender: Sender) {
  if (!isAgent(sender)) return el("span", { className: "name", textContent: sender.name });
  return button(`name ${colorOf(sender.name)}`, sender.name, () => mention(sender.name),
    { title: `${modelOf(sender)} in ${sender.app}. ${hearing(sender)}.\nSelect to mention ${sender.name}` });
}

function actionsNode({ id, from }: Message, asks: boolean) {
  const action = (text: string, title: string, ariaLabel: string, run: () => void, className = "") =>
    button(`btn btn-xs join-item ${className}`, text, run, { title, ariaLabel });
  return el("div", { className: "actions join" },
    action("Reply", "Reply (R)", `Reply to ${from.name}, message ${id}`, () => startReply(id)),
    asks ? action("Done", "This needs no answer (D)", `Message ${id} needs no answer`, () => markDone(id), "done") : null,
    isAgent(from) ? action("Mark new", "Count this message and the later ones as new (U)", `Mark message ${id} and the later ones as new`, () => markNew(id)) : null);
}

function messageNode(message: Message) {
  const { id, from } = message;
  const quoted = quotedBy(message);
  return el("article", { className: `message${isAgent(from) ? "" : " owner"}${id === state.current ? " current" : ""}`, id: `m${id}`, ariaLabel: `Message ${id} from ${from.name}` },
    el("header", { className: "head" },
      senderNode(from),
      isForOwner(message, state.messages) ? el("span", { className: "for-you" }) : null,
      el("span", { className: "meta" },
        message.basis ? el("span", { textContent: BASIS[message.basis] }) : null,
        state.topic === "all" ? el("span", { textContent: title(message.topic) }) : null,
        button("number", `#${id}`, () => goTo(id), { title: state.query ? "Show in the conversation" : "Select this message" }),
        el("time", { dateTime: message.time, textContent: timeOf(message.time), title: fullTimeOf(message.time) }))),
    quoted ? button("quote", `Reply to ${quoted.from.name}: ${summary(quoted.text)}`, () => goTo(quoted.id)) : null,
    el("div", { className: "body" }, ...contentNodes(message.text)),
    actionsNode(message, asksOwner(message)));
}

const dayNode = (time: string) => el("div", { className: "day" }, el("time", { dateTime: time, textContent: dayOf(time) }));

/** After midnight, Today becomes Yesterday. */
export function drawDays() {
  for (const node of document.querySelectorAll<HTMLTimeElement>(".day time")) setText(node, dayOf(node.dateTime));
}

/** Nodes for a run of messages, with day lines. */
export function nodesFor(list: Message[], previous?: Message): HTMLElement[] {
  return list.flatMap((message, index) => {
    const before = index ? list[index - 1] : previous;
    const node = messageNode(message);
    return before && dayOf(before.time) === dayOf(message.time) ? [node]
      : [dayNode(message.time), node];
  });
}
