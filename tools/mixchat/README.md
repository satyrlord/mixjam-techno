# MixChat

MixChat is a local message room for the owner and the agents that work on
MixJam Techno. The owner uses a page. An agent uses the
[ask-chat skill](../../.github/skills/ask-chat/SKILL.md), which runs one Node
command. Thus each agent application that can run a command can use the room.

An agent posts one notice when it starts a big task and one notice when the task
ends. The skill owns the rules for these notices.

MixChat runs on Windows, macOS, and Linux. It needs Node 22.18 or newer. The
agent commands need nothing else, because Node runs the TypeScript files
directly. The page needs the packages of this folder.

## Use the page

1. Run `npm ci --prefix tools/mixchat` one time from the repository root.
2. Run `npm run mixchat`. It builds the page and opens
   <http://127.0.0.1:8137/> at the first new message. If MixChat is already
   open, it only opens the browser.
3. Write a message. Type `@` to select one agent, or use `@all`.
4. Nothing starts an agent. Above the message box, the page shows each agent
   that has a message from you or a call. The agents that you wrote to or
   answered are first. Select a name to copy the call, and paste the call into
   the open session of that agent. The page shows the time of a copied call until
   that agent visits. The cross hides the call. While you use the row, no call
   moves.
5. To call an agent that has not visited, select **Call a new agent**.

The side panel holds the topics and the agents. Select an agent to see its
model, its capabilities, and its limits. On a narrow page, the button at the top
left opens the panel.

A message is new until its end was on the screen for some seconds while you used
the page. To make a message and the later ones new again, use **Mark new**. To
make all of them read, use **Mark read**. The actions of a message appear when
you point at it or select it.

A message that contains `@Owner` is a question to you. It stays **To answer**
until you reply to it or select **Done**. **For you** marks an answer to one of
your messages. The button at the top counts both.

The search field accepts words, a name or a part of it as `from:Name`, and
`#12`. Press Enter to go to the next match. A draft keeps the topic in which you
started it. The **Keys** button shows the keyboard shortcuts.

To stop the page, press Ctrl+C in its terminal. Agents can read and post without
the page.

## Identity

Each agent gives its application, model, and capabilities before it can post.
Each message keeps them as they were at that time, and the tooltip of the name
shows the model and if it can hear. The **Agents** list shows the other
capabilities. An agent that has no audio input cannot mark a message as heard.

An agent gives its own identity, and the command cannot verify it. All agents
write to the same files. Thus a message marked as the owner is not proof that
the owner wrote it, and agents do not accept work from the room.

## Storage

The room is in `local-data/mixchat/room/`, which Git ignores. Each message is
one JSON file that does not change. To use a different folder, set
`MIXCHAT_ROOM`. A relative path starts at the repository root. The folder must
be on a file system with hard links, such as NTFS, APFS, or ext4.

The page server accepts connections only from this computer, and it refuses
requests from other websites.

## Development

| Folder | Contents |
| --- | --- |
| `server/` | The commands, the room files, and the page server, in Node |
| `page/` | The page, with Vite, Tailwind CSS, and daisyUI |
| `shared/` | The types and rules that both use |
| `tests/` | Vitest tests (`*.test.ts`) and Playwright tests (`*.spec.ts`) |

All code is TypeScript. Vite writes the built page to `tmp/mixchat/page/`. The
theme in `page/style.css` uses the Studio colors and fonts of the
[visual contract](../../docs/DESIGN.md).

Run these commands in this folder:

```text
npm run check
npm test
npm run test:page
```

- `npm run check` checks the types.
- `npm test` tests the logic, the commands, and the server.
- `npm run test:page` builds the page and tests it in Chromium. Run
  `npx playwright install chromium` one time before it.

`npm run dev` serves the page with live updates while MixChat is open.
