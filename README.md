# prosvibe-kit

Bits of our games anyone can use, in a jam or out of one. MIT.

![Sparks, an explosion, magic and a pickup, drawn on WebGL2](bevy_popfx/effects.jpg)

| | |
|---|---|
| **[Looking good on everything](looks/)** | How to make a 3D game look great from a gaming PC to a browser tab. Any engine. With our numbers, a script that scores a screenshot, and prompts for your AI |
| **[`bevy_popfx`](bevy_popfx/)** | Explosions, sparks, smoke and splashes for Bevy in one line. No art files, runs on WebGL2 |
| **[`bevy_worklet_audio`](bevy_worklet_audio/)** | Sound for Bevy that keeps playing when a frame is slow, in the browser too |

The plugins are for Bevy 0.20:

```toml
[dependencies]
bevy_popfx = { git = "https://github.com/AnthonE/prosvibe-kit" }
bevy_worklet_audio = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

## Try them

Both on one page. You need the `wasm32-unknown-unknown` target and
`wasm-bindgen-cli` at the version in `Cargo.lock`.

```bash
demo/build_web.sh
python3 -m http.server -d target/web
```

## In a game jam

It is general-purpose code under an open licence. Most jams let you use that
if you credit it. Check yours, and list it in your credits:

> Effects and sound: prosvibe-kit (MIT), github.com/AnthonE/prosvibe-kit

## Where it comes from

[Gates](https://github.com/AnthonE/Gates), a survival game, and
[oneshot](https://github.com/AnthonE/oneshot), an arena shooter. The particle
pool and the mixer are theirs, copied in by `sync.sh`.
