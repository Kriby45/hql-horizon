//! How long the server has been quiet, when SkyBlock threw the player out, and how fast one clicks.
//! After NoammAddons' FreezeDisplay, SBKick and InfoDisplay.

use crate::extras::cfg::{Cat, Feature, argb, choice, color, feature, is, num, on, pick, slide, toggle};
use crate::extras::hud::{Element, element};
use crate::extras::pen::{HEIGHT, Pen};
use crate::extras::text::{cut, plain};
use crate::extras::{What, World};
use mod_api::ClientHost;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub const FEATURES: &[Feature] = &[
    feature(
        Cat::Screen,
        "freeze",
        "Freeze Display",
        ["How long the server has said nothing.", "Depuis combien de temps le serveur ne répond plus."],
        &[color("freeze.color", "Color", 0xFFF5_4927, false), slide("freeze.least", "Threshold", 500.0, 100.0, 2000.0, 100.0, "ms"), toggle("freeze.dungeons", "Only in Dungeons", true)],
    ),
    feature(Cat::Screen, "sbkick", "SB Kick", ["How long ago SkyBlock kicked you, to know when to join again.", "Depuis quand SkyBlock vous a expulsé, pour savoir quand revenir."], &[toggle("sbkick.tell", "Send Party Message", false)]),
    feature(
        Cat::Screen,
        "clicks",
        "CPS Display",
        ["How many times a second you click, left and right.", "Combien de fois par seconde vous cliquez, à gauche et à droite."],
        &[
            pick("clicks.label", "CPS Label Position", 0, &["Right", "Left", "Hidden"]),
            color("clicks.number", "CPS Number Color", 0xFFFF_FFFF, false),
            color("clicks.line", "CPS Separator Color", 0xFFAA_AAAA, false),
            color("clicks.word", "CPS Label Color", 0xFF55_FFFF, false).among("clicks.label", &[0, 1]),
        ],
    ),
];

#[derive(Default)]
pub struct Small {
    /// When SkyBlock threw the player out.
    kicked: Option<u64>,
}
pub fn hear(w: &mut World, _: &dyn ClientHost, what: &What) {
    let What::Said(_, said) = what else { return };
    let said = said.trim();
    let thrown = matches!(said, "A kick occurred in your connection, so you were put in the SkyBlock lobby!" | "You were kicked while joining that server!");
    if on("sbkick") && w.all.small.kicked.is_none() && (thrown || said == "There was a problem joining SkyBlock, try again in a moment!") {
        w.all.small.kicked = Some(w.now);
        if thrown && is("sbkick.tell") {
            w.out.party("You were kicked while joining that server!");
        }
    }
}
/// When the last clicks were, each button's in its turn.
static CLICKS: [[AtomicU64; 32]; 2] = [const { [const { AtomicU64::new(0) }; 32] }; 2];
static NEXT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub fn clicked(button: usize, now: u64) {
    if let Some(all) = CLICKS.get(button) {
        all[NEXT[button].fetch_add(1, Relaxed) as usize % all.len()].store(now, Relaxed);
    }
}
fn rate(button: usize, now: u64) -> usize {
    CLICKS[button].iter().map(|c| c.load(Relaxed)).filter(|c| *c > 0 && *c + 1000 > now).count()
}
/// When the server last said it is there.
pub static ALIVE: AtomicU64 = AtomicU64::new(0);

pub const HUDS: &[Element] = &[
    element("freeze", "Freeze Display", [480.0, 200.0], || on("freeze"), |pen, w, sample| {
        let since = ALIVE.load(Relaxed);
        let quiet = pen.now.saturating_sub(since);
        let shows = since > 0 && quiet as f64 > num("freeze.least") && (w.dungeon || !is("freeze.dungeons"));
        let text = format!("{}ms", if shows { quiet } else { sample.then_some(567)? });
        pen.middle(&text, [0.0; 2], argb("freeze.color"), 1.0);
        Some([pen.width(&text), HEIGHT])
    })
    .centred(),
    element("sbkick", "SB Kick", [480.0, 250.0], || on("sbkick"), |pen, w, sample| {
        let since = w.all.small.kicked.map(|at| w.now.saturating_sub(at)).filter(|n| *n < 60_000 && !(w.dungeon && *n > 10_000)).or(sample.then_some(12_340))?;
        Some(pen.centred(&[format!("§cLast kicked from SkyBlock §b{}s ago", cut(since as f64 / 1000.0, 2))]))
    })
    .centred()
    .sized(1.5),
    element("clicks", "CPS Display", [480.0, 440.0], || on("clicks"), |pen, w, sample| {
        let rates = [rate(0, pen.now), rate(1, pen.now)];
        // Not shown before the game is there.
        if w.ticks == 0 && !sample {
            return None;
        }
        let [left, line, right] = [rates[0].to_string(), " | ".to_owned(), rates[1].to_string()];
        let (word, number) = (argb("clicks.word"), argb("clicks.number"));
        let mut parts = vec![(left, number), (line, argb("clicks.line")), (right, number)];
        match choice("clicks.label") {
            0 => parts.push((" CPS".into(), word)),
            1 => parts.insert(0, ("CPS ".into(), word)),
            _ => {}
        }
        // The line between the two stays where it is.
        let before = parts.iter().position(|p| p.0 == " | ").unwrap_or(0);
        let mut x = -parts[..before].iter().map(|p| pen.width(&p.0)).sum::<f32>() - pen.width(" | ") / 2.0;
        let mut wide = 0.0;
        for (text, tint) in &parts {
            let end = pen.text(text, [x, 0.0], *tint);
            wide += end - x;
            x = end;
        }
        Some([wide, HEIGHT])
    })
    .centred(),
];

/// What the line over the hotbar loses. Its parts stand apart by several spaces.
pub fn shorten(line: &str, drops: impl Fn(&str) -> bool) -> Option<String> {
    let mut parts: Vec<String> = vec![String::new()];
    let mut spaces = String::new();
    for c in line.chars() {
        if c == ' ' {
            spaces.push(c);
            continue;
        }
        if spaces.len() > 2 && c != '§' || spaces.len() > 2 {
            parts.push(String::new());
        } else {
            let last = parts.last_mut()?;
            last.push_str(&spaces);
        }
        spaces.clear();
        parts.last_mut()?.push(c);
    }
    let all = parts.len();
    parts.retain(|p| !drops(plain(p).trim()));
    (parts.len() < all).then(|| parts.join("     "))
}
