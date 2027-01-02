//! The player's own shortcuts: a command run by a shorter one, by a key, or by either.

use crate::ui::World;
use std::sync::{Mutex, MutexGuard, PoisonError};

const FILE: &str = "shortcuts.txt";
/// How many there may be, and how long what is written in them.
const MOST: usize = 100;
pub const LONGEST: usize = 200;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcut {
    /// Both without their slash.
    pub command: String,
    pub alias: String,
    /// The key as the game names it, none when empty, and what is held with it.
    pub key: String,
    pub held: u32,
    /// What is written on that key.
    pub label: String,
    /// The islands, and the classes of a dungeon, it works with: "Hub,Garden", or "!Hub,Garden" for
    /// everywhere but there; any when no name is in it.
    pub island: String,
    pub class: String,
}
/// What an island filter can be, as the player list names them.
pub const ISLANDS: [&str; 24] = [
    "Private Island", "Garden", "Hub", "Dungeon Hub", "Catacombs", "Kuudra", "Crimson Isle", "The End", "Spider's Den", "The Park", "Galatea", "Torrhus Canyon",
    "The Farming Islands", "Gold Mine", "Deep Caverns", "Dwarven Mines", "Mineshaft", "Crystal Hollows", "Jerry's Workshop", "Backwater Bayou", "Lotus Atoll", "Critter Safari", "The Rift", "Dark Auction",
];
pub const CLASSES: [&str; 5] = ["Archer", "Berserk", "Healer", "Mage", "Tank"];
/// What can be chosen for one of the filters.
pub fn choices(class: bool) -> &'static [&'static str] {
    if class { &CLASSES } else { &ISLANDS }
}

/// The names a filter holds, and whether they are those it keeps away from.
pub fn held_by(filter: &str) -> (bool, Vec<&str>) {
    let rest = filter.strip_prefix('!');
    (rest.is_some(), rest.unwrap_or(filter).split(',').filter(|name| !name.is_empty()).collect())
}
fn written(but: bool, names: &[&str]) -> String {
    format!("{}{}", if but { "!" } else { "" }, names.join(","))
}
/// `filter` with the choice `name` ticked or unticked, the ticked ones in the order of the choices.
pub fn ticked(filter: &str, class: bool, name: &str) -> String {
    let (but, names) = held_by(filter);
    let keeps = |one: &&str| names.contains(one) != (*one == name);
    written(but, &choices(class).iter().copied().filter(keeps).collect::<Vec<_>>())
}
/// `filter` turned from "there only" to "everywhere but there", or back.
pub fn turned(filter: &str) -> String {
    let (but, names) = held_by(filter);
    written(!but, &names)
}
/// Whether `filter` lets a shortcut work where `is` tells of each name whether it is the player's.
pub fn allows(filter: &str, is: impl Fn(&str) -> bool) -> bool {
    let (but, names) = held_by(filter);
    names.is_empty() || names.into_iter().any(is) != but
}
/// Where the player is, and their class in the dungeon there.
static PLACE: Mutex<(String, Option<&str>)> = Mutex::new((String::new(), None));
/// The class the player list gives `own`: "[300] [MVP+] Steve (Berserk XL)".
pub fn class_of(lines: impl Iterator<Item = String>, own: &str) -> Option<&'static str> {
    lines.map(|line| crate::data::plain(&line)).find_map(|line| {
        let (who, said) = line.rsplit_once('(')?;
        who.split_whitespace().any(|word| word == own).then_some(())?;
        let first = said.split([' ', ')']).next()?;
        CLASSES.into_iter().find(|class| *class == first)
    })
}
/// The player is on `area`; in a dungeon the class stays while the list says they are dead.
pub fn place(area: &str, class: Option<&'static str>) {
    let mut at = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    at.1 = if area == "Catacombs" { class.or(at.1.filter(|_| at.0 == area)) } else { None };
    area.clone_into(&mut at.0);
}
impl Shortcut {
    fn works(&self) -> bool {
        let at = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
        allows(&self.island, |name| crate::souls::island(&at.0).eq_ignore_ascii_case(crate::souls::island(name)))
            && allows(&self.class, |name| at.1 == Some(name))
    }
    fn narrow(&self) -> usize {
        usize::from(!held_by(&self.island).1.is_empty()) + usize::from(!held_by(&self.class).1.is_empty())
    }
}
/// Of those that work here, the one with the most filters, the first of them.
fn best<'a>(all: impl Iterator<Item = &'a Shortcut>) -> Option<&'a Shortcut> {
    all.filter(|s| !s.command.is_empty() && s.works()).min_by_key(|s| 2 - s.narrow())
}
/// What the controls of the list do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    /// The player's own, or the warps there are already.
    Warps(bool),
    Add,
    Remove(usize),
    /// Writes in the command, or in what stands for it.
    Write(usize, bool),
    Key(usize),
    /// Shows or folds all but its command.
    Open(usize),
    /// Lists what one of its filters can hold, the class one or the island one.
    Filter(usize, bool),
    /// Ticks or unticks one of the list.
    Tick(usize, bool, usize),
    /// Works on those ticked, or everywhere but on them.
    Mode(usize, bool),
}
struct State {
    read: bool,
    changed: bool,
    all: Vec<Shortcut>,
}
static STATE: Mutex<State> = Mutex::new(State { read: false, changed: false, all: Vec::new() });
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn read(text: &str) -> Vec<Shortcut> {
    let one = |line: &str| {
        let mut parts = line.split('\t').map(str::to_owned);
        let (command, alias, key) = (parts.next()?, parts.next()?, parts.next()?);
        Some(Shortcut { command, alias, key, held: parts.next()?.trim().parse().ok()?, label: String::new(), island: parts.next().unwrap_or_default(), class: parts.next().unwrap_or_default() }).filter(|s| !s.command.is_empty())
    };
    text.lines().filter_map(one).take(MOST).collect()
}
pub fn write(all: &[Shortcut]) -> String {
    all.iter().map(|s| format!("{}\t{}\t{}\t{}\t{}\t{}\n", s.command, s.alias, s.key, s.held, s.island, s.class)).collect()
}
/// At each tick: reads them once, writes them when they changed, and finds what is on their keys.
pub fn follow(world: &dyn World, label: &dyn Fn(&str) -> Option<String>) {
    let mut state = state();
    if !std::mem::replace(&mut state.read, true) {
        state.all = world.load(FILE).map(|text| read(&text)).unwrap_or_default();
    }
    for one in state.all.iter_mut().filter(|s| !s.key.is_empty() && s.label.is_empty()) {
        let with: String = [(1, "Shift+"), (2, "Ctrl+"), (4, "Alt+")].into_iter().filter(|m| one.held & m.0 != 0).map(|m| m.1).collect();
        one.label = with + &label(&one.key).unwrap_or_else(|| one.key.rsplit('.').next().unwrap_or("-").to_uppercase());
    }
    if std::mem::take(&mut state.changed) {
        world.keep(FILE, &write(&state.all));
    }
}
pub fn all() -> Vec<Shortcut> {
    state().all.clone()
}
/// One more, empty, before the others: false when there are too many.
pub fn add() -> bool {
    let mut state = state();
    let fits = state.all.len() < MOST;
    if fits {
        state.all.insert(0, Shortcut::default());
    }
    fits
}
pub fn remove(n: usize) {
    let mut state = state();
    if n < state.all.len() {
        state.all.remove(n);
        state.changed = true;
    }
}
/// What was written in one of them: the command, or what stands for it.
pub fn put(n: usize, alias: bool, text: &str) {
    let mut state = state();
    if let Some(one) = state.all.get_mut(n) {
        let text = text.trim().trim_start_matches('/').trim_start();
        if alias {
            one.alias = text.chars().filter(|c| !c.is_whitespace()).collect();
        } else {
            text.clone_into(&mut one.command);
        }
        state.changed = true;
    }
}
/// Sets one of its filters; empty for any.
pub fn limit(n: usize, class: bool, only: &str) {
    let mut state = state();
    if let Some(one) = state.all.get_mut(n) {
        only.clone_into(if class { &mut one.class } else { &mut one.island });
        state.changed = true;
    }
}
/// Gives one its key, taken from the one that had it with the same filters; an empty name for none.
pub fn bind(n: usize, key: &str, held: u32) {
    let mut state = state();
    let filters = state.all.get(n).map(|s| (s.island.clone(), s.class.clone())).unwrap_or_default();
    for (at, one) in state.all.iter_mut().enumerate() {
        if at == n {
            (one.key, one.held) = (key.to_owned(), held);
            one.label.clear();
        } else if !key.is_empty() && one.key == key && one.held == held && (&one.island, &one.class) == (&filters.0, &filters.1) {
            one.key.clear();
            one.label.clear();
        }
    }
    state.changed = true;
}
/// What a command the player typed stands for, with all that follows it.
pub fn stands(typed: &str) -> Option<String> {
    let typed = typed.trim().trim_start_matches('/');
    let (first, rest) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    // The one that opens the settings always does.
    if first.is_empty() || first.eq_ignore_ascii_case("hql") {
        return None;
    }
    let state = state();
    let one = best(state.all.iter().filter(|s| s.alias.to_lowercase() == first.to_lowercase()))?;
    Some(format!("{} {}", one.command, rest.trim()).trim_end().to_owned())
}
/// The bit a key holds while it is down, for shift, control and alt.
pub fn own_bit(key: &str) -> u32 {
    [(".shift", 1), (".control", 2), (".alt", 4)].iter().find(|k| key.ends_with(k.0)).map_or(0, |k| k.1)
}
/// The command of a key that was pressed.
pub fn pressed(key: &str, held: u32) -> Option<String> {
    let held = held & 7 & !own_bit(key);
    best(state().all.iter().filter(|s| s.key == key && s.held == held)).map(|s| s.command.clone())
}
/// Whether any has a key with these held.
pub fn keyed(held: u32) -> bool {
    best(state().all.iter().filter(|s| !s.key.is_empty() && s.held == held & 7)).is_some()
}
