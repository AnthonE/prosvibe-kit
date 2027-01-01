# bevy_plates

Game-style UI for Bevy: panels, buttons, health bars, orbs and cooldowns, one
component each. No textures.

![A game's UI: bars, orbs, a hotbar and three cards](plates.jpg)

Everything there but the icons and the words is this plugin.

**[Play with it](https://anthone.github.io/prosvibe-kit/?page=hud)**

```toml
[dependencies]
bevy_plates = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_plates::{Gauge, Plate, PlatesPlugin};

App::new().add_plugins((DefaultPlugins, PlatesPlugin));

commands.spawn((
    Node { width: px(320), padding: UiRect::all(px(20)), ..default() },
    Plate::panel(),
    children![(
        Node { width: percent(100), height: px(22), ..default() },
        Gauge::health(0.8),
    )],
));
```

It works on any `Node`, so your layout stays as it is. The rim is drawn inside
the node: give a panel some padding.

## Panels and buttons

| | |
|---|---|
| `Plate::panel()` | Cut corners, an inlaid line, a gem in the top |
| `Plate::soft()` | A little see-through, for what sits over the game |
| `Plate::tooltip()`, `Plate::inset()` | A tooltip, and a darker pane inside a panel |
| `Plate::button()` | A button |
| `Plate::call()` | The one to press now: it glows, and a sheen crosses it |
| `Plate::frame()` | Only the rim. Put it on the same node as an `ImageNode` |
| `Plate::card()` | A tall card with a band for its title |
| `Plate::danger()` | Red round the screen's edge while health is low |

On a button it lights under the pointer, sinks when pressed, and goes grey with
`InteractionDisabled`. That works with `bevy::ui_widgets::Button` and with the
older `Interaction`. To choose those looks yourself, add `PlateStates`.

## Your own look

![The same UI in four looks](skins.jpg)

Any colour can be the metal, and any colour the slab:

```rust
Plate::panel().metal(Metal::SILVER).slab(Color::srgb(0.10, 0.17, 0.27));

// Neon.
Plate { rim: 1.5, veins: 0.0, grain: 0.0, ..Plate::panel() }
    .gem(0.0)
    .metal(Color::srgb(0.25, 0.95, 0.90))
    .glow(Color::srgba(0.25, 0.95, 0.90, 0.16));

// Round corners: the node's own `border_radius`.
Plate::button().rounded();
```

`.runner(1.0)` sends a light round the rim, for what is picked. `.prism()`
turns the metal through the colours, for what is rare. Every number is a field
on [`Plate`](src/plate.rs).

## Bars and orbs

```rust
Gauge::health(0.8)              // green, beats red under a quarter
Gauge::mana(0.5)                // blue
Gauge::enemy(1.0)               // red
Gauge::progress(0.3)            // gold
Gauge::new(color, 0.5)          // yours
Gauge::enemy(0.8).upright()     // fills from the bottom: an orb, in a round node
```

Set `gauge.value` and the rest happens: what was lost stays a moment, then
drains. `shield` adds a pale stretch past the end.

## Cooldowns

Put one over an icon and start it. It counts down by itself, and flashes when
it is ready.

```rust
commands.spawn((Node { width: px(58), height: px(58), ..default() }, Cooldown::new(4.0)));

if cooldown.ready() {
    cooldown.start();
}
```

`Rule::gem()` is the line under a title.

## Good to know

- Each panel, bar and button is a draw call of its own. A whole HUD is a few
  dozen, which is fine. For a list of hundreds of rows, use plain
  `BackgroundColor` on the rows.
- Lengths are in UI pixels, so it is as sharp on a phone as on a big screen.
- A `Gauge` or a `Plate` needs a size from your layout: an empty node with no
  width draws nothing.
- The fonts in the picture are Cinzel and Roboto Condensed, both free. They are
  in [`demo/assets`](../demo/assets).
- It needs Bevy 0.20 with its UI on, which it is unless you turned the default
  features off.

MIT. From our game [Eloram](https://github.com/AnthonE/Eloram).
