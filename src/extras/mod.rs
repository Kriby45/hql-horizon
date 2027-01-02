//! What is of no dungeon in particular: how the game looks, what stands on the screen, and what
//! helps the hands. Moved from Dungeon Explorer, with its own options and window: `/hql extras`.
//!
//! Licensed under the GPL, version 3 or later, as Dungeon Explorer is: after NoammAddons and
//! Devonian.

pub mod cfg;
mod deploy;
mod field;
mod gui;
mod hud;
mod hudedit;
mod item;
mod looks;
mod mark;
mod pen;
mod small;
mod text;
mod tools;
mod wire;
#[cfg(test)]
mod tests;

use cfg::{Feature, choice, num};
use mod_api::text::Text;
use mod_api::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError, TryLockError};

pub use gui::Page;

pub type Block = [i32; 3];
pub type Point = [f64; 3];
/// The screen of the window of these options.
const SCREEN: &str = "hql_extras";

pub trait Blocks {
    fn name(&self, at: Block) -> Option<&'static str>;
}
pub fn is_air(name: &str) -> bool {
    matches!(name, "air" | "cave_air" | "void_air")
}
pub const MODES: &[&str] = &["Outline", "Fill", "Filled Outline"];
pub const SOUNDS: [&str; 10] = ["Experience Orb", "Pling", "Level Up", "Anvil", "Vault Opening", "Bell", "Blaze Hurt", "Cat Meow", "Ender Dragon Growl", "Amethyst"];
const IDS: [&str; 10] = [
    "entity.experience_orb.pickup", "block.note_block.pling", "entity.player.levelup", "block.anvil.land", "block.vault.open_shutter", "block.note_block.bell", "entity.blaze.hurt", "entity.cat.ambient", "entity.ender_dragon.growl",
    "block.amethyst_block.chime",
];
/// The three options `id` has of its sound.
pub fn ring(out: &mut Out, [sound, volume, pitch]: [&str; 3]) {
    out.sound(&format!("minecraft:{}", IDS[choice(sound).min(9)]), num(volume) as f32, num(pitch) as f32);
}
pub fn share(have: f64, all: f64, reversed: bool) -> &'static str {
    let part = if all > 0.0 { have / all * 100.0 } else { 0.0 };
    let n = [part > 75.0, part > 50.0, part > 25.0, true].iter().position(|b| *b).unwrap_or(3);
    (if reversed { ["§c", "§6", "§e", "§a"] } else { ["§a", "§e", "§6", "§c"] })[n]
}

/// What a feature is told of.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Each tick of the game, and each of the server's.
    Tick,
    Beat,
    Left,
    /// A message of the chat, with its `§` codes and without.
    Said(String, String),
    /// A line over the hotbar.
    Bar(String),
    Sound { name: String, at: Point, volume: f32, pitch: f32 },
}

#[derive(Debug, Default)]
pub struct Title {
    lines: [String; 2],
    stays: i32,
}
/// What is owed to the game.
#[derive(Debug, Default)]
pub struct Out {
    commands: VecDeque<String>,
    next: u64,
    pub sounds: Vec<(String, f32, f32)>,
    pub title: Option<Title>,
}
const BETWEEN: u64 = 350;
impl Out {
    pub fn command(&mut self, command: impl Into<String>) {
        self.commands.push_back(command.into());
    }
    pub fn party(&mut self, line: &str) {
        self.command(format!("pc {line}"));
    }
    pub fn sound(&mut self, name: &str, volume: f32, pitch: f32) {
        self.sounds.push((name.to_owned(), volume, pitch));
    }
    pub fn title(&mut self, title: &str, below: &str, seconds: f64) {
        self.title = Some(Title { lines: [title, below].map(text::amp), stays: (seconds * 20.0) as i32 });
    }
    fn give(&mut self, host: &mut dyn ClientHost) {
        for (name, volume, pitch) in self.sounds.drain(..) {
            let _ = host.play_local_sound(&SoundPlay::ui(&name).with_volume(volume).with_pitch(pitch), 0);
        }
        if let Some(title) = self.title.take() {
            host.set_title_times(0, title.stays, 5);
            let _ = host.set_subtitle(text::styled(&title.lines[1]));
            let _ = host.set_title(text::styled(&title.lines[0]));
        }
        if host.millis() >= self.next && let Some(command) = self.commands.pop_front() {
            self.next = host.millis() + BETWEEN;
            let _ = host.send_chat(&format!("/{command}"));
        }
    }
}

#[derive(Default)]
pub struct All {
    looks: looks::Looks,
    tools: tools::Tools,
    deploy: deploy::Deploy,
    small: small::Small,
}
#[derive(Default)]
pub struct World {
    pub now: u64,
    /// The server's ticks since the world was entered.
    pub beat: u64,
    pub ticks: u64,
    pub dungeon: bool,
    pub feet: Point,
    pub eye: Point,
    pub turn: [f32; 2],
    /// The id of what is held, and of what is worn, from the head down.
    pub held: String,
    pub worn: [String; 4],
    /// The title of the open menu.
    pub menu: String,
    pub out: Out,
    pub all: All,
}
static WORLD: LazyLock<Mutex<World>> = LazyLock::new(Mutex::default);
pub fn world() -> MutexGuard<'static, World> {
    WORLD.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn free() -> Option<MutexGuard<'static, World>> {
    match WORLD.try_lock() {
        Ok(world) => Some(world),
        Err(TryLockError::Poisoned(world)) => Some(world.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
type Hears = fn(&mut World, &dyn ClientHost, &What);
const HEARS: &[Hears] = &[looks::hear, tools::hear, deploy::hear, small::hear];
fn tell(w: &mut World, host: &dyn ClientHost, what: &What) {
    HEARS.iter().for_each(|hear| hear(w, host, what));
}

const GENERAL: &[Feature] = &[cfg::feature(
    cfg::Cat::Settings,
    "gui",
    "Window",
    ["The colours of this window, and how its features are sorted.", "Les couleurs de cette fenêtre, et l'ordre de ses fonctions."],
    &[
        cfg::toggle("gui.theme", "Follow HQL's theme", true).tip("Takes the colour of the theme chosen in HQL.", "Prend la couleur du thème choisi dans HQL."),
        cfg::color("gui.accent", "Accent Color", 0xFF63_B0D9, false).off("gui.theme"),
        cfg::pick("gui.sort", "Sort Features", 1, &["Name", "Width", "None"]),
        cfg::pick("gui.layout", "Keyboard", 0, &["AZERTY", "QWERTY"]),
        cfg::button("Edit HUD", cfg::Act::Hud),
    ],
)
.starts()];
const FEATURES: &[&[Feature]] = &[GENERAL, looks::FEATURES, tools::FEATURES, deploy::FEATURES, small::FEATURES];
pub fn features() -> impl Iterator<Item = &'static Feature> {
    FEATURES.iter().copied().flatten()
}
pub const HUDS: &[&[hud::Element]] = &[looks::HUDS, tools::HUDS, deploy::HUDS, small::HUDS];

/// The blocks around, as the game has them.
pub struct Ground<'a> {
    pub host: &'a dyn ClientHost,
    pub level: LevelRef,
}
impl<'a> Ground<'a> {
    pub fn of(host: &'a dyn ClientHost) -> Option<Self> {
        Some(Self { host, level: host.client_session().client_level()? })
    }
    pub fn property(&self, at: Block, key: &str) -> Option<String> {
        self.level.block_property(self.host, at, key)
    }
}
static NAMES: LazyLock<Mutex<std::collections::HashMap<BlockState, &'static str>>> = LazyLock::new(Mutex::default);
fn block_name(host: &dyn ClientHost, state: BlockState) -> &'static str {
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(name) = names.get(&state) {
        return name;
    }
    let Some(said) = host.block_state_string(state) else { return "" };
    let said = said.split('[').next().unwrap_or("").trim_start_matches("minecraft:");
    // As many as the game has states of blocks, for good.
    let name: &'static str = Box::leak(said.to_owned().into_boxed_str());
    names.insert(state, name);
    name
}
impl Blocks for Ground<'_> {
    fn name(&self, at: Block) -> Option<&'static str> {
        self.level.block_state(self.host, at).map(|state| block_name(self.host, state))
    }
}
pub fn everyone(ground: &Ground) -> Vec<EntityRef> {
    const FAR: f64 = 4096.0;
    ground.level.entities_in(ground.host, [-FAR; 3], [FAR; 3]).unwrap_or_default()
}
pub fn far(a: Point, b: Point) -> f64 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f64>().sqrt()
}
pub fn block_of(at: Point) -> Block {
    at.map(|n| n.floor() as i32)
}
pub fn look([yaw, pitch]: [f32; 2]) -> Point {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()]
}
/// The item in slot `n` of the open menu.
pub fn slot(host: &dyn ClientHost, n: usize) -> Option<ItemStack> {
    host.screen_menu()?.slot(host, n)?
}
/// The lowest price of `id` at the auctions, as HQL knows it.
pub fn lowest(id: &str) -> f64 {
    crate::lowest_bin(id)
}

static GUI: LazyLock<Mutex<gui::Gui>> = LazyLock::new(Mutex::default);
fn menu() -> MutexGuard<'static, gui::Gui> {
    GUI.lock().unwrap_or_else(PoisonError::into_inner)
}
#[derive(Default)]
struct Later {
    open: Option<(Page, u8)>,
    leave: bool,
    read: bool,
    theme: u64,
}
static LATER: Mutex<Later> = Mutex::new(Later { open: None, leave: false, read: false, theme: 0 });
fn later() -> MutexGuard<'static, Later> {
    LATER.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn open(page: Page) {
    later().open = Some((page, 40));
}
fn file() -> Option<ConfigPath> {
    ConfigPath::new("hql/extras").ok()
}
fn keep(host: &mut dyn ClientHost) {
    let mut later = later();
    if !later.read {
        later.read = true;
        if let Some(said) = file().and_then(|f| host.config_files().read(&f).ok()) {
            *cfg::change() = cfg::Cfg::read(&String::from_utf8_lossy(&said));
        }
    }
    if host.millis() >= later.theme {
        later.theme = host.millis() + 1000;
        let said = ConfigPath::new("hql/theme").ok().and_then(|f| host.config_files().read(&f).ok()).map(|said| String::from_utf8_lossy(&said).into_owned());
        pen::follow_theme(said.as_deref());
        if cfg::cfg().dirty && !own(host) {
            let said = cfg::cfg().write();
            if file().is_some_and(|f| host.config_files().write(&f, said.as_bytes()).is_ok()) {
                cfg::change().dirty = false;
            }
        }
    }
}
fn own(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(SCREEN)
}
fn ours(host: &dyn ClientHost, screen: &str) -> bool {
    screen == "mod" && own(host)
}
fn follow_menu(host: &mut dyn ClientHost) {
    let wants = std::mem::take(&mut menu().wants);
    for want in wants {
        match want {
            gui::Want::Click(pitch) => drop(host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click").with_volume(0.25).with_pitch(pitch), 0)),
            gui::Want::Command(_) => menu().page = Page::Hud,
            gui::Want::Leave => later().leave = true,
        }
    }
    let (leaves, opens) = {
        let mut later = later();
        (std::mem::take(&mut later.leave), later.open)
    };
    if leaves && own(host) {
        menu().close();
        host.mod_screen_close(SCREEN);
    }
    if let Some((page, tries)) = opens {
        // The chat closes a moment after its command.
        if host.mod_screen_open(SCREEN) {
            menu().open(page);
            later().open = None;
        } else {
            later().open = (tries > 0).then(|| (page, tries.saturating_sub(1)));
        }
    }
}

// What HQL's hooks pass on.
/// Each tick of the game; `here` whether the server is Hypixel's.
pub fn tick(host: &mut dyn ClientHost, here: bool, area: &str) {
    keep(host);
    follow_menu(host);
    if let Some(bright) = here.then(|| looks::follow(&mut world())).flatten() {
        host.set_fullbright(bright);
    }
    if host.local_player().is_none() || !here {
        return;
    }
    if host.playing() && let Some(down) = tools::sprints(host) {
        let _ = host.set_mapping_down("key.sprint", down);
    }
    let mut out = {
        let mut w = world();
        looks::aims(host, &w);
        w.now = host.millis();
        w.ticks += 1;
        w.dungeon = area.contains("Catacombs") || area == "Dungeon";
        let player = host.local_player();
        if let Some(player) = &player {
            let entity = player.entity();
            w.feet = entity.position(host).unwrap_or(w.feet);
        }
        if let Some(camera) = host.camera() {
            w.eye = camera.position;
            w.turn = [camera.yaw, camera.pitch];
        }
        w.held = host.local_held_stack(Hand::Main).as_ref().map(item::id).unwrap_or_default();
        let worn = [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
        w.worn = worn.map(|slot| host.local_equipment(slot).as_ref().map(item::id).unwrap_or_default());
        for sound in std::mem::take(&mut *HEARD.lock().unwrap_or_else(PoisonError::into_inner)) {
            tell(&mut w, host, &sound);
        }
        tell(&mut w, host, &What::Tick);
        std::mem::take(&mut w.out)
    };
    // Given with nothing of ours held: the game may ask the hooks again.
    out.give(host);
    let mut w = world();
    let new = std::mem::replace(&mut w.out, out);
    w.out.commands.extend(new.commands);
    w.out.sounds.extend(new.sounds);
    w.out.title = new.title.or(w.out.title.take());
}
static HEARD: Mutex<Vec<What>> = Mutex::new(Vec::new());
/// A sound is about to play; whether another takes its place.
pub fn sound(name: &str, at: Point, volume: f32, pitch: f32, starting: bool) -> bool {
    if let Ok(mut all) = HEARD.try_lock() && all.len() < 64 && name.trim_start_matches("minecraft:").find(':').is_none() {
        all.push(What::Sound { name: name.trim_start_matches("minecraft:").to_owned(), at, volume, pitch });
    }
    starting && tools::hit(name)
}
/// A line of the server's, in the chat or over the hotbar.
pub fn chat(host: &dyn ClientHost, message: &Text, overlay: bool) {
    let line = text::flat(message);
    let what = if overlay { What::Bar(line) } else { What::Said(line.clone(), text::plain(&line)) };
    if let Some(mut w) = free() {
        tell(&mut w, host, &what);
    }
}
pub fn left(host: &dyn ClientHost) {
    let mut w = world();
    w.beat = 0;
    w.menu.clear();
    tell(&mut w, host, &What::Left);
}
/// The server's ping: one of its ticks.
pub fn ping(host: &dyn ClientHost) {
    small::ALIVE.store(host.millis(), Relaxed);
    if let Some(mut w) = free() {
        w.beat += 1;
        tell(&mut w, host, &What::Beat);
    }
}
pub fn packet(host: &dyn ClientHost, name: &str, body: &[u8]) {
    let Some(mut w) = free() else { return };
    match name {
        "set_equipment" => deploy::read(&mut w, host, name, body),
        "open_screen" => {
            let mut body = wire::Body(body);
            if let (Some(_), Some(_)) = (body.varint(), body.varint()) {
                w.menu = body.chat().map(|t| text::plain(&t)).unwrap_or_default();
            }
        }
        "container_close" => w.menu.clear(),
        _ => {}
    }
}
/// A packet about to leave: whether it is swallowed.
pub fn sends(name: &str) -> bool {
    match name {
        "use_item" => {
            if let Some(mut w) = free() {
                tools::uses(&mut w);
            }
        }
        "sign_update" => return tools::swallows(),
        "container_close" => {
            if let Some(mut w) = free() {
                w.menu.clear();
            }
        }
        _ => {}
    }
    false
}
pub fn clicked(host: &dyn ClientHost, button: i32) {
    if host.playing() {
        small::clicked(button as usize, host.millis());
    }
}
pub fn puffs(options: &ParticleOptions, at: Point) -> bool {
    deploy::puffs(options, at)
}
pub fn upside(entity: u32) -> bool {
    looks::upside(entity)
}
pub fn name_tag(host: &dyn ClientHost, id: u32, kind: &str, visible: &mut bool) {
    if cfg::on("names") {
        if cfg::is("names.own") && host.local_player().is_some_and(|p| p.entity().id() == id) {
            *visible = true;
        }
        if cfg::is("names.dinner") && *visible && kind != "minecraft:player" && looks::upside(id) {
            *visible = false;
        }
    }
}
pub fn over_item(host: &dyn ClientHost, stack: &ItemStack, at: [f32; 2], draw: &mut dyn DrawContext) {
    looks::over_item(host, stack, at, draw);
}
static DARKENED: AtomicBool = AtomicBool::new(false);
/// A layer of the game's own interface is about to be drawn: whether it goes.
pub fn layer(host: &dyn ClientHost, layer: &str, draw: &mut dyn DrawContext, here: bool) -> bool {
    if !here {
        return false;
    }
    if !DARKENED.swap(true, Relaxed) {
        looks::darken(draw, false);
    }
    looks::hides(layer) || layer.ends_with("overlay_message") && free().is_some_and(|w| looks::bar(host, &w, draw))
}
pub fn status(event: &mut HudStatusLayoutEvent<'_>) {
    if let Some(level) = looks::experience() {
        if event.layout.contextual_bar == ContextualBar::Experience {
            event.layout.contextual_bar = ContextualBar::Empty;
        }
        event.layout.show_experience_level &= level;
    }
}
pub fn day() -> Option<i64> {
    looks::day()
}
pub fn skips_front() -> bool {
    cfg::on("camera") && cfg::is("camera.front")
}
pub fn hides_stuck() -> bool {
    cfg::on("camera") && cfg::is("camera.block")
}
pub fn replaces_outline(host: &dyn ClientHost, here: bool) -> bool {
    cfg::on("block") && here && free().is_some_and(|w| looks::looked(&w, host).is_some())
}
pub fn over_world(host: &dyn ClientHost, draw: &mut dyn DrawContext, here: bool) {
    DARKENED.store(false, Relaxed);
    if here {
        looks::darken(draw, true);
    }
    if own(host) || host.debug_overlay_visible() || !here {
        return;
    }
    let Some(w) = free() else { return };
    let mut pen = pen::Pen::new(draw, host, host.millis());
    hud::draw_all(&mut pen, &w);
}
pub fn geometry(host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>, here: bool) {
    let (Some(w), Some(camera)) = (free(), host.camera()) else { return };
    if !here {
        return;
    }
    let mut marks = mark::Marks::new(event.view.camera, [camera.yaw, camera.pitch], camera.partial_tick);
    deploy::mark(&w, host, &mut marks);
    looks::mark(&w, host, &mut marks);
    tools::mark(&w, host, &mut marks);
    marks.give(event);
}
pub fn frame(host: &mut dyn ClientHost) {
    tools::frame(host);
}
/// A click in a menu: whether it is refused.
pub fn refuses(slot: usize) -> bool {
    free().is_some_and(|w| tools::refuses(&w, slot))
}
fn screen_size(host: &dyn ClientHost, screen: &ScreenView<'_>) -> [f32; 2] {
    match (host.window_size(), host.gui_scale()) {
        (Some(size), Some(scale)) => size.map(|n| (n as f32 / scale as f32).ceil()),
        _ => [screen.rect[2], screen.rect[3]],
    }
}
/// Before a screen is drawn: whether ours covers it.
pub fn screen_pre(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) -> bool {
    let Some(mut w) = free() else { return false };
    if screen.menu.is_some() || !tools::prices(&mut w, host, screen.id) {
        return false;
    }
    let mut pen = pen::Pen::new(draw, host, host.millis());
    pen.mouse = screen.mouse;
    tools::draw_price(&mut pen, &w);
    true
}
/// After a screen is drawn: our own window.
pub fn screen_post(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) -> bool {
    if !ours(host, screen.id) {
        return false;
    }
    let mut pen = pen::Pen::new(draw, host, host.millis());
    pen.mouse = screen.mouse;
    menu().draw(&mut pen);
    true
}
/// Whether the press was ours.
pub fn press(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    let [_, _, w, h] = screen.rect;
    if ours(host, screen.id) {
        menu().press(screen.mouse, button, host.modifiers().shift(), [w, h]);
        return true;
    }
    let Some(mut w) = free() else { return false };
    if tools::prices(&mut w, host, screen.id) {
        tools::price_press(&mut w, screen.mouse, screen_size(host, screen));
        return true;
    }
    screen.menu.is_some() && tools::pressed(&mut w, host, &gui::button_name(button))
}
pub fn release(host: &dyn ClientHost, screen: &str) -> bool {
    if !ours(host, screen) {
        return false;
    }
    menu().release();
    true
}
pub fn scroll(host: &dyn ClientHost, screen: &str, up: f32) -> bool {
    if !ours(host, screen) {
        return false;
    }
    menu().wheel(up);
    true
}
pub fn key(host: &dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32, repeat: bool) -> bool {
    if ours(host, screen.id) {
        menu().key(key, modifiers & 2 != 0, modifiers & 1 != 0, &|| host.clipboard_text());
        return true;
    }
    let Some(mut w) = free() else { return false };
    if tools::prices(&mut w, host, screen.id) && key != "key.keyboard.escape" {
        tools::price_key(&mut w, key);
        return true;
    }
    screen.menu.is_some() && !repeat && tools::pressed(&mut w, host, key)
}
pub fn typed(host: &dyn ClientHost, screen: &str, c: char) -> bool {
    if ours(host, screen) {
        menu().typed(c);
        return true;
    }
    if let Some(mut w) = free() && tools::prices(&mut w, host, screen) {
        tools::price_typed(&mut w, c);
        return true;
    }
    false
}
pub fn register(registrar: &mut dyn Registrar) {
    let _ = deploy::PUFFS.set(["minecraft:dust", "minecraft:happy_villager", "minecraft:flame"].map(|id| registrar.particle_key(id)));
}
