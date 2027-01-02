//! What the entries of an RNG Meter pay for each point, over each of them and, left of the menu,
//! the five best.

use crate::data::{brief, plain};
use crate::paint::{self, Painter, Rect, overlaps};
use crate::price::{self, Prices};
use crate::ui::World;
use crate::{DATA, Game, haul, on, slay, stack};
use mod_api::{ClientHost, DrawContext, ItemStack};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, PoisonError};

/// How often the menu is read, in milliseconds.
const LOOK: u64 = 250;
const BEST: usize = 5;
const ROW: f32 = 11.0;
/// At least and at most this wide.
const WIDE: [f32; 2] = [90.0, 200.0];

/// Whether `title` is that of an RNG Meter's menu.
pub fn titled(title: &str) -> bool {
    title.contains("RNG Meter") || title.contains("Experimentation Table RNG")
}
/// The title without its page: "(2/2) Catacombs (F7) RNG Meter".
pub fn whole(title: &str) -> &str {
    let paged = title.starts_with('(') && title[1..].split_once(") ").is_some_and(|(page, _)| page.contains('/'));
    if paged { title.split_once(") ").map_or(title, |(_, rest)| rest) } else { title }
}
/// What an entry is called in the list: a book by its enchantment.
pub fn shown(lines: &[String]) -> String {
    let name = haul::bare(lines.first().map_or("", String::as_str));
    if let Some(of) = name.strip_prefix("Enchanted Book (").and_then(|b| b.strip_suffix(')')) {
        return of.to_owned();
    }
    if name == "Enchanted Book"
        && let Some(of) = lines.iter().skip(1).map(|l| l.trim()).find(|l| !l.is_empty())
    {
        return of.to_owned();
    }
    name
}
/// The names of the five that pay the most, the best first.
pub fn best<'a>(all: impl Iterator<Item = (&'a str, f64)>) -> Vec<&'a str> {
    let mut all: Vec<_> = all.collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    all.into_iter().take(BEST).map(|e| e.0).collect()
}

#[derive(Clone)]
struct Entry {
    stack: Option<ItemStack>,
    key: &'static str,
    ratio: f64,
    price: f64,
    need: f64,
    /// What the dungeon chest costs, where the table says.
    chest: Option<f64>,
}

/// What an entry of the meter `title` pays; `None` for what is no entry, or has no known price.
fn entry(title: &str, stack: &ItemStack, lines: &[String], prices: &Prices) -> Option<Entry> {
    let (key, need) = slay::needed(title, lines)?;
    let sold = |id: &str| prices.any(id).or_else(|| price::market(&DATA, id).iter().find_map(|id| prices.any(id)));
    let name = lines.first()?.trim();
    let price = stack::tag(stack)
        .and_then(|tag| price::own_market(tag, 1))
        .and_then(|id| sold(&id))
        .or_else(|| slay::sold_as(lines).iter().find_map(|id| sold(id)))
        .or_else(|| haul::id(&DATA, name).filter(|_| name != "Enchanted Book").and_then(|id| sold(&id)))?;
    // A dungeon drop still has its chest to be paid for.
    let chest = if key == "hql.meter.score" { slay::chest_cost(title, lines) } else { None };
    let ratio = (price - chest.unwrap_or(0.0)) / need;
    Some(Entry { stack: None, key, ratio, price, need, chest })
}

#[derive(Default)]
struct Board {
    /// The open meter's title, empty elsewhere.
    title: String,
    /// The meter the entries are of: its pages add up.
    of: String,
    all: BTreeMap<String, Entry>,
    looked: u64,
}
static BOARD: LazyLock<Mutex<Board>> = LazyLock::new(Mutex::default);

fn lines_of(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    Game(host).lines(stack).iter().map(|l| plain(l)).collect()
}

/// How many of an item its tooltip prices: an entry of a meter is one, whatever number its slot
/// shows (an enchanted book's is its level).
pub fn count(lines: &[String], stacked: u32) -> f64 {
    let title = BOARD.try_lock().ok().map(|b| b.title.clone()).unwrap_or_default();
    priced(&title, &lines.iter().map(|l| plain(l)).collect::<Vec<_>>(), stacked)
}
/// `count`, in the menu titled `title`.
pub fn priced(title: &str, lines: &[String], stacked: u32) -> f64 {
    if titled(title) && slay::needed(title, lines).is_some() { 1.0 } else { f64::from(stacked) }
}

/// The line under an entry's tooltip.
pub fn tip(host: &dyn ClientHost, stack: &ItemStack, prices: &Prices) -> Option<String> {
    let title = BOARD.try_lock().ok().filter(|b| !b.title.is_empty())?.title.clone();
    let e = entry(&title, stack, &lines_of(host, stack), prices)?;
    let say = |key: &str| Game(host).say(key);
    let minus = match e.chest {
        Some(cost) if cost > 0.0 => format!(" - {} {}", brief(cost), say("hql.meter.chest")),
        None if e.key == "hql.meter.score" => format!(", {}", say("hql.meter.unknown")),
        _ => String::new(),
    };
    let colour = if e.ratio < 0.0 { "§c" } else { "§a" };
    Some(format!("§7{}: {colour}{} §8({}{minus} / {})", say(e.key), slay::ratio(e.ratio), brief(e.price), brief(e.need)))
}

/// Reads the open meter and lists its best left of the menu at `panel`.
#[allow(clippy::too_many_arguments)]
pub fn slots(host: &dyn ClientHost, draw: &mut dyn DrawContext, title: &str, panel: Rect, prices: &Prices, taken: &[Rect], mouse: [f32; 2], grey: bool) {
    let mut board = BOARD.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(menu) = host.screen_menu().filter(|_| titled(title)) else {
        board.title.clear();
        board.of.clear();
        board.all.clear();
        return;
    };
    let now = host.millis();
    let changed = board.title != title;
    if board.of != whole(title) {
        board.of = whole(title).to_owned();
        board.all.clear();
    }
    board.title = title.to_owned();
    if changed || now.saturating_sub(board.looked) >= LOOK {
        board.looked = now;
        let all: Vec<_> = (0..).map_while(|n| menu.slot(host, n)).collect();
        // The player's own slots are the last.
        for stack in all.iter().take(all.len().saturating_sub(36)).flatten() {
            let lines = lines_of(host, stack);
            if let Some(mut found) = entry(title, stack, &lines, prices) {
                found.stack = Some(stack.clone());
                board.all.insert(shown(&lines), found);
            }
        }
    }
    if !on(host, "meter_top") {
        return;
    }
    let names = best(board.all.iter().map(|(name, e)| (name.as_str(), e.ratio)));
    let Some(first) = names.first().and_then(|n| board.all.get(*n)) else { return };
    let mut zones: Vec<(Rect, ())> = Vec::new();
    let mut p = Painter { draw, mouse, zones: &mut zones, plain: grey };
    let head = format!("{} - {}", Game(host).say("hql.meter.top"), Game(host).say(first.key));
    let tall = 17.0 + names.len() as f32 * ROW;
    let y = (panel[1] + (panel[3] - tall) / 2.0).max(4.0).floor();
    // The player's own buttons may be beside the menu.
    let beside = |t: &&Rect| t[0] < panel[0] && overlaps(**t, [0.0, y, panel[0], tall]);
    let end = taken.iter().filter(beside).map(|t| t[0]).fold(panel[0], f32::min) - 6.0;
    let widest = names.iter().filter_map(|n| board.all.get(*n).map(|e| 26.0 + p.width(n) + 8.0 + p.width(&slay::ratio(e.ratio)))).fold(p.width(&head), f32::max);
    let wide = widest.clamp(WIDE[0], WIDE[1]).min(end - 4.0).floor();
    if wide < WIDE[0] {
        return;
    }
    let x = (end - wide).floor();
    let title = p.fit(&head, wide);
    p.text(&title, x, y + 2.0, paint::ORANGE);
    p.fill([x, y + 13.0, wide, 1.0], paint::EDGE);
    for (n, name) in names.iter().enumerate() {
        let Some(e) = board.all.get(*name) else { continue };
        let top = y + 17.0 + n as f32 * ROW;
        let value = slay::ratio(e.ratio);
        let figure = p.width(&value);
        p.text(&format!("{}.", n + 1), x, top, paint::SOFT);
        if let Some(stack) = &e.stack {
            p.draw.item_stack(stack, [x + 11.0, top - 1.0], 10.0);
        }
        let short = p.fit(name, wide - 26.0 - figure - 6.0);
        p.text(&short, x + 24.0, top, paint::WHITE);
        p.text(&value, x + wide - figure, top, if e.ratio < 0.0 { paint::SOFT } else { paint::PEACH });
    }
}
