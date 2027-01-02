//! The game itself: find every spark, quickly. Put your own here.

use bevy::prelude::*;
use bevy_menus::{Menu, Menus, Settings};
use bevy_player::Shake;
use bevy_popfx::{Pop, PopFx, Throw};

use crate::player::You;
use crate::world::height;
use crate::Stage;

/// Where the sparks are: across, and how far over the land.
const SPARKS: [(f32, f32, f32); 8] = [
    (0.0, 1.0, 8.0),    // straight ahead
    (0.0, 6.2, -4.0),   // on the tower
    (-15.0, 0.9, -9.0), // on the hill
    (-9.5, 2.9, 11.2),  // on the crates
    (12.0, 0.7, 13.0),  // under the arch
    (39.4, 7.6, 6.0),   // at the end of the posts
    (-15.0, 0.0, -4.0), // across on the raft: its height is found below
    (14.0, 1.0, -18.0), // by itself in the grass
];

/// How near is near enough.
const REACH: f32 = 1.3;

pub fn plugin(app: &mut App) {
    app.init_resource::<Run>()
        .add_message::<Found>()
        .add_systems(OnEnter(Stage::Play), start)
        .add_systems(Update, bob)
        .add_systems(Update, (clock, find).chain().run_if(in_state(Stage::Play)))
        .add_systems(OnEnter(Stage::Won), won);
}

/// How this go is going.
#[derive(Resource, Default)]
pub struct Run {
    pub found: usize,
    pub of: usize,
    pub secs: f32,
    /// The quickest yet.
    pub best: Option<f32>,
}

/// A spark was found, there.
#[derive(Message)]
pub struct Found(pub Vec3);

#[derive(Component)]
struct Spark {
    home: Vec3,
}

fn start(
    mut commands: Commands,
    mut run: ResMut<Run>,
    old: Query<Entity, With<Spark>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    *run = Run {
        of: SPARKS.len(),
        best: run.best,
        ..default()
    };
    let shape = meshes.add(Sphere::new(0.28).mesh().ico(3).expect("3 is few enough"));
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.62, 0.08),
        emissive: LinearRgba::rgb(1.5, 0.55, 0.02),
        ..default()
    });
    for home in places() {
        commands.spawn((
            Mesh3d(shape.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_translation(home),
            bevy::light::NotShadowCaster,
            Spark { home },
        ));
    }
}

pub fn places() -> impl Iterator<Item = Vec3> {
    SPARKS.iter().enumerate().map(|(i, &(x, up, z))| {
        let y = if i == 6 {
            // On the pillar, as high as the tower.
            height(0.0, -4.0) + 5.0 + 1.0
        } else {
            // Over the sea it is measured from there.
            height(x, z).max(-3.0) + up
        };
        Vec3::new(x, y, z)
    })
}

fn bob(time: Res<Time>, mut sparks: Query<(&Spark, &mut Transform)>) {
    for (s, mut t) in &mut sparks {
        let k = time.elapsed_secs() * 2.0 + s.home.x;
        t.translation = s.home + Vec3::Y * k.sin() * 0.12;
        t.scale = Vec3::splat(1.0 + (k * 1.7).sin() * 0.06);
    }
}

/// `Time` stands still while the pause menu is up, and so does this.
fn clock(time: Res<Time>, mut run: ResMut<Run>) {
    run.secs += time.delta_secs();
}

fn find(
    mut commands: Commands,
    player: Single<&Transform, With<You>>,
    sparks: Query<(Entity, &Transform), With<Spark>>,
    mut run: ResMut<Run>,
    mut fx: ResMut<PopFx>,
    mut shakes: MessageWriter<Shake>,
    mut found: MessageWriter<Found>,
    mut next: ResMut<NextState<Stage>>,
) {
    // From its middle, not its feet.
    let me = player.translation + Vec3::Y * 0.9;
    for (e, t) in &sparks {
        if t.translation.distance(me) > REACH {
            continue;
        }
        commands.entity(e).despawn();
        run.found += 1;
        fx.throw(
            Pop::Pickup,
            Throw::at(t.translation)
                .tinted(Color::srgb(1.0, 0.8, 0.3))
                .scaled(1.5),
        );
        shakes.write(Shake::all(0.2));
        found.write(Found(t.translation));
        info!("spark {} of {}", run.found, run.of);
        if run.found == run.of {
            next.set(Stage::Won);
        }
    }
}

/// A time as it is read: 1:05.3
pub fn time(secs: f32) -> String {
    let tenths = (secs.max(0.0) * 10.0) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// A menu made on the spot, for what it has to say.
fn won(mut run: ResMut<Run>, mut menus: ResMut<Menus>, mut settings: ResMut<Settings>) {
    let record = run.best.is_none_or(|b| run.secs < b);
    if record {
        run.best = Some(run.secs);
    }
    let best = time(run.best.unwrap_or(run.secs));
    let menu = Menu::new("All of them!")
        .under(if record {
            format!("{}, your best yet", time(run.secs))
        } else {
            format!("{}. Your best is {best}", time(run.secs))
        })
        .close("Again", "play")
        .close("To the title", "leave");
    menus.add("won", menu, &mut settings);
    menus.open("won");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::START;

    #[test]
    fn every_spark_is_over_the_land_and_the_sea() {
        for p in places() {
            assert!(p.y > height(p.x, p.z) + 0.4 && p.y > 0.5, "{p}");
        }
        assert!(START.y > height(START.x, START.z) && height(START.x, START.z) > 1.0);
    }

    #[test]
    fn a_time_reads_as_one() {
        assert_eq!(time(65.37), "1:05.3");
        assert_eq!(time(0.0), "0:00.0");
    }
}
