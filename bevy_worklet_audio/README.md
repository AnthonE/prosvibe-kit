# bevy_worklet_audio

Sound for Bevy that keeps playing when a frame is slow.

**[Hear it](https://anthone.github.io/prosvibe-kit/?page=pops)**, and press "Slow every frame".

```toml
[dependencies]
bevy_worklet_audio = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_worklet_audio::{Audio, Clip, Ear, LoopingSound, Sound, WorkletAudioPlugin};

App::new().add_plugins((DefaultPlugins, WorkletAudioPlugin::default()));

// Once:
audio.play(&zap, Sound::at(enemy).volume(0.6).pitch(1.1));

// A loop that follows its entity and stops when it goes:
commands.spawn((Transform::default(), LoopingSound::new(engine, Sound::default().range(3.0, 80.0))));

// Where the player listens from:
commands.spawn((Camera3d::default(), Ear));
```

`zap` and `engine` are `Handle<Clip>`, loaded as any asset:
`assets.load("zap.ogg")`. `audio` is `ResMut<Audio>`.

## Why

In a browser, Bevy's own audio is mixed on the page's one thread, between
frames. When a frame is late (a level loading, a big spawn, a slow laptop)
the sound has a hole in it. Here the mixer is a 23 KB wasm module on the
browser's audio thread, and the game posts it a few bytes a frame.

A steady hum in Chromium, every frame held up, measured at the speakers
(`node demo/check.mjs gaps`):

| each frame held up by | Bevy's audio, share silent | longest hole | this plugin |
|---|---|---|---|
| nothing | 0% | none | 0% |
| 60 ms | 46% | 44 ms | 0% |
| 150 ms | 74% | 145 ms | 0% |

It needs no `SharedArrayBuffer`, so no special headers. There is no
file to fetch either: the module is inside the crate. On the desktop
the same mixer runs in the sound card's callback.

## What it does

- 40 one-shots and 32 loops at once. Past that the quietest gives way: put a
  `LoopingSound` on all eighty torches, and the ones you can hear play.
- Left and right, distance, pitch, a low-pass (`muffle`), a delayed start.
- A limiter, so a pile-up of explosions doesn't crackle.
- Loops never click when they start, stop or move.

## Good to know

- A browser plays nothing until the first click or key. Sounds asked for
  before that are dropped and loops wait; `audio.running()` says when it is on.
- Clips are held in memory, decoded and in mono: effects and loops, not an
  hour of music. 512 at once; one you drop is let go.
- Ship the `snippets/` folder that `wasm-bindgen` writes beside your game's
  `.js` (Trunk and the Bevy CLI do it for you), and build with
  `--target web` or a bundler.
- In a hidden tab the sound pauses with the game.
  `WorkletAudioPlugin::default().play_hidden(true)` plays on.
- `.wav` and `.mp3` decode in every browser. `.ogg` needs Safari 18.4 or later.
- Turn Bevy's own `bevy_audio` feature off if nothing else uses it.
- The page must be on https or localhost, as for any audio worklet.
- On Linux, building needs ALSA's headers (`libasound2-dev`).

Bevy 0.20. MIT. The mixer is the one [oneshot](https://github.com/AnthonE/oneshot) plays in.
