# bevy_player

A player for Bevy, in first or third person, that feels good before you touch a
number. No physics engine.

![A robot on a course of stairs, slopes and lifts, and the same through its eyes](player.jpg)

**[Play it](https://anthone.github.io/prosvibe-kit/?page=run)**, on a computer or a phone.

```toml
[dependencies]
bevy_player = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_player::{Player, PlayerCamera, PlayerPlugin, Solid};

App::new().add_plugins((DefaultPlugins, PlayerPlugin));

// Anything with a mesh (what hangs on it isn't), or a whole glTF by its root.
commands.spawn((Mesh3d(ground), MeshMaterial3d(soil), Solid));

commands.spawn((Player::shooter(), Transform::from_xyz(0.0, 1.0, 0.0)));
commands.spawn((Camera3d::default(), PlayerCamera::first_person()));
```

That walks, runs, jumps, crouches, climbs stairs, slides off cliffs and rides
lifts. Keyboard and mouse, a pad and a touchscreen all work.

## Three feels to start from

| | |
|---|---|
| `Player::shooter()` | Quick and floaty, a high jump you commit to. From our arena shooter, oneshot |
| `Player::survival()` | A walk, a sprint and a low jump. From our survival game, Gates |
| `Player::platformer()` | Snappy, a double jump, jumps as long as you hold them. For third person |

Every number is a field, and you can change it while the game runs:

```rust
Player { jump: 4.0, air_jumps: 1, ..Player::shooter() }
```

Jumps are in metres, so `jump: 4.0` clears 4 metres. They are the same height on
a slow computer as on a fast one.

## The feel

It is on from the start:

- **A jump just after an edge still counts**, and so does one just before landing.
- **You duck by yourself** under what is too low to walk under. The crouch key works
  too, and `ducks: false` leaves it to the key.
- **Stairs are smooth.** So is going down them.
- **The view dips when you land**, more the further you fell, and bobs as you walk.
- **Third person** keeps the camera out of walls.

And three you add:

```rust
// Your model, as a child of the player. It turns, leans into a run,
// stretches off a jump, squashes on a landing and ducks. It faces -Z.
commands.spawn((Figure::default(), model, ChildOf(player)));

// A gun or a torch, as a child of the camera. It lags, bobs and sways.
commands.spawn((Held::default(), gun, Transform::from_xyz(0.2, -0.2, -0.5), ChildOf(camera)));
held.kick(1.0);

// An explosion.
shakes.write(Shake::at(place, 1.0));    // MessageWriter<Shake>
```

**Put `PlayerCamera::motion` in your settings.** It turns all the bobbing and
shaking down, to nothing at 0. Some people feel ill without it.

## Sounds and dust

```rust
fn steps(mut steps: MessageReader<Footstep>) {
    for s in steps.read() {
        // s.at, s.left, s.speed, and s.on: what it stepped on
    }
}
```

`Jumped` and `Landed` are the same. The [sounds](../sounds/) have footsteps,
jumps and landings.

## The rest of it

| | |
|---|---|
| Change the keys, the mouse speed | `Controls`, a resource |
| Stop it while a menu is up | `controls.enabled = false` |
| Move it | Write its `Transform` |
| Throw it: a jump pad, a blast | `body.push(Vec3::Y * 12.0)` |
| What does a shot hit? | `solids.ray(from, way, 100.0)`, on the `Solids` resource |
| A bot, or a friend over the net | `Player { controlled: false, .. }`, then write its `Steer` and `Look` |
| How fast is it going? On the ground? | `Body` |
| A wall it can walk through | `NotSolid`, on a part of a scene that is `Solid` |
| A fire button on a phone | `TouchButton` on your UI node, or that finger jumps too. Hear it with `On<PointerPress>` |
| Draw a stick for a thumb | `TouchStick` says where |

## Good to know

- A mesh's triangles are its shape. For a big detailed model, mark a simple
  hidden mesh `Solid` instead.
- Something `Solid` can move and turn. One with thousands of triangles that
  moves every frame is slow.
- It is for a person walking. It doesn't push boxes, and players walk through
  each other. If you need real physics, use
  [Avian](https://github.com/avianphysics/avian).
- Up is +Y, a metre is 1, and it doesn't walk on walls.
- Wait for it: a player holds still until the ground under it has loaded.

MIT. The moves are from [oneshot](https://github.com/AnthonE/oneshot) and
[Gates](https://github.com/AnthonE/Gates), the squash and lean from
[Eloram](https://github.com/AnthonE/Eloram).
