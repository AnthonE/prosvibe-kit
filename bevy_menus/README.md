# bevy_menus

Title, pause and settings menus for Bevy, in a few lines. They work with a
mouse, keys, a pad and a finger. What the player sets is saved.

![A title screen and its settings](menus.jpg)

**[Play it](https://anthone.github.io/prosvibe-kit/?page=menu)**: a small game with
these menus on it.

```toml
[dependencies]
bevy_menus = { git = "https://github.com/AnthonE/prosvibe-kit" }
```

```rust
use bevy::prelude::*;
use bevy_menus::{Menu, MenuPlugin};

App::new().add_plugins((
    DefaultPlugins,
    MenuPlugin::new("my-game")
        .menu("title", Menu::title("My Game")
            .close("Play", "play")
            .open("Settings", "settings")
            .quit("Quit"))
        .menu("pause", Menu::new("Paused")
            .pauses()
            .close("Resume", "resume")
            .open("Settings", "settings"))
        .menu("settings", Menu::new("Settings")
            .slider("Volume", "volume", 0.0..=1.0, 0.8)
            .toggle("Camera shake", "shake", true)
            .key("Jump", "jump", KeyCode::Space))
        .start("title")
        .pause("pause"),
));
```

That is the whole of it: no layout, no focus to manage, no save file. Esc and a
pad's Start pause the game, and a touchscreen gets a pause button.

## Hear a button

Each has a name of yours. It comes back when it is pressed:

```rust
fn presses(mut presses: MessageReader<MenuPressed>) {
    for p in presses.read() {
        if p.id == "play" { /* start */ }
    }
}
```

| | |
|---|---|
| `.close("Play", "play")` | Closes the menus and tells you |
| `.button("Save", "save")` | Tells you, and the menu stays |
| `.ask("Leave", "leave", "Back to the title?")` | Asks yes or no first |
| `.open("Settings", "settings")` | Opens another menu, which gets a Back button |
| `.quit("Quit")` | Leaves the game. In a browser it isn't there |

## Read a setting

```rust
fn jump(keys: Res<ButtonInput<KeyCode>>, settings: Res<Settings>) {
    if keys.just_pressed(settings.key("jump")) { /* hop */ }
}
```

| | |
|---|---|
| `.slider("Volume", "volume", 0.0..=1.0, 0.8)` | `settings.number("volume")` |
| `.toggle("Camera shake", "shake", true)` | `settings.on("shake")` |
| `.choice("Quality", "quality", ["Low", "High"], 1)` | `settings.pick("quality")`, from 0 |
| `.key("Jump", "jump", KeyCode::Space)` | `settings.key("jump")` |
| `.reset("Reset")` | Puts them all back, after asking |

To apply them all, once at the start and again when one changes:

```rust
app.add_systems(Update, apply.run_if(resource_changed::<Settings>));
```

Settings are kept in the browser, or in a small text file in the player's own
settings folder. A key that is taken from another action swaps the two, so nothing
is ever left without one.

Also `.label("Sound")` for a heading, `.text("How to play…")`, and `.note("…")` for
a small line under the last row.

## The look

```rust
MenuPlugin::new("my-game").skin(MenuSkin::frost())
```

`forge`, `frost`, `neon` and `candy`, or your own colours: it is a resource, and you
can change it while the game runs. Give it your fonts with
`.fonts(title, rest)`. `skin.plate(Plate::panel())` puts the rest of your UI in
the same look.

It is drawn with [`bevy_plates`](../bevy_plates), and scales itself from a phone to
a big screen.

## With a player

For a first-person game add `.takes_mouse()`: the mouse is the game's when no
menu is up. With [`bevy_player`](../bevy_player):

```rust
fn gate(menus: Res<Menus>, mut controls: ResMut<Controls>) {
    controls.enabled = !menus.is_open();
}
```

## Sounds

`MenuBeat` says when the focus moves, a button is pressed or a setting changes. The
[sounds](../sounds/) have one for each, in `ui/`.

## Good to know

- `.pauses()` stops `Time`. Anything on `Time<Real>` goes on.
- It needs a camera, as all Bevy UI does.
- Open one yourself with `menus.open("shop")`, on the `Menus` resource.
- Only keyboard keys can be changed: not the mouse's buttons, nor a pad's.
- The words are yours, so it speaks any language your font does. Only "Yes",
  "No", "On", "Off", "Press a key" and the key names are in English.

MIT. The focus is after the one in our shooter,
[oneshot](https://github.com/AnthonE/oneshot), and so is the key table.
