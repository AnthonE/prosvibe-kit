# Free game sounds

162 sound effects for any engine, 292 files. They start the moment you play
them, and they are already levelled, so nothing jumps out.

**[Hear them, and download the lot](https://anthone.github.io/prosvibe-kit/sounds.html)**

Each comes as `.ogg` and `.mp3`. Use `.ogg` in Bevy, Godot, Unity or Unreal.
For a web page use `.mp3`: Safari only plays `.ogg` from 18.4.

## What there is

| | | |
|---|---|---|
| `player/` | Moving, falling, coming back | `die`, `fall`, `hurt`, `jump`, `jump_double`, `land`, `level_up`, `respawn`, `rush`, `snowball_hit`, `snowball_throw`, `step`, `step_snow`, `teleport` |
| `combat/` | Hits, shots, blasts, things breaking | `alarm`, `cannon`, `collapse`, `crumble`, `crystal_break`, `empty`, `explosion`, `gun`, `gun_heavy`, `hit`, `hit_small`, `laser`, `reload`, `shield`, `swing`, `swing_small`, `tower_fall`, `tower_hit`, `tower_shot`, `zap` |
| `reward/` | Coins, streaks, winning and losing | `assist`, `beam`, `coin`, `lose`, `pickup`, `potion`, `powerup`, `secret`, `streak_1`, `streak_2`, `streak_3`, `streak_4`, `streak_5`, `tick`, `win` |
| `ui/` | Menus, shops, dialogue | `buy`, `cards_dealt`, `choose`, `click`, `close`, `countdown`, `error`, `found`, `horn`, `hover`, `open`, `point_up`, `ready`, `sell`, `shuffle`, `type` |
| `world/` | Doors, chests, water | `chest`, `door`, `splash`, `switch` |
| `status/` | Stunned, slowed, healed, sped up | `cleanse`, `heal`, `launched`, `reveal`, `root`, `shove`, `silence`, `slow`, `speed`, `strength`, `stun` |
| `ping/` | Signals to your team | `attack`, `coming`, `danger`, `look`, `missing`, `retreat` |
| `loop/` | Wind, fire, an engine, a ship. They join end to end | `engine`, `fire`, `space`, `wind` |

And nine kinds of magic and weapon, each with the same eight moments:

| | |
|---|---|
| The kinds | `fire/`, `ice/`, `water/`, `wind/`, `shadow/`, `nature/`, `earth/`, `holy/`, `steel/` |
| The moments | `cast`, `throw`, `hit`, `explode`, `windup`, `dash`, `buff`, `ultimate` |

So a fireball is `fire/cast`, `fire/throw` and `fire/hit`.

What each one sounds like is in [`sounds.json`](sounds.json), which is also
handy to give your AI: *"Here is sounds.json. Pick a sound for everything that
happens in my game and play it there."*

## Using them

Some come in a few takes, `hit_1`, `hit_2` and so on. Pick one at random each
time, and it won't sound like a machine. Shifting the pitch by up to 5% helps too.

In Bevy, with its own audio (turn on the `vorbis` feature if you have turned
the default ones off):

```rust
commands.spawn((
    AudioPlayer::new(assets.load("sounds/reward/coin_1.ogg")),
    PlaybackSettings::DESPAWN,
));
```

In a web page, call this from a click or a key the first time:

```js
new Audio('sounds/reward/coin_1.mp3').play();
```

Loud things are as loud as quiet ones, so turn footsteps and hovers down in
your game. Interface sounds sit a little under the rest, and loops well under.

## Licence

[MIT](LICENSE). Some are built on recordings by [Kenney](https://kenney.nl),
which are CC0. The rest is made in code. For your credits:

> Sounds: prosvibe-kit (MIT), github.com/AnthonE/prosvibe-kit, with recordings by Kenney (CC0)

## Making them again

They come from our game [Eloram](https://github.com/AnthonE/Eloram), renamed
for any game, and some new ones made with the same tools.

```bash
python3 -I sounds/build.py path/to/Eloram
```
