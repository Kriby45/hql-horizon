//! The search of the auction house and of the bazaar: a box in the place of Hypixel's sign, over
//! what was searched for before.

use crate::field::Field;
use crate::paint::{self, Painter, Rect, inside};
use crate::ui::World;
use mod_api::DrawContext;

/// As many characters as the box takes.
const MOST: usize = 60;
/// What a line of a sign holds.
const LINE: usize = 15;
/// How many searches each market keeps.
const KEPT: usize = 10;
const ROW: f32 = 14.0;
/// What has a search: the bazaar, the auction house and the museum, as the file names them.
const NAMES: [&str; 3] = ["bz", "ah", "museum"];
const FILE: &str = "searches.txt";
/// How long after the menu the sign may come, in milliseconds.
const COMING: u64 = 5000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pick {
    Box,
    Go,
    Past(usize),
    Drop(usize),
    Clear,
}
#[derive(Default)]
pub struct Search {
    /// The menu last seen, by its place in `NAMES`, and when.
    market: Option<(usize, u64)>,
    field: Field,
    /// When it last showed; 0 when it is closed.
    shown: u64,
    /// The searches of each, the last first.
    past: [Vec<String>; 3],
    loaded: bool,
    scroll: usize,
    list: Rect,
    zones: Vec<(Rect, Pick)>,
    /// Sent: the sign is closing.
    gone: bool,
}

/// The search as the lines of the sign: a second one when it is too long for the first.
pub fn split(text: &str) -> (String, Option<String>) {
    let chars: Vec<char> = text.trim().chars().collect();
    if chars.len() <= LINE {
        return (chars.into_iter().collect(), None);
    }
    let cut = chars[..=LINE].iter().rposition(|c| *c == ' ').filter(|n| *n > 0).unwrap_or(LINE);
    let whole = |c: &[char]| c.iter().collect::<String>().trim().to_owned();
    (whole(&chars[..cut]), Some(whole(&chars[cut..chars.len().min(cut + 1 + LINE)])))
}

impl Search {
    /// A menu titled `title` is open.
    pub fn sees(&mut self, title: &str, now: u64) {
        self.market = if title.contains("Bazaar") {
            Some((0, now))
        } else if title.contains("Auction") {
            Some((1, now))
        } else if title.contains("Museum") {
            Some((2, now))
        } else {
            self.market.filter(|_| title.is_empty())
        };
    }
    /// Whether a sign with these lines asks what to look for, not a price or an amount. That of the
    /// museum asks nothing else.
    pub fn asks(&self, lines: &[String; 4]) -> bool {
        let museum = self.which() == 2 && self.market.is_some() && lines.iter().any(|l| l.contains("^^^"));
        museum || lines.iter().any(|l| l.to_lowercase().contains("query"))
    }
    /// Whether a search opened from a market shows, once a sign that asks for one is there.
    pub fn begins(&mut self, world: &dyn World) -> bool {
        let now = world.millis();
        if self.gone && now.saturating_sub(self.shown) < 400 {
            self.shown = now;
            return true;
        }
        if self.shown == 0 || now.saturating_sub(self.shown) >= 400 {
            if self.market.is_none_or(|m| now.saturating_sub(m.1) > COMING) {
                return false;
            }
            if !std::mem::replace(&mut self.loaded, true) {
                for line in world.load(FILE).unwrap_or_default().lines() {
                    if let Some((which, text)) = line.split_once('\t')
                        && let Some(n) = NAMES.iter().position(|n| *n == which)
                    {
                        self.past[n].push(text.to_owned());
                    }
                }
                self.past.iter_mut().for_each(|p| p.truncate(KEPT));
            }
            self.field = Field::default();
            (self.scroll, self.gone) = (0, false);
        }
        self.shown = now;
        true
    }
    fn which(&self) -> usize {
        self.market.map_or(0, |m| m.0)
    }
    fn keep(&self, world: &dyn World) {
        let lines = NAMES.iter().zip(&self.past).flat_map(|(name, past)| past.iter().map(move |t| format!("{name}\t{t}\n")));
        world.keep(FILE, &lines.collect::<String>());
    }
    /// Sends what is written, "" to go back.
    fn send(&mut self, world: &dyn World, text: String) -> Option<String> {
        if std::mem::replace(&mut self.gone, true) {
            return None;
        }
        let text = text.trim().to_owned();
        if !text.is_empty() {
            let which = self.which();
            let past = &mut self.past[which];
            past.retain(|t| !t.eq_ignore_ascii_case(&text));
            past.insert(0, text.clone());
            past.truncate(KEPT);
            self.keep(world);
        }
        Some(text)
    }

    pub fn draw(&mut self, draw: &mut dyn DrawContext, world: &dyn World, mouse: [f32; 2], plain: bool) {
        let [w, h] = draw.size();
        let mut zones = std::mem::take(&mut self.zones);
        zones.clear();
        draw.fill([0.0, 0.0, w, h], paint::ink(paint::SHADE));
        let mut p = Painter { draw, mouse, zones: &mut zones, plain };
        let which = self.which();
        let past = &self.past[which];
        let wide = 240.0f32.min(w - 12.0);
        let (x, y) = (((w - wide) / 2.0).floor(), (h * 0.16).floor().max(4.0));
        let room = (((h - y - 45.0) / ROW).floor().max(1.0) as usize).min(KEPT);
        let fit = room.min(past.len());
        // The box, and its button.
        let go = world.say("hql.seek.go");
        let long = p.width(&go) + 12.0;
        let area = [x + 6.0, y, wide - 16.0 - long, 16.0];
        p.framed(area, paint::ORANGE, paint::WELL);
        p.zone(area, Pick::Box);
        p.glass(area[0] + 4.0, area[1] + 4.0, paint::SOFT);
        let at = [area[0] + 16.0, area[1] + 4.0];
        if self.field.text.is_empty() {
            p.text("...", at[0] + 3.0, at[1], paint::FAINT);
        }
        self.field.draw(&mut p, at, area[2] - 20.0, paint::WHITE, true, world.millis());
        p.button([x + wide - 6.0 - long, y, long, 16.0], &go, false, Pick::Go);
        // What was searched for.
        p.text(&world.say("hql.find.recent"), x + 7.0, y + 23.0, paint::SOFT);
        if past.is_empty() {
            p.text(&world.say("hql.seek.none"), x + 7.0, y + 38.0, paint::FAINT);
        } else {
            let clear = world.say("hql.find.clear");
            let long = p.width(&clear);
            let area = [x + wide - 9.0 - long, y + 21.0, long + 4.0, 11.0];
            let colour = if p.hover(area) { paint::RED } else { paint::FAINT };
            p.text(&clear, area[0] + 2.0, y + 23.0, colour);
            p.zone(area, Pick::Clear);
        }
        self.scroll = self.scroll.min(past.len() - fit);
        self.list = [x, y + 35.0, wide, fit as f32 * ROW];
        for (n, text) in past.iter().enumerate().skip(self.scroll).take(fit) {
            let row = [x + 4.0, y + 35.0 + (n - self.scroll) as f32 * ROW, wide - 10.0, ROW];
            let cross = [row[0] + row[2] - ROW, row[1], ROW, ROW];
            if p.hover(row) {
                p.fill(row, paint::RAISED);
            }
            p.zone(row, Pick::Past(n));
            let shown = p.fit(text, row[2] - 24.0);
            p.text(&shown, row[0] + 4.0, row[1] + 3.0, paint::WHITE);
            let colour = if p.hover(cross) { paint::RED } else { paint::FAINT };
            p.centred("x", cross, colour);
            p.zone(cross, Pick::Drop(n));
        }
        if past.len() > fit {
            let track = [x + wide - 4.0, y + 35.0, 1.0, fit as f32 * ROW];
            let knob = (track[3] * fit as f32 / past.len() as f32).max(6.0);
            let at = self.scroll as f32 / (past.len() - fit) as f32;
            p.fill([track[0], track[1] + ((track[3] - knob) * at).round(), 1.0, knob], paint::ORANGE);
        }
        self.zones = zones;
    }
    /// A click; what to send, if it does.
    pub fn press(&mut self, world: &dyn World, mouse: [f32; 2], button: i32) -> Option<String> {
        let pick = self.zones.iter().rev().find(|z| inside(z.0, mouse)).map(|z| z.1)?;
        let which = self.which();
        match pick {
            Pick::Box if button == 1 => self.field = Field::default(),
            _ if button != 0 => {}
            Pick::Go => return self.send(world, self.field.text.clone()),
            Pick::Past(n) => {
                let text = self.past[which].get(n)?.clone();
                return self.send(world, text);
            }
            Pick::Drop(n) => {
                if n < self.past[which].len() {
                    self.past[which].remove(n);
                }
                self.keep(world);
            }
            Pick::Clear => {
                self.past[which].clear();
                self.keep(world);
            }
            Pick::Box => {}
        }
        None
    }
    pub fn wheel(&mut self, up: f32) {
        self.scroll = if up > 0.0 { self.scroll.saturating_sub(2) } else { self.scroll + 2 };
    }
    pub fn typed(&mut self, c: char) {
        self.field.insert(&c.to_string(), MOST);
    }
    /// A key; what to send, if it does.
    pub fn key(&mut self, world: &dyn World, key: &str, control: bool) -> Option<String> {
        match key {
            "enter" | "keypad.enter" => return self.send(world, self.field.text.clone()),
            "escape" => return self.send(world, String::new()),
            _ => drop(self.field.edit(key, control, || world.paste(), MOST)),
        }
        None
    }
}
