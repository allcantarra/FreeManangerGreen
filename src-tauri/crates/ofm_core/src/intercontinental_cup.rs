//! The FIFA Intercontinental Cup: an annual single-elimination playoff that
//! crowns a "world champion" from the six confederations' club champions.
//! Real format (revived 2024): the UEFA champion waits in the final; the
//! CONMEBOL (Libertadores) champion only plays the Concacaf champion (Dérbi
//! das Américas); the AFC champion only plays the CAF/OFC playoff winner
//! (Africa-Asia-Pacific Cup); those two winners meet in the Challenger Cup,
//! whose winner faces UEFA in the final. This asymmetric bye depth (UEFA
//! skips two rounds, AFC skips one) can't be expressed by the generic
//! single-competition knockout auto-seeder, so each tie is staged explicitly
//! here as its own single-fixture knockout round, gated on its two source
//! teams being known.
//!
//! Runs once a day (five cheap champion lookups) from
//! `turn::process_day_with_capture`; a no-op once the final is decided until
//! the next season's continental competitions produce fresh champions.

use crate::game::Game;
use crate::schedule::seed_knockout_round;
use crate::world_cup::world_cup_champion;
use chrono::Utc;
use domain::league::{CompetitionScope, CompetitionType, FixtureCompetition, League};

pub const COMPETITION_ID: &str = "fifa-intercontinental-cup";

const UEFA_ID: &str = "uefa-champions-league";
const CONMEBOL_ID: &str = "conmebol-libertadores";
const AFC_ID: &str = "afc-champions-league-elite";
const CAF_ID: &str = "caf-champions-league";
const CONCACAF_ID: &str = "concacaf-champions-cup";
const OFC_ID: &str = "ofc-champions-league";

const AFRICA_OCEANIA_PLAYOFF: &str = "Africa-Oceania Playoff";
const DERBY_OF_THE_AMERICAS: &str = "Dérbi das Américas";
const AFRICA_ASIA_PACIFIC_CUP: &str = "Africa-Asia-Pacific Cup";
const CHALLENGER_CUP: &str = "Copa Challenger";
const FINAL: &str = "Final";

fn champion_of(game: &Game, competition_id: &str) -> Option<String> {
    let competition = game.competitions.iter().find(|c| c.id == competition_id)?;
    world_cup_champion(competition)
}

fn round_winner(cup: &League, round_name: &str) -> Option<String> {
    let round = cup.knockout_rounds.iter().find(|r| r.name == round_name)?;
    if !round.completed {
        return None;
    }
    let fixture_id = round.fixture_ids.first()?;
    let fixture = cup.fixtures.iter().find(|f| &f.id == fixture_id)?;
    let result = fixture.result.as_ref()?;
    Some(if result.advancing_is_home() {
        fixture.home_team_id.clone()
    } else {
        fixture.away_team_id.clone()
    })
}

fn has_round(cup: &League, round_name: &str) -> bool {
    cup.knockout_rounds.iter().any(|r| r.name == round_name)
}

fn stage_tie(cup: &mut League, round_name: &str, home: String, away: String, today: chrono::DateTime<Utc>) {
    seed_knockout_round(cup, &[home, away], today, FixtureCompetition::InternationalClub);
    if let Some(round) = cup.knockout_rounds.last_mut() {
        round.name = round_name.to_string();
    }
}

pub fn process_intercontinental_cup(game: &mut Game) {
    let today = game.clock.current_date;

    let cup_index = match game.competitions.iter().position(|c| c.id == COMPETITION_ID) {
        Some(index) => index,
        None => {
            let mut cup = League::new(COMPETITION_ID.to_string(), "FIFA Intercontinental Cup".to_string(), 0, &[]);
            cup.kind = CompetitionType::InternationalClub;
            cup.scope = CompetitionScope::International;
            cup.priority = 8_000;
            game.competitions.push(cup);
            if !game.active_competition_ids.is_empty()
                && !game.active_competition_ids.iter().any(|id| id == COMPETITION_ID)
            {
                game.active_competition_ids.push(COMPETITION_ID.to_string());
            }
            game.competitions.len() - 1
        }
    };

    // Already decided this cycle — wait for the source continentals to reset
    // for a new season (their own champion becomes unknowable again) before
    // clearing this out and starting a fresh cycle.
    if round_winner(&game.competitions[cup_index], FINAL).is_some() {
        let sources_reset = [UEFA_ID, CONMEBOL_ID, AFC_ID, CAF_ID, CONCACAF_ID, OFC_ID]
            .iter()
            .all(|id| champion_of(game, id).is_none());
        if sources_reset {
            let cup = &mut game.competitions[cup_index];
            cup.fixtures.clear();
            cup.knockout_rounds.clear();
        } else {
            return;
        }
    }

    // Two independent early ties, each gated only on its own two champions.
    if !has_round(&game.competitions[cup_index], AFRICA_OCEANIA_PLAYOFF)
        && let (Some(caf), Some(ofc)) = (
            champion_of(game, CAF_ID),
            champion_of(game, OFC_ID),
        )
    {
        stage_tie(&mut game.competitions[cup_index], AFRICA_OCEANIA_PLAYOFF, caf, ofc, today);
    }
    if !has_round(&game.competitions[cup_index], DERBY_OF_THE_AMERICAS)
        && let (Some(concacaf), Some(conmebol)) = (
            champion_of(game, CONCACAF_ID),
            champion_of(game, CONMEBOL_ID),
        )
    {
        stage_tie(&mut game.competitions[cup_index], DERBY_OF_THE_AMERICAS, concacaf, conmebol, today);
    }

    // Africa-Asia-Pacific Cup: AFC champion vs the Africa-Oceania winner.
    if !has_round(&game.competitions[cup_index], AFRICA_ASIA_PACIFIC_CUP)
        && let Some(africa_oceania_winner) = round_winner(&game.competitions[cup_index], AFRICA_OCEANIA_PLAYOFF)
        && let Some(afc) = champion_of(game, AFC_ID)
    {
        stage_tie(&mut game.competitions[cup_index], AFRICA_ASIA_PACIFIC_CUP, afc, africa_oceania_winner, today);
    }

    // Challenger Cup: Africa-Asia-Pacific winner vs the Dérbi das Américas winner.
    if !has_round(&game.competitions[cup_index], CHALLENGER_CUP)
        && let Some(aap_winner) = round_winner(&game.competitions[cup_index], AFRICA_ASIA_PACIFIC_CUP)
        && let Some(derby_winner) = round_winner(&game.competitions[cup_index], DERBY_OF_THE_AMERICAS)
    {
        stage_tie(&mut game.competitions[cup_index], CHALLENGER_CUP, aap_winner, derby_winner, today);
    }

    // Final: Challenger Cup winner vs the UEFA champion, who has waited out
    // every earlier round.
    if !has_round(&game.competitions[cup_index], FINAL)
        && let Some(challenger_winner) = round_winner(&game.competitions[cup_index], CHALLENGER_CUP)
        && let Some(uefa) = champion_of(game, UEFA_ID)
    {
        stage_tie(&mut game.competitions[cup_index], FINAL, challenger_winner, uefa, today);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::TimeZone;
    use domain::league::{Fixture, FixtureStatus, KnockoutRoundState, MatchResult};
    use domain::manager::Manager;
    use domain::team::Team;

    fn manager() -> Manager {
        Manager::new("mgr".to_string(), "A".to_string(), "B".to_string(), "1980-01-01".to_string(), "England".to_string())
    }

    fn team(id: &str) -> Team {
        Team::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            "ENG".to_string(),
            "City".to_string(),
            "Stadium".to_string(),
            10_000,
        )
    }

    fn crowned_champion(id: &str, champion: &str) -> League {
        let mut league = League::new(id.to_string(), id.to_string(), 2026, &[champion.to_string(), format!("{champion}-runner-up")]);
        league.kind = CompetitionType::ContinentalClub;
        league.knockout_rounds.push(KnockoutRoundState {
            id: format!("{id}-final"),
            name: "Final".to_string(),
            fixture_ids: vec![format!("{id}-final-fixture")],
            bye_team_ids: vec![],
            completed: true,
        });
        league.fixtures.push(Fixture {
            id: format!("{id}-final-fixture"),
            competition_id: id.to_string(),
            matchday: 1,
            date: "2026-01-01".to_string(),
            home_team_id: champion.to_string(),
            away_team_id: format!("{champion}-runner-up"),
            competition: FixtureCompetition::ContinentalClub,
            status: FixtureStatus::Completed,
            result: Some(MatchResult {
                home_goals: 1,
                away_goals: 0,
                ..Default::default()
            }),
        });
        league
    }

    fn game_with_champions() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap());
        let mut game = Game::new(clock, manager(), vec![], vec![], vec![], vec![]);
        game.competitions = vec![
            crowned_champion(UEFA_ID, "uefa-champ"),
            crowned_champion(CONMEBOL_ID, "conmebol-champ"),
            crowned_champion(AFC_ID, "afc-champ"),
            crowned_champion(CAF_ID, "caf-champ"),
            crowned_champion(CONCACAF_ID, "concacaf-champ"),
            crowned_champion(OFC_ID, "ofc-champ"),
        ];
        for competition in &game.competitions {
            for fixture in &competition.fixtures {
                for id in [&fixture.home_team_id, &fixture.away_team_id] {
                    if !game.teams.iter().any(|t| &t.id == id) {
                        game.teams.push(team(id));
                    }
                }
            }
        }
        game
    }

    fn play_out(cup: &mut League, round_name: &str, winner_is_home: bool) {
        let round = cup.knockout_rounds.iter().find(|r| r.name == round_name).unwrap().clone();
        for fixture_id in &round.fixture_ids {
            let fixture = cup.fixtures.iter_mut().find(|f| &f.id == fixture_id).unwrap();
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(MatchResult {
                home_goals: if winner_is_home { 1 } else { 0 },
                away_goals: if winner_is_home { 0 } else { 1 },
                ..Default::default()
            });
        }
        if let Some(round) = cup.knockout_rounds.iter_mut().find(|r| r.name == round_name) {
            round.completed = true;
        }
    }

    #[test]
    fn stages_all_five_ties_in_order_as_champions_and_winners_become_known() {
        let mut game = game_with_champions();

        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(has_round(cup, AFRICA_OCEANIA_PLAYOFF));
        assert!(has_round(cup, DERBY_OF_THE_AMERICAS));
        assert!(!has_round(cup, AFRICA_ASIA_PACIFIC_CUP), "AFC tie needs the Africa-Oceania winner first");

        let cup_index = game.competitions.iter().position(|c| c.id == COMPETITION_ID).unwrap();
        play_out(&mut game.competitions[cup_index], AFRICA_OCEANIA_PLAYOFF, true);
        play_out(&mut game.competitions[cup_index], DERBY_OF_THE_AMERICAS, false);

        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(has_round(cup, AFRICA_ASIA_PACIFIC_CUP));
        assert!(!has_round(cup, CHALLENGER_CUP), "Challenger Cup needs the Africa-Asia-Pacific winner first");
        assert!(!has_round(cup, FINAL), "final needs the Challenger Cup decided first");

        play_out(&mut game.competitions[cup_index], AFRICA_ASIA_PACIFIC_CUP, true);
        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(has_round(cup, CHALLENGER_CUP));
        assert!(!has_round(cup, FINAL), "final needs the Challenger Cup decided first");

        play_out(&mut game.competitions[cup_index], CHALLENGER_CUP, true);
        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(has_round(cup, FINAL), "final should now be seeded once the Challenger Cup winner is known");
        let final_round = cup.knockout_rounds.iter().find(|r| r.name == FINAL).unwrap();
        let final_fixture = cup.fixtures.iter().find(|f| Some(&f.id) == final_round.fixture_ids.first()).unwrap();
        assert!(
            final_fixture.home_team_id == "uefa-champ" || final_fixture.away_team_id == "uefa-champ",
            "UEFA champion must wait for the final, not an earlier round"
        );
    }

    #[test]
    fn does_not_reseed_a_decided_final_while_source_champions_are_still_the_same() {
        let mut game = game_with_champions();
        for _ in 0..6 {
            process_intercontinental_cup(&mut game);
            let cup_index = game.competitions.iter().position(|c| c.id == COMPETITION_ID).unwrap();
            for round_name in [AFRICA_OCEANIA_PLAYOFF, DERBY_OF_THE_AMERICAS, AFRICA_ASIA_PACIFIC_CUP, CHALLENGER_CUP, FINAL] {
                if has_round(&game.competitions[cup_index], round_name)
                    && !game.competitions[cup_index].knockout_rounds.iter().find(|r| r.name == round_name).unwrap().completed
                {
                    play_out(&mut game.competitions[cup_index], round_name, true);
                }
            }
        }
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(round_winner(cup, FINAL).is_some());
        let rounds_after_final = cup.knockout_rounds.len();

        process_intercontinental_cup(&mut game);
        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert_eq!(cup.knockout_rounds.len(), rounds_after_final, "must not rebuild while the same champions are still crowned");
    }

    #[test]
    fn resets_and_rebuilds_once_source_competitions_no_longer_have_a_decided_champion() {
        let mut game = game_with_champions();
        for _ in 0..6 {
            process_intercontinental_cup(&mut game);
            let cup_index = game.competitions.iter().position(|c| c.id == COMPETITION_ID).unwrap();
            for round_name in [AFRICA_OCEANIA_PLAYOFF, DERBY_OF_THE_AMERICAS, AFRICA_ASIA_PACIFIC_CUP, CHALLENGER_CUP, FINAL] {
                if has_round(&game.competitions[cup_index], round_name)
                    && !game.competitions[cup_index].knockout_rounds.iter().find(|r| r.name == round_name).unwrap().completed
                {
                    play_out(&mut game.competitions[cup_index], round_name, true);
                }
            }
        }
        assert!(round_winner(game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap(), FINAL).is_some());

        // Simulate the new season: source continentals go back to an
        // in-progress (uncompleted) bracket, so their champion is unknown.
        for id in [UEFA_ID, CONMEBOL_ID, AFC_ID, CAF_ID, CONCACAF_ID, OFC_ID] {
            let source = game.competitions.iter_mut().find(|c| c.id == id).unwrap();
            source.knockout_rounds.clear();
            source.fixtures.clear();
        }

        process_intercontinental_cup(&mut game);
        let cup = game.competitions.iter().find(|c| c.id == COMPETITION_ID).unwrap();
        assert!(cup.knockout_rounds.is_empty(), "should reset once every source champion is unknown again");
    }
}
