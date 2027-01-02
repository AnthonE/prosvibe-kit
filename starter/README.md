# Eight Sparks

A small game to start yours from: a grassy island, a robot, and eight lost
sparks to find against the clock. It has a title screen, a pause, settings that
save, sound, effects, and a start and an end. It runs on the desktop, in a
browser and on a phone.

**[Play it](https://anthone.github.io/prosvibe-kit/starter/)**

![The island, and the title screen over it](starter.jpg)

## Start

You need [Rust](https://rustup.rs). On Linux you also need
[Bevy's packages](https://bevy.org/learn/quick-start/getting-started/setup/#installing-os-dependencies).

1. Press **Use this template** at the top of
   [the starter's page](https://github.com/AnthonE/prosvibe-starter), and give your game
   a name.
2. Clone your new repository, as its green **Code** button says.
3. Run it. The first time takes some minutes, and after that a few seconds:

```bash
cargo run
```

## Make it yours

1. The name: `name` in `Cargo.toml`, and `TITLE` in `src/main.rs`.
2. The game: `src/goal.rs`. Finding sparks is about 200 lines. Put your own
   idea in their place.
3. The place: `src/world.rs`. One function, `height`, is the whole island.
4. You: `src/player.rs`. Three feels to pick from, and where to put a model.

| | |
|---|---|
| `src/main.rs` | The plugins, and the stages: title, play, won |
| `src/world.rs` | The island, the sea, the ruins |
| `src/player.rs` | The robot, the camera, the dust |
| `src/goal.rs` | The sparks, the clock, winning |
| `src/hud.rs` | What is on the screen while you play |
| `src/menus.rs` | Title, pause, settings |
| `src/sounds.rs` | Every sound |

## With an AI

[`AGENTS.md`](AGENTS.md) tells it how the game is laid out, how each plugin is
used, and what goes wrong. Claude Code, Codex and Cursor read it by themselves. To
any other, say "read AGENTS.md first". Then ask for something small:

> Add an enemy that wanders the island and knocks me back when it touches me.

> Make the island a desert at sunset.

> Add a second jump pad and a timer that costs me the game at zero.

## Put it online

**On GitHub:** in your repository's Settings > Pages, set the source to **GitHub
Actions**. Every push to `main` then puts the game at
`https://YOUR-NAME.github.io/YOUR-REPO/`. Nothing to install, on any computer.

**On itch.io:** each of those runs also leaves a `game.zip`. Upload it, and tick
"This file will be played in the browser".

**On your own computer** (Mac, Linux, or Git Bash on Windows):

```bash
./web.sh serve
```

## Credits

List these in your game's credits:

> Made with prosvibe-kit (MIT), github.com/AnthonE/prosvibe-kit, and Bevy.
> Some sounds use recordings by Kenney (CC0). Fonts: Cinzel (OFL) and Roboto
> Condensed (Apache 2.0).

What you make with this is yours.
