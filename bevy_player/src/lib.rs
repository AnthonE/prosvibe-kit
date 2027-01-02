//! A player for Bevy, in first or third person, that feels good before you
//! touch a number. No physics engine: mark what it stands on [`Solid`].
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_player::{Player, PlayerCamera, PlayerPlugin, Solid};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, PlayerPlugin))
//!         .add_systems(Startup, setup)
//!         .run();
//! }
//!
//! fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
//!     let ground = meshes.add(Plane3d::default().mesh().size(50.0, 50.0));
//!     commands.spawn((Mesh3d(ground), Solid));
//!     commands.spawn((Player::shooter(), Transform::from_xyz(0.0, 1.0, 0.0)));
//!     commands.spawn((Camera3d::default(), PlayerCamera::first_person()));
//! }
//! ```
//!
//! Keyboard and mouse, a pad and a touchscreen all work: see [`Controls`].
//! [`Footstep`], [`Jumped`] and [`Landed`] are messages, for your sounds and
//! dust. [`Figure`] makes a model lean, squash and turn; [`Held`] makes a
//! thing in the hand sway and kick; [`Shake`] shakes the camera.

mod body;
mod camera;
mod figure;
mod input;
mod solid;
mod spring;

use bevy::input::InputSystems;
use bevy::prelude::*;

pub use body::{Body, Look, Player, Steer};
pub use camera::{Held, PlayerCamera, Shake};
pub use figure::Figure;
pub use input::{Controls, TouchButton, TouchStick};
pub use solid::{Hit, NotSolid, Solid, Solids};

/// Moves every [`Player`], its camera and what it holds.
pub struct PlayerPlugin;

/// When it all happens.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlayerSystems {
    /// The keys are read into [`Steer`] and [`Look`]: in `PreUpdate`. Change
    /// them in `Update`.
    Read,
    /// Players walk, then cameras and figures follow: in `PostUpdate`, before
    /// transforms are passed down. The messages are written here, so `Update`
    /// reads them a frame later.
    Move,
}

/// A foot came down.
#[derive(Message, Clone, Copy, Debug)]
pub struct Footstep {
    pub player: Entity,
    pub at: Vec3,
    pub left: bool,
    /// Metres a second: louder for a run.
    pub speed: f32,
    /// What it came down on.
    pub on: Option<Entity>,
}

/// A player left the ground by jumping.
#[derive(Message, Clone, Copy, Debug)]
pub struct Jumped {
    pub player: Entity,
    pub at: Vec3,
    /// A second jump, off nothing.
    pub in_air: bool,
}

/// A player came down.
#[derive(Message, Clone, Copy, Debug)]
pub struct Landed {
    pub player: Entity,
    pub at: Vec3,
    /// How fast it was falling, metres a second. Past 12 hurts.
    pub speed: f32,
    pub on: Option<Entity>,
}

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Solids>()
            .init_resource::<Controls>()
            .init_resource::<TouchStick>()
            .init_resource::<input::Fingers>()
            .add_observer(input::take_finger)
            .add_message::<Footstep>()
            .add_message::<Jumped>()
            .add_message::<Landed>()
            .add_message::<Shake>()
            .add_systems(
                PreUpdate,
                (input::grab, input::read)
                    .chain()
                    .in_set(PlayerSystems::Read)
                    .after(InputSystems)
                    // A finger on a button is known to be by then.
                    .after(bevy::picking::PickingSystems::Last),
            )
            .add_systems(
                PostUpdate,
                (
                    solid::gather,
                    walk,
                    (camera::follow, figure::pose),
                    camera::hold,
                    input::follow_browser,
                )
                    .chain()
                    .in_set(PlayerSystems::Move)
                    .before(TransformSystems::Propagate),
            );
    }
}

fn walk(
    time: Res<Time>,
    solids: Res<Solids>,
    mut players: Query<(
        Entity,
        &Player,
        &Steer,
        &mut Look,
        &mut body::Body,
        &mut Transform,
    )>,
    mut steps: MessageWriter<Footstep>,
    mut jumps: MessageWriter<Jumped>,
    mut lands: MessageWriter<Landed>,
) {
    let tick = 1.0 / body::HZ;
    let dt = time.delta_secs();
    for (player, p, steer, mut look, mut b, mut t) in &mut players {
        // Where it was put: at first, or by hand since.
        if !b.started || t.translation.distance_squared(b.drawn) > 1e-8 {
            let to = t.translation;
            let (v, waited) = (b.velocity, b.waited);
            b.put(to);
            (b.velocity, b.waited) = (v, waited);
            b.drawn = to;
        }
        // Held up until the ground is there.
        if b.waited >= 0.0 {
            if solids.loading() && b.waited < 30.0 {
                b.waited += dt;
                continue;
            }
            b.waited = -1.0;
        }
        // Carried by what it stands on.
        b.carried = Vec3::ZERO;
        if let Some((e, was)) = b.on {
            match solids.place(e) {
                Some(now) if now != was => {
                    let by = now.affine() * was.affine().inverse();
                    let to = by.transform_point3(b.feet);
                    let d = to - b.feet;
                    b.feet += d;
                    b.before += d;
                    if dt > 0.0 {
                        b.carried = d / dt;
                    }
                    let ahead = by.transform_vector3(Vec3::NEG_Z);
                    let turned = (-ahead.x).atan2(-ahead.z);
                    if turned.abs() > 1e-6 {
                        look.yaw += turned;
                    }
                    b.on = Some((e, now));
                }
                Some(_) => {}
                None => b.on = None,
            }
        }
        b.owed += dt.min(0.1);
        while b.owed >= tick {
            b.owed -= tick;
            let mut beats = [None; 4];
            let mut n = 0;
            b.tick(p, steer, look.yaw, &solids, |x| {
                if n < 4 {
                    beats[n] = Some(x);
                    n += 1;
                }
            });
            let at = b.feet;
            let on = b.on.map(|o| o.0);
            for beat in beats.into_iter().flatten() {
                match beat {
                    body::Beat::Jumped { in_air } => {
                        // With the speed of what it jumped off.
                        if !in_air {
                            let c = b.carried;
                            b.velocity += Vec3::new(c.x, c.y.max(0.0), c.z);
                        }
                        jumps.write(Jumped { player, at, in_air });
                    }
                    // Put down on the ground, it didn't land.
                    body::Beat::Landed { speed } if speed < 1.5 => {}
                    body::Beat::Landed { speed } => {
                        lands.write(Landed {
                            player,
                            at,
                            speed,
                            on,
                        });
                    }
                    body::Beat::Step { left } => {
                        steps.write(Footstep {
                            player,
                            at,
                            left,
                            speed: b.speed(),
                            on,
                        });
                    }
                }
            }
        }
        b.drawn = b.between(b.owed / tick);
        if t.translation != b.drawn {
            t.translation = b.drawn;
        }
    }
}
