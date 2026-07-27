//! Real CONMEBOL rule the generic group-stage → knockout seeding
//! (`group_stage::maybe_seed_knockout_from_groups`) can't express on its
//! own, because it only ever looks at one competition's own groups: the
//! Libertadores' third-placed group finishers aren't eliminated — they drop
//! into a Copa Sul-Americana playoff round against the Sul-Americana's own
//! second-placed group finishers, and the winners join the Sul-Americana's
//! group winners (byes) in its round of 16.
//!
//! Sul-Americana's own auto-seed is suppressed by id in `group_stage.rs`;
//! this module seeds it instead, once both competitions have finished their
//! group stage for the season. Runs once a day (cheap: two id lookups) from
//! `turn::process_day_with_capture`, and is a no-op the rest of the time.

use crate::game::Game;
use crate::group_stage::sorted_group_standings;
use crate::schedule::seed_knockout_round;
use chrono::Utc;
use domain::league::{FixtureCompetition, FixtureStatus, League};

pub const LIBERTADORES_ID: &str = "conmebol-libertadores";
pub const SUDAMERICANA_ID: &str = "conmebol-sudamericana";

/// The team at 0-based `place` (0 = winner, 1 = runner-up, 2 = third) of
/// each group that has that many entries yet.
fn group_finishers(league: &League, place: usize) -> Vec<String> {
    league
        .groups
        .iter()
        .filter_map(|group| sorted_group_standings(group).into_iter().nth(place))
        .map(|entry| entry.team_id)
        .collect()
}

fn group_stage_complete(league: &League) -> bool {
    !league.fixtures.is_empty()
        && league
            .fixtures
            .iter()
            .all(|fixture| fixture.status == FixtureStatus::Completed)
}

pub fn process_group_stage_crossovers(game: &mut Game) {
    let Some(sud_index) = game
        .competitions
        .iter()
        .position(|c| c.id == SUDAMERICANA_ID)
    else {
        return;
    };
    // Already seeded this season (or a previous one already ran) — nothing
    // to do until the next time both group stages reset.
    if !game.competitions[sud_index].knockout_rounds.is_empty() {
        return;
    }
    if !group_stage_complete(&game.competitions[sud_index]) {
        return;
    }

    let Some(lib) = game.competitions.iter().find(|c| c.id == LIBERTADORES_ID) else {
        return;
    };
    // Libertadores hasn't finished its own groups yet — its third-placed
    // finishers aren't known. Wait for a later day rather than seeding the
    // Sul-Americana without them.
    if !group_stage_complete(lib) {
        return;
    }
    let thirds = group_finishers(lib, 2);
    if thirds.is_empty() {
        return;
    }

    let sud = &game.competitions[sud_index];
    let firsts = group_finishers(sud, 0);
    let seconds = group_finishers(sud, 1);
    if firsts.is_empty() || seconds.is_empty() {
        return;
    }

    // Byes first (group winners, direct to the round of 16), then the
    // playoff pairs (Sul-Americana runner-up vs Libertadores third place).
    // Any runner-up without a Libertadores opponent (mismatched group
    // counts) gets a bye too rather than being dropped.
    let mut team_ids = firsts;
    let mut leftover_seconds = Vec::new();
    for (second, third) in seconds.into_iter().zip(thirds.into_iter().chain(std::iter::repeat_with(String::new))) {
        if third.is_empty() {
            leftover_seconds.push(second);
        } else {
            team_ids.push(second);
            team_ids.push(third);
        }
    }
    team_ids.extend(leftover_seconds);

    let sud = &mut game.competitions[sud_index];
    seed_knockout_round(
        sud,
        &team_ids,
        Utc::now().max(game.clock.current_date),
        FixtureCompetition::ContinentalClub,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use crate::game::Game;
    use chrono::{TimeZone, Utc};
    use domain::league::{
        CompetitionFormat, CompetitionRules, CompetitionScope, CompetitionType, Fixture,
        GroupState, League, StandingEntry,
    };
    use domain::manager::Manager;

    fn manager() -> Manager {
        Manager::new(
            "mgr".to_string(),
            "A".to_string(),
            "B".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        )
    }

    fn completed_group_league(id: &str, groups: Vec<Vec<&str>>) -> League {
        let mut league = League::new(id.to_string(), id.to_string(), 2026, &[]);
        league.kind = CompetitionType::ContinentalClub;
        league.scope = CompetitionScope::Continental;
        league.rules = CompetitionRules {
            format: CompetitionFormat::GroupAndKnockout,
            ..Default::default()
        };
        league.groups = groups
            .iter()
            .enumerate()
            .map(|(gi, teams)| GroupState {
                id: format!("{id}-group-{gi}"),
                name: format!("Group {gi}"),
                team_ids: teams.iter().map(|t| t.to_string()).collect(),
                standings: teams
                    .iter()
                    .enumerate()
                    .map(|(rank, t)| {
                        let mut entry = StandingEntry::new(t.to_string());
                        // First team in the input list finishes top of the group.
                        entry.points = (teams.len() - rank) as u32 * 3;
                        entry
                    })
                    .collect(),
            })
            .collect();
        // One already-completed fixture per group so group_stage_complete()
        // is true — content doesn't matter, only that every fixture is done.
        for (gi, teams) in groups.iter().enumerate() {
            league.fixtures.push(Fixture {
                id: format!("{id}-f{gi}"),
                competition_id: id.to_string(),
                matchday: 1,
                date: "2026-01-01".to_string(),
                home_team_id: teams[0].to_string(),
                away_team_id: teams[1].to_string(),
                competition: domain::league::FixtureCompetition::ContinentalClub,
                status: domain::league::FixtureStatus::Completed,
                result: Some(domain::league::MatchResult {
                    home_goals: 1,
                    away_goals: 0,
                    ..Default::default()
                }),
            });
        }
        league
    }

    fn game_with(competitions: Vec<League>) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap());
        let mut game = Game::new(clock, manager(), vec![], vec![], vec![], vec![]);
        game.competitions = competitions;
        game
    }

    #[test]
    fn seeds_sudamericana_playoff_from_libertadores_thirds_once_both_group_stages_are_done() {
        let lib = completed_group_league(
            LIBERTADORES_ID,
            vec![vec!["l1a", "l1b", "l1c", "l1d"], vec!["l2a", "l2b", "l2c", "l2d"]],
        );
        let sud = completed_group_league(
            SUDAMERICANA_ID,
            vec![vec!["s1a", "s1b", "s1c", "s1d"], vec!["s2a", "s2b", "s2c", "s2d"]],
        );
        let mut game = game_with(vec![lib, sud]);

        process_group_stage_crossovers(&mut game);

        let sud = game
            .competitions
            .iter()
            .find(|c| c.id == SUDAMERICANA_ID)
            .unwrap();
        assert_eq!(sud.knockout_rounds.len(), 1, "playoff round should be seeded");
        let round = &sud.knockout_rounds[0];
        // 2 group winners (byes) + 2 playoff ties (4 teams) = 6 entrants;
        // next power of two is 8, so 2 of the 6 get a bye (the 2 winners).
        assert_eq!(round.bye_team_ids.len(), 2);
        assert_eq!(round.fixture_ids.len(), 2, "two playoff ties (2nd vs Libertadores 3rd)");
        // Byes are the group winners (highest points = first team in each list).
        assert!(round.bye_team_ids.contains(&"l1a".to_string()) == false);
        assert!(round.bye_team_ids.contains(&"s1a".to_string()));
        assert!(round.bye_team_ids.contains(&"s2a".to_string()));
    }

    #[test]
    fn does_nothing_until_libertadores_group_stage_is_also_done() {
        let mut lib = completed_group_league(
            LIBERTADORES_ID,
            vec![vec!["l1a", "l1b", "l1c", "l1d"]],
        );
        lib.fixtures[0].status = domain::league::FixtureStatus::Scheduled;
        lib.fixtures[0].result = None;
        let sud = completed_group_league(SUDAMERICANA_ID, vec![vec!["s1a", "s1b", "s1c", "s1d"]]);
        let mut game = game_with(vec![lib, sud]);

        process_group_stage_crossovers(&mut game);

        let sud = game
            .competitions
            .iter()
            .find(|c| c.id == SUDAMERICANA_ID)
            .unwrap();
        assert!(sud.knockout_rounds.is_empty());
    }

    #[test]
    fn is_idempotent_once_seeded() {
        let lib = completed_group_league(LIBERTADORES_ID, vec![vec!["l1a", "l1b", "l1c", "l1d"]]);
        let sud = completed_group_league(SUDAMERICANA_ID, vec![vec!["s1a", "s1b", "s1c", "s1d"]]);
        let mut game = game_with(vec![lib, sud]);

        process_group_stage_crossovers(&mut game);
        process_group_stage_crossovers(&mut game);

        let sud = game
            .competitions
            .iter()
            .find(|c| c.id == SUDAMERICANA_ID)
            .unwrap();
        assert_eq!(sud.knockout_rounds.len(), 1, "second call must not reseed");
    }
}
