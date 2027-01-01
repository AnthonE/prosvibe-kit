# bevy_meadow

Add one component to your ground and grass grows on it.

![A meadow with a path through it, a ruin, and the trail a ball has left](meadow.jpg)

**[Try it](https://anthone.github.io/prosvibe-kit/?page=field)**

```toml
[dependencies]
bevy_meadow = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_meadow::{Meadow, MeadowPlugin};

App::new().add_plugins((DefaultPlugins, MeadowPlugin));

commands.spawn((Mesh3d(terrain), MeshMaterial3d(soil), Meadow::default()));
```

- **Any ground.** A plane, a heightfield, a model's mesh. It grows on what
  faces up and isn't too steep.
- **Any size.** It grows in blocks round the camera, the same every time you
  come back.
- **No textures.** The blades are drawn when the app starts.
- **No compute shaders**, so WebGL2 draws what the desktop does.

## It answers back

```rust
// Whatever walks leaves a trail, which stands up again after a while.
commands.spawn((player, Treads::default()));

// Nothing grows through the floor of a hut.
commands.spawn((hut, NoGrass::rect(4.0, 6.0)));
commands.spawn((campfire, NoGrass::circle(1.5)));

fn weather(mut wind: ResMut<Wind>) {
    wind.strength = 0.8;             // 0 is a still day, 1 a gale
    wind.blast(grenade, 1.0);        // a ring runs out through the grass
}
```

## Your own meadow

`Meadow::default()` · `Meadow::lawn()` · `Meadow::savanna()`

```rust
Meadow::default()
    .height(0.6)
    .flowers(0.2)
    .color(Color::srgb(0.4, 0.6, 0.3))
    // None on the path, none above the snow line.
    .only_where(|at, _normal| if at.x.abs() < 1.0 || at.y > 30.0 { 0.0 } else { 1.0 });
```

Every part is a public field. Change the component while the game runs and it
grows again.

## Good to know

- **Colour the ground like the grass**, a little darker. It shows between the
  tufts, and beyond `distance` it is all there is.
- Most of the cost is how many tufts are drawn. Past half its distance a third
  of them are, which you don't see. For a weak machine turn down `distance`
  first, then `density`.
- It casts no shadow and takes them from everything else.
- It is thickest round one camera: the first active `Camera3d`, or the one with
  `MeadowCamera`.
- `NoGrass` is read where the thing first stands. Insert it again if it moves.
- Take `Treads` off while its owner is in the air.
- Your ground's mesh has to be readable: keep `RenderAssetUsages::MAIN_WORLD`,
  which is the default.
- With MSAA on, as it is by default, the blades have soft edges. Without it,
  or with a depth prepass (ambient occlusion, TAA), they are cut sharp.

Bevy 0.20. MIT. From the grass in [oneshot](https://github.com/AnthonE/oneshot).
