//! How the game looks: its sky, its light, its overlays, its bars and its items. After
//! NoammAddons' TimeChanger, Camera, BlockOverlay, DarkMode, BossBarHealth, PlayerHud,
//! NameTagTweaks, ItemOverlays, SalvageOverlay and Tweaks.

use crate::extras::cfg::{Cat, Feature, argb, checks, choice, color, feature, head, is, num, on, pick, slide, ticked, toggle};
use crate::extras::MODES;
use crate::extras::hud::{Element, element};
use crate::extras::item;
use crate::extras::mark::{Marks, Style};
use crate::extras::pen::{HEIGHT, Pen, WHITE, faded};
use crate::extras::{Blocks, Point};
use crate::extras::text::{cut, number, plain};
use crate::extras::{Ground, What, World};
use mod_api::{ClientHost, CrosshairTarget, DrawContext, ItemStack, ScreenView, Tag};
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const PIECES: &[(&str, bool)] = &[("Health", false), ("Defense", false), ("True Defense", false), ("Mana", false), ("Overflow Mana", false), ("Vitality", false), ("Dungeon Room Secrets", false), ("Armor Stacks", false), ("Terminator Stacks", false), ("Skill XP", false), ("Essence Drops", false)];
pub const FEATURES: &[Feature] = &[
    feature(
        Cat::View,
        "time",
        "Time Changer",
        ["Shows the sky of another time of day.", "Montre le ciel d'une autre heure du jour."],
        &[pick("time.when", "Time", 0, &["Day", "Noon", "Sunset", "Night", "Midnight", "Sunrise", "Real Time", "Custom"]), slide("time.own", "Custom Time", 6000.0, 0.0, 23_900.0, 100.0, "").among("time.when", &[7])],
    ),
    feature(
        Cat::View,
        "camera",
        "Camera",
        ["Full light, and nothing over the view.", "Une lumière maximale, et rien devant la vue."],
        &[
            toggle("camera.bright", "Full Bright", false),
            toggle("camera.front", "Disable Front Camera", false).tip("Skips the camera that faces you.", "Saute la caméra qui vous fait face."),
            toggle("camera.block", "Hide Block Overlay", false).tip("The block you are stuck in.", "Le bloc dans lequel vous êtes coincé."),
        ],
    ),
    feature(
        Cat::View,
        "block",
        "Block Overlay",
        ["Highlights the block you look at.", "Surligne le bloc que vous regardez."],
        &[
            pick("block.mode", "Mode", 2, MODES),
            color("block.fill", "Fill Color", 0x3263_B0D9, true).among("block.mode", &[1, 2]),
            color("block.line", "Outline Color", 0xFF63_B0D9, false).among("block.mode", &[0, 2]),
            slide("block.width", "Line Width", 2.5, 1.0, 10.0, 0.1, "").among("block.mode", &[0, 2]),
            toggle("block.ether", "Hide with Etherwarp", false),
        ],
    ),
    feature(Cat::View, "dark", "Dark Mode", ["Darkens the screen.", "Assombrit l'écran."], &[slide("dark.much", "Opacity", 25.0, 1.0, 80.0, 1.0, "%"), toggle("dark.hud", "Tint HUD", false).tip("Darkens what is over the world too.", "Assombrit aussi l'interface.")]),
    feature(
        Cat::Screen,
        "player",
        "Player HUD",
        ["What HQL's own HUD does not have, and what the game shows of you that you may not want.", "Ce que le HUD de HQL n'a pas, et ce que le jeu affiche de vous et dont vous ne voulez pas."],
        &[
            checks("player.shown", "Elements", &[("Overflow Mana", false), ("Effective HP", false), ("Armor Stacks", false), ("Skill XP", false)]),
            checks("player.hides", "Hide from Actionbar", PIECES),
            head("Extras"),
            toggle("player.bars", "Hide Health, Armor and Food bars", false),
            toggle("player.xp", "Hide XP bar", false),
            toggle("player.level", "Keep XP Level", false).on("player.xp"),
        ],
    ),
    feature(
        Cat::Screen,
        "names",
        "Nametag Tweaks",
        ["Your own name over your head, and fewer others.", "Votre propre nom au-dessus de votre tête, et moins d'autres."],
        &[toggle("names.own", "Show Own Nametag", false), toggle("names.dinner", "Hide Dinnerbone Nametag", false)],
    ),
    feature(
        Cat::Screen,
        "items",
        "Item Overlays",
        ["What a book or a cake is, on its picture.", "Ce qu'est un livre ou un gâteau, sur son image."],
        &[toggle("items.cake", "Cake Numbers", false), toggle("items.book", "Enchanted Book Abbreviation", false), toggle("items.level", "Enchanted Book Level", false)],
    ),
    feature(Cat::Screen, "tweaks", "Tweaks", ["Small changes to the game's own interface.", "De petits changements à l'interface du jeu."], &[toggle("tweaks.held", "Hide Hotbar Tooltips", false).tip("The name of the item you take in hand.", "Le nom de l'objet que vous prenez en main.")]),
];

/// The time of day to show instead of the world's.
pub fn day() -> Option<i64> {
    if !on("time") {
        return None;
    }
    const TIMES: [i64; 6] = [1000, 6000, 12_000, 13_000, 18_000, 23_000];
    Some(match choice("time.when") {
        6 => {
            let [hour, minute, _] = crate::extras::text::wall();
            (i64::from(hour) * 1000 + i64::from(minute) * 1000 / 60 - 6000).rem_euclid(24_000)
        }
        7 => num("time.own") as i64,
        n => TIMES[n.min(5)],
    })
}

/// What is told by the line over the hotbar.
#[derive(Default)]
pub struct Looks {
    health: f64,
    defense: f64,
    overflow: Option<String>,
    stacks: Option<String>,
    skill: Option<(String, u64)>,
    /// What stands in the place of that line, and until when.
    bar: Option<(String, u64)>,
    /// The boss' bars this frame.
    bright: Option<bool>,
}
/// Which piece of the line over the hotbar this is.
fn piece(said: &str) -> Option<usize> {
    let digits = said.starts_with(|c: char| c.is_ascii_digit());
    if digits && said.contains('❤') {
        Some(0)
    } else if said.ends_with("True Defense") {
        Some(2)
    } else if digits && said.ends_with("Defense") {
        Some(1)
    } else if digits && said.contains("✎") {
        Some(3)
    } else if digits && said.contains('ʬ') && !said.contains('✎') {
        Some(4)
    } else if digits && said.contains('♨') {
        Some(5)
    } else if said.contains(" Secrets") && said.contains('/') {
        Some(6)
    } else if digits && said.chars().last().is_some_and(|c| "ᝐ⁑҉Ѫ⚶".contains(c)) {
        Some(7)
    } else if matches!(said, "T1!" | "T2!" | "T3!" | "T1" | "T2" | "T3") {
        Some(8)
    } else if said.starts_with('+') && said.contains("Essence") {
        Some(10)
    } else if said.starts_with('+') && said.contains('(') {
        Some(9)
    } else {
        None
    }
}
pub fn hear(w: &mut World, host: &dyn ClientHost, what: &What) {
    match what {
        What::Tick if w.ticks % 10 == 0 && on("names") && is("names.dinner") => find_upside(host),
        What::Left => {
            let bright = w.all.looks.bright;
            w.all.looks = Looks { bright, ..Looks::default() };
        }
        What::Bar(line) if on("player") => {
            let now = w.now;
            let looks = &mut w.all.looks;
            (looks.overflow, looks.stacks) = (None, None);
            // Read as they are taken apart.
            let seen = std::cell::RefCell::new(Vec::new());
            let new = crate::extras::small::shorten(line, |said| {
                let kind = piece(said);
                seen.borrow_mut().extend(kind.map(|k| (k, said.to_owned())));
                kind.is_some_and(|k| ticked("player.hides", k))
            });
            for (kind, said) in seen.into_inner() {
                match kind {
                    0 => looks.health = number(said.split('/').next_back().unwrap_or("")).unwrap_or(0.0).max(number(&said).unwrap_or(0.0)),
                    1 => looks.defense = number(&said).unwrap_or(0.0),
                    3 => looks.overflow = said.split_whitespace().find(|p| p.contains('ʬ')).map(str::to_owned),
                    4 => looks.overflow = Some(said),
                    7 => looks.stacks = Some(said),
                    9 => looks.skill = Some((said, now + 3000)),
                    _ => {}
                }
            }
            looks.bar = new.map(|line| (line, now + 3000));
        }
        _ => {}
    }
}
/// The light follows the option, and is given back.
pub fn follow(w: &mut World) -> Option<bool> {
    let wants = on("camera") && is("camera.bright");
    let old = w.all.looks.bright.replace(wants);
    (old != Some(wants) && (wants || old.is_some())).then_some(wants)
}
/// Whether the line over the hotbar is ours to draw, and draws it.
pub fn bar(host: &dyn ClientHost, w: &World, draw: &mut dyn DrawContext) -> bool {
    let Some((line, until)) = w.all.looks.bar.as_ref().filter(|b| on("player") && w.now < b.1) else { return false };
    let [wide, tall] = draw.size();
    let left = (*until - w.now) as f32 / 1000.0;
    let mut pen = Pen::new(draw, host, w.now);
    pen.middle(line, [wide / 2.0, tall - 72.0], faded(WHITE, left.min(1.0)), 1.0);
    true
}
/// Whether a layer of the game's own interface is not drawn.
pub fn hides(layer: &str) -> bool {
    match layer.trim_start_matches("minecraft:") {
        "player_health" => on("player") && is("player.bars"),
        "selected_item_name" => on("tweaks") && is("tweaks.held"),
        _ => false,
    }
}
/// Whether the bar of experience goes, and whether its number stays.
pub fn experience() -> Option<bool> {
    (on("player") && is("player.xp")).then(|| is("player.level"))
}
fn tint(draw: &mut dyn DrawContext) {
    let [wide, tall] = draw.size();
    draw.fill([0.0, 0.0, wide, tall], ((num("dark.much") * 2.55) as u32) << 24);
}
/// Darkens the world, under the interface or over it.
pub fn darken(draw: &mut dyn DrawContext, over: bool) {
    if on("dark") && is("dark.hud") == over {
        tint(draw);
    }
}

/// How much of its place a block fills, for those whose name tells.
fn filled(name: &str, half: Option<&str>) -> Option<[Point; 2]> {
    const LESS: [&str; 41] = [
        "stairs", "fence", "wall", "button", "lever", "torch", "sign", "door", "gate", "pane", "bars", "rail", "head", "skull", "pot", "candle", "lantern", "chain", "plate", "bed", "banner", "vine", "flower", "sapling", "grass", "fern", "bush", "mushroom", "coral", "cake", "anvil",
        "hopper", "cauldron", "stand", "rod", "tripwire", "ladder", "repeater", "comparator", "bell", "wire",
    ];
    if name.ends_with("_slab") {
        return Some(match half {
            Some("top") => [[0.0, 0.5, 0.0], [1.0; 3]],
            Some("bottom") => [[0.0; 3], [1.0, 0.5, 1.0]],
            _ => [[0.0; 3], [1.0; 3]],
        });
    }
    if name.ends_with("carpet") {
        return Some([[0.0; 3], [1.0, 0.0625, 1.0]]);
    }
    if name.ends_with("chest") {
        return Some([[0.0625, 0.0, 0.0625], [0.9375, 0.875, 0.9375]]);
    }
    if matches!(name, "player_head" | "skeleton_skull" | "wither_skeleton_skull") {
        return Some([[0.25, 0.0, 0.25], [0.75, 0.5, 0.75]]);
    }
    let whole = matches!(name, "grass_block" | "mushroom_stem" | "chain_command_block") || name.ends_with("mushroom_block") || name.ends_with("coral_block");
    (whole || !LESS.iter().any(|l| name.contains(l))).then_some([[0.0; 3], [1.0; 3]])
}
/// Whether someone gave it the name that turns it over.
pub fn upside(id: u32) -> bool {
    UPSIDE.lock().unwrap_or_else(PoisonError::into_inner).contains(&id)
}
static UPSIDE: Mutex<Vec<u32>> = Mutex::new(Vec::new());
fn find_upside(host: &dyn ClientHost) {
    let all = Ground::of(host).map(|g| crate::extras::everyone(&g)).unwrap_or_default();
    let turned = |e: &mod_api::EntityRef| e.custom_name(host).ok().flatten().is_some_and(|n| matches!(plain(&crate::extras::text::flat(&n)).trim(), "Dinnerbone" | "Grumm"));
    *UPSIDE.lock().unwrap_or_else(PoisonError::into_inner) = all.iter().filter(|e| turned(e)).map(|e| e.id()).collect();
}
/// The block looked at, when ours takes the place of the game's outline.
pub fn looked(w: &World, host: &dyn ClientHost) -> Option<[Point; 2]> {
    if !on("block") || is("block.ether") && ETHER.load(Relaxed) {
        return None;
    }
    let _ = w;
    let Some(CrosshairTarget::Block { pos, .. }) = host.crosshair_target() else { return None };
    let ground = Ground::of(host)?;
    let at = [pos.x, pos.y, pos.z];
    let name = ground.name(at)?;
    let half = name.ends_with("_slab").then(|| ground.property(at, "type")).flatten();
    let [low, high] = filled(name, half.as_deref())?;
    Some([low, high].map(|c| std::array::from_fn(|n| f64::from(at[n]) + c[n])))
}
/// Whether an etherwarp is being aimed.
static ETHER: AtomicBool = AtomicBool::new(false);
pub fn aims(host: &dyn ClientHost, w: &World) {
    if on("block") && is("block.ether") {
        let sneaks = host.local_player().is_some_and(|p| p.entity().is_crouching(host) == Some(true));
        let warps = w.held == "ETHERWARP_CONDUIT" || host.local_held_stack(mod_api::Hand::Main).as_ref().and_then(item::tag).and_then(|t| item::entry(t, "ethermerge")).and_then(item::whole) == Some(1);
        ETHER.store(sneaks && warps, Relaxed);
    }
}
pub fn mark(w: &World, host: &dyn ClientHost, marks: &mut Marks) {
    let Some([low, high]) = looked(w, host) else { return };
    let (mode, through) = (choice("block.mode"), false);
    if mode != 0 {
        marks.bounds(low, high, argb("block.fill"), Style::FACES, through);
    }
    if mode != 1 {
        marks.bounds(low, high, argb("block.line"), Style::LINES.wide(num("block.width") as f32), through);
    }
}

/// Over the picture of a book or a cake.
pub fn over_item(host: &dyn ClientHost, stack: &ItemStack, [x, y]: [f32; 2], draw: &mut dyn DrawContext) {
    if !on("items") {
        return;
    }
    let mut pen = Pen::new(draw, host, 0);
    if is("items.cake") && let Some(year) = plain(&item::name(host, stack)).strip_prefix("New Year Cake (Year ").and_then(|y| y.strip_suffix(')')) {
        pen.middle(&format!("§b{year}"), [x + 8.0, y + 8.0], WHITE, 0.8);
    }
    // One enchantment is written over a book only: on a piece of gear it says nothing.
    if item::id(stack) != "ENCHANTED_BOOK" || !is("items.book") && !is("items.level") {
        return;
    }
    let Some(Tag::Compound(all)) = item::tag(stack).and_then(|t| item::entry(t, "enchantments")) else { return };
    let mut each = all.iter();
    let (Some((name, level)), None) = (each.next(), each.next()) else { return };
    let (text, scale) = shortened(&name.to_string_lossy());
    if is("items.book") {
        pen.text_at(&text, [x, y], WHITE, scale, true);
    }
    if is("items.level") && let Some(level) = item::whole(level) {
        let level = level.to_string();
        pen.text(&level, [x + 17.0 - pen.width(&level), y + 9.0], WHITE);
    }
}
/// "sharpness" as "Sha.", "ultimate_soul_eater" as "SE" in pink.
fn shortened(name: &str) -> (String, f32) {
    let parts: Vec<&str> = name.split('_').filter(|p| !p.is_empty()).collect();
    let firsts = |parts: &[&str]| parts.iter().filter_map(|p| p.chars().next()).flat_map(char::to_uppercase).collect::<String>();
    match parts.as_slice() {
        ["ultimate", rest @ ..] => (format!("§d§l{}", firsts(rest)), if rest.len() > 2 { 0.6 } else { 0.8 }),
        [one] => {
            let mut letters = one.chars().take(3);
            let first = letters.next().map(|c| c.to_ascii_uppercase()).unwrap_or('?');
            (format!("{first}{}.", letters.collect::<String>()), 0.8)
        }
        ["looting", ..] => ("L".to_owned(), 0.8),
        all => (firsts(all), 0.8),
    }
}
pub const HUDS: &[Element] = &[
    element("overflow", "Overflow Mana", [560.0, 470.0], || on("player") && ticked("player.shown", 0), |pen, w, sample| {
        one(pen, w.all.looks.overflow.as_ref().map(|t| format!("§3{t}")).or(sample.then(|| "§3600ʬ".into()))?)
    }),
    element("toughness", "Effective HP", [560.0, 480.0], || on("player") && ticked("player.shown", 1), |pen, w, sample| {
        let n = w.all.looks.health * (1.0 + w.all.looks.defense / 100.0);
        let n = if n > 0.0 { n } else { sample.then_some(7.3e6)? };
        one(pen, format!("§2{}", crate::extras::text::short(n)))
    }),
    element("stacks", "Armor Stacks", [560.0, 490.0], || on("player") && ticked("player.shown", 2), |pen, w, sample| one(pen, w.all.looks.stacks.as_ref().map(|t| format!("§6{t}")).or(sample.then(|| "§610ᝐ".into()))?)),
    element("skill", "Skill XP", [480.0, 450.0], || on("player") && ticked("player.shown", 3), |pen, w, sample| {
        let text = w.all.looks.skill.as_ref().filter(|s| w.now < s.1).map(|s| format!("§3{}", s.0)).or(sample.then(|| "§3+12.5 Combat (1,234/5,000)".into()))?;
        Some(pen.centred(&[text]))
    })
    .centred(),
];
fn one(pen: &mut Pen, text: String) -> Option<[f32; 2]> {
    Some([pen.text(&text, [0.0; 2], WHITE), HEIGHT])
}
