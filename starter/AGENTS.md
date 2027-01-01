# AGENTS.md

A small 3D game in Rust, on Bevy **0.20**, with the plugins of
[prosvibe-kit](https://github.com/AnthonE/prosvibe-kit). It runs on the desktop, in
a browser (WebGL2) and on a phone, from the same code.

## Where things are

| | |
|---|---|
| `src/main.rs` | The plugins, and `Stage`: `Title`, `Play`, `Won` |
| `src/world.rs` | The island. `height(x, z)` is the land, `put(...)` stands a solid thing on it |
| `src/player.rs` | The robot, the camera, its dust, falling in the sea |
| `src/goal.rs` | The rules: the sparks, the clock, winning. A new game replaces this |
| `src/hud.rs` | What is on the screen while playing |
| `src/menus.rs` | Title, pause, settings. `apply` is what each setting does |
| `src/sounds.rs` | Every sound |
| `web/index.html`, `web.sh` | The web page, and what builds it |

Each file is a Bevy plugin: `pub fn plugin(app: &mut App)`. Put a new thing in a
new file, and add it to the list in `main.rs`. Files talk by messages: `goal.rs`
writes `Found`, `sounds.rs` hears it.

## Check your work

```bash
cargo clippy
```

```bash
cargo test
```

Both are quick after the first time. Run them after every change, and fix what
they say. The test in `main.rs` plays the whole game with no window, and wins: change
it with the rules, and it goes on telling you that the game works. `cargo run` opens
a window. If you can't see a screen, say that you
haven't seen it run.

To see it in a browser: `./web.sh serve`, then http://localhost:8080.

## Bevy 0.20: what is different from older code

What you remember is likely older. When the compiler disagrees, read the source
of the version in use, under `~/.cargo/registry/src/*/bevy*-0.20*/`.

- Events that are read later are **messages**: `#[derive(Message)]`,
  `app.add_message::<T>()`, `MessageWriter`, `MessageReader`.
- Events on one entity are **observers**: `commands.spawn(..).observe(|e: On<PointerClick>| ..)`.
- No bundles: spawn components in a tuple. `Camera3d::default()`, `Mesh3d(handle)`,
  `MeshMaterial3d(handle)`, `ChildOf(parent)`.
- Buttons are `bevy::ui_widgets::Button` with `On<Activate>`.
- Shaders are WESL: `import bevy_pbr::...;`, not `#import`.
- `border_radius` is a field of `Node`.

## The plugins

Lengths are metres, +Y is up, and things face −Z.

**bevy_player**: walking, with no physics engine.

- `Solid` on anything with a mesh, or on a glTF's root, makes it stand-on-able. It can
  move, and carries who is on it. `NotSolid` takes a part out.
- `Player::platformer()`, `::shooter()`, `::survival()`. Every number is a field.
- Its `Transform` is its feet: write it to move the player. `Body` has `velocity`,
  `grounded`, `crouched`, `speed()`. `body.push(Vec3::Y * 12.0)` throws it.
- `PlayerCamera::third_person()` or `first_person()`, on the `Camera3d`.
- `Figure` on a child leans and squashes it. `figure.hit(away)` makes it reel.
- `Held` on a child of the camera sways a gun or a torch. `held.kick(1.0)`.
- Messages: `Footstep`, `Jumped`, `Landed`. To shake the camera, write
  `Shake::all(0.3)` or `Shake::at(place, 1.0)`.
- `Res<Solids>`: `solids.ray(from, way, 100.0)` gives a `Hit` with `at`, `normal`,
  `distance` and `entity`. Use it for shots, sight and the ground under an enemy.
- A walker that isn't the player: `Player { controlled: false, ..Player::survival() }`,
  and write its `Steer` and `Look` each frame.

**bevy_menus**: see `menus.rs`. `.close("Play", "play")` comes back as `MenuPressed` with that id.
`Res<Settings>`: `.number(id)`, `.on(id)`, `.pick(id)`, `.key(id)`. `ResMut<Menus>`:
`.open(name)`, `.close()`, `.is_open()`.

**bevy_popfx**: `ResMut<PopFx>`.
`fx.throw(Pop::Explosion, Throw::at(place).toward(normal).tinted(color).scaled(2.0))`.
`Sparks Dust Plume Muzzle Explosion Splash Blood Leaves Pickup Magic Fire Smoke`.
`Fire` and `Smoke` are one wisp: throw one every few frames.

**bevy_worklet_audio**: in place of Bevy's own audio, which breaks up in a browser.
`audio.play(&clip, Sound::at(place).volume(0.6).pitch(1.1))`, on `ResMut<Audio>`, where
`clip` is a `Handle<Clip>`. A loop is a `LoopingSound` on an entity. Use `.mp3`.

**bevy_weathered**: `Weathered::concrete() bricks() stone() planks() paint() metal()
container() rock() panels()` on a plain box with a `StandardMaterial`. `.moving()` for
what moves, `.edges(Edges::Cylinder)` for a cylinder.

**bevy_meadow**: `Meadow` on the ground. `NoGrass::circle(1.5)` or `rect(4.0, 6.0)`
on what stands in it. `ResMut<Wind>`: `.strength`, `.blast(place, 1.0)`.

**bevy_plates**: on any UI `Node`. `Plate::panel() soft() button() call() frame()`,
`Gauge::health(0.8)`, `Cooldown::new(4.0)`. `skin.plate(Plate::panel())`, with
`Res<MenuSkin>`, matches the menus.

Each has a README with more, at
`https://github.com/AnthonE/prosvibe-kit/tree/main/bevy_player` and so on. 162 free
sounds are listed, with what each sounds like, in
`https://github.com/AnthonE/prosvibe-kit/blob/main/sounds/sounds.json`.

## Rules

- **The game runs in `Stage::Play`.** Give rules `.run_if(in_state(Stage::Play))`, and
  what belongs to one go `DespawnOnExit(Stage::Play)`, or it is still there the
  next time.
- **Use `Time`, not `Time<Real>`**, for anything in the game: the pause menu stops
  the first.
- **It must run in a browser.** WebGL2 only: no compute shaders, no storage buffers.
  No threads, no files written, no `std::time::Instant`.
- **Sounds go in `sounds.rs`**, started by a message.
- **Every button works by touch too.** A phone has a stick, a look and a jump. If
  the game needs another action, give it a button on the screen in `hud.rs`.
- Change one thing at a time, and keep it running.

## What goes wrong

- **A query conflict panics as the game starts, not as it builds.** Two queries in
  one system that could both reach the same component, one of them `&mut`, need
  `With` and `Without` filters that keep them apart.
- **A `Single` with nothing to find skips its system in silence.** If a system
  seems never to run, look there first.
- **Nothing is heard before the first click**, in any browser.
- **A mesh of thousands of triangles that is `Solid` and moves every frame is slow.**
  Mark a simple hidden one instead.
- **Trees, rocks, many of one thing**: make the mesh and the material once, and clone
  the handles.
- `Cargo.lock` holds the exact versions. `cargo update` brings the kit's latest, and
  may change more than you wanted.
