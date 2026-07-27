//! National-team scheduling and simulation.
//!
//! National teams contest FIFA-style friendlies during international windows;
//! results are derived from squad strength and the called-up players carry
//! fatigue, fitness, morale, and injury risk back to their clubs (full
//! carry-back over the shared [`Player`](domain::player::Player) records).
//!
//! Every national team is scoreline-only auto-sim EXCEPT the human manager's
//! own (`NationalTeam.manager_id == game.manager.id`), which the frontend
//! routes to a live-match session instead (see
//! `live_match_manager::create_national_team_live_match`); its result is
//! applied via `apply_live_match_report` rather than `play_national_match`.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Utc};
use domain::league::{Fixture, FixtureCompetition, FixtureStatus, GoalEvent, League, MatchResult};
use domain::national_team::NationalTeam;
use domain::player::Player;
use domain::world_history::HistoricalPlayerAwardWinner;
use rand::{Rng, RngExt};

use crate::game::Game;

/// Synthetic competition id used to tag national-team friendly fixtures.
pub const INTERNATIONAL_FRIENDLY_COMPETITION_ID: &str = "international-friendlies";

/// Number of players that feature (and therefore wear) per national-team match.
const MATCH_SQUAD_SIZE: usize = 11;

/// International break dates for a season. FIFA-style: autumn windows in
/// September, October and November, then spring windows in March and June of
/// the following calendar year. `season_start` is the club season's start
/// (around August), so all five windows fall within the season.
pub fn international_window_dates(season_start: DateTime<Utc>) -> Vec<String> {
    let start_year = season_start.year();
    let windows = [
        (start_year, 9, 9),
        (start_year, 10, 14),
        (start_year, 11, 18),
        (start_year + 1, 3, 24),
        (start_year + 1, 6, 9),
    ];
    windows
        .iter()
        .filter_map(|(year, month, day)| {
            chrono::NaiveDate::from_ymd_opt(*year, *month, *day)
                .map(|date| date.format("%Y-%m-%d").to_string())
        })
        .collect()
}

/// Consecutive days a single international window spans. When many national
/// matches share a window (e.g. World Cup qualifying, with every group playing
/// the same matchday), they are spread across this block instead of piling
/// onto the opening date.
pub const INTERNATIONAL_WINDOW_SPAN_DAYS: i64 = 5;

/// Every calendar date covered by the international windows, expanding each
/// window into its [`INTERNATIONAL_WINDOW_SPAN_DAYS`]-day block. National-team
/// match nights spread across this block, so club fixtures must keep clear of
/// the whole span — not just each window's opening date.
pub fn international_window_span_dates(window_dates: &[String]) -> Vec<String> {
    window_dates
        .iter()
        .filter_map(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
        .flat_map(|date| {
            (0..INTERNATIONAL_WINDOW_SPAN_DAYS).filter_map(move |offset| {
                date.checked_add_signed(chrono::Duration::days(offset))
                    .map(|day| day.format("%Y-%m-%d").to_string())
            })
        })
        .collect()
}

/// Schedule one friendly per international window for every national team that
/// can field a squad. Fixtures are stored on the **home** team only so each
/// match is simulated exactly once during day processing.
pub fn schedule_national_team_friendlies(
    national_teams: &mut [NationalTeam],
    window_dates: &[String],
    rng: &mut impl Rng,
) {
    let mut eligible: Vec<usize> = national_teams
        .iter()
        .enumerate()
        .filter(|(_, team)| !team.squad_player_ids.is_empty())
        .map(|(index, _)| index)
        .collect();
    if eligible.len() < 2 {
        return;
    }

    for (window_index, date) in window_dates.iter().enumerate() {
        shuffle(&mut eligible, rng);
        for pair in eligible.chunks(2) {
            let [home_idx, away_idx] = pair else {
                continue; // Odd team out sits this window.
            };
            let home_id = national_teams[*home_idx].id.clone();
            let away_id = national_teams[*away_idx].id.clone();
            let fixture = Fixture {
                id: format!("ntf-{window_index}-{home_id}-{away_id}"),
                competition_id: INTERNATIONAL_FRIENDLY_COMPETITION_ID.to_string(),
                matchday: window_index as u32 + 1,
                date: date.clone(),
                home_team_id: home_id,
                away_team_id: away_id,
                competition: FixtureCompetition::InternationalNation,
                status: FixtureStatus::Scheduled,
                result: None,
            };
            national_teams[*home_idx].fixtures.push(fixture);
        }
    }
}

/// Simulate every national-team fixture due on `today`, applying full carry-back
/// to the called-up club players. Returns the number of fixtures simulated.
pub fn process_national_team_fixtures_due(
    game: &mut Game,
    today: &str,
    rng: &mut impl Rng,
) -> usize {
    // The human manager's own national team (if any) plays its fixtures live
    // instead — the frontend detects that fixture and routes to a live-match
    // session before this ever runs, exactly like a club fixture. Skip it
    // here too so an app-restart re-run of process_day never auto-resolves a
    // match the user hasn't actually played yet.
    let skip_nation_id = game.manager.national_team_id.clone();
    process_national_team_fixtures_due_except(game, today, rng, skip_nation_id.as_deref())
}

fn process_national_team_fixtures_due_except(
    game: &mut Game,
    today: &str,
    rng: &mut impl Rng,
    skip_nation_id: Option<&str>,
) -> usize {
    let due: Vec<(usize, usize)> = game
        .national_teams
        .iter()
        .enumerate()
        .filter(|(_, team)| Some(team.id.as_str()) != skip_nation_id)
        .flat_map(|(team_index, team)| {
            team.fixtures
                .iter()
                .enumerate()
                .filter(|(_, fixture)| {
                    fixture.date == today && fixture.status == FixtureStatus::Scheduled
                })
                .map(move |(fixture_index, _)| (team_index, fixture_index))
        })
        .collect();

    let mut simulated = 0;
    for (team_index, fixture_index) in due {
        let (home_id, away_id) = {
            let fixture = &game.national_teams[team_index].fixtures[fixture_index];
            (fixture.home_team_id.clone(), fixture.away_team_id.clone())
        };

        let (home_goals, away_goals, home_scorers, away_scorers) =
            play_national_match(game, &home_id, &away_id, rng);

        let fixture = &mut game.national_teams[team_index].fixtures[fixture_index];
        fixture.status = FixtureStatus::Completed;
        fixture.result = Some(MatchResult {
            home_goals,
            away_goals,
            home_scorers,
            away_scorers,
            report: None,
            home_penalties: None,
            away_penalties: None,
        });
        game.world_history.apply_national_result(
            &crate::world_cup::nation_code_of_national_team(&home_id),
            &crate::world_cup::nation_code_of_national_team(&away_id),
            home_goals,
            away_goals,
            false,
        );
        simulated += 1;
    }
    simulated
}

/// Apply a completed **live-match** report to a national-team fixture the
/// human manager just played — the interactive counterpart of the auto-sim
/// path above. Marks the fixture, records world history, and carries
/// fatigue/injury/morale back to both squads' club players, same as
/// `process_national_team_fixtures_due`, just fed by the engine's real report
/// instead of a sampled scoreline.
pub fn apply_live_match_report(
    game: &mut Game,
    team_index: usize,
    fixture_index: usize,
    report: &engine::MatchReport,
    rng: &mut impl Rng,
) {
    let (home_id, away_id, fixture_id) = {
        let fixture = &game.national_teams[team_index].fixtures[fixture_index];
        (
            fixture.home_team_id.clone(),
            fixture.away_team_id.clone(),
            fixture.id.clone(),
        )
    };

    let home_scorers: Vec<GoalEvent> = report
        .goals
        .iter()
        .filter(|g| g.side == engine::Side::Home)
        .map(|g| GoalEvent {
            player_id: g.scorer_id.clone(),
            minute: g.minute,
        })
        .collect();
    let away_scorers: Vec<GoalEvent> = report
        .goals
        .iter()
        .filter(|g| g.side == engine::Side::Away)
        .map(|g| GoalEvent {
            player_id: g.scorer_id.clone(),
            minute: g.minute,
        })
        .collect();

    let fixture = &mut game.national_teams[team_index].fixtures[fixture_index];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult {
        home_goals: report.home_goals,
        away_goals: report.away_goals,
        home_scorers,
        away_scorers,
        report: None,
        home_penalties: report.home_penalties,
        away_penalties: report.away_penalties,
    });

    game.world_history.apply_national_result(
        &crate::world_cup::nation_code_of_national_team(&home_id),
        &crate::world_cup::nation_code_of_national_team(&away_id),
        report.home_goals,
        report.away_goals,
        false,
    );

    let home_squad = squad_ids_for(game, &home_id);
    let away_squad = squad_ids_for(game, &away_id);
    apply_carry_back(game, &home_squad, report.home_goals, report.away_goals, rng);
    apply_carry_back(game, &away_squad, report.away_goals, report.home_goals, rng);

    sync_national_fixture_result(game, &fixture_id);
}

/// Tally goals scored across every played fixture of a national-team
/// tournament (World Cup/Euro/Copa América) and return its top scorer —
/// called once the champion is decided, while the competition's fixtures
/// (with their `home_scorers`/`away_scorers`) are still present. Ties break
/// on `player_id` for determinism. `None` if nobody has scored yet (e.g. a
/// tournament that was somehow decided without a single goal).
pub fn tournament_top_scorer(
    game: &Game,
    competition: &League,
) -> Option<HistoricalPlayerAwardWinner> {
    let mut tally: HashMap<String, (u32, String)> = HashMap::new();
    for fixture in &competition.fixtures {
        let Some(result) = &fixture.result else {
            continue;
        };
        for goal in &result.home_scorers {
            let entry = tally
                .entry(goal.player_id.clone())
                .or_insert((0, fixture.home_team_id.clone()));
            entry.0 += 1;
            entry.1 = fixture.home_team_id.clone();
        }
        for goal in &result.away_scorers {
            let entry = tally
                .entry(goal.player_id.clone())
                .or_insert((0, fixture.away_team_id.clone()));
            entry.0 += 1;
            entry.1 = fixture.away_team_id.clone();
        }
    }

    let mut ranked: Vec<(String, u32, String)> = tally
        .into_iter()
        .map(|(player_id, (goals, team_id))| (player_id, goals, team_id))
        .collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    let (player_id, goals, team_id) = ranked.into_iter().next()?;
    if goals == 0 {
        return None;
    }

    let player_name = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .map(|player| player.full_name.clone())
        .unwrap_or_else(|| player_id.clone());
    let team_name = game
        .national_teams
        .iter()
        .find(|team| team.id == team_id)
        .map(|team| team.name.clone())
        .unwrap_or_else(|| team_id.clone());

    Some(HistoricalPlayerAwardWinner {
        player_id,
        player_name,
        team_id,
        team_name,
        value: f64::from(goals),
        is_real: true,
    })
}

/// After a national-team tournament's draw or a knockout advance adds
/// fixtures to its competition (World Cup, Euro, Copa América — anything
/// whose fixtures the user's own nation might need to play live), mirror
/// any fixture not yet present onto BOTH participating `NationalTeam.fixtures`
/// lists. Unlike a friendly (stored on the home team only — see
/// `schedule_national_team_friendlies`), a tournament fixture must be
/// findable regardless of which side the user's own nation was drawn on, so
/// `scheduled_user_national_fixture` (time_advancement.rs) can route it to a
/// live-match session instead of letting it fall through to auto-sim.
pub fn mirror_competition_fixtures_into_national_teams(game: &mut Game, competition_id: &str) {
    let Some(competition) = game.competitions.iter().find(|c| c.id == competition_id) else {
        return;
    };
    let mirrored_ids: std::collections::HashSet<String> = game
        .national_teams
        .iter()
        .flat_map(|nation| nation.fixtures.iter().map(|fixture| fixture.id.clone()))
        .collect();
    let new_fixtures: Vec<Fixture> = competition
        .fixtures
        .iter()
        .filter(|fixture| !mirrored_ids.contains(&fixture.id))
        .cloned()
        .collect();

    for fixture in new_fixtures {
        for nation_id in [fixture.home_team_id.as_str(), fixture.away_team_id.as_str()] {
            if let Some(nation) = game.national_teams.iter_mut().find(|n| n.id == nation_id) {
                nation.fixtures.push(fixture.clone());
            }
        }
    }
}

/// After a live-played national fixture is recorded on the user's own
/// `NationalTeam.fixtures` entry, propagate the same result to the other
/// participating nation's mirrored copy and — when this fixture belongs to a
/// real tournament rather than a friendly — to the competition's own
/// fixture, advancing its group table / knockout bracket exactly like the
/// auto-sim day-processing path would have. Champion announcement itself
/// isn't triggered here: the next `process_world_cup_fixtures_due` /
/// `process_continental_cup_fixtures_due` pass (already re-run right after a
/// live match via `finish_live_match_day`) checks for a decided champion
/// unconditionally every time, so it picks this up on its own.
pub fn sync_national_fixture_result(game: &mut Game, fixture_id: &str) {
    let Some(mirrored) = game.national_teams.iter().find_map(|nation| {
        nation
            .fixtures
            .iter()
            .find(|fixture| fixture.id == fixture_id)
            .cloned()
    }) else {
        return;
    };

    for nation_id in [mirrored.home_team_id.as_str(), mirrored.away_team_id.as_str()] {
        if let Some(nation) = game.national_teams.iter_mut().find(|n| n.id == nation_id)
            && let Some(fixture) = nation.fixtures.iter_mut().find(|f| f.id == fixture_id)
        {
            fixture.status = mirrored.status.clone();
            fixture.result = mirrored.result.clone();
        }
    }

    if mirrored.competition_id == INTERNATIONAL_FRIENDLY_COMPETITION_ID {
        return;
    }
    let Some(competition_index) = game
        .competitions
        .iter()
        .position(|competition| competition.id == mirrored.competition_id)
    else {
        return;
    };
    let Some(fixture_index) = game.competitions[competition_index]
        .fixtures
        .iter()
        .position(|fixture| fixture.id == fixture_id)
    else {
        return;
    };
    {
        let fixture = &mut game.competitions[competition_index].fixtures[fixture_index];
        fixture.status = mirrored.status.clone();
        fixture.result = mirrored.result.clone();
    }

    let competition = &mut game.competitions[competition_index];
    crate::group_stage::process_completed_fixture(competition, fixture_index);
    if crate::world_cup::is_world_cup_playoff(competition) {
        crate::world_cup::advance_world_cup_playoff(competition);
    } else {
        crate::schedule::advance_knockout_competition_round(competition);
    }

    mirror_competition_fixtures_into_national_teams(game, &mirrored.competition_id);
}

/// Play one national-team match between two squads: derive the scoreline from
/// squad strength and apply full carry-back (fatigue, fitness, injuries,
/// morale) to the involved club players.
pub fn play_national_match(
    game: &mut Game,
    home_national_team_id: &str,
    away_national_team_id: &str,
    rng: &mut impl Rng,
) -> (u8, u8, Vec<GoalEvent>, Vec<GoalEvent>) {
    let home_squad = squad_ids_for(game, home_national_team_id);
    let away_squad = squad_ids_for(game, away_national_team_id);
    let home_strength = squad_strength(&home_squad, &game.players);
    let away_strength = squad_strength(&away_squad, &game.players);
    let (home_goals, away_goals) = simulate_scoreline(home_strength, away_strength, rng);

    let home_scorers = simulate_goal_scorers(&home_squad, &game.players, home_goals, rng);
    let away_scorers = simulate_goal_scorers(&away_squad, &game.players, away_goals, rng);

    apply_carry_back(game, &home_squad, home_goals, away_goals, rng);
    apply_carry_back(game, &away_squad, away_goals, home_goals, rng);
    (home_goals, away_goals, home_scorers, away_scorers)
}

pub(crate) fn squad_ids_for(game: &Game, national_team_id: &str) -> Vec<String> {
    game.national_teams
        .iter()
        .find(|team| team.id == national_team_id)
        .map(|team| team.squad_player_ids.clone())
        .unwrap_or_default()
}

/// The best XI ids from a squad, strongest first.
fn match_day_xi(squad_player_ids: &[String], players: &[Player]) -> Vec<String> {
    let mut rated: Vec<(String, u8)> = squad_player_ids
        .iter()
        .filter_map(|pid| players.iter().find(|p| &p.id == pid).map(|p| (p.id.clone(), p.ovr)))
        .collect();
    rated.sort_by(|left, right| right.1.cmp(&left.1));
    rated
        .into_iter()
        .take(MATCH_SQUAD_SIZE)
        .map(|(id, _)| id)
        .collect()
}

/// Average OVR of a squad's best XI; used as match strength.
fn squad_strength(squad_player_ids: &[String], players: &[Player]) -> f64 {
    let xi = match_day_xi(squad_player_ids, players);
    if xi.is_empty() {
        return 50.0;
    }
    let total: u32 = xi
        .iter()
        .filter_map(|pid| players.iter().find(|p| &p.id == pid).map(|p| p.ovr as u32))
        .sum();
    total as f64 / xi.len() as f64
}

/// Derive a scoreline from the two sides' strengths. Shared with the tiered
/// (dormant-league) simulation, which resolves matches by scoreline only.
pub(crate) fn simulate_scoreline(
    home_strength: f64,
    away_strength: f64,
    rng: &mut impl Rng,
) -> (u8, u8) {
    let edge = (home_strength - away_strength) / 10.0;
    let home_xg = (1.3 + 0.25 * edge).clamp(0.2, 4.0);
    let away_xg = (1.1 - 0.25 * edge).clamp(0.2, 4.0);
    (sample_goals(home_xg, rng), sample_goals(away_xg, rng))
}

/// Extra-time scoreline for a knockout tie still level after 90 minutes: a
/// shorter, lower-scoring period derived from the same strengths.
pub(crate) fn simulate_extra_time(
    home_strength: f64,
    away_strength: f64,
    rng: &mut impl Rng,
) -> (u8, u8) {
    let edge = (home_strength - away_strength) / 10.0;
    // ~30 minutes at roughly a third of a full match's expected goals.
    let home_xg = (0.45 + 0.1 * edge).clamp(0.05, 1.5);
    let away_xg = (0.40 - 0.1 * edge).clamp(0.05, 1.5);
    (sample_goals(home_xg, rng), sample_goals(away_xg, rng))
}

/// A penalty shootout decided from squad strength: five kicks each, then sudden
/// death until one side leads after equal kicks. Returns `(home, away)` — never
/// a tie.
pub(crate) fn simulate_shootout(
    home_strength: f64,
    away_strength: f64,
    rng: &mut impl Rng,
) -> (u8, u8) {
    // Conversion rates nudged a little by the strength edge around a ~0.75 base.
    let edge = (home_strength - away_strength) / 100.0;
    let home_rate = (0.75 + edge).clamp(0.55, 0.92);
    let away_rate = (0.75 - edge).clamp(0.55, 0.92);
    let mut home = 0u8;
    let mut away = 0u8;
    for _ in 0..5 {
        if rng.random_range(0.0..1.0) < home_rate {
            home += 1;
        }
        if rng.random_range(0.0..1.0) < away_rate {
            away += 1;
        }
    }
    while home == away {
        if rng.random_range(0.0..1.0) < home_rate {
            home += 1;
        }
        if rng.random_range(0.0..1.0) < away_rate {
            away += 1;
        }
    }
    (home, away)
}

/// Play a national-team **knockout** match: regulation, then extra time if
/// level, then a penalty shootout if still level — so a winner always emerges.
/// Returns the (possibly extra-time) goals and scorers plus the shootout score
/// when one was needed. Applies the same carry-back as a normal match.
pub fn play_national_knockout_match(
    game: &mut Game,
    home_national_team_id: &str,
    away_national_team_id: &str,
    rng: &mut impl Rng,
) -> (u8, u8, Vec<GoalEvent>, Vec<GoalEvent>, Option<u8>, Option<u8>) {
    let home_squad = squad_ids_for(game, home_national_team_id);
    let away_squad = squad_ids_for(game, away_national_team_id);
    let home_strength = squad_strength(&home_squad, &game.players);
    let away_strength = squad_strength(&away_squad, &game.players);

    let (mut home_goals, mut away_goals) = simulate_scoreline(home_strength, away_strength, rng);
    if home_goals == away_goals {
        let (extra_home, extra_away) = simulate_extra_time(home_strength, away_strength, rng);
        home_goals = home_goals.saturating_add(extra_home);
        away_goals = away_goals.saturating_add(extra_away);
    }
    let (home_penalties, away_penalties) = if home_goals == away_goals {
        let (home, away) = simulate_shootout(home_strength, away_strength, rng);
        (Some(home), Some(away))
    } else {
        (None, None)
    };

    let home_scorers = simulate_goal_scorers(&home_squad, &game.players, home_goals, rng);
    let away_scorers = simulate_goal_scorers(&away_squad, &game.players, away_goals, rng);

    apply_carry_back(game, &home_squad, home_goals, away_goals, rng);
    apply_carry_back(game, &away_squad, away_goals, home_goals, rng);
    (
        home_goals,
        away_goals,
        home_scorers,
        away_scorers,
        home_penalties,
        away_penalties,
    )
}

/// Distribute `goal_count` goals among squad players, weighted by OVR.
/// Returns sorted `GoalEvent` entries (ascending minute).
pub fn simulate_goal_scorers(
    squad_player_ids: &[String],
    players: &[Player],
    goal_count: u8,
    rng: &mut impl Rng,
) -> Vec<GoalEvent> {
    if goal_count == 0 || squad_player_ids.is_empty() {
        return Vec::new();
    }
    let player_ovr: HashMap<&str, u8> =
        players.iter().map(|p| (p.id.as_str(), p.ovr)).collect();
    // Clamp OVR to at least 1 so zero-rated players still get a uniform chance
    // rather than being silently collapsed to candidates[0].
    let candidates: Vec<(&String, u8)> = squad_player_ids
        .iter()
        .filter_map(|pid| player_ovr.get(pid.as_str()).copied().map(|ovr| (pid, ovr.max(1))))
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let total_weight: u32 = candidates.iter().map(|(_, ovr)| *ovr as u32).sum();
    let mut scorers = Vec::with_capacity(goal_count as usize);
    for _ in 0..goal_count {
        let roll: u32 = rng.random_range(0..total_weight.max(1));
        let mut cumulative = 0u32;
        let scorer_id = candidates
            .iter()
            .find(|(_, ovr)| {
                cumulative += *ovr as u32;
                roll < cumulative
            })
            .map(|(pid, _)| (*pid).clone())
            .unwrap_or_else(|| candidates[0].0.clone());
        let minute = rng.random_range(1u8..=90);
        scorers.push(GoalEvent { player_id: scorer_id, minute });
    }
    scorers.sort_by_key(|g| g.minute);
    scorers
}

/// Sample a goal count from an expected-goals mean (Knuth's Poisson), capped.
fn sample_goals(mean: f64, rng: &mut impl Rng) -> u8 {
    let threshold = (-mean).exp();
    let mut goals = 0u8;
    let mut product = 1.0;
    loop {
        product *= rng.random_range(0.0..1.0);
        if product <= threshold || goals >= 9 {
            break;
        }
        goals += 1;
    }
    goals
}

/// Apply fatigue, fitness, injury risk, and a small morale nudge to a national
/// team's match-day side. `goals_for`/`goals_against` drive the morale change.
fn apply_carry_back(
    game: &mut Game,
    squad_player_ids: &[String],
    goals_for: u8,
    goals_against: u8,
    rng: &mut impl Rng,
) {
    let morale_delta: i16 = match goals_for.cmp(&goals_against) {
        std::cmp::Ordering::Greater => 2,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Less => -1,
    };

    let xi = match_day_xi(squad_player_ids, &game.players);
    for pid in xi {
        if let Some(player) = game.players.iter_mut().find(|p| p.id == pid) {
            crate::player_wear::apply_match_wear(player, 90, rng);
            crate::player_wear::roll_match_injury(player, rng);
            if morale_delta != 0 {
                player.morale = (player.morale as i16 + morale_delta).clamp(10, 100) as u8;
            }
        }
    }
}

fn shuffle(items: &mut [usize], rng: &mut impl Rng) {
    for i in (1..items.len()).rev() {
        let j = rng.random_range(0..=i);
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::TimeZone;
    use domain::manager::Manager;
    use domain::player::{Player, PlayerAttributes, Position};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn penalty_shootout_always_produces_a_winner() {
        for seed in 0..50u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let (home, away) = simulate_shootout(75.0, 75.0, &mut rng);
            assert_ne!(home, away, "a shootout must not end level (seed {seed})");
        }
    }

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

    fn make_player(id: &str, ovr: u8) -> Player {
        let mut player = Player::new(
            id.to_string(),
            format!("{id} name"),
            format!("{id} fullname"),
            "2000-01-01".to_string(),
            "ENG".to_string(),
            Position::Midfielder,
            attrs(),
        );
        player.ovr = ovr;
        player.condition = 100;
        player.fitness = 80;
        player
    }

    fn make_national_team(id: &str, nation: &str, squad: &[&str]) -> NationalTeam {
        let mut team = NationalTeam::new(
            id.to_string(),
            format!("{nation} National Team"),
            nation.to_string(),
            None,
        );
        team.squad_player_ids = squad.iter().map(|s| s.to_string()).collect();
        team
    }

    fn empty_game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 9, 9, 12, 0, 0).unwrap());
        let manager = Manager::new(
            "mgr".to_string(),
            "Alex".to_string(),
            "Boss".to_string(),
            "1980-01-01".to_string(),
            "ENG".to_string(),
        );
        Game::new(clock, manager, vec![], vec![], vec![], vec![])
    }

    #[test]
    fn international_window_dates_are_five_in_season_order() {
        let season_start = Utc.with_ymd_and_hms(2026, 8, 1, 0, 0, 0).unwrap();
        let dates = international_window_dates(season_start);

        assert_eq!(dates.len(), 5);
        assert_eq!(
            dates,
            vec![
                "2026-09-09".to_string(),
                "2026-10-14".to_string(),
                "2026-11-18".to_string(),
                "2027-03-24".to_string(),
                "2027-06-09".to_string(),
            ]
        );
        let mut sorted = dates.clone();
        sorted.sort();
        assert_eq!(dates, sorted, "windows should already be chronological");
    }

    #[test]
    fn schedule_assigns_one_friendly_per_team_per_window() {
        let mut teams = vec![
            make_national_team("nt-eng", "ENG", &["p1"]),
            make_national_team("nt-bra", "BRA", &["p2"]),
            make_national_team("nt-fra", "FRA", &["p3"]),
            make_national_team("nt-ger", "GER", &["p4"]),
        ];
        let windows = vec!["2026-09-09".to_string(), "2026-10-14".to_string()];
        let mut rng = StdRng::seed_from_u64(7);

        schedule_national_team_friendlies(&mut teams, &windows, &mut rng);

        let all_fixtures: Vec<&Fixture> = teams.iter().flat_map(|t| t.fixtures.iter()).collect();
        // 4 teams -> 2 fixtures per window, 2 windows -> 4 fixtures total.
        assert_eq!(all_fixtures.len(), 4);
        for window in &windows {
            let in_window: Vec<&&Fixture> =
                all_fixtures.iter().filter(|f| &f.date == window).collect();
            assert_eq!(in_window.len(), 2);
            let mut participants: Vec<&str> = in_window
                .iter()
                .flat_map(|f| [f.home_team_id.as_str(), f.away_team_id.as_str()])
                .collect();
            participants.sort();
            participants.dedup();
            assert_eq!(participants.len(), 4, "every team plays once per window");
        }
        assert!(all_fixtures.iter().all(|f| {
            f.competition == FixtureCompetition::InternationalNation
                && f.status == FixtureStatus::Scheduled
        }));
    }

    #[test]
    fn schedule_skips_teams_without_a_squad() {
        let mut teams = vec![
            make_national_team("nt-eng", "ENG", &["p1"]),
            make_national_team("nt-bra", "BRA", &[]),
        ];
        let windows = vec!["2026-09-09".to_string()];
        let mut rng = StdRng::seed_from_u64(1);

        schedule_national_team_friendlies(&mut teams, &windows, &mut rng);

        assert!(teams.iter().all(|t| t.fixtures.is_empty()));
    }

    #[test]
    fn process_due_fixtures_completes_match_and_carries_fatigue_back() {
        let mut game = empty_game();
        game.players = vec![
            make_player("p1", 80),
            make_player("p2", 60),
        ];
        let mut home = make_national_team("nt-eng", "ENG", &["p1"]);
        home.fixtures.push(Fixture {
            id: "ntf-0".to_string(),
            competition_id: INTERNATIONAL_FRIENDLY_COMPETITION_ID.to_string(),
            matchday: 1,
            date: "2026-09-09".to_string(),
            home_team_id: "nt-eng".to_string(),
            away_team_id: "nt-bra".to_string(),
            competition: FixtureCompetition::InternationalNation,
            status: FixtureStatus::Scheduled,
            result: None,
        });
        let away = make_national_team("nt-bra", "BRA", &["p2"]);
        game.national_teams = vec![home, away];

        let mut rng = StdRng::seed_from_u64(42);
        let simulated = process_national_team_fixtures_due(&mut game, "2026-09-09", &mut rng);

        assert_eq!(simulated, 1);
        let fixture = &game.national_teams[0].fixtures[0];
        assert_eq!(fixture.status, FixtureStatus::Completed);
        assert!(fixture.result.is_some());
        // Both called-up players carried fatigue back to their clubs.
        assert!(game.players.iter().all(|p| p.condition < 100));
    }

    #[test]
    fn process_ignores_fixtures_on_other_days() {
        let mut game = empty_game();
        game.players = vec![make_player("p1", 80), make_player("p2", 70)];
        let mut home = make_national_team("nt-eng", "ENG", &["p1"]);
        home.fixtures.push(Fixture {
            id: "ntf-0".to_string(),
            competition_id: INTERNATIONAL_FRIENDLY_COMPETITION_ID.to_string(),
            matchday: 1,
            date: "2026-10-14".to_string(),
            home_team_id: "nt-eng".to_string(),
            away_team_id: "nt-bra".to_string(),
            competition: FixtureCompetition::InternationalNation,
            status: FixtureStatus::Scheduled,
            result: None,
        });
        game.national_teams = vec![home, make_national_team("nt-bra", "BRA", &["p2"])];

        let mut rng = StdRng::seed_from_u64(3);
        let simulated = process_national_team_fixtures_due(&mut game, "2026-09-09", &mut rng);

        assert_eq!(simulated, 0);
        assert_eq!(
            game.national_teams[0].fixtures[0].status,
            FixtureStatus::Scheduled
        );
        assert!(game.players.iter().all(|p| p.condition == 100));
    }

    #[test]
    fn stronger_team_outscores_weaker_over_many_friendlies() {
        let mut rng = StdRng::seed_from_u64(99);
        let mut home_total = 0u32;
        let mut away_total = 0u32;
        for _ in 0..400 {
            let (home, away) = simulate_scoreline(85.0, 60.0, &mut rng);
            home_total += home as u32;
            away_total += away as u32;
        }
        assert!(
            home_total > away_total,
            "a much stronger home side should outscore the weaker one (home {home_total} vs away {away_total})"
        );
    }

    fn make_tournament_competition(id: &str, fixtures: Vec<Fixture>) -> domain::league::League {
        let mut competition = domain::league::League::new(
            id.to_string(),
            "Test Cup".to_string(),
            2026,
            &["nt-eng".to_string(), "nt-bra".to_string(), "nt-fra".to_string(), "nt-ger".to_string()],
        );
        competition.kind = domain::league::CompetitionType::InternationalNation;
        competition.scope = domain::league::CompetitionScope::International;
        competition.rules.format = domain::league::CompetitionFormat::GroupAndKnockout;
        competition.groups.push(domain::league::GroupState {
            id: format!("{id}-group-A"),
            name: "A".to_string(),
            team_ids: vec!["nt-eng".to_string(), "nt-bra".to_string(), "nt-fra".to_string(), "nt-ger".to_string()],
            standings: vec![
                domain::league::StandingEntry::new("nt-eng".to_string()),
                domain::league::StandingEntry::new("nt-bra".to_string()),
                domain::league::StandingEntry::new("nt-fra".to_string()),
                domain::league::StandingEntry::new("nt-ger".to_string()),
            ],
        });
        competition.fixtures = fixtures;
        competition
    }

    fn make_tournament_fixture(id: &str, competition_id: &str, home: &str, away: &str, date: &str) -> Fixture {
        Fixture {
            id: id.to_string(),
            competition_id: competition_id.to_string(),
            matchday: 1,
            date: date.to_string(),
            home_team_id: home.to_string(),
            away_team_id: away.to_string(),
            competition: FixtureCompetition::InternationalNation,
            status: FixtureStatus::Scheduled,
            result: None,
        }
    }

    #[test]
    fn mirror_pushes_fixture_onto_both_participating_nations() {
        let mut game = empty_game();
        game.national_teams = vec![
            make_national_team("nt-eng", "ENG", &["p1"]),
            make_national_team("nt-bra", "BRA", &["p2"]),
        ];
        let fixture = make_tournament_fixture("wc-f1", "cup-1", "nt-eng", "nt-bra", "2026-06-10");
        game.competitions.push(make_tournament_competition("cup-1", vec![fixture]));

        mirror_competition_fixtures_into_national_teams(&mut game, "cup-1");

        assert_eq!(game.national_teams[0].fixtures.len(), 1, "home nation gets a copy");
        assert_eq!(game.national_teams[1].fixtures.len(), 1, "away nation gets a copy too");
        assert_eq!(game.national_teams[0].fixtures[0].id, "wc-f1");
        assert_eq!(game.national_teams[1].fixtures[0].id, "wc-f1");
    }

    #[test]
    fn mirror_is_idempotent_and_only_copies_new_fixtures() {
        let mut game = empty_game();
        game.national_teams = vec![
            make_national_team("nt-eng", "ENG", &["p1"]),
            make_national_team("nt-bra", "BRA", &["p2"]),
        ];
        let fixture = make_tournament_fixture("wc-f1", "cup-1", "nt-eng", "nt-bra", "2026-06-10");
        game.competitions.push(make_tournament_competition("cup-1", vec![fixture]));

        mirror_competition_fixtures_into_national_teams(&mut game, "cup-1");
        mirror_competition_fixtures_into_national_teams(&mut game, "cup-1");

        assert_eq!(game.national_teams[0].fixtures.len(), 1, "no duplicate on a second call");
    }

    #[test]
    fn sync_propagates_result_to_the_other_nation_and_the_competition_fixture() {
        let mut game = empty_game();
        game.national_teams = vec![
            make_national_team("nt-eng", "ENG", &["p1"]),
            make_national_team("nt-bra", "BRA", &["p2"]),
        ];
        let fixture = make_tournament_fixture("wc-f1", "cup-1", "nt-eng", "nt-bra", "2026-06-10");
        game.competitions.push(make_tournament_competition("cup-1", vec![fixture]));
        mirror_competition_fixtures_into_national_teams(&mut game, "cup-1");

        // The user plays it live: only the home nation's mirrored copy is
        // updated directly, exactly like `apply_live_match_report` does.
        let result = MatchResult {
            home_goals: 2,
            away_goals: 1,
            home_scorers: vec![],
            away_scorers: vec![],
            report: None,
            home_penalties: None,
            away_penalties: None,
        };
        game.national_teams[0].fixtures[0].status = FixtureStatus::Completed;
        game.national_teams[0].fixtures[0].result = Some(result.clone());

        sync_national_fixture_result(&mut game, "wc-f1");

        assert_eq!(
            game.national_teams[1].fixtures[0].status,
            FixtureStatus::Completed,
            "the other nation's mirrored copy picks up the result too"
        );
        assert_eq!(
            game.national_teams[1].fixtures[0].result.as_ref().map(|r| r.home_goals),
            Some(2)
        );

        let competition = &game.competitions[0];
        let competition_fixture = competition.fixtures.iter().find(|f| f.id == "wc-f1").unwrap();
        assert_eq!(competition_fixture.status, FixtureStatus::Completed);
        assert_eq!(competition_fixture.result.as_ref().unwrap().home_goals, 2);
        // Group table processed for the winner.
        let group = &competition.groups[0];
        let eng_standing = group.standings.iter().find(|s| s.team_id == "nt-eng").unwrap();
        assert_eq!(eng_standing.points, 3, "the group table advanced from the synced result");
    }

    #[test]
    fn sync_ignores_a_friendly_fixture_id_it_does_not_recognise() {
        let mut game = empty_game();
        game.national_teams = vec![make_national_team("nt-eng", "ENG", &["p1"])];
        // No fixture with this id exists anywhere — must be a no-op, not a panic.
        sync_national_fixture_result(&mut game, "does-not-exist");
        assert!(game.national_teams[0].fixtures.is_empty());
    }

    #[test]
    fn tournament_top_scorer_tallies_goals_across_every_played_fixture() {
        let mut game = empty_game();
        game.players = vec![make_player("striker-1", 80), make_player("striker-2", 75)];
        game.national_teams = vec![
            make_national_team("nt-eng", "ENG", &["striker-1"]),
            make_national_team("nt-bra", "BRA", &["striker-2"]),
        ];

        let mut fixture_a = make_tournament_fixture("f1", "cup-1", "nt-eng", "nt-bra", "2026-06-10");
        fixture_a.status = FixtureStatus::Completed;
        fixture_a.result = Some(MatchResult {
            home_goals: 2,
            away_goals: 1,
            home_scorers: vec![
                GoalEvent { player_id: "striker-1".to_string(), minute: 10 },
                GoalEvent { player_id: "striker-1".to_string(), minute: 55 },
            ],
            away_scorers: vec![GoalEvent { player_id: "striker-2".to_string(), minute: 40 }],
            report: None,
            home_penalties: None,
            away_penalties: None,
        });
        let mut fixture_b = make_tournament_fixture("f2", "cup-1", "nt-bra", "nt-eng", "2026-06-14");
        fixture_b.status = FixtureStatus::Completed;
        fixture_b.result = Some(MatchResult {
            home_goals: 1,
            away_goals: 1,
            home_scorers: vec![GoalEvent { player_id: "striker-2".to_string(), minute: 20 }],
            away_scorers: vec![GoalEvent { player_id: "striker-1".to_string(), minute: 70 }],
            report: None,
            home_penalties: None,
            away_penalties: None,
        });
        let competition = make_tournament_competition("cup-1", vec![fixture_a, fixture_b]);

        let winner = tournament_top_scorer(&game, &competition).expect("someone scored");

        assert_eq!(winner.player_id, "striker-1");
        assert_eq!(winner.value, 3.0, "3 goals across both fixtures beats striker-2's 2");
        assert_eq!(winner.team_id, "nt-eng");
        assert!(winner.is_real);
    }

    #[test]
    fn tournament_top_scorer_is_none_when_nobody_scored() {
        let game = empty_game();
        let mut fixture = make_tournament_fixture("f1", "cup-1", "nt-eng", "nt-bra", "2026-06-10");
        fixture.status = FixtureStatus::Completed;
        fixture.result = Some(MatchResult {
            home_goals: 0,
            away_goals: 0,
            home_scorers: vec![],
            away_scorers: vec![],
            report: None,
            home_penalties: None,
            away_penalties: None,
        });
        let competition = make_tournament_competition("cup-1", vec![fixture]);

        assert!(tournament_top_scorer(&game, &competition).is_none());
    }
}
