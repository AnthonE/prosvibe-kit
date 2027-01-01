# bevy_weathered

Add one component and a plain box looks like concrete, brick or worn metal.

![The same boxes, plain above and weathered below](before-after.jpg)

Those are Bevy's own `Cuboid`, `Cylinder` and `Sphere` in flat colours, under
the same light. There isn't a texture in either picture.

**[Try it](https://anthone.github.io/prosvibe-kit/?page=yard)**

```toml
[dependencies]
bevy_weathered = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_weathered::{Weathered, WeatheredPlugin};

App::new().add_plugins((DefaultPlugins, WeatheredPlugin));

commands.spawn((
    Mesh3d(meshes.add(Cuboid::new(4.0, 2.5, 0.4))),
    MeshMaterial3d(materials.add(Color::srgb(0.55, 0.54, 0.51))),
    Transform::from_xyz(0.0, 1.25, 0.0),
    Weathered::concrete(),
));
```

- **Your material, plus the weather.** The colour, the textures, the lights and
  the shadows are `StandardMaterial`'s.
- **One uniform, no textures**, so WebGL2 draws what the desktop does.
- **No two alike.** The stains come from where a thing stands. Boxes of the
  same size and look share one material.

![A container up close: ribs, rust, chipped edges](close.jpg)

## The looks

`concrete` · `panels` · `stone` · `bricks` · `planks` · `metal` · `paint` ·
`container` · `rock`

They don't change your colour, so give a brick wall a brick's.

```rust
Weathered::paint().amount(0.5)            // half as worn; 2.0 is a ruin
Weathered::stone().snowy()                // snow on top
Weathered::rock().dusted(0.6, [0.1, 0.2, 0.05])   // moss
Weathered::paint().moving()               // for what moves, or the stains swim
Weathered::paint().ground(0.0)            // for a box standing on another
Weathered::metal().edges(Edges::Cylinder) // rims wear, courses go round
Weathered::bricks().scaled(10.0)          // for a game that isn't in metres
```

Every part is a public field: `Weathered { streaks: 0.0, ..Weathered::bricks() }`.
Change the component while the game runs and it follows. Remove it and the
plain material comes back.

## A whole model

```rust
commands.spawn((WorldAssetRoot(house), WeatheredScene(Weathered::concrete())));
```

`house` is a glTF's scene. Every mesh in it gets the weather, over its own textures. It is a quick way to
make two asset packs look like one game.

It shows most on big, flat things: walls, buildings, vehicles. On a helmet or a
gun it is a light film of dust, unless you turn `amount` up, draw it finer with
`scaled(0.3)`, or let it snow.

## Good to know

- Sizes are life-size in metres.
- Edges wear on boxes, and on cylinders if you say so. Any other mesh gets
  everything else.
- While it is on, the entity has a `MeshMaterial3d<WeatheredMaterial>` in place
  of its `StandardMaterial`. Change the `StandardMaterial` asset and it
  follows; or insert a new one.
- Not for characters: on a skinned mesh the stains swim as it moves.
- It sets a `MeshTag` on the entity if there isn't one.
- It is a longer shader than the plain one. Over a whole screen on a weak GPU,
  turn down the resolution first.

Bevy 0.20. MIT. From the shader on the walls of
[oneshot](https://github.com/AnthonE/oneshot).
