import "./style.css";
import { isAgent } from "../shared/room.ts";
import { leavePanel, listenToAgents, panelCovers } from "./agents.ts";
import { copyNextCall, listenToCalls } from "./calls.ts";
import { cancelReply, closeSuggest, focusBox, isReplying, isSuggesting, listenToComposer, startReply } from "./composer.ts";
import { $ } from "./dom.ts";
import { listenToLog, outlined, step } from "./log.ts";
import { note } from "./note.ts";
import { listenToReading, markAllRead, markDone, markNew, nextNew } from "./reading.ts";
import { keepRefreshing, refresh } from "./refresh.ts";
import { state } from "./state.ts";
import { buildTopics, clearSearch, listenToSearch, setTopic, VIEWS } from "./view.ts";

/** Close or leave the nearest thing. */
function escape() {
  const focused = document.activeElement as HTMLElement | null;
  if (isSuggesting()) closeSuggest();
  else if ($("keys").matches(":popover-open")) $("keys").hidePopover();
  else if (panelCovers()) leavePanel();
  else if (focused === $("text")) { if (isReplying()) cancelReply(); else focused.blur(); }
  else if (focused === $("search") || state.query) { clearSearch(); $("log").focus({ preventScroll: true }); }
  else if (isReplying()) cancelReply();
  else focused?.blur();
}

/** Use the outlined message. The first press only shows which one it is. */
const withMessage = (key: string, run: (id: number) => void) => () => {
  const message = outlined();
  if (message?.isNew) note(`#${message.id} has the outline. Press ${key} again to use it.`, "done");
  else if (message) run(message.id);
};

const markOutlinedNew = withMessage("U", (id) => { if (isAgent(state.messages.get(id)!.from)) markNew(id); });

const SHORTCUTS: Record<string, (event: KeyboardEvent) => void> = {
  n: () => nextNew(),
  f: () => nextNew(true),
  j: () => step(1),
  k: () => step(-1),
  r: withMessage("R", startReply),
  d: withMessage("D", markDone),
  u: (event) => (event.shiftKey ? markAllRead() : markOutlinedNew()),
  c: copyNextCall,
  "?": () => $("keys").togglePopover(),
  "/": focusBox,
  s: () => $("search").focus(),
  ...Object.fromEntries(VIEWS.map((view, index) => [String(index + 1), () => setTopic(view)])),
};

document.addEventListener("keydown", (event) => {
  const key = event.key.toLowerCase();
  const command = event.ctrlKey || event.metaKey;
  let action = SHORTCUTS[key];
  if (key === "escape") action = escape;
  else if (command && key === "k") action = SHORTCUTS.s;
  else if (command || event.altKey || panelCovers() || (event.target instanceof Element && event.target.closest("input, textarea, select"))) return;
  if (!action) return;
  event.preventDefault();
  action(event);
});
document.addEventListener("visibilitychange", () => { if (!document.hidden) void refresh(); });

buildTopics();
listenToAgents();
listenToCalls();
listenToComposer();
listenToLog();
listenToReading();
listenToSearch();
void refresh();
keepRefreshing();
