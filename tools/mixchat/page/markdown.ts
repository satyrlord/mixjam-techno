// The Markdown that agents usually write, as plain data. It does not touch the document.

export interface Item {
  text: string;
  lists: ListBlock[];
  /** Only a task has this. */
  done?: boolean;
}

export interface ListBlock {
  type: "list";
  ordered: boolean;
  start: number;
  items: Item[];
}

export type Block =
  | { type: "text" | "heading" | "quote" | "code"; text: string }
  | { type: "rule" }
  | { type: "table"; head: string[]; rows: string[][] }
  | ListBlock;

export type Part =
  | { type: "text" | "code" | "bold" | "strike" | "italic"; text: string }
  | { type: "link"; text: string; url: string }
  | { type: "mention"; text: string; name: string }
  | { type: "ref"; text: string; id: number };

const FENCE = /^(\s*)(`{3,}(?=[^`]*$)|~{3,})/; // A line such as ```npm test``` is text.
const HEADING = /^#{1,4}\s+(.+)$/;
const QUOTE = /^>\s?(.*)$/;
const ITEM = /^(\s*)([-*•]|\d+[.)])\s+(.*)$/;
const RULE = /^\s*(-{3,}|\*{3,})\s*$/;
const TABLE_LINE = /^\s*(?:\|\s*)?:?-+:?\s*(?:\|\s*:?-+:?\s*)*(?:\|\s*)?$/;

/** The cells of a line. A bar after a backslash is text. */
function cells(line: string) {
  return line.trim().replace(/^\||(?<!\\)\|$/g, "").split(/(?<!\\)\|/).map((cell) => cell.trim().replaceAll("\\|", "|"));
}

function startsTable(lines: string[], i: number) {
  const next = lines[i + 1] ?? "";
  return lines[i]!.includes("|") && next.includes("|") && TABLE_LINE.test(next);
}

function startsBlock(lines: string[], i: number) {
  const line = lines[i]!;
  return !line.trim() || [FENCE, HEADING, QUOTE, ITEM, RULE].some((p) => p.test(line)) || startsTable(lines, i);
}

/** Read one block of code. It ends at a fence of the same kind that is not shorter. */
function parseCode(lines: string[], i: number): { text: string; end: number } {
  const [, indent, fence] = lines[i]!.match(FENCE)!;
  const isEnd = (line: string) => {
    const mark = line.trim();
    return mark.startsWith(fence!) && mark === fence![0]!.repeat(mark.length);
  };
  const code: string[] = [];
  for (i += 1; i < lines.length && !isEnd(lines[i]!); i += 1) {
    // The code in a list has the indent of the list, which is not a part of the code.
    const spaces = lines[i]!.length - lines[i]!.trimStart().length;
    code.push(lines[i]!.slice(Math.min(spaces, indent!.length)));
  }
  return { text: code.join("\n"), end: i + 1 };
}

const LIST_DEPTH = 5;

/** Is this line, which follows empty lines, a part of the list before them? */
const isMoreOfList = (line = "") => !FENCE.test(line) && (ITEM.test(line) || /^\s+\S/.test(line));

/** Read one list. A list in an item keeps its own type and its own numbers. */
function parseList(lines: string[], i: number): { block: ListBlock; end: number } {
  const open: { indent: number; list: ListBlock }[] = []; // The lists from the outside to the inside, with the indent of each.
  let item: Item | null = null;
  for (; i < lines.length; i += 1) {
    const line = lines[i]!;
    if (!line.trim()) {
      let next = i;
      while (next < lines.length && !lines[next]!.trim()) next += 1;
      if (!isMoreOfList(lines[next])) break;
      i = next - 1;
      continue;
    }
    if (FENCE.test(line)) break;
    const match = line.match(ITEM);
    if (!match) {
      if (!/^\s/.test(line)) break;
      item!.text += `\n${line.trim()}`;
      continue;
    }
    const indent = match[1]!.length;
    const ordered = /\d/.test(match[2]!);
    while (open.length > 1 && indent < open.at(-1)!.indent) open.pop();
    let top = open.at(-1);
    if (top && indent > top.indent + 1 && open.length < LIST_DEPTH) top = undefined;
    else if (top && top.list.ordered !== ordered) {
      if (open.length === 1) break; // A different list starts here.
      open.pop();
      item = open.at(-1)!.list.items.at(-1)!;
      top = undefined;
    }
    if (!top) {
      const list: ListBlock = { type: "list", ordered, start: ordered ? parseInt(match[2]!, 10) : 1, items: [] };
      item?.lists.push(list);
      top = { indent, list };
      open.push(top);
    }
    const task = match[3]!.match(/^\[([ xX])\]\s+(.*)$/);
    item = { text: task ? task[2]! : match[3]!, lists: [] };
    if (task) item.done = task[1] !== " ";
    top.list.items.push(item);
  }
  return { block: open[0]!.list, end: i };
}

/** Split the Markdown that agents usually write into plain data. */
export function parseBlocks(text: string): Block[] {
  const lines = text.split("\n");
  const blocks: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    if (!line.trim()) i += 1;
    else if (FENCE.test(line)) {
      const code = parseCode(lines, i);
      blocks.push({ type: "code", text: code.text });
      i = code.end;
    } else if (HEADING.test(line)) {
      blocks.push({ type: "heading", text: line.match(HEADING)![1]! });
      i += 1;
    } else if (RULE.test(line)) {
      blocks.push({ type: "rule" });
      i += 1;
    } else if (startsTable(lines, i)) {
      const head = cells(line);
      const rows: string[][] = [];
      for (i += 2; i < lines.length && lines[i]!.includes("|"); i += 1) rows.push(cells(lines[i]!));
      blocks.push({ type: "table", head, rows });
    } else if (QUOTE.test(line)) {
      const quote: string[] = [];
      for (; i < lines.length && QUOTE.test(lines[i]!); i += 1) quote.push(lines[i]!.match(QUOTE)![1]!);
      blocks.push({ type: "quote", text: quote.join("\n") });
    } else if (ITEM.test(line)) {
      const list = parseList(lines, i);
      blocks.push(list.block);
      i = list.end;
    } else {
      const words = [line];
      for (i += 1; i < lines.length && !startsBlock(lines, i); i += 1) words.push(lines[i]!);
      blocks.push({ type: "text", text: words.join("\n") });
    }
  }
  return blocks;
}

const INLINE = new RegExp([
  "(?<!`)(?<ticks>`{1,3})(?!`)(?<code>[^\\n]+?)(?<!`)\\k<ticks>(?!`)",
  "\\*\\*(?=\\S)(?<bold>[^\\n]{1,400}?)\\*\\*(?!\\*)",
  "~~(?=\\S)(?<strike>[^~\\n]{1,400})~~",
  "(?<![\\w*])\\*(?=[^\\s*])(?<star>[^*\\n]{0,300}[^\\s*])\\*(?![\\w*])",
  "(?<![\\w/\\\\])_(?=[^\\s_])(?<line>[^_\\n]{0,300}[^\\s_])_(?!\\w)",
  "\\[(?<label>[^\\[\\]\\n]+)\\]\\((?<target>https?://(?:[^\\s()]|\\([^\\s()]*\\))+)\\)",
  "(?<url>https?://[^\\s<>\"]*[^\\s<>\".,;:!?)\\]'*_~])",
  "(?<![\\p{L}\\p{N}_@])@(?<name>[A-Za-z][A-Za-z0-9.-]*[A-Za-z0-9])(?![\\p{L}\\p{N}_]|[.-][\\p{L}\\p{N}_])",
  "(?<![\\p{L}\\p{N}_#&])#(?<number>\\d+)\\b",
].join("|"), "gu");

/** Spaces on both sides of the code only keep the backticks apart. */
const trimCode = (code: string) => (code.startsWith(" ") && code.endsWith(" ") && code.trim() ? code.slice(1, -1) : code);

/** The end of an address. A closing bracket is a part of it only if the address opened that bracket. */
function endOfUrl(text: string, start: number, end: number): number {
  let open = 0;
  for (let i = start; i < end; i += 1) open += Number(text[i] === "(") - Number(text[i] === ")");
  while (open > 0 && text[end] === ")") {
    open -= 1;
    end += 1;
  }
  return end;
}

export function parseInline(text: string): Part[] {
  const parts: Part[] = [];
  let end = 0;
  for (const match of text.matchAll(INLINE)) {
    if (match.index > end) parts.push({ type: "text", text: text.slice(end, match.index) });
    const all = match[0];
    end = match.index + all.length;
    const { code, bold, strike, star, line, label, target, url, name, number } = match.groups!;
    if (code) parts.push({ type: "code", text: trimCode(code) });
    else if (bold) parts.push({ type: "bold", text: bold });
    else if (strike) parts.push({ type: "strike", text: strike });
    else if (star || line) parts.push({ type: "italic", text: (star ?? line)! });
    else if (label) parts.push({ type: "link", text: label, url: target! });
    else if (url) {
      end = endOfUrl(text, match.index, end);
      const address = text.slice(match.index, end);
      parts.push({ type: "link", text: address, url: address });
    } else if (name) parts.push({ type: "mention", text: all, name: name.toLowerCase() });
    else parts.push({ type: "ref", text: all, id: Number(number) });
  }
  if (end < text.length) parts.push({ type: "text", text: text.slice(end) });
  return parts;
}

/** One line of plain text for a quote. */
export function summary(text: string) {
  const line = text.split("\n").find((l) => l.trim() && !FENCE.test(l)) ?? "";
  return line.replace(/^\s*(#{1,4}|>|[-*•])\s+/, "").replace(/`|\*\*|~~/g, "");
}
