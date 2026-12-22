// Small helpers for the document, the storage, the clipboard, and the time.

/** An element of index.html, which is always there. */
export const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

export const messageNodeOf = (id: number | null) => (id === null ? null : document.getElementById(`m${id}`));

type Child = Node | string | null;

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((child) => child !== null));
  return node;
}

/** A button that does not send a form. */
export const button = (className: string, textContent: string, onclick: (event: MouseEvent) => void, more: Partial<HTMLButtonElement> = {}) =>
  el("button", { type: "button", className, textContent, onclick, ...more });

export function setText(node: Element, text: string) {
  if (node.textContent !== text) node.textContent = text;
}

export const store = {
  get<T>(key: string, otherwise: T): T {
    try {
      return (JSON.parse(localStorage.getItem(`mixchat.${key}`) ?? "null") as T | null) ?? otherwise;
    } catch {
      return otherwise;
    }
  },
  set(key: string, value: unknown) {
    try {
      localStorage.setItem(`mixchat.${key}`, JSON.stringify(value));
    } catch { /* A private window can refuse this. */ }
  },
};

export const title = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);
export const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch { // An embedded browser can block the clipboard.
    const box = el("textarea", { value: text, className: "fixed -top-52" });
    const focused = document.activeElement as HTMLElement | null;
    document.body.append(box);
    box.select();
    const done = document.execCommand("copy");
    box.remove();
    focused?.focus();
    return done;
  }
}

const flashes = new WeakMap<HTMLElement, { label: string; timer: number }>();

/** Show a different label for a moment. */
export function flash(node: HTMLElement, text: string) {
  const current = flashes.get(node);
  clearTimeout(current?.timer);
  const label = current?.label ?? node.textContent ?? "";
  node.textContent = text;
  const timer = window.setTimeout(() => {
    node.textContent = label;
    flashes.delete(node);
  }, 1600);
  flashes.set(node, { label, timer });
}

// One formatter for each format. A new formatter for each message is slow.
const TIME = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const DAY = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long" });
const DAY_YEAR = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric" });
const FULL = new Intl.DateTimeFormat("en-GB", { dateStyle: "full", timeStyle: "short" });

export const timeOf = (time: string | number) => TIME.format(new Date(time));
export const fullTimeOf = (time: string) => FULL.format(new Date(time));

export function dayOf(time: string): string {
  const date = new Date(time);
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  if (date.toDateString() === today.toDateString()) return "Today";
  if (date.toDateString() === yesterday.toDateString()) return "Yesterday";
  return (date.getFullYear() === today.getFullYear() ? DAY : DAY_YEAR).format(date);
}

export function when(time: string): string {
  const day = dayOf(time);
  return day === "Today" ? timeOf(time) : `${day.replace("Yesterday", "yesterday")}, ${timeOf(time)}`;
}
