// The choice of the topic and of the search.

import { TOPICS } from "../shared/room.ts";
import { closePanel } from "./agents.ts";
import { drawSend, forgetTopicChoice } from "./composer.ts";
import { $, button, el, title } from "./dom.ts";
import { drawLog, resetHit, savePlace, stepHit } from "./log.ts";
import { drawCounts } from "./reading.ts";
import { state } from "./state.ts";
import type { View } from "./state.ts";

export const VIEWS: View[] = ["all", ...TOPICS];
const box = $<HTMLInputElement>("search");

export function buildTopics() {
  $("topics").replaceChildren(...VIEWS.map((view, index) => {
    const node = button("", "", () => setTopic(view), { title: `Shortcut: ${index + 1}` });
    node.dataset.topic = view;
    node.append(title(view), el("span", { className: "count" }));
    return el("li", {}, node);
  }));
}

export function setTopic(view: View) {
  if (view !== state.topic) {
    if (!state.query) savePlace();
    state.topic = view;
    forgetTopicChoice();
  }
  closePanel();
  box.placeholder = view === "all" ? "Search" : `Search ${title(view)}`;
  drawLog();
  drawCounts();
  drawSend();
}

function search(text: string) {
  const query = text.trim();
  if (query === state.query) return; // A space changes nothing.
  if (!state.query) savePlace();
  if (query) closePanel();
  state.query = query;
  resetHit();
  drawLog();
  drawCounts();
}

export function runSearch(text: string) {
  box.value = text;
  search(text);
}

export function clearSearch() {
  if (state.query || box.value) runSearch("");
}

export function listenToSearch() {
  box.addEventListener("input", () => search(box.value));
  box.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    stepHit(event.shiftKey ? -1 : 1);
  });
}
