# prosvibe-kit

Bits of our games anyone can use, in a jam or out of one. MIT.

**[Try it in your browser](https://anthone.github.io/prosvibe-kit/)**, on a computer or a phone.

![The same boxes, plain above and weathered below](bevy_weathered/before-after.jpg)

**Starting a game?** [Take the starter](https://github.com/AnthonE/prosvibe-starter) ([play it](https://anthone.github.io/prosvibe-kit/starter/)): an island to run about on, a goal, menus,
sound and a web page, already put together. With a guide for your AI.

| | |
|---|---|
| **[Looking good on everything](looks/)** | How to make a 3D game look great from a gaming PC to a browser tab. Any engine. With our numbers, a script that scores a screenshot, and prompts for your AI |
| **[`bevy_meadow`](bevy_meadow/)** | One component on your ground and grass grows on it: wind, flowers, footprints, blasts. No textures |
| **[`bevy_weathered`](bevy_weathered/)** | One component and a plain box looks like concrete, brick or worn metal. No textures |
| **[`bevy_player`](bevy_player/)** | A first- or third-person player that feels good before you touch a number. Stairs, lifts, pads, phones. No physics engine |
| **[`bevy_menus`](bevy_menus/)** | Title, pause and settings in a few lines. Mouse, keys, pad and touch, saved settings, keys you can change |
| **[`bevy_plates`](bevy_plates/)** | Game-style UI: panels, buttons, health bars, orbs and cooldowns. One component each, no textures |
| **[`bevy_popfx`](bevy_popfx/)** | Explosions, sparks, smoke and splashes for Bevy in one line. No art files, runs on WebGL2 |
| **[Sounds](sounds/)** | 162 free game sounds, trimmed and levelled, for any engine. [Hear them](https://anthone.github.io/prosvibe-kit/sounds.html) |
| **[`bevy_worklet_audio`](bevy_worklet_audio/)** | Sound for Bevy that keeps playing when a frame is slow, in the browser too |

The plugins are for Bevy 0.20:

```toml
[dependencies]
bevy_meadow = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_weathered = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_player = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_menus = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_plates = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_popfx = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_worklet_audio = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

## Try them

[The demo page](https://anthone.github.io/prosvibe-kit/) has a small game with the whole kit in it, and the player, every effect, the sound, the grass, the weathered
boxes, the UI and the free sounds, on a computer or a phone. To run it yourself you need the `wasm32-unknown-unknown`
target and `wasm-bindgen-cli` at the version in `Cargo.lock`.

```bash
FAST=1 demo/build_web.sh
python3 -m http.server -d target/web
```

Without `FAST=1` it takes longer and comes out smaller, for a host. The
`target/web` folder is the whole site: any static host will do. To put it on
GitHub Pages, set Settings > Pages > Source to **GitHub Actions**, then run the
`demo` workflow.

## In a game jam

It is general-purpose code under an open licence. Most jams let you use that
if you credit it. Check yours, and list it in your credits:

> Player, menus, effects, sound, UI and materials: prosvibe-kit (MIT), github.com/AnthonE/prosvibe-kit

## Where it comes from

[Gates](https://github.com/AnthonE/Gates), a survival game, and
[oneshot](https://github.com/AnthonE/oneshot), an arena shooter. The player is
after both. The particle
pool and the mixer are theirs, copied in by `sync.sh`. The sounds and the UI are from
[Eloram](https://github.com/AnthonE/Eloram).
