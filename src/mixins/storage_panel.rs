// While HQL's storage shows, the game's chest is not drawn behind it: the window may then be anywhere. The game
// still tells the menu's title, and the hook that HQL draws from still runs.
fn hql_storage_panel(game: &Game<'_>, batch: &mut horizon_client::hud::HudBatch) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    if !::hql::storage_alone() {
        return Continue(());
    }
    game.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
    let title = game.chest_title(game.chest_rows().unwrap_or(3));
    super::screen_info::name_container(|| title.plain());
    Break(())
}