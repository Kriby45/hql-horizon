//! Drives the menu as a player would, on a screen that only records what is drawn.

use crate::extras::cfg::{self, Kind, Value};

use crate::extras::pen::Pen;
use mod_api::prelude::*;
use mod_api::{ClientHost, ClientModifiers, DrawContext, GuiDraw, GuiVertex, Host};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The options are one for the whole mod: tests that touch them take turns.
pub fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    *cfg::change() = cfg::Cfg::new();
    turn
}

pub fn lang(text: &str) -> HashMap<String, String> {
    let entry = |line: &str| {
        let (key, value) = line.trim().trim_end_matches(',').split_once("\": \"")?;
        Some((key.trim_start_matches('"').to_owned(), value.trim_end_matches('"').to_owned()))
    };
    text.lines().filter_map(entry).collect()
}
#[derive(Default)]
pub struct Fake {
    pub now: Cell<u64>,
    pub words: HashMap<String, String>,
}
impl Host for Fake {}
mod_api::impl_host_areas!(Fake);
impl ClientHost for Fake {}
mod_api::impl_client_host_areas!(Fake, except(client_input, config));
impl ConfigClientHost for Fake {
    fn translate(&self, key: &str) -> Option<String> {
        self.words.get(key).cloned()
    }
}
impl ClientInputClientHost for Fake {
    fn millis(&self) -> u64 {
        self.now.get()
    }
    fn modifiers(&self) -> ClientModifiers {
        ClientModifiers::default()
    }
}

/// The game font's widths.
pub fn wide(c: char) -> f32 {
    match c {
        'i' | '!' | '.' | ',' | ':' | '\'' | '|' => 2.0,
        'l' => 3.0,
        't' | 'I' | ' ' | '[' | ']' => 4.0,
        'f' | 'k' | '(' | ')' | '"' => 5.0,
        _ => 6.0,
    }
}
pub struct Screen {
    pub size: [f32; 2],
    pub log: String,
    clips: usize,
    poses: Vec<[f32; 4]>,
}
impl Screen {
    pub fn new(size: [f32; 2]) -> Self {
        Self { size, log: String::new(), clips: 0, poses: Vec::new() }
    }
}
/// The numbers in what a pose reads as: x, y, turn, scale.
fn posed(push: &GuiDraw) -> [f32; 4] {
    let said = format!("{push:?}");
    let numbers: Vec<f32> = said.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|n| n.parse().ok()).collect();
    [numbers[0], numbers[1], numbers[2], numbers[3]]
}
impl DrawContext for Screen {
    fn size(&self) -> [f32; 2] {
        self.size
    }
    fn fill(&mut self, [x, y, w, h]: [f32; 4], argb: u32) {
        writeln!(self.log, "F\t{x}\t{y}\t{w}\t{h}\t{argb:08X}").unwrap();
    }
    fn fill_gradient(&mut self, [x, y, w, h]: [f32; 4], top: u32, bottom: u32) {
        writeln!(self.log, "G\t{x}\t{y}\t{w}\t{h}\t{top:08X}\t{bottom:08X}\ty").unwrap();
    }
    fn triangles(&mut self, triangles: &[[GuiVertex; 3]]) {
        if triangles.len() > 2 {
            for t in triangles {
                self.quad([t[0].pos, t[1].pos, t[2].pos, t[2].pos], t[0].argb);
            }
        } else if let [[a, _, c], [_, _, d]] = triangles {
            let ([x, y], [right, below]) = (a.pos, c.pos);
            writeln!(self.log, "G\t{x}\t{y}\t{}\t{}\t{:08X}\t{:08X}\tx", right - x, below - y, a.argb, d.argb).unwrap();
        }
    }
    fn quad(&mut self, p: [[f32; 2]; 4], argb: u32) {
        let all: Vec<String> = p.iter().flatten().map(f32::to_string).collect();
        writeln!(self.log, "Q\t{}\t{argb:08X}", all.join("\t")).unwrap();
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        self.text_scaled(text, at, argb, shadow, 1.0);
    }
    fn text_scaled(&mut self, text: &str, [x, y]: [f32; 2], argb: u32, _: bool, scale: f32) {
        writeln!(self.log, "T\t{x}\t{y}\t{argb:08X}\t{text}\t{scale}\t{}", self.text_width(text) * scale).unwrap();
    }
    fn sprite(&mut self, name: &str, _: [f32; 4], [x, y, w, h]: [f32; 4], _: Option<u32>) -> bool {
        writeln!(self.log, "S\t{x}\t{y}\t{w}\t{h}\t{}", name.trim_start_matches("dungeon:")).unwrap();
        true
    }
    fn gui_paint(&mut self, draws: &[GuiDraw]) -> Result<(), mod_api::text::TextFormError> {
        for draw in draws {
            match draw {
                GuiDraw::Push(_) => self.poses.push(posed(draw)),
                GuiDraw::Pop => drop(self.poses.pop()),
                GuiDraw::Text { text, color, .. } => {
                    let [x, y, _, k] = *self.poses.last().expect("a pose");
                    let text = text.plain();
                    let bold = text.chars().count() as f32;
                    writeln!(self.log, "T\t{x}\t{y}\t{color:08X}\t{text}\t{k}\t{}", (self.text_width(&text) + bold) * k).unwrap();
                }
                GuiDraw::PlayerFace { .. } => {
                    let [x, y, turn, k] = *self.poses.last().expect("a pose");
                    let corner = |a: f32, b: f32| [x + (a * turn.cos() - b * turn.sin()) * k, y + (a * turn.sin() + b * turn.cos()) * k];
                    self.quad([corner(-8.0, -8.0), corner(-8.0, 8.0), corner(8.0, 8.0), corner(8.0, -8.0)], 0xFFC6_8E6A);
                    self.quad([corner(-8.0, -8.0), corner(-8.0, -3.0), corner(8.0, -3.0), corner(8.0, -8.0)], 0xFF4A_3020);
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn item_stack(&mut self, _: &mod_api::ItemStack, [x, y]: [f32; 2], size: f32) -> bool {
        self.fill([x + 1.0, y + 1.0, size - 2.0, size - 2.0], 0xFF80_8080);
        true
    }
    fn text_width(&self, text: &str) -> f32 {
        text.chars().map(wide).sum()
    }
    fn push_clip(&mut self, [x, y, w, h]: [f32; 4]) -> Result<(), mod_api::GuiClipRefusal> {
        self.clips += 1;
        writeln!(self.log, "C\t{x}\t{y}\t{w}\t{h}").unwrap();
        Ok(())
    }
    fn pop_clip(&mut self) -> Result<(), mod_api::GuiClipRefusal> {
        self.clips -= 1;
        writeln!(self.log, "P").unwrap();
        Ok(())
    }
}
/// Writes a drawing for the picture maker, when asked.
pub fn picture(name: &str, log: &str) {
    if let Ok(folder) = std::env::var("DUNGEON_PREVIEW") {
        std::fs::write(format!("{folder}/{name}.txt"), log).unwrap();
    }
}
/// What `draw` puts on a screen this large.
pub fn drawn(size: [f32; 2], host: &Fake, draw: impl FnOnce(&mut Pen)) -> String {
    let mut screen = Screen::new(size);
    draw(&mut Pen::new(&mut screen, host, host.now.get()));
    assert!(screen.clips == 0 && screen.poses.is_empty(), "a clip or a pose stays open");
    screen.log
}


#[test]
fn the_window_shows_every_tab_and_starts_with_all_off() {
    let _alone = alone();
    let mut ids = std::collections::HashSet::new();
    for feature in crate::extras::features() {
        assert!(ids.insert(feature.id), "{} twice", feature.id);
        assert_eq!(cfg::cfg().feature(feature.id), feature.id == "gui", "{}", feature.id);
    }
    let mut gui = crate::extras::gui::Gui::default();
    gui.open(crate::extras::Page::Menu);
    let log = drawn([960.0, 540.0], &Fake::default(), |pen| gui.draw(pen));
    for name in ["HQL Extras", "View", "Screen", "Tools", "Settings", "Time Changer", "Camera"] {
        assert!(log.contains(name), "{name} is not there:\n{log}");
    }
    picture("extras", &log);
}
/// A file saved or read in the wrong encoding shows on screen.
#[test]
fn no_text_is_garbled() {
    let window = include_str!("gui.rs");
    assert!(!window.contains('\u{c2}') && !window.contains('\u{c3}'));
}
