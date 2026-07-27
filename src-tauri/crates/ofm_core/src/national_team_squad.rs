//! Player call-ups for the human manager's own national team. Every other
//! national team keeps getting its squad auto-picked by OVR (see
//! `world_cup::prepare_national_squads`, which now skips any team with a
//! `manager_id` so a human convocação is never silently overwritten).
//!
//! Eligibility mirrors the real call-up rule: born-for/qualified-for that
//! football nation, not retired, not currently injured. There is no
//! suspension mechanic in this engine yet, so it isn't filtered here.

use crate::game::Game;
use domain::player::Player;

/// Real tournament squads run 23–26; this engine has no reason to allow more.
pub const MIN_SQUAD_SIZE: usize = 18;
pub const MAX_SQUAD_SIZE: usize = 26;

fn player_is_eligible_for(player: &Player, football_nation: &str) -> bool {
    if player.retired || player.injury.is_some() {
        return false;
    }
    let nation = if player.football_nation.is_empty() {
        player.nationality.as_str()
    } else {
        player.football_nation.as_str()
    };
    nation == football_nation
}

/// Every player eligible to be called up for `nation_id`, strongest first.
pub fn eligible_call_up_pool<'a>(game: &'a Game, nation_id: &str) -> Vec<&'a Player> {
    let Some(nation) = game.national_teams.iter().find(|n| n.id == nation_id) else {
        return Vec::new();
    };
    let mut pool: Vec<&Player> = game
        .players
        .iter()
        .filter(|player| player_is_eligible_for(player, &nation.football_nation))
        .collect();
    pool.sort_by(|a, b| b.ovr.cmp(&a.ovr));
    pool
}

/// Sets the human manager's call-up list for their own national team.
/// Refuses to touch any other nation's squad — call-ups are a perk of
/// actually holding the job, not a general-purpose editor.
pub fn call_up_players(
    game: &mut Game,
    nation_id: &str,
    player_ids: Vec<String>,
) -> Result<(), String> {
    let nation = game
        .national_teams
        .iter()
        .find(|n| n.id == nation_id)
        .ok_or_else(|| format!("National team {nation_id} not found"))?;
    if nation.manager_id.as_deref() != Some(game.manager.id.as_str()) {
        return Err(format!(
            "Manager does not coach national team {nation_id}"
        ));
    }
    if !(MIN_SQUAD_SIZE..=MAX_SQUAD_SIZE).contains(&player_ids.len()) {
        return Err(format!(
            "Squad must have between {MIN_SQUAD_SIZE} and {MAX_SQUAD_SIZE} players, got {}",
            player_ids.len()
        ));
    }

    let eligible_ids: std::collections::HashSet<&str> = eligible_call_up_pool(game, nation_id)
        .iter()
        .map(|player| player.id.as_str())
        .collect();
    if let Some(bad_id) = player_ids.iter().find(|id| !eligible_ids.contains(id.as_str())) {
        return Err(format!("Player {bad_id} is not eligible for {nation_id}"));
    }

    let nation = game
        .national_teams
        .iter_mut()
        .find(|n| n.id == nation_id)
        .expect("checked above");
    nation.squad_player_ids = player_ids;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use domain::national_team::NationalTeam;
    use domain::player::{Injury, Position, PlayerAttributes};

    fn attrs() -> PlayerAttributes {
        PlayerAttributes {
            pace: 70,
            stamina: 70,
            strength: 70,
            agility: 70,
            passing: 70,
            shooting: 70,
            tackling: 70,
            dribbling: 70,
            defending: 70,
            positioning: 70,
            vision: 70,
            decisions: 70,
            composure: 70,
            aggression: 70,
            teamwork: 70,
            leadership: 70,
            handling: 50,
            reflexes: 50,
            aerial: 60,
        }
    }

    fn make_player(id: &str, football_nation: &str, ovr: u8) -> Player {
        let mut player = Player::new(
            id.to_string(),
            format!("{id} first"),
            format!("{id} last"),
            "2000-01-01".to_string(),
            football_nation.to_string(),
            Position::Midfielder,
            attrs(),
        );
        player.ovr = ovr;
        player
    }

    fn make_game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 11, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr1".to_string(),
            "Alex".to_string(),
            "Boss".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.national_team_id = Some("nt-eng".to_string());

        let players: Vec<Player> = (0..30)
            .map(|i| make_player(&format!("eng{i}"), "ENG", 60 + (i % 20) as u8))
            .chain(std::iter::once(make_player("bra0", "BR", 90)))
            .collect();

        let mut game = Game::new(clock, manager, vec![], players, vec![], vec![]);
        let mut england = NationalTeam::new(
            "nt-eng".to_string(),
            "England".to_string(),
            "ENG".to_string(),
            None,
        );
        england.manager_id = Some("mgr1".to_string());
        game.national_teams = vec![england];
        game
    }

    #[test]
    fn eligible_pool_excludes_wrong_nation_and_injured_and_retired() {
        let mut game = make_game();
        game.players[0].injury = Some(Injury {
            name: "Hamstring".to_string(),
            days_remaining: 10,
        });
        game.players[1].retired = true;

        let pool = eligible_call_up_pool(&game, "nt-eng");

        assert!(!pool.iter().any(|p| p.id == "eng0"), "injured player must be excluded");
        assert!(!pool.iter().any(|p| p.id == "eng1"), "retired player must be excluded");
        assert!(!pool.iter().any(|p| p.id == "bra0"), "wrong nationality must be excluded");
        assert!(pool.iter().any(|p| p.id == "eng2"));
    }

    #[test]
    fn eligible_pool_is_sorted_strongest_first() {
        let game = make_game();
        let pool = eligible_call_up_pool(&game, "nt-eng");
        for pair in pool.windows(2) {
            assert!(pair[0].ovr >= pair[1].ovr);
        }
    }

    #[test]
    fn call_up_players_sets_squad_for_own_nation() {
        let mut game = make_game();
        let ids: Vec<String> = (0..23).map(|i| format!("eng{i}")).collect();

        let result = call_up_players(&mut game, "nt-eng", ids.clone());

        assert!(result.is_ok());
        assert_eq!(
            game.national_teams[0].squad_player_ids,
            ids
        );
    }

    #[test]
    fn call_up_players_rejects_non_managed_nation() {
        let mut game = make_game();
        game.national_teams[0].manager_id = Some("someone-else".to_string());
        let ids: Vec<String> = (0..23).map(|i| format!("eng{i}")).collect();

        let result = call_up_players(&mut game, "nt-eng", ids);

        assert!(result.is_err());
    }

    #[test]
    fn call_up_players_rejects_ineligible_player() {
        let mut game = make_game();
        let mut ids: Vec<String> = (0..22).map(|i| format!("eng{i}")).collect();
        ids.push("bra0".to_string());

        let result = call_up_players(&mut game, "nt-eng", ids);

        assert!(result.is_err());
    }

    #[test]
    fn call_up_players_rejects_squad_outside_size_bounds() {
        let mut game = make_game();
        let too_few: Vec<String> = (0..5).map(|i| format!("eng{i}")).collect();

        let result = call_up_players(&mut game, "nt-eng", too_few);

        assert!(result.is_err());
    }

    #[test]
    fn call_up_players_leaves_other_nations_untouched() {
        let mut game = make_game();
        let mut brazil = NationalTeam::new(
            "nt-bra".to_string(),
            "Brazil".to_string(),
            "BR".to_string(),
            None,
        );
        brazil.squad_player_ids = vec!["bra0".to_string()];
        game.national_teams.push(brazil);

        let ids: Vec<String> = (0..23).map(|i| format!("eng{i}")).collect();
        call_up_players(&mut game, "nt-eng", ids).unwrap();

        assert_eq!(
            game.national_teams
                .iter()
                .find(|n| n.id == "nt-bra")
                .unwrap()
                .squad_player_ids,
            vec!["bra0".to_string()]
        );
    }
}
