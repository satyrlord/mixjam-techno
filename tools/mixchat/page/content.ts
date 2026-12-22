// The text of a message. It is untrusted, so it becomes text nodes only, never HTML.

import { button, copyText, el, flash } from "./dom.ts";
import { goTo } from "./log.ts";
import { parseBlocks, parseInline } from "./markdown.ts";
import type { Block, ListBlock, Part } from "./markdown.ts";
import { note } from "./note.ts";
import { isKnown, state } from "./state.ts";

function codeNode(text: string) {
  const copy = async () => {
    if (String(getSelection())) return; // The owner selects a part of it.
    if (await copyText(text)) note(`Copied ${text}`, "done");
    else note("Copy failed.", "error");
  };
  return el("code", {
    textContent: text, title: "Click to copy", tabIndex: 0, role: "button", onclick: copy,
    onkeydown: (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        void copy();
      }
    },
  });
}

function partNode(part: Part): Node | string {
  switch (part.type) {
    case "bold": return el("strong", {}, ...inline(part.text));
    case "italic": return el("em", {}, ...inline(part.text));
    case "strike": return el("s", {}, ...inline(part.text));
    case "code": return codeNode(part.text);
    case "link": return el("a", { href: part.url, target: "_blank", rel: "noopener noreferrer", title: part.url, textContent: part.text });
    case "mention": return isKnown(part.name) ? el("strong", { className: part.name === "owner" ? "text-primary" : "", textContent: part.text }) : part.text;
    case "ref": return state.messages.has(part.id) ? button("ref", part.text, () => goTo(part.id)) : part.text;
    default: return part.text;
  }
}

const inline = (text: string) => parseInline(text).map(partNode);

function listNode(list: ListBlock): HTMLElement {
  const items = list.items.map((item) => {
    const task = item.done === undefined ? null
      : el("span", { className: item.done ? "task done" : "task", role: "img", ariaLabel: item.done ? "Done" : "Not done" });
    return el("li", { className: task ? "list-none" : "" }, task, ...inline(item.text), ...item.lists.map(listNode));
  });
  return list.ordered ? el("ol", { start: list.start }, ...items) : el("ul", {}, ...items);
}

function codeBlock(text: string) {
  const copy = button("btn btn-xs m-1.5", "Copy", async () => flash(copy, (await copyText(text)) ? "Copied" : "Copy failed"));
  return el("div", { className: "code" }, el("pre", {}, el("code", { textContent: text })), copy);
}

function tableNode(head: string[], rows: string[][]) {
  return el("div", { className: "wide overflow-x-auto" }, el("table", { className: "table table-sm w-auto" },
    el("thead", {}, el("tr", {}, ...head.map((cell) => el("th", {}, ...inline(cell))))),
    el("tbody", {}, ...rows.map((row) => el("tr", {}, ...row.map((cell) => el("td", {}, ...inline(cell))))))));
}

function blockNode(block: Block): HTMLElement {
  switch (block.type) {
    case "code": return codeBlock(block.text);
    case "heading": return el("p", { className: "heading" }, ...inline(block.text));
    case "quote": return el("blockquote", {}, ...inline(block.text));
    case "rule": return el("hr");
    case "list": return listNode(block);
    case "table": return tableNode(block.head, block.rows);
    default: return el("p", {}, ...inline(block.text));
  }
}

export const contentNodes = (text: string) => parseBlocks(text).map(blockNode);
