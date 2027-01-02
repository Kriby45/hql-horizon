// The player's own swing is as slow as the settings ask, as under Mining Fatigue. Only its
// animation: how fast a block breaks stays the game's.
fn hql_swing(duration: i32, animation: SwingAnimation) -> i32 {
    ::hql::swing_length(duration, animation.duration)
}
