import { $, button } from "./dom.ts";

export type NoteKind = "" | "done" | "warning" | "error";
type Action = [label: string, run: () => void];

const COLORS: Record<NoteKind, string> = { "": "text-muted", done: "text-muted", warning: "text-warning", error: "text-error" };
let timer = 0;
let kind: NoteKind = "";
let about: string | null = null;

/** Show a line beside Send. */
export function note(text: string, newKind: NoteKind = "", ...actions: Action[]) {
  clearTimeout(timer);
  kind = newKind;
  about = null;
  $("note").dataset.kind = kind;
  $("note").className = `note ${COLORS[kind]}`;
  $("note").replaceChildren(text, ...actions.map(([label, run]) => button("btn btn-xs ml-2", label, run)));
  if (kind === "done") timer = window.setTimeout(() => note(""), actions.length ? 20_000 : 5000);
}

export const noteKind = () => kind;

/** The unknown name that the note is about. The note goes away when that agent visits. */
export const notedName = () => about;
export const setNotedName = (name: string | null) => { about = name; };
