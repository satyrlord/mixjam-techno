import { join, resolve } from "node:path";

export const ROOT = join(import.meta.dirname, "..", "..", "..");
/** npm and the agents use different working folders, so a relative path starts at the repository root. */
export const ROOM = resolve(ROOT, process.env.MIXCHAT_ROOM || join("local-data", "mixchat", "room"));
/** Vite writes the built page here. Git ignores tmp/, so no built file is in the project. */
export const PAGE = join(ROOT, "tmp", "mixchat", "page");
export const DEFAULT_PORT = 8137;
