//! Deployables: after Devonian's.

use crate::extras::cfg::{Cat, Feature, feature, is, on, pick, toggle, choice};
use crate::extras::hud::{Element, element};
use crate::extras::item;
use crate::extras::mark::Marks;
use crate::extras::pen::{Pen, WHITE};
use crate::extras::wire::{self, Body};
use crate::extras::{Ground, Point, What, World, far};
use mod_api::{ClientHost, ItemStack, ParticleKey, ParticleOptions};
use std::f64::consts::TAU;
use std::sync::{Mutex, OnceLock, PoisonError};
pub const FEATURES: &[Feature] = &[
    feature(
        Cat::Tools,
        "deployables",
        "Deployables",
        ["The power orb, flare or umberella you stand near, and how long it lasts.", "L'orbe, la fusée ou l'umberella près de vous, et sa durée restante."],
        &[
            toggle("deployables.hud", "Deployable HUD", true),
            toggle("deployables.shade", "Color Deployable Timer", false),
            pick("deployables.puffs", "Deployable Particles", 1, &["Default", "Custom", "None"]),
        ],
    ),
];

#[derive(Default)]
pub struct Deploy {
    orbs: Vec<Orb>,
    /// The armour stands whose heads were looked at.
    seen: std::collections::HashSet<u32>,
    active: Option<usize>,
    motes: Vec<Mote>,
}
pub fn hear(w: &mut World, host: &dyn ClientHost, what: &What) {
    match what {
        What::Tick => {
            if !w.all.deploy.orbs.is_empty() || !w.all.deploy.motes.is_empty() {
                follow(w, host);
            }
        }
        What::Beat => pass(&mut w.all.deploy),
        What::Left => {
            w.all.deploy = Deploy::default();
            *SPOTS.lock().unwrap_or_else(PoisonError::into_inner) = Vec::new();
        }
        _ => {}
    }
}
pub const HUDS: &[Element] = &[element("deployables", "Deployables", [600.0, 400.0], || on("deployables") && is("deployables.hud"), near).sized(1.2)];

/// A thing one puts down: its id or the owner of its head, how long it lasts and how far it
/// reaches; the first are the better ones.
struct Kind {
    id: &'static str,
    owner: u128,
    seconds: u64,
    range: f64,
}
const fn orb(id: &'static str, seconds: u64, range: f64) -> Kind {
    Kind { id, owner: 0, seconds, range }
}
const fn flare(owner: u128) -> Kind {
    Kind { id: "", owner, seconds: 180, range: 40.0 }
}
const PLASMA: usize = 0;
const SOS: usize = 1;
const OVER: usize = 2;
const ALERT: usize = 3;
const MANA: usize = 4;
const WARNING: usize = 5;
const RADIANT: usize = 6;
const KINDS: [Kind; 8] = [
    orb("PLASMAFLUX_POWER_ORB", 60, 20.0),
    flare(0x680f7ffe_6925_396e_9d6c_7b3fe6c57e11),
    orb("OVERFLUX_POWER_ORB", 60, 18.0),
    flare(0xee51537a_c348_3492_be77_d835d8d98cdd),
    orb("MANA_FLUX_POWER_ORB", 30, 18.0),
    flare(0x20878304_7e4f_3dd1_b1f9_72d50bbb9fce),
    orb("RADIANT_POWER_ORB", 30, 18.0),
    orb("UMBERELLA", 300, 30.0),
];
#[derive(Debug)]
struct Orb {
    entity: u32,
    kind: usize,
    /// In ticks.
    left: u64,
    at: Option<Point>,
    /// How high it stood when it came: orbs bob.
    y: f64,
    head: Option<ItemStack>,
    /// How many ticks it may still take to appear, and where its particles were.
    tries: u8,
    old: Vec<Option<Point>>,
}
/// A particle of ours.
#[derive(Debug)]
struct Mote {
    at: Point,
    step: Point,
    age: u16,
    most: u16,
    rgb: u32,
}
/// Where orbs and flares are, for the particles the game is about to make.
static SPOTS: Mutex<Vec<(Point, bool)>> = Mutex::new(Vec::new());
/// Dust, happy villager and flame.
pub static PUFFS: OnceLock<[ParticleKey; 3]> = OnceLock::new();
const DUST: [u32; 6] = [0x6C_C7EB, 0xBC_2525, 0x3B_0E37, 0x6A_3294, 0x0D_0606, 0x6C_C7EB];

/// Whether a particle of the game's gives way.
pub fn puffs(options: &ParticleOptions, at: Point) -> bool {
    let Some(Some(n)) = PUFFS.get().map(|p| p.iter().position(|k| *k == options.ty)) else { return false };
    let spots = SPOTS.lock().unwrap_or_else(PoisonError::into_inner);
    if spots.is_empty() {
        return false;
    }
    let near = |most: f64, flares: bool| spots.iter().any(|(spot, flare)| *flare == flares && far(*spot, at) < most);
    match n {
        0 => {
            let [r, g, b, _] = options.color.map(|c| (c * 255.0).round() as u32);
            DUST.contains(&(r << 16 | g << 8 | b)) && (near(24.0, false) || near(24.0, true))
        }
        1 => near(3.0, false) || near(3.0, true),
        _ => near(6.0, true),
    }
}
pub fn read(w: &mut World, _: &dyn ClientHost, name: &str, body: &[u8]) {
    if name != "set_equipment" || body.len() < 24 || !on("deployables") {
        return;
    }
    let Some(id) = Body(body).id() else { return };
    let kind = KINDS.iter().position(|k| if k.id.is_empty() { body.windows(16).any(|part| part == k.owner.to_be_bytes()) } else { wire::holds(body, k.id) });
    if let Some(kind) = kind && w.all.deploy.seen.insert(id) {
        let head = wire::skin(body);
        SKIN.lock().unwrap_or_else(PoisonError::into_inner).extend(head.map(|h| (id, h)));
        w.all.deploy.orbs.push(Orb { entity: id, kind, left: KINDS[kind].seconds * 20, at: None, y: 0.0, head: None, tries: 20, old: Vec::new() });
    }
}
/// The skins of the heads that were read, until there is a game to make them with.
static SKIN: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// A tick of the server for what lasts.
fn pass(gear: &mut Deploy) {
    gear.orbs.iter_mut().for_each(|o| o.left = o.left.saturating_sub(1));
    gear.orbs.retain(|o| o.left > 0);
}
fn follow(w: &mut World, host: &dyn ClientHost) {
    if !w.dungeon {
        pass(&mut w.all.deploy);
    }
    let mut gear = std::mem::take(&mut w.all.deploy);
    if Ground::of(host).is_some() && !gear.orbs.is_empty() {
        gear.orbs.retain_mut(|orb| {
            match host.entity(orb.entity).and_then(|e| e.position(host)) {
                Some(at) => {
                    if orb.at.is_none() {
                        orb.y = at[1] + if KINDS[orb.kind].id.is_empty() { 0.0 } else { 1.0 };
                        let mut skins = SKIN.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(n) = skins.iter().position(|s| s.0 == orb.entity) {
                            orb.head = item::head(host, &skins.swap_remove(n).1);
                        }
                    }
                    orb.at = Some(at);
                    true
                }
                None if orb.at.is_none() && orb.tries > 0 => {
                    orb.tries -= 1;
                    true
                }
                None => false,
            }
        });
    }
    gear.orbs.sort_by_key(|o| (o.kind, u64::MAX - o.left));
    gear.active = gear.orbs.iter().position(|o| o.at.is_some_and(|at| far(at, w.feet) < KINDS[o.kind].range));
    let custom = on("deployables") && choice("deployables.puffs") == 1;
    let hidden = on("deployables") && choice("deployables.puffs") > 0;
    let spots = if hidden { gear.orbs.iter().filter_map(|o| Some((o.at?, KINDS[o.kind].id.is_empty()))).map(|(at, flare)| ([at[0], at[1] + 1.0, at[2]], flare)).collect() } else { Vec::new() };
    *SPOTS.lock().unwrap_or_else(PoisonError::into_inner) = spots;
    for mote in &mut gear.motes {
        mote.at = std::array::from_fn(|n| mote.at[n] + mote.step[n]);
        mote.age += 1;
    }
    gear.motes.retain(|m| m.age < m.most);
    if custom {
        let Deploy { orbs, motes, .. } = &mut gear;
        for orb in orbs {
            let Some(at) = orb.at.filter(|at| far(*at, w.feet) < 48.0) else { continue };
            let age = (KINDS[orb.kind].seconds * 20).saturating_sub(orb.left);
            let mut new = Vec::new();
            parts(orb.kind, age as f64, [at[0], orb.y + 1.7, at[2]], at[1] + 1.8, &mut new);
            let mut now = Vec::with_capacity(new.len());
            for (n, (to, rgb, most)) in new.into_iter().enumerate() {
                let from = orb.old.get(n).copied().flatten().unwrap_or(to);
                // One that jumped begins anew.
                let step = if far(from, to) < 3.0 { std::array::from_fn(|k| to[k] - from[k]) } else { [0.0; 3] };
                motes.push(Mote { at: from, step, age: 0, most, rgb });
                now.push(Some(to));
            }
            orb.old = now;
        }
    } else {
        gear.motes.clear();
    }
    w.all.deploy = gear;
}
type Part = (Point, u32, u16);
/// Rings that turn about each other: how many motes, the tilt, the pace, how wide, the colour.
fn rings(t: f64, [x, _, z]: Point, high: f64, all: &[(usize, f64, f64, f64, u32)], out: &mut Vec<Part>) {
    let t = t / 50.0;
    for &(count, tilt, k, wide, rgb) in all {
        let (a, n) = (tilt.to_radians(), [0.0; 3]);
        let normal = [a.cos() * t.cos() * (k * t).cos() - t.sin() * (k * t).sin(), a.sin() * (k * t).cos(), a.cos() * t.sin() * (k * t).cos() + t.cos() * (k * t).sin()];
        let _ = n;
        let mut u = [0.0, 1.0, if normal[2] == 0.0 { 1.0 } else { -normal[1] / normal[2] }];
        let long = (u[1] * u[1] + u[2] * u[2]).sqrt();
        u = u.map(|n| n / long);
        let v = [normal[1] * u[2] - normal[2] * u[1], normal[2] * u[0] - normal[0] * u[2], normal[0] * u[1] - normal[1] * u[0]];
        for n in 0..count {
            let (sin, cos) = (TAU * n as f64 / count as f64).sin_cos();
            out.push(([x + wide * (u[0] * cos + v[0] * sin), high + wide * (u[1] * cos + v[1] * sin), z + wide * (u[2] * cos + v[2] * sin)], rgb, 5));
        }
    }
}
/// The particles of a kind at tick `t`: around `[x, y, z]`, or as high as it now is.
fn parts(kind: usize, t: f64, at: Point, high: f64, out: &mut Vec<Part>) {
    let [x, y, z] = at;
    match kind {
        RADIANT => out.extend((0..10).map(|n| {
            let (sin, cos) = (TAU * f64::from(n) / 10.0 + t * 0.2).sin_cos();
            ([x + cos, (high - y) * 1.5 + y, z + sin], 0x33_CC28, 20)
        })),
        MANA => {
            let (y, t) = (y - 1.0, t % 100.0);
            if t < 69.0 {
                let (t, k) = (t * 4.0, 0.01);
                out.extend((0..5).map(|n| {
                    let (sin, cos) = (t + TAU * f64::from(n) / 5.0).sin_cos();
                    ([2.0 * cos / (k * t).cosh() + x, 2.0 * (k * t).tanh() + y, 2.0 * sin / (k * t).cosh() + z], 0x00_7FFF, if t > 50.0 { 10 } else { 20 })
                }));
            } else if t < 80.0 {
                let t = t - 69.0;
                out.push(([x, -0.02 * t * t + 2.0 + y, z], 0x00_7FFF, 10));
            } else {
                let wide = 2.0 * (t - 80.0) / 20.0;
                out.extend((0..30).map(|n| {
                    let (sin, cos) = (TAU * f64::from(n) / 30.0 + (t * 7.3 + f64::from(n)).sin() / 40.0).sin_cos();
                    ([wide * cos + x, y, wide * sin + z], 0x00_7FFF, 5)
                }));
            }
        }
        OVER => rings(t, at, high, &[(30, 150.0, 2.4, 1.2, 0x3B_0E37), (25, 90.0, 4.6, 1.0, 0x7C_1A2E), (20, 10.0, 3.2, 0.8, 0xBC_2525)], out),
        PLASMA => rings(t, at, high, &[(30, 150.0, 2.4, 1.2, 0x0D_0606), (25, 90.0, 4.6, 1.0, 0x3B_0E37), (20, 60.0, 3.2, 0.8, 0x6A_3294), (15, 10.0, 6.7, 0.6, 0xD1_91FC)], out),
        WARNING => {
            let q: f64 = 2.5;
            let k = q / (q + 2.0);
            let t = t * 0.342 + TAU / 2.0;
            out.extend((0..3).map(|n| {
                let a = f64::from(n) * 10.0 + t;
                let ((sa, ca), (sk, ck)) = (a.sin_cos(), (k * a).sin_cos());
                ([2.0 * (k * ca * ck + sa * sk) + x, 2.0 * (1.0 - k * k).sqrt() * ck + y, 2.0 * (k * sa * ck - ca * sk) + z], 0x33_CC28, 20)
            }));
        }
        ALERT => out.extend((0..5).map(|n| {
            let a = f64::from(n) * 50.0 + t * 0.2;
            let ((sa, ca), (sk, ck)) = (a.sin_cos(), (0.6 * a).sin_cos());
            ([2.0 * ck * ca + x, 2.0 * sk + y, 2.0 * ck * sa + z], 0x00_7FFF, 20)
        })),
        SOS => {
            let t = t * 0.19 + TAU / 2.0;
            out.extend((0..8).map(|n| {
                let o = TAU * f64::from(n) / 4.0;
                ([2.0 * (2.0 * t + 60f64.to_radians() + o).sin() + x, 2.0 * t.sin() + y, 2.0 * (3.0 * t + 20f64.to_radians() + o).sin() + z], 0x99_19CC, 20)
            }));
        }
        _ => {
            let (sa, ca) = 70f64.to_radians().sin_cos();
            out.extend((0..3).map(|n| {
                let o = TAU * f64::from(n) / 3.0 + t * 0.1;
                let ((so, co), (sk, ck)) = (o.sin_cos(), (8.0 / 3.0 * o).sin_cos());
                ([ca * co * ck - so * sk + x, sa * ck + high, ca * so * ck + co * sk + z], 0xBA_5916, 20)
            }));
        }
    }
}
pub fn mark(w: &World, _: &dyn ClientHost, marks: &mut Marks) {
    let motes = &w.all.deploy.motes;
    if motes.is_empty() {
        return;
    }
    let [lx, ly, lz] = marks.look;
    let flat = lx.hypot(lz).max(0.001);
    let right = [-lz / flat, 0.0, lx / flat];
    let up = [-lx * ly / flat, flat, -lz * ly / flat];
    let partial = f64::from(marks.partial);
    for mote in motes {
        let at: Point = std::array::from_fn(|n| mote.at[n] + mote.step[n] * partial);
        let size = 0.09 * (1.0 - f64::from(mote.age) / f64::from(mote.most) * 0.6);
        let corner = |a: f64, b: f64| std::array::from_fn(|n| at[n] + (right[n] * a + up[n] * b) * size);
        marks.quad([corner(-1.0, 1.0), corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)], 0xFF00_0000 | mote.rgb);
    }
}
fn near(pen: &mut Pen, w: &World, sample: bool) -> Option<[f32; 2]> {
    let gear = &w.all.deploy;
    let orb = gear.active.and_then(|n| gear.orbs.get(n));
    if orb.is_none() && !sample {
        return None;
    }
    let (left, whole) = orb.map_or((42, 60), |o| (o.left.div_ceil(20), KINDS[o.kind].seconds));
    if let Some(head) = orb.and_then(|o| o.head.as_ref()) {
        pen.item(head, [0.0, 0.0], 18.0);
    }
    let shade = if is("deployables.shade") { crate::extras::share(left as f64, whole as f64, false) } else { "§e" };
    let text = format!("{shade}{left}s");
    pen.text(&text, [20.0, 6.0], WHITE);
    Some([20.0 + pen.width(&text), 20.0])
}

