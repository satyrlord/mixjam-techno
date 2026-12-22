# MixJam Techno agent skills

These repository skills follow the current owner decisions. If they exist,
`AGENTS.md` and the private notes that the Toolchain and folders section of
[docs/DEVELOPMENT.md](../../docs/DEVELOPMENT.md) names record those decisions.
The skills also work without them. [ARCHITECTURE.md](../../docs/ARCHITECTURE.md)
describes the native application boundary. Use the current repository files to
verify commands and behavior.

Each skill's `description` owns its trigger. The action column copies the
first sentence of that description. If you change a description, change its row.

| Skill | Action |
| --- | --- |
| [album-analysis](album-analysis/SKILL.md) | Add or correct an Album Review: a deep-listening analysis of a released album or the owner's own album or song. |
| [ask-chat](ask-chat/SKILL.md) | Visit MixChat, the room where the owner and the agents of this project talk, to read messages, answer them, ask questions, and announce the start and the end of a big task. |
| [clean-workspace](clean-workspace/SKILL.md) | Audit `tmp/`, `local-data/` and `target/` or clean the requested workspace files. |
| [create-skill](create-skill/SKILL.md) | Create, change, or audit a repository skill: its triggers, steps, completion criteria, references, and writing. |
| [dead-code-audit](dead-code-audit/SKILL.md) | Audit MixJam Techno reachability and remove proven dead items. |
| [deslop](deslop/SKILL.md) | Remove evidence-backed slop from code, prose, data, configuration, and tests. |
| [explore-test](explore-test/SKILL.md) | Test a feature of the built MixJam Techno application by use, and report its bugs and usability issues. |
| [full-code-review](full-code-review/SKILL.md) | Review a MixJam Techno change set against current code and product contracts. |
| [generate-scene-openai](generate-scene-openai/SKILL.md) | Generate or edit opaque 1440p or 4K MixJam Techno Visualizer landscape backdrops and multi-angle scene prototypes through the OpenAI Flare image API. |
| [grill-me](grill-me/SKILL.md) | Challenge a MixJam Techno plan or design before implementation. |
| [improve-codebase-architecture](improve-codebase-architecture/SKILL.md) | Improve MixJam Techno architecture and ownership boundaries, or refactor its code without a change in behavior. |
| [operate-app](operate-app/SKILL.md) | Operate the running MixJam Techno window through its agent control channel. |
| [run-quality-gate](run-quality-gate/SKILL.md) | Run or repair MixJam Techno's documented Rust and native-artifact checks. |
| [song-review](song-review/SKILL.md) | Review, rate, or master a song made with MixJam Techno. |
| [visualizer-backdrop](visualizer-backdrop/SKILL.md) | Build or replace a Visualizer landscape backdrop with a legal 4K image, a Realm Gate, an RGBA semantic mask, and an RGBA surface map. |

The writing policy for all skills is in the Writing policy: ASD-STE100 section
of [deslop/PROSE.md](deslop/PROSE.md).

Each song-review role also has an agent definition for each harness:
`.claude/agents/` for Claude Code and `.codex/agents/` for Codex. Each
definition is a thin wrapper that points to the song-review skill.

The `first-time-listener` agent is in the same folders. It rates a song with no
background, so it is not a song-review role and reads no skill. Give it only the
path of the song and the genre.
