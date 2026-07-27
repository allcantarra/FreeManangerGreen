//! The FIFA Club World Cup: an annual 32-team, 8-group tournament (2025
//! revival format) — top two per group reach the Round of 16, then straight
//! knockout to the final. The field is filled from six confederations' own
//! continental club competitions by the real quota (UEFA 12, CONMEBOL 6,
//! AFC 4, CAF 4, Concacaf 4, OFC 1) plus one host-confederation bonus slot
//! (Concacaf/USA hosted the 2025 revival) for 32 total.
//!
//! The real tournament's quota is earned over a multi-year FIFA ranking
//! window the engine doesn't model; this approximates it with that season's
//! continental group-stage standings (points, then goal difference, then
//! goals for) — the same shape of table the real ranking rewards, just
//! measured over one season instead of four.
//!
//! Runs once a day (six cheap lookups) from `turn::process_day_with_capture`;
//! a no-op once the field is drawn, until the next season's continental
//! competitions reset.

use crate::game::Game;
use crate::group_stage::{generate_group_knockout_cup_with, sorted_group_standings, GroupStageConfig};
use crate::world_cup::world_cup_champion;
use chrono::Duration;
use domain::league::{CompetitionScope, CompetitionType, League, StandingEntry};

pub const COMPETITION_ID: &str = "fifa-club-world-cup";

const UEFA_ID: &str = "uefa-champions-league";
const CONMEBOL_ID: &str = "conmebol-libertadores";
const AFC_ID: &str = "afc-champions-league-elite";
const CAF_ID: &str = "caf-champions-league";
const CONCACAF_ID: &str = "concacaf-champions-cup";
const OFC_ID: &str = "ofc-champions-league";

/// Confederation quota, plus Concacaf's +1 host-confederation bonus slot.
const QUOTAS: [(&str, usize); 5] = [
    (UEFA_ID, 12),
    (CONMEBOL_ID, 6),
    (AFC_ID, 4),
    (CAF_ID, 4),
    (CONCACAF_ID, 4 + 1),
];

/// A `GroupAndKnockout` competition has finished its group stage exactly when
/// `maybe_seed_knockout_from_groups` has seeded its bracket — the same
/// invariant `continental_crossover` relies on.
fn group_stage_done(competition: &League) -> bool {
    !competition.knockout_rounds.is_empty()
}

fn top_n_by_group_stage(competition: &League, n: usize) -> Vec<String> {
    let mut all: Vec<StandingEntry> = competition.groups.iter().flat_map(sorted_group_standings).collect();
    all.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
    });
    all.into_iter().take(n).map(|entry| entry.team_id).collect()
}

fn find<'a>(game: &'a Game, id: &str) -> Option<&'a League> {
    game.competitions.iter().find(|c| c.id == id)
}

fn maybe_reset_for_new_cycle(game: &mut Game) {
    let Some(cup) = find(game, COMPETITION_ID) else {
        return;
    };
    if world_cup_champion(cup).is_none() {
        return; // still in progress this cycle
    }
    let sources_reset = QUOTAS
        .iter()
        .copied()
        .all(|(id, _)| find(game, id).is_none_or(|c| !group_stage_done(c)))
        && find(game, OFC_ID).is_none_or(|c| world_cup_champion(c).is_none());
    if sources_reset {
        game.competitions.retain(|c| c.id != COMPETITION_ID);
        game.active_competition_ids.retain(|id| id != COMPETITION_ID);
    }
}

pub fn process_club_world_cup(game: &mut Game) {
    if find(game, COMPETITION_ID).is_some() {
        maybe_reset_for_new_cycle(game);
        return;
    }

    let sources_ready = QUOTAS
        .iter()
        .copied()
        .all(|(id, _)| find(game, id).is_some_and(group_stage_done));
    let ofc_champion = find(game, OFC_ID).and_then(world_cup_champion);
    if !sources_ready || ofc_champion.is_none() {
        return;
    }

    let mut field: Vec<String> = QUOTAS
        .iter()
        .copied()
        .flat_map(|(id, n)| top_n_by_group_stage(find(game, id).expect("checked in sources_ready"), n))
        .collect();
    field.push(ofc_champion.expect("checked above"));

    // A small or incomplete world can leave a confederation's continental
    // short of real qualifiers — stage whatever real field showed up rather
    // than block the tournament on a fixed 32, but still require enough for
    // a sane bracket.
    if field.len() < 8 {
        return;
    }

    let season = find(game, UEFA_ID).map(|c| c.season).unwrap_or(0);
    let start_date = game.clock.current_date + Duration::days(30);
    let config = GroupStageConfig {
        legs: 1,
        matchday_gap_days: 3,
        qualifiers_per_group: 2,
        knockout_round_gap_days: 4,
        knockout_matches_per_day: 2,
        ..GroupStageConfig::default()
    };
    let mut cup = generate_group_knockout_cup_with(
        "FIFA Club World Cup",
        season,
        &field,
        start_date,
        CompetitionType::InternationalClub,
        CompetitionScope::International,
        &config,
    );
    cup.id = COMPETITION_ID.to_string();
    cup.priority = 8_500;
    game.competitions.push(cup);
    if !game.active_competition_ids.is_empty()
        && !game.active_competition_ids.iter().any(|id| id == COMPETITION_ID)
    {
        game.active_competition_ids.push(COMPETITION_ID.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::{TimeZone, Utc};
    use domain::league::{Fixture, FixtureCompetition, FixtureStatus, GroupState, KnockoutRoundState, MatchResult};
    use domain::manager::Manager;

    fn manager() -> Manager {
        Manager::new("mgr".to_string(), "A".to_string(), "B".to_string(), "1980-01-01".to_string(), "England".to_string())
    }

    fn game_with(competitions: Vec<League>) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap());
        let mut game = Game::new(clock, manager(), vec![], vec![], vec![], vec![]);
        game.competitions = competitions;
        game
    }

    /// A `GroupAndKnockout` source with `n` groups of 4 (teams named
    /// `{prefix}{group}{rank}`, rank 1 finishing top of its group) and its
    /// knockout bracket already seeded (group stage done).
    fn finished_group_stage(id: &str, prefix: &str, groups: usize) -> League {
        let mut league = League::new(id.to_string(), id.to_string(), 2026, &[]);
        league.kind = CompetitionType::ContinentalClub;
        league.groups = (0..groups)
            .map(|g| GroupState {
                id: format!("{id}-group-{g}"),
                name: format!("Group {g}"),
                team_ids: (0..4).map(|r| format!("{prefix}-g{g}-r{r}")).collect(),
                standings: (0..4)
                    .map(|r| {
                        let mut entry = StandingEntry::new(format!("{prefix}-g{g}-r{r}"));
                        entry.points = (4 - r) as u32 * 3;
                        entry
                    })
                    .collect(),
            })
            .collect();
        // One completed fixture per group so nothing else depends on real play.
        league.fixtures.push(Fixture {
            id: format!("{id}-f0"),
            competition_id: id.to_string(),
            matchday: 1,
            date: "2026-01-01".to_string(),
            home_team_id: format!("{prefix}-g0-r0"),
            away_team_id: format!("{prefix}-g0-r1"),
            competition: FixtureCompetition::ContinentalClub,
            status: FixtureStatus::Completed,
            result: Some(MatchResult { home_goals: 1, away_goals: 0, ..Default::default() }),
        });
        league.knockout_rounds.push(KnockoutRoundState {
            id: format!("{id}-round-1"),
            name: "Round of 16".to_string(),
            fixture_ids: vec![],
            bye_team_ids: vec![],
            completed: false,
        });
        league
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
            result: Some(MatchResult { home_goals: 1, away_goals: 0, ..Default::default() }),
        });
        league
    }

    fn all_sources_ready() -> Vec<League> {
        vec![
            finished_group_stage(UEFA_ID, "uefa", 4),
            finished_group_stage(CONMEBOL_ID, "conmebol", 2),
            finished_group_stage(AFC_ID, "afc", 2),
            finished_group_stage(CAF_ID, "caf", 2),
            finished_group_stage(CONCACAF_ID, "concacaf", 2),
            crowned_champion(OFC_ID, "ofc-champ"),
        ]
    }

    #[test]
    fn drafts_the_32_team_field_once_every_source_is_ready() {
        let mut game = game_with(all_sources_ready());

        process_club_world_cup(&mut game);

        let cup = find(&game, COMPETITION_ID).expect("cup should be created");
        assert_eq!(cup.rules.format, domain::league::CompetitionFormat::GroupAndKnockout);
        let field_size: usize = cup.groups.iter().map(|g| g.team_ids.len()).sum();
        // 12 (UEFA) + 6 (CONMEBOL) + 4 (AFC) + 4 (CAF) + 5 (Concacaf incl. host) + 1 (OFC) = 32
        assert_eq!(field_size, 32);
        assert!(cup.participant_ids.contains(&"ofc-champ".to_string()));
        // UEFA's top group finisher (rank 0 in each group) must have been selected.
        assert!(cup.participant_ids.contains(&"uefa-g0-r0".to_string()));
        // UEFA's worst-ranked entrants (rank 3 of a 4th group) lose out to the 12-slot cap.
        assert!(!cup.participant_ids.contains(&"uefa-g3-r3".to_string()));
    }

    #[test]
    fn waits_for_every_confederation_before_drafting() {
        let mut sources = all_sources_ready();
        // AFC hasn't finished its group stage yet.
        sources[2] = League::new(AFC_ID.to_string(), AFC_ID.to_string(), 2026, &[]);
        let mut game = game_with(sources);

        process_club_world_cup(&mut game);

        assert!(find(&game, COMPETITION_ID).is_none());
    }

    #[test]
    fn does_not_redraft_while_the_same_cycle_is_still_in_progress() {
        let mut game = game_with(all_sources_ready());
        process_club_world_cup(&mut game);
        let first_field: Vec<String> = find(&game, COMPETITION_ID).unwrap().participant_ids.clone();

        process_club_world_cup(&mut game);
        process_club_world_cup(&mut game);

        assert_eq!(find(&game, COMPETITION_ID).unwrap().participant_ids, first_field);
    }
}
