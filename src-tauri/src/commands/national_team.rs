use std::sync::Arc;

use log::info;
use tauri::State;

use ofm_core::game::Game;
use ofm_core::national_team_squad;
use ofm_core::state::StateManager;

use crate::commands::util::mutate_active_game;

const NO_ACTIVE_GAME: &str = "be.error.noActiveGameSession";

/// Every player eligible to be called up for `nation_id` (born-for/qualified,
/// not retired, not injured), strongest first.
#[tauri::command]
pub fn get_national_team_call_up_pool(
    state: State<'_, Arc<StateManager>>,
    nation_id: String,
) -> Result<Vec<domain::player::Player>, String> {
    state
        .get_game(|game| {
            national_team_squad::eligible_call_up_pool(game, &nation_id)
                .into_iter()
                .cloned()
                .collect()
        })
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())
}

/// Sets the human manager's call-up list (18-26 players) for their own
/// national team. Rejects ineligible players and non-managed nations.
#[tauri::command]
pub fn set_national_team_call_ups(
    state: State<'_, Arc<StateManager>>,
    nation_id: String,
    player_ids: Vec<String>,
) -> Result<Game, String> {
    info!(
        "[cmd] set_national_team_call_ups: nation={}, {} players",
        nation_id,
        player_ids.len()
    );
    mutate_active_game(&state, |game| {
        national_team_squad::call_up_players(game, &nation_id, player_ids)
    })
}
