//! The item in hand: how large it shows, and how slowly it swings, as under Mining Fatigue.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The sizes to choose from, and their places as the settings write them.
pub const SIZES: [&str; 17] = ["40%", "50%", "60%", "70%", "80%", "90%", "100%", "110%", "120%", "130%", "140%", "150%", "160%", "170%", "180%", "190%", "200%"];
pub const PLACES: [&str; 17] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];
/// The place of the game's own size.
pub const USUAL: usize = 6;
pub const KEY: &str = "hand_size";

/// The level of Mining Fatigue the swing shows, 0 for the game's own.
static FATIGUE: AtomicUsize = AtomicUsize::new(0);

pub fn follow(level: usize) {
    FATIGUE.store(level.min(3), Relaxed);
}
/// How many ticks a swing takes: `asked` by the game, `base` for the item's own.
pub fn swing_length(asked: i32, base: i32) -> i32 {
    match FATIGUE.load(Relaxed) as i32 {
        0 => asked,
        level => base + level * 2,
    }
}
/// How the hand posed by `moved` and `turned` (pitch, yaw, roll in degrees) is moved and scaled to
/// show at the size of place `size`. The game scales about the eye, which changes nothing to see:
/// the move brings the middle of that back to where the item is.
pub fn sized(off: bool, size: usize, moved: [f32; 3], turned: [f32; 3]) -> ([f32; 3], f32) {
    let scale = (40 + 10 * size.min(SIZES.len() - 1)) as f32 / 100.0;
    let [x, y, z] = [if off { -0.56 } else { 0.56 }, -0.52, -0.72_f32];
    let turn = |a: f32, b: f32, degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (a * cos - b * sin, a * sin + b * cos)
    };
    let (x, y) = turn(x, y, turned[2]);
    let (z, x) = turn(z, x, turned[1]);
    let (y, z) = turn(y, z, turned[0]);
    let kept = 1.0 - scale;
    ([moved[0] + x * kept, moved[1] + y * kept, moved[2] + z * kept], scale)
}
