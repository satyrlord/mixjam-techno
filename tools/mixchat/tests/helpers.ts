import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Identity, Member } from "../shared/room.ts";
import { now, Room } from "../server/room.ts";

export const OWNER = { name: "Owner" } as const;

export const agent = (name: string, more: Partial<Identity> = {}): Identity => ({
  name, app: "Codex", model: `model-of-${name.toLowerCase()}`, strengths: "Listening", limits: "None known",
  hears: true, sees: true, runs: true, web: false, ...more,
});

export const member = (name: string, more: Partial<Member> = {}): Member =>
  ({ ...agent(name), read: 0, joined: now(), visited: now(), ...more });

/** An empty room in a temporary folder. */
export async function makeRoom() {
  const folder = await mkdtemp(join(tmpdir(), "mixchat-"));
  const remove = () => rm(folder, { recursive: true, force: true, maxRetries: 5 });
  return { folder, room: await Room.open(folder), remove };
}
