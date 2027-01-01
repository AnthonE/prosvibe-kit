//! Every sound, in one place. A system somewhere else writes a message, and it is
//! heard here.
//!
//! More sounds, free: https://anthone.github.io/prosvibe-kit/sounds.html

use bevy::prelude::*;
use bevy_menus::MenuBeat;
use bevy_player::{Footstep, Jumped, Landed};
use bevy_worklet_audio::{Audio, Clip, LoopingSound, Sound, WorkletAudioPlugin};

use crate::goal::Found;
use crate::player::Splashed;
use crate::Stage;

pub fn plugin(app: &mut App) {
    app.add_plugins(WorkletAudioPlugin::default())
        .add_message::<Splashed>()
        .add_systems(PreStartup, load)
        .add_systems(Startup, wind)
        .add_systems(Update, (moves, splash, goal, menus))
        .add_systems(OnEnter(Stage::Won), won);
}

#[derive(Resource)]
struct Sounds {
    step: Vec<Handle<Clip>>,
    jump: Vec<Handle<Clip>>,
    jump_again: Vec<Handle<Clip>>,
    land: Vec<Handle<Clip>>,
    found: Vec<Handle<Clip>>,
    splash: Handle<Clip>,
    respawn: Handle<Clip>,
    win: Handle<Clip>,
    wind: Handle<Clip>,
    hover: Handle<Clip>,
    click: Handle<Clip>,
    open: Handle<Clip>,
    close: Handle<Clip>,
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    // mp3, because every browser plays it.
    let one = |name: &str| assets.load(format!("sounds/{name}.mp3"));
    let some = |name: &str, n: usize| (1..=n).map(|i| one(&format!("{name}_{i}"))).collect();
    commands.insert_resource(Sounds {
        step: some("step", 5),
        jump: some("jump", 3),
        jump_again: some("jump_double", 2),
        land: some("land", 3),
        found: some("pickup", 3),
        splash: one("splash_1"),
        respawn: one("respawn"),
        win: one("win"),
        wind: one("wind"),
        hover: one("hover"),
        click: one("click"),
        open: one("open"),
        close: one("close"),
    });
}

/// It never stops.
fn wind(mut commands: Commands, sounds: Res<Sounds>) {
    commands.spawn(LoopingSound::new(
        sounds.wind.clone(),
        Sound::default().volume(0.35),
    ));
}

/// Another take each time, at not quite the same pitch, or it sounds like a
/// machine.
fn vary(clips: &[Handle<Clip>], n: &mut usize) -> (Handle<Clip>, f32) {
    *n += 1;
    let pitch = 0.94 + (*n * 7 % 13) as f32 * 0.01;
    (clips[*n * 3 % clips.len()].clone(), pitch)
}

fn moves(
    mut steps: MessageReader<Footstep>,
    mut jumps: MessageReader<Jumped>,
    mut lands: MessageReader<Landed>,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut n: Local<usize>,
) {
    let mut play = |clips: &[Handle<Clip>], at: Vec3, volume: f32| {
        let (clip, pitch) = vary(clips, &mut n);
        audio.play(&clip, Sound::at(at).volume(volume).pitch(pitch));
    };
    for s in steps.read() {
        play(&sounds.step, s.at, 0.08 + 0.025 * s.speed.min(9.0));
    }
    for j in jumps.read() {
        let clips = if j.in_air {
            &sounds.jump_again
        } else {
            &sounds.jump
        };
        play(clips, j.at, 0.35);
    }
    for l in lands.read() {
        play(&sounds.land, l.at, (l.speed * 0.055).min(0.8));
    }
}

fn splash(mut splashes: MessageReader<Splashed>, sounds: Res<Sounds>, mut audio: ResMut<Audio>) {
    for s in splashes.read() {
        audio.play(&sounds.splash, Sound::at(s.0).volume(0.8));
        audio.play(&sounds.respawn, Sound::default().volume(0.4).delay(0.25));
    }
}

fn goal(
    mut found: MessageReader<Found>,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut n: Local<usize>,
) {
    for f in found.read() {
        let (clip, pitch) = vary(&sounds.found, &mut n);
        audio.play(&clip, Sound::at(f.0).volume(0.7).pitch(pitch));
    }
}

fn won(sounds: Res<Sounds>, mut audio: ResMut<Audio>) {
    audio.play(&sounds.win, Sound::default().volume(0.7).delay(0.3));
}

fn menus(mut beats: MessageReader<MenuBeat>, sounds: Res<Sounds>, mut audio: ResMut<Audio>) {
    for b in beats.read() {
        let (clip, volume) = match b {
            MenuBeat::Moved => (&sounds.hover, 0.25),
            MenuBeat::Changed => (&sounds.hover, 0.4),
            MenuBeat::Pressed => (&sounds.click, 0.5),
            MenuBeat::Opened => (&sounds.open, 0.4),
            MenuBeat::Back => (&sounds.close, 0.4),
        };
        audio.play(clip, Sound::default().volume(volume));
    }
}
