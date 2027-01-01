#!/usr/bin/env python3
"""Make the pack: ogg/, mp3/ and sounds.json.

    python3 -I sounds/build.py path/to/Eloram [--sheets DIR] [--only fire,ui/click]

The sounds are the game Eloram's (github.com/AnthonE/Eloram, `art/tools/sounds.py`):
synthesis and Kenney's CC0 recordings, layered, trimmed to their start and
levelled. They are made again here from that, under names for any game. The few
that need a recording Eloram's repository doesn't hold are taken from its own
finished files instead. What a jam needs and Eloram hadn't is in EXTRA, below,
made with the same tools.

Every file is decoded again and measured; a bad one fails the run. Needs numpy,
Pillow (--sheets) and ffmpeg with libvorbis and libmp3lame.
"""
import argparse
import importlib.util
import json
import multiprocessing as mp
import os
import shutil
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))

# Eloram's families of magic and weapons, and the moments each has.
FAMILY = {
    "ember": "fire", "frost": "ice", "tide": "water", "wind": "wind", "dusk": "shadow",
    "growth": "nature", "stone": "earth", "bronze": "holy", "steel": "steel",
}
MOMENT = {
    "cast": "cast", "launch": "throw", "impact": "hit", "blast": "explode", "windup": "windup",
    "dash": "dash", "buff": "buff", "ult": "ultimate",
}
# The rest, one by one: Eloram's name, ours, and what it is where its own words are about its
# game.
NAMES = {
    "auto.swing": ("combat/swing", None),
    "auto.hit": ("combat/hit", None),
    "minion.swing": ("combat/swing_small", None),
    "minion.hit": ("combat/hit_small", None),
    "minion.shot": ("combat/zap", None),
    "minion.siege": ("combat/cannon", None),
    "minion.die": ("combat/crumble", None),
    "turret.shot": ("combat/tower_shot", "a tower's bolt: a charged zap and whoosh"),
    "turret.hit": ("combat/tower_hit", "a heavy bolt striking: a crackling thump"),
    "turret.warn": ("combat/alarm", "something has seen you: a low rising warning tone"),
    "turret.fall": ("combat/tower_fall", "a tower coming down: a crack and a roar of falling stone"),
    "inhibitor.fall": ("combat/crystal_break", "a great crystal breaking: a ringing shatter and boom"),
    "nexus.fall": ("combat/collapse", "everything coming down: a huge shatter and a long falling roar"),
    "shield.up": ("combat/shield", None),
    "status.stun": ("status/stun", None),
    "status.root": ("status/root", None),
    "status.silence": ("status/silence", None),
    "status.slow": ("status/slow", None),
    "status.airborne": ("status/launched", None),
    "status.shove": ("status/shove", None),
    "status.reveal": ("status/reveal", None),
    "status.immune": ("status/cleanse", None),
    "empowered": ("status/strength", None),
    "hasted": ("status/speed", None),
    "heal": ("status/heal", None),
    "blink": ("player/teleport", "there at once: a sharp zip and a pop"),
    "step": ("player/step_snow", "a footstep: a soft crunch of snow on stone"),
    "death.champion": ("player/fall", "someone falls: a heavy body-fall and a low swell"),
    "death.own": ("player/die", None),
    "respawn": ("player/respawn", "back again: a soft rising whoosh and chime"),
    "level.up": ("player/level_up", None),
    "tag.throw": ("player/snowball_throw", None),
    "tag.hit": ("player/snowball_hit", None),
    "tag.dash": ("player/rush", "a rush forward: a long swish"),
    "relic.take": ("reward/potion", "a potion drunk: a bright bubbling heal"),
    "relic.beam": ("reward/beam", "a beam about to fall: a rising hum"),
    "augment.proc": ("reward/tick", "something small goes right: a little magical tick"),
    "gold.coin": ("reward/coin", "a coin: one bright plink"),
    "takedown.x1": ("reward/streak_1", "a kill: a punchy low hit, one bright note up and a few coins"),
    "takedown.x2": ("reward/streak_2", "two running: the hit, two notes up and more coins"),
    "takedown.x3": ("reward/streak_3", "three running: the hit, three notes up and a spill of coins"),
    "takedown.x4": ("reward/streak_4", "four running: a heavier hit, four notes up and a shower of coins"),
    "takedown.x5": ("reward/streak_5", "five running: the heaviest hit, a run of notes to a ringing chord"),
    "takedown.assist": ("reward/assist", "a hand in it: a soft two-note chime and a coin or two"),
    "ui.click": ("ui/click", None),
    "ui.buy": ("ui/buy", None),
    "ui.sell": ("ui/sell", None),
    "ui.level": ("ui/point_up", "a point spent: a short bright tick up"),
    "ui.card": ("ui/cards_dealt", "cards dealt: three soft flips"),
    "ui.augment": ("ui/choose", "a choice made: a shimmering confirm"),
    "ui.reroll": ("ui/shuffle", "a quick shuffle of cards"),
    "ui.error": ("ui/error", None),
    "ui.found": ("ui/found", "something found: a bright rising chime"),
    "ui.ready": ("ui/ready", None),
    "ui.tick": ("ui/countdown", None),
    "ui.vote": ("ui/horn", "a two-note horn"),
    "ping.look": ("ping/look", "look here: a short clear bell"),
    "ping.danger": ("ping/danger", "careful: a sharp two-tone warning"),
    "ping.coming": ("ping/coming", "on my way: a quick rising run"),
    "ping.gone": ("ping/missing", "where did they go: a questioning two-note fall"),
    "ping.attack": ("ping/attack", "go in: a bold low horn"),
    "ping.back": ("ping/retreat", "fall back: a falling three-note warning"),
    "amb.wind": ("loop/wind", "a cold wind, a seamless 24 s stereo loop"),
    "amb.fire": ("loop/fire", "a fire's crackle, a seamless 8 s loop"),
}

# The sounds Eloram hadn't: name, takes, bus, what (with its length, which the mastering reads).
EXTRA = {}


def extra(name, takes, what, bus="effects", loop=False):
    def reg(fn):
        EXTRA[name] = (fn, takes, what, bus, loop)
        return fn
    return reg


@extra("player/jump", 3, "a jump: a quick soft rise, 0.22 s")
def _(v, S):
    n = S.T(0.22)
    t = S.tt(n)
    f = S.curve(n, [(0, 190), (0.05, 260), (0.22, 520)]) * v.j(0.03)
    body = (np.sin(S.phase(f)) + 0.25 * np.sin(S.phase(2 * f))) * np.exp(-t / 0.07) * np.minimum(1, t / 0.004)
    air = S.whoosh(n, v.rng, 500, 1800, q=1.0) * S.bump(n, 0.05, 0.05)
    return S.unit(body) + 0.5 * S.unit(air)


@extra("player/jump_double", 2, "a second jump in the air: the same, higher, with a sparkle, 0.28 s")
def _(v, S):
    n = S.T(0.28)
    t = S.tt(n)
    f = S.curve(n, [(0, 330), (0.05, 450), (0.25, 980)]) * v.j(0.03)
    body = (np.sin(S.phase(f)) + 0.3 * np.sin(S.phase(2 * f))) * np.exp(-t / 0.08) * np.minimum(1, t / 0.004)
    sp = S.grains(n, v.rng, 120, 3500, 8000, 0.02, 0.05) * S.decay(n, 0.1)
    return S.unit(body) + 0.3 * S.unit(sp)


@extra("player/land", 3, "landing from a jump: a soft low thud and a scuff, 0.2 s")
def _(v, S):
    n = S.T(0.2)
    hit = S.thump(n, 130 * v.j(0.06), 52, 0.012, 0.05, click=0.1, rng=v.rng)
    scuff = S.ffilt(S.pink(n, v.rng), lambda f: S.bp(f, 1100, 0.7)) * np.exp(-S.tt(n) / 0.03)
    return S.unit(hit) + 0.4 * S.unit(scuff)


@extra("player/step", 5, "a footstep on a hard floor, 0.18 s")
def _(v, S):
    # From just before the heel lands, so that it lands when it is played.
    x = S.smp("step_rpg", v.k * 2, v.j(0.03))
    return S.fit(x[max(0, S.first_above(x, 0.5) - S.T(0.004)):], S.T(0.18))


@extra("player/hurt", 3, "you are hit: a dull smack with a short fall in it, 0.3 s")
def _(v, S):
    n = S.T(0.3)
    t = S.tt(n)
    hit = S.thump(n, 210 * v.j(0.05), 70, 0.01, 0.06, click=0.5, rng=v.rng)
    f = S.curve(n, [(0, 420), (0.12, 250), (0.3, 170)]) * v.j(0.04)
    fall = S.lp_saw(S, f, n) * np.exp(-t / 0.08)
    return S.sat(S.unit(hit) + 0.45 * S.unit(fall), 1.4)


@extra("reward/pickup", 3, "something picked up: two quick bright notes, 0.25 s")
def _(v, S):
    n = S.T(0.25)
    m = 81 + [0, 2, 4][v.k]
    return S.notes_seq(n, [(S.mf(m), 0), (S.mf(m + 7), 0.055)], "pluck", 0.1, [0.7, 1.0])


@extra("reward/powerup", 1, "a power-up: a fast climb to a held chord, 0.9 s")
def _(v, S):
    n = S.T(0.9)
    run = S.notes_seq(n, [(S.mf(m), 0.05 * i) for i, m in enumerate((67, 71, 74, 79, 83, 86, 91))], "pluck",
                      0.16, [0.5, 0.55, 0.6, 0.7, 0.8, 0.9, 1.0])
    ring = S.notes_seq(n, [(S.mf(m), 0.33) for m in (79, 83, 86)], "bell", 0.3, [0.5, 0.45, 0.4])
    return S.unit(run) + 0.5 * S.unit(ring)


@extra("reward/secret", 1, "a secret found: an odd little run that opens out, 1.2 s")
def _(v, S):
    n = S.T(1.2)
    seq = [(S.mf(m), 0.09 * i) for i, m in enumerate((78, 77, 74, 68, 67, 75, 79, 84))]
    return S.room(S.endfade(S.notes_seq(n, seq, "bell", 0.3, [0.7] * 7 + [1.0]), 0.15), 0.3)


@extra("reward/win", 1, "you win: a brass call up to a bright chord, 2.0 s")
def _(v, S):
    n = S.T(2.0)
    out = np.zeros(n)
    for m, when, length, g in ((67, 0, 0.16, 0.7), (67, 0.17, 0.1, 0.6), (67, 0.28, 0.1, 0.6), (72, 0.4, 1.5, 1.0),
                               (76, 0.4, 1.5, 0.8), (79, 0.4, 1.5, 0.8), (60, 0.4, 1.5, 0.7)):
        L = S.T(length)
        x = S.tone(L, S.mf(m), "brass") * np.minimum(1, (L - np.arange(L)) / S.T(min(0.5, length * 0.4)))
        S.place(out, x, when, g)
    top = S.notes_seq(n, [(S.mf(84), 0.42), (S.mf(88), 0.5), (S.mf(91), 0.58)], "bell", 0.6, [0.6, 0.6, 0.7])
    return S.unit(out) + 0.35 * S.unit(top)


@extra("reward/lose", 1, "you lose: four low notes stepping down, 1.8 s")
def _(v, S):
    n = S.T(1.8)
    out = np.zeros(n)
    for m, when, length in ((60, 0, 0.3), (58, 0.3, 0.3), (56, 0.6, 0.3), (51, 0.9, 0.9)):
        L = S.T(length)
        x = S.tone(L, S.mf(m), "brass") + 0.6 * S.tone(L, S.mf(m - 12), "brass")
        S.place(out, x * np.minimum(1, (L - np.arange(L)) / S.T(length * 0.45)), when)
    return out


@extra("combat/laser", 3, "a laser: a hard falling zap, 0.25 s")
def _(v, S):
    n = S.T(0.25)
    t = S.tt(n)
    f = 240 + 2600 * v.j(0.08) * np.exp(-t / 0.045)
    x = np.sin(S.phase(f) + 2.2 * np.sin(S.phase(f * 1.5))) * np.exp(-t / 0.07)
    return S.sat(S.unit(x), 1.5) + 0.25 * S.unit(S.whoosh(n, v.rng, 3000, 900)) * np.exp(-t / 0.05)


@extra("combat/gun", 4, "a shot: a crack, a thump and a tail off the walls, 0.5 s")
def _(v, S):
    n = S.T(0.5)
    t = S.tt(n)
    ck = S.ffilt(S.white(n, v.rng), lambda f: S.hp(f, 900, 1) * S.lp(f, 9000, 2)) * np.exp(-t / 0.006)
    body = S.ffilt(S.pink(n, v.rng), lambda f: S.bp(f, 420, 0.5)) * np.exp(-t / 0.035)
    low = S.thump(n, 170 * v.j(0.05), 55, 0.008, 0.055, click=0.0, rng=v.rng)
    tail = S.ffilt(S.pink(n, v.rng), lambda f: S.lp(f, 1700, 2)) * np.exp(-t / 0.13) * np.minimum(1, t / 0.02)
    return S.sat(1.0 * S.unit(ck) + 0.9 * S.unit(body) + 0.9 * S.unit(low), 2.2) + 0.2 * S.unit(tail)


@extra("combat/gun_heavy", 2, "a shotgun or a cannon up close: wider and deeper, 0.8 s")
def _(v, S):
    n = S.T(0.8)
    t = S.tt(n)
    ck = S.ffilt(S.white(n, v.rng), lambda f: S.hp(f, 500, 1) * S.lp(f, 7000, 2)) * np.exp(-t / 0.012)
    body = S.ffilt(S.pink(n, v.rng), lambda f: S.bp(f, 260, 0.5)) * np.exp(-t / 0.07)
    low = S.thump(n, 120 * v.j(0.05), 40, 0.014, 0.11, click=0.0, rng=v.rng)
    tail = S.ffilt(S.pink(n, v.rng), lambda f: S.lp(f, 1100, 2)) * np.exp(-t / 0.22) * np.minimum(1, t / 0.03)
    return S.sat(0.8 * S.unit(ck) + 1.0 * S.unit(body) + 1.1 * S.unit(low), 2.6) + 0.3 * S.unit(tail)


@extra("combat/reload", 1, "a magazine out, one in, and the slide, 0.75 s")
def _(v, S):
    n = S.T(0.75)
    out = np.zeros(n)
    for i, when, rate, g in ((0, 0.0, 1.1, 0.6), (1, 0.3, 0.9, 0.9), (0, 0.55, 1.35, 1.0)):
        S.place(out, clack(S, v, i, rate), when, g)
    return out


@extra("combat/empty", 1, "nothing left to fire: a dry click, 0.1 s")
def _(v, S):
    return S.fit(clack(S, v, 0, 1.5), S.T(0.1))


@extra("combat/explosion", 3, "an explosion: a deep boom with debris after it, 1.3 s")
def _(v, S):
    n = S.T(1.3)
    t = S.tt(n)
    boom = S.fit(S.smp("lowboom", v.k, v.j(0.06)), n)
    low = S.thump(n, 110 * v.j(0.05), 34, 0.02, 0.22, click=0.3, rng=v.rng)
    body = S.ffilt(S.brown(n, v.rng), lambda f: S.hp(f, 60, 1) * S.lp(f, 2600, 2)) * np.exp(-t / 0.18)
    bits = S.crackle(n, v.rng, S.curve(n, [(0, 0), (0.1, 90), (0.6, 30), (1.3, 0)]), 500, 3500)
    return S.sat(S.unit(low) + 0.8 * S.unit(body) + 0.7 * S.unit(boom), 1.8) + 0.25 * S.unit(bits)


@extra("world/door", 2, "a wooden door: a creak and a latch, 0.9 s")
def _(v, S):
    n = S.T(0.9)
    out = np.zeros(n)
    S.place(out, S.fit(S.smp("creak", v.k, 1.1), S.T(0.7)), 0, 0.8)
    S.place(out, S.fit(S.smp("metal_click", 1, 0.8), S.T(0.2)), 0.68, 1.0)
    return out


@extra("world/switch", 2, "a switch thrown, 0.15 s")
def _(v, S):
    n = S.T(0.15)
    return S.fit(S.smp("ui_switch", v.k * 3, 0.7), n) + 0.5 * S.thump(n, 160, 90, 0.01, 0.03)


@extra("world/chest", 1, "a chest opened: a latch, a creak and a glimmer, 1.3 s")
def _(v, S):
    n = S.T(1.3)
    out = np.zeros(n)
    latch = S.smp("metal_click", 1, 0.9)
    S.place(out, S.fit(latch[S.first_above(latch, 0.3):], S.T(0.2)), 0, 0.9)
    S.place(out, S.fit(S.smp("creak", 2, 1.25), S.T(0.5)), 0.12, 0.6)
    glow = S.notes_seq(n, [(S.mf(m), 0.5 + 0.07 * i) for i, m in enumerate((79, 83, 86, 91))], "bell", 0.35)
    return S.unit(out) + 0.6 * S.unit(glow)


@extra("world/splash", 2, "into the water: a slap and spray, 0.7 s")
def _(v, S):
    n = S.T(0.7)
    return S.unit(S.splash(n, v.rng, 1.2)) + 0.3 * S.unit(S.bubbles(n, v.rng, S.curve(n, [(0, 0), (0.15, 60), (0.7, 0)])))


@extra("ui/hover", 1, "the pointer over a button: barely a tick, 0.05 s", bus="ui")
def _(v, S):
    n = S.T(0.05)
    return S.fit(S.smp("ui_tick", 1, 1.2), n)


@extra("ui/open", 1, "a menu opening: a soft rise, 0.25 s", bus="ui")
def _(v, S):
    n = S.T(0.25)
    return S.notes_seq(n, [(S.mf(72), 0), (S.mf(79), 0.05)], "pluck", 0.09, [0.8, 1.0])


@extra("ui/close", 1, "and closing: the same, down, 0.25 s", bus="ui")
def _(v, S):
    n = S.T(0.25)
    return S.notes_seq(n, [(S.mf(79), 0), (S.mf(72), 0.05)], "pluck", 0.09, [0.8, 1.0])


@extra("ui/type", 4, "a letter of dialogue: a small blip, 0.05 s", bus="ui")
def _(v, S):
    n = S.T(0.05)
    return S.tone(n, S.mf(76 + [0, 1, 3, 5][v.k]), "square", 0.02)


@extra("loop/engine", 1, "a small motor idling, a seamless 4 s loop; raise its pitch to drive", bus="ambience", loop=True)
def _(v, S):
    n = S.T(4.0)
    t = S.tt(n)
    base = 27.0  # a whole number of turns in the loop, and so its harmonics
    out = np.zeros(n)
    for h in range(1, 40):
        g = (1.0 if h % 2 == 0 else 0.55) / h ** 0.8 * np.exp(-h / 22)
        out += g * np.sin(2 * np.pi * base * h * t + v.rng.uniform(0, 6.3))
    puff = 0.5 + 0.5 * np.sin(2 * np.pi * base * 2 * t)
    air = S.cfilt(S.cnoise(n, v.rng), lambda f: S.bp(f, 380, 0.6))
    return S.unit(out) + 0.35 * S.unit(air) * puff * (0.8 + 0.2 * S.cwander(n, v.rng, 3.0))


@extra("loop/space", 1, "the hum inside a ship, a seamless 12 s loop", bus="ambience", loop=True)
def _(v, S):
    n = S.T(12.0)
    t = S.tt(n)
    out = np.zeros(n)
    for f, g in ((48, 1.0), (72, 0.6), (96.25, 0.5), (144.25, 0.25), (193, 0.15)):
        slow = 0.75 + 0.25 * S.cwander(n, v.rng, 0.4)
        out += g * np.sin(2 * np.pi * round(f * 12) / 12 * t + v.rng.uniform(0, 6.3)) * slow
    air = S.cfilt(S.cnoise(n, v.rng), lambda f: S.hp(f, 120, 1) * S.lp(f, 900, 2))
    return S.unit(out) + 0.3 * S.unit(air) * (0.8 + 0.2 * S.cwander(n, v.rng, 0.3))


def clack(S, v, i, rate):
    """Metal on metal, with enough body to be heard over a fight."""
    n = S.T(0.16)
    x = S.smp("metal_click", i, rate)
    x = S.fit(x[max(0, S.first_above(x, 0.4) - S.T(0.003)):], n)
    body = S.ffilt(S.pink(n, v.rng), lambda f: S.bp(f, 1700 * rate, 1.2)) * np.exp(-S.tt(n) / 0.018)
    return S.sat(S.unit(x) + 0.7 * S.unit(body), 2.5)


def lp_saw(S, f, n):
    return S.ffilt(S.saw(f, n, top=6000), lambda q: S.lp(q, 1800, 2))


# ------------------------------------------------------------------- making them ----

S = None
ROOT = None


def load(eloram):
    """Eloram's tool as a module, its packs unpacked in a cache beside it."""
    global S, ROOT
    ROOT = eloram
    path = os.path.join(eloram, "art", "tools", "sounds.py")
    spec = importlib.util.spec_from_file_location("sounds", path)
    S = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(S)
    S.SRC = S.Sources(os.path.join(HERE, ".cache"))
    S.ROOM = S.make_room(np.random.default_rng(7))
    S.lp_saw = lp_saw
    # A thump laid in a longer sound ended on a faint click.
    thump = S.thump
    S.thump = lambda *a, **k: S.endfade(thump(*a, **k), 0.04)


def plan():
    man = json.load(open(os.path.join(ROOT, "web", "assets", "audio", "manifest.json"), encoding="utf-8"))
    out = []
    for d in man["sounds"]:
        if d["optional"] or d["bus"] not in ("effects", "ui", "ambience"):
            continue
        head, _, moment = d["name"].partition(".")
        if head in FAMILY and moment in MOMENT:
            name, what = f"{FAMILY[head]}/{MOMENT[moment]}", None
        else:
            name, what = NAMES[d["name"]]
        out.append((name, what or tidy(d["what"]), d))
    for name, (fn, takes, what, bus, loop) in EXTRA.items():
        stem = name.replace("/", ".")
        d = {"name": stem, "takes": takes, "what": what, "bus": bus, "loop": loop, "stereo": False,
             "files": [stem if takes == 1 else f"{stem}.{k + 1}" for k in range(takes)]}
        S.DESIGNS[stem] = lambda v, fn=fn: fn(v, S)
        out.append((name, tidy(what), d))
    return sorted(out, key=lambda x: x[0])


def tidy(what):
    """Without its length: that is measured."""
    return S.re.sub(r", [0-9.]+ s$", "", what)


def encode(y, path, stereo):
    codec = ["-c:a", "libvorbis", "-q:a", "5"] if path.endswith(".ogg") else ["-c:a", "libmp3lame", "-q:a", "4", "-id3v2_version", "0"]
    data = np.ascontiguousarray(S.chans(y), dtype="<f4").tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "f32le", "-ar", str(S.SR), "-ac", "2" if stereo else "1",
                    "-i", "-", *codec, "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", path],
                   input=data, check=True)


def job(args):
    name, d, k = args
    stereo = d["stereo"]
    again = True
    try:
        y = S.render(d, k)
    except OSError:
        # Made from a pack Eloram's repository hasn't got: its own finished file.
        again = False
        y = S.decode(os.path.join(ROOT, "web", "assets", "audio", d["files"][k] + ".ogg"), 2 if stereo else 1)
        y = y if stereo else y[:, 0]
    stem = name if d["takes"] == 1 else f"{name}_{k + 1}"
    bad, rows = [], {}
    for fmt in ("ogg", "mp3"):
        path = os.path.join(HERE, fmt, f"{stem}.{fmt}")
        g = 0.0
        for _ in range(6):
            encode(y * S.db(g), path, stereo)
            x, m = S.measure(path, stereo)
            if m["peak"] <= S.CEIL:
                break
            g -= m["peak"] - S.CEIL + 0.15
        if m["peak"] > S.CEIL:
            bad.append("peak")
        if abs(m["rms"] - S.TARGET[d["bus"]]) > S.RMS_TOL + 0.5:
            bad.append(f"level {m['rms']:.1f}")
        # An mp3 starts a little late by its nature; players that read its header take that off.
        if not d["loop"] and fmt == "ogg" and m["onset"] > 6.0:
            bad.append(f"late start {m['onset']:.1f} ms")
        rows[fmt] = m
    img = S.spectrogram(x) if SHEETS else None
    return name, stem, k, again, rows["ogg"]["dur"], bad, img


SHEETS = None


def main():
    global SHEETS
    ap = argparse.ArgumentParser()
    ap.add_argument("eloram")
    ap.add_argument("--sheets")
    ap.add_argument("--only")
    a = ap.parse_args()
    SHEETS = a.sheets
    load(os.path.abspath(a.eloram))
    for p in S.PACKS:
        try:
            S.SRC.pack(p)
        except OSError:
            pass
    sounds = plan()
    only = tuple(a.only.split(",")) if a.only else None
    todo = [(n, d, k) for n, _, d in sounds for k in range(d["takes"]) if not only or n.startswith(only)]
    if not only:
        for fmt in ("ogg", "mp3"):
            shutil.rmtree(os.path.join(HERE, fmt), ignore_errors=True)
    for n, _, _ in sounds:
        for fmt in ("ogg", "mp3"):
            os.makedirs(os.path.join(HERE, fmt, os.path.dirname(n)), exist_ok=True)
    with mp.get_context("fork").Pool() as pool:
        done = pool.map(job, todo, chunksize=1)
    made = {}
    for name, stem, k, again, dur, bad, img in done:
        made.setdefault(name, []).append((stem, again, dur, bad, img))
    wrong = [f"{s}: {', '.join(b)}" for v in made.values() for s, _, _, b, _ in v if b]
    if not only:
        index = [{"name": n, "what": what, "files": [s for s, *_ in made[n]], "seconds": round(made[n][0][2], 2),
                  **({"loop": True} if d["loop"] else {})} for n, what, d in sounds]
        with open(os.path.join(HERE, "sounds.json"), "w", encoding="utf-8") as f:
            f.write("[\n" + ",\n".join("  " + json.dumps(x, ensure_ascii=False) for x in index) + "\n]\n")
    if SHEETS:
        os.makedirs(SHEETS, exist_ok=True)
        groups = {}
        for n, v in made.items():
            groups.setdefault(n.split("/")[0], []).append((n, [(s, i) for s, _, _, _, i in v]))
        for g, rows in groups.items():
            S.sheet(g, rows, os.path.join(SHEETS, f"{g}.png"))
    size = {fmt: sum(os.path.getsize(os.path.join(r, f)) for r, _, fs in os.walk(os.path.join(HERE, fmt)) for f in fs) for fmt in ("ogg", "mp3")}
    print(f"{len(made)} sounds, {len(done)} files a format, {sum(not x[3] for x in done)} from Eloram's finished files;",
          ", ".join(f"{k} {v / 2**20:.1f} MiB" for k, v in size.items()))
    if wrong:
        sys.exit("\n  ".join([f"{len(wrong)} wrong:"] + wrong))


if __name__ == "__main__":
    main()
