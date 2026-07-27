//! Continental national-team cups — Eurocopa (UEFA) and Copa América
//! (CONMEBOL) — sharing one generic implementation instead of duplicating
//! `world_cup.rs`. Each is scoped to a single confederation, so neither needs
//! the multi-confederation berth/pot/inter-confederation-playoff machinery a
//! world tournament requires; both reuse the same group-and-knockout engine
//! (`group_stage.rs`) as the World Cup finals.
//!
//! Cadence: both land in the same year, two years after a World Cup year
//! (`year % 4 == 0`, since the World Cup itself is `year % 4 == 2`).
//!
//! Interactivity follows the Wave 0 retrofit in `national_team.rs`: every
//! fixture this module schedules is mirrored onto both participating
//! `NationalTeam.fixtures`, so the human manager's own nation plays its
//! matches live instead of being auto-simulated, exactly like the World Cup.

use chrono::{DateTime, Datelike, Utc};
use domain::league::{
    CompetitionFormat, CompetitionScope, CompetitionType, FixtureStatus, GroupState, League,
    MatchResult, StandingEntry,
};
use domain::message::{InboxMessage, MessageCategory, MessagePriority};
use domain::news::{NewsArticle, NewsCategory};
use domain::world_history::{
    CopaAmericaChampionRecord, CopaAmericaHostRecord, EuroChampionRecord, EuroHostRecord,
};
use rand::{Rng, RngExt};

use crate::game::Game;
use crate::group_stage::GroupStageConfig;
use crate::nations;

/// Which continental cup a [`ContinentalCupConfig`] instantiates — used to
/// dispatch champion/host recording to the right `WorldHistoryArchive` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinentalCupKind {
    Euro,
    CopaAmerica,
}

/// Shape of one continental cup: which confederation plays it, how big the
/// qualifying groups and the finals field are, and whether it borrows guest
/// nations from a neighbouring confederation (Copa América's CONCACAF
/// invitees).
pub struct ContinentalCupConfig {
    pub kind: ContinentalCupKind,
    /// e.g. "euro-" / "copa-america-" — every competition this module
    /// creates for this cup is id-prefixed with this, mirroring
    /// `world_cup.rs`'s `QUALIFYING_COMPETITION_PREFIX` pattern; it is how
    /// `is_continental_cup_competition` tells Euro's fixtures apart from
    /// Copa América's (and the World Cup's) sharing the same
    /// `CompetitionScope::Continental`.
    pub id_prefix: &'static str,
    pub name_key: &'static str,
    pub qualifying_name_key: &'static str,
    /// FIFA confederation code from `nations::confederation_of_region`.
    pub confederation: &'static str,
    /// Total nations in the finals field.
    pub finalist_count: usize,
    /// Whether this cup has its own qualifying campaign at all. `false`
    /// means every confederation member enters the finals directly (Copa
    /// América: only 10 CONMEBOL nations exist, too few to need one).
    pub qualifying: bool,
    /// Guest confederation invited to fill the finals field alongside the
    /// host confederation's own qualifiers/entrants (Copa América invites
    /// CONCACAF; Euro invites nobody).
    pub guest_confederation: Option<&'static str>,
    pub guest_count: usize,
    /// How many nations from each *qualifying* group advance directly to
    /// the finals field, plus how many additional best-placed finishers
    /// across all qualifying groups backfill the rest — deliberately
    /// separate from `finals.best_third_qualifiers` below, which governs a
    /// different extraction (the finals' own group stage seeding its
    /// knockout bracket), not this one (qualifying groups feeding the
    /// finals field). Unused when `qualifying` is `false`.
    pub qualifying_direct_per_group: usize,
    pub qualifying_best_remainder: usize,
    /// Finals group-and-knockout shape (group size is fixed at 4 by
    /// `group_stage.rs`; this controls qualifiers-per-group, best-thirds,
    /// and knockout pacing).
    pub finals: GroupStageConfig,
}

/// Nations per qualifying group; a single round-robin among this many fits
/// within a season's 5 international windows (`round_robin_matchdays` never
/// exceeds 5 for group sizes up to 6).
const QUALIFYING_GROUP_SIZE: usize = 6;
const KNOCKOUT_GAP_DAYS: u32 = 3;
const GROUP_MATCHDAY_GAP_DAYS: i64 = 2;

pub fn euro_config() -> ContinentalCupConfig {
    ContinentalCupConfig {
        kind: ContinentalCupKind::Euro,
        id_prefix: "euro-",
        name_key: "tournaments.competitions.euro",
        qualifying_name_key: "tournaments.competitions.euroQualifying",
        confederation: "uefa",
        finalist_count: 24,
        qualifying: true,
        guest_confederation: None,
        guest_count: 0,
        // ~54 UEFA nations / 6 per qualifying group = 9 groups; 2 direct
        // qualifiers each (18) + the 6 best third-placed finishers = 24,
        // matching `finalist_count`. Recompute if the nation catalog or
        // `QUALIFYING_GROUP_SIZE` changes.
        qualifying_direct_per_group: 2,
        qualifying_best_remainder: 6,
        finals: GroupStageConfig {
            legs: 1,
            matchday_gap_days: GROUP_MATCHDAY_GAP_DAYS,
            qualifiers_per_group: 2,
            // The real 2016+ Euro format: 6 groups of 4, top two plus the
            // four best third-placed finishers reach the round of 16.
            best_third_qualifiers: 4,
            knockout_round_gap_days: KNOCKOUT_GAP_DAYS,
            max_concurrent_matches_per_day: Some(4),
            knockout_matches_per_day: 4,
        },
    }
}

pub fn copa_america_config() -> ContinentalCupConfig {
    ContinentalCupConfig {
        kind: ContinentalCupKind::CopaAmerica,
        id_prefix: "copa-america-",
        name_key: "tournaments.competitions.copaAmerica",
        qualifying_name_key: "tournaments.competitions.copaAmericaQualifying",
        confederation: "conmebol",
        finalist_count: 16,
        qualifying: false,
        guest_confederation: Some("concacaf"),
        guest_count: 6,
        qualifying_direct_per_group: 0,
        qualifying_best_remainder: 0,
        finals: GroupStageConfig {
            legs: 1,
            matchday_gap_days: GROUP_MATCHDAY_GAP_DAYS,
            qualifiers_per_group: 2,
            best_third_qualifiers: 0,
            knockout_round_gap_days: KNOCKOUT_GAP_DAYS,
            max_concurrent_matches_per_day: Some(4),
            knockout_matches_per_day: 4,
        },
    }
}

/// Continental cups land two years after a World Cup year (`year % 4 == 2`),
/// so `year % 4 == 0`.
pub fn is_continental_cup_summer(year: i32) -> bool {
    year.rem_euclid(4) == 0
}

fn finals_id(config: &ContinentalCupConfig, year: i32) -> String {
    format!("{}{year}", config.id_prefix)
}

fn qualifying_id(config: &ContinentalCupConfig, year: i32) -> String {
    format!("{}qualifying-{year}", config.id_prefix)
}

pub fn is_continental_cup_competition(competition: &League, config: &ContinentalCupConfig) -> bool {
    competition.kind == CompetitionType::InternationalNation
        && competition.scope == CompetitionScope::Continental
        && competition.id.starts_with(config.id_prefix)
}

fn is_finals_competition(competition: &League, config: &ContinentalCupConfig, year: i32) -> bool {
    competition.id == finals_id(config, year)
}

fn is_qualifying_competition(competition: &League) -> bool {
    competition.rules.format == CompetitionFormat::LeagueTable
}

/// Retire this cup's one-shot competitions the same way
/// `end_of_season::regenerate_competitions_for_new_season` retires the World
/// Cup's: drop the finals outright once played (the champion is already
/// recorded in `world_history`, nothing else reads the finished bracket),
/// and drop a qualifying campaign once its season has passed too — but keep
/// one still in progress (its finals still ahead) across the rollover.
pub fn retire_finished_competitions(
    game: &mut Game,
    config: &ContinentalCupConfig,
    kickoff_year: u32,
) {
    game.competitions.retain(|competition| {
        if !is_continental_cup_competition(competition, config) {
            return true;
        }
        is_qualifying_competition(competition) && competition.season > kickoff_year
    });
}

/// Confederation member nation codes, filtered from every nation the game
/// knows about (`nations::all_nations`) rather than just the World Cup's
/// smaller curated `NATION_CATALOG` — a Euro qualifying campaign needs a
/// realistic ~54-nation UEFA pool to actually eliminate anyone, not the
/// ~26-nation subset the World Cup draws its field from.
fn confederation_nation_codes(confederation: &str) -> Vec<String> {
    nations::all_nations()
        .filter(|nation| nations::confederation_of_region(nation.region_id) == confederation)
        .map(|nation| nation.code.to_string())
        .collect()
}

fn national_team_id_of(code: &str) -> String {
    crate::world_cup::national_team_id(code)
}

/// The confirmed host nation code for this cup's `year`, if one has been
/// awarded — dispatches to the right `WorldHistoryArchive` field.
fn continental_cup_host_for_year(
    game: &Game,
    config: &ContinentalCupConfig,
    year: u32,
) -> Option<String> {
    match config.kind {
        ContinentalCupKind::Euro => game.world_history.euro_host(year).map(str::to_string),
        ContinentalCupKind::CopaAmerica => {
            game.world_history.copa_america_host(year).map(str::to_string)
        }
    }
}

/// Fires once, on the season's first international window (the same day
/// `national_team::international_window_dates` opens on), the season before
/// a cup with a qualifying phase (Euro) is due — kicking off its campaign.
/// A no-op for a cup with no qualifying phase (Copa América) or on any day
/// that isn't that exact window opener.
pub fn schedule_continental_cup_qualifying_if_due(
    game: &mut Game,
    today: DateTime<Utc>,
    config: &ContinentalCupConfig,
) -> bool {
    if !config.qualifying {
        return false;
    }
    let cup_year = today.year() + 1;
    if !is_continental_cup_summer(cup_year) {
        return false;
    }
    let windows = crate::national_team::international_window_dates(today);
    let today_str = today.format("%Y-%m-%d").to_string();
    if windows.first() != Some(&today_str) {
        return false;
    }
    if game
        .competitions
        .iter()
        .any(|competition| competition.id == qualifying_id(config, cup_year))
    {
        return false;
    }
    schedule_continental_cup_qualifying(game, config, cup_year, &windows);
    true
}

/// Fires on a continental cup's own kickoff day, for a cup with **no**
/// qualifying phase (Copa América): every confederation member (plus
/// guests) enters the finals directly. A cup with a qualifying phase (Euro)
/// never uses this path — its finals are scheduled by
/// `maybe_advance_qualifying_to_finals` instead, once its campaign finishes.
pub fn schedule_continental_cup_finals_if_due(
    game: &mut Game,
    kickoff: DateTime<Utc>,
    config: &ContinentalCupConfig,
) -> bool {
    if config.qualifying {
        return false;
    }
    let year = kickoff.year();
    if !is_continental_cup_summer(year) {
        return false;
    }
    if game
        .competitions
        .iter()
        .any(|competition| is_finals_competition(competition, config, year))
    {
        return false;
    }
    schedule_continental_cup_finals(game, config, year, kickoff, None);
    true
}

/// Build the qualifying competition: confederation members split into
/// single-leg round-robin groups of up to [`QUALIFYING_GROUP_SIZE`],
/// scheduled one matchday per window.
fn schedule_continental_cup_qualifying(
    game: &mut Game,
    config: &ContinentalCupConfig,
    year: i32,
    windows: &[String],
) {
    if windows.is_empty() {
        return;
    }
    let codes = confederation_nation_codes(config.confederation);
    if codes.len() < 4 {
        return;
    }
    crate::world_cup::prepare_national_squads(game, &codes);
    let ranked_codes = crate::world_cup::ranked_field(game, &codes);

    let competition_id = qualifying_id(config, year);
    let mut competition = League::new(
        competition_id.clone(),
        format!("{} Qualifying {year}", config.name_key),
        year as u32,
        &[],
    );
    competition.kind = CompetitionType::InternationalNation;
    competition.scope = CompetitionScope::Continental;
    competition.rules.format = CompetitionFormat::LeagueTable;
    competition.standings.clear();
    competition.priority = 8_500;
    competition.name_key = Some(config.qualifying_name_key.to_string());

    let base_date = crate::schedule::date_str_to_utc(&windows[0]).unwrap_or_else(Utc::now);
    let group_count = ranked_codes.len().div_ceil(QUALIFYING_GROUP_SIZE).max(1);
    let mut groups: Vec<Vec<String>> = vec![Vec::new(); group_count];
    // Snake-distribute by rank so no single group is stacked with every
    // strong nation.
    for (index, code) in ranked_codes.iter().enumerate() {
        let row = index / group_count;
        let column = index % group_count;
        let group = if row.is_multiple_of(2) { column } else { group_count - 1 - column };
        groups[group].push(national_team_id_of(code));
    }

    let mut participant_ids: Vec<String> = Vec::new();
    let mut all_fixtures: Vec<domain::league::Fixture> = Vec::new();
    for (group_index, team_ids) in groups.iter().enumerate() {
        if team_ids.len() < 2 {
            continue;
        }
        participant_ids.extend(team_ids.iter().cloned());
        let mut fixtures = crate::schedule::build_round_robin_fixtures_with(
            &competition_id,
            team_ids,
            base_date,
            domain::league::FixtureCompetition::InternationalNation,
            1,
            1,
        );
        // Round-robin matchdays for up to 6 teams never exceed the season's
        // 5 windows; place each matchday on its window date directly rather
        // than the generic day-gap spacing.
        for fixture in &mut fixtures {
            if let Some(date) = windows.get(fixture.matchday as usize - 1) {
                fixture.date = date.clone();
            }
        }
        all_fixtures.extend(fixtures);
        competition.groups.push(GroupState {
            id: format!("{competition_id}-group-{group_index}"),
            name: char::from(b'A' + (group_index % 26) as u8).to_string(),
            team_ids: team_ids.clone(),
            standings: team_ids.iter().map(|id| StandingEntry::new(id.clone())).collect(),
        });
    }
    if competition.groups.is_empty() {
        return;
    }

    competition.fixtures = all_fixtures;
    competition.participant_ids = participant_ids;
    let competition_id = competition.id.clone();
    game.competitions.push(competition);
    if !game.active_competition_ids.is_empty() {
        game.active_competition_ids.push(competition_id.clone());
    }
    crate::national_team::mirror_competition_fixtures_into_national_teams(game, &competition_id);
}

/// Build the finals: a group-and-knockout competition seeded from
/// `predetermined_field` (the qualifiers, plus any guests) or, for a cup
/// with no qualifying phase, every confederation member (plus guests).
fn schedule_continental_cup_finals(
    game: &mut Game,
    config: &ContinentalCupConfig,
    year: i32,
    kickoff: DateTime<Utc>,
    predetermined_field: Option<Vec<String>>,
) {
    let mut field = predetermined_field.unwrap_or_else(|| {
        crate::world_cup::ranked_field(game, &confederation_nation_codes(config.confederation))
    });

    if let Some(guest_confederation) = config.guest_confederation {
        let guest_codes = confederation_nation_codes(guest_confederation);
        crate::world_cup::prepare_national_squads(game, &guest_codes);
        let ranked_guests = crate::world_cup::ranked_field(game, &guest_codes);
        field.extend(ranked_guests.into_iter().take(config.guest_count));
    }

    // The host auto-qualifies: ensure it is in the field, displacing the
    // weakest entrant (by ranking) if the field is already full so the size
    // stays constant — mirrors `world_cup::schedule_world_cup_with_field`.
    if let Some(host_code) = continental_cup_host_for_year(game, config, year as u32)
        && !field.iter().any(|code| code == &host_code)
    {
        if field.len() >= config.finalist_count
            && let Some(weakest) = crate::world_cup::ranked_field(game, &field).pop()
            && let Some(position) = field.iter().position(|code| code == &weakest)
        {
            field.remove(position);
        }
        field.push(host_code);
    }

    field.truncate(config.finalist_count);
    if field.len() < 4 {
        return;
    }
    crate::world_cup::prepare_national_squads(game, &field);
    let ranked = crate::world_cup::ranked_field(game, &field);
    let team_ids: Vec<String> = ranked.iter().map(|code| national_team_id_of(code)).collect();

    let competition_id = finals_id(config, year);
    let mut cup = crate::group_stage::generate_group_knockout_cup_with(
        &format!("{} {year}", config.name_key),
        year as u32,
        &team_ids,
        kickoff,
        CompetitionType::InternationalNation,
        CompetitionScope::Continental,
        &config.finals,
    );
    cup.id = competition_id.clone();
    for (index, group) in cup.groups.iter_mut().enumerate() {
        group.id = format!("{competition_id}-group-{index}");
    }
    cup.priority = 9_800;
    cup.name_key = Some(config.name_key.to_string());
    game.competitions.push(cup);
    if !game.active_competition_ids.is_empty() {
        game.active_competition_ids.push(competition_id.clone());
    }
    crate::national_team::mirror_competition_fixtures_into_national_teams(game, &competition_id);
}

/// Once a qualifying campaign's every fixture is played, extract the
/// qualified field and kick off the finals — the qualifying→finals handoff
/// that has no World Cup equivalent to mirror (the World Cup's qualifying
/// and finals are scheduled independently, tied only by calendar year).
fn maybe_advance_qualifying_to_finals(
    game: &mut Game,
    competition_index: usize,
    config: &ContinentalCupConfig,
    today: &str,
) {
    let competition = &game.competitions[competition_index];
    if !is_qualifying_competition(competition) {
        return;
    }
    let Some(year) = competition
        .id
        .strip_prefix(&format!("{}qualifying-", config.id_prefix))
        .and_then(|year_str| year_str.parse::<i32>().ok())
    else {
        return;
    };
    if game
        .competitions
        .iter()
        .any(|c| is_finals_competition(c, config, year))
    {
        return; // Already advanced.
    }
    let all_played = competition
        .fixtures
        .iter()
        .all(|fixture| fixture.status == FixtureStatus::Completed);
    if !all_played || competition.fixtures.is_empty() {
        return;
    }

    let field_nation_ids = crate::group_stage::qualified_field_by_rank(
        &competition.groups,
        config.qualifying_direct_per_group,
        config.qualifying_best_remainder,
    );
    let field_codes: Vec<String> = field_nation_ids
        .iter()
        .map(|id| crate::world_cup::nation_code_of_national_team(id))
        .collect();

    let kickoff = crate::schedule::date_str_to_utc(today)
        .unwrap_or_else(Utc::now)
        + chrono::Duration::days(21);
    schedule_continental_cup_finals(game, config, year, kickoff, Some(field_codes));
}

/// Simulate every due fixture of this continental cup, exactly like
/// `world_cup::process_world_cup_fixtures_due`: the human manager's own
/// nation is skipped (it plays live instead — see the Wave 0 retrofit),
/// results feed `WorldHistoryArchive` ranking, groups/knockout advance, and
/// a decided champion is announced. Returns the number of fixtures
/// simulated.
pub fn process_continental_cup_fixtures_due(
    game: &mut Game,
    today: &str,
    rng: &mut impl Rng,
    config: &ContinentalCupConfig,
) -> usize {
    let skip_nation_id = game.manager.national_team_id.clone();
    process_continental_cup_fixtures_due_except(game, today, rng, config, skip_nation_id.as_deref())
}

fn process_continental_cup_fixtures_due_except(
    game: &mut Game,
    today: &str,
    rng: &mut impl Rng,
    config: &ContinentalCupConfig,
    skip_nation_id: Option<&str>,
) -> usize {
    let competition_indices: Vec<usize> = game
        .competitions
        .iter()
        .enumerate()
        .filter(|(_, competition)| is_continental_cup_competition(competition, config))
        .map(|(index, _)| index)
        .collect();

    let mut simulated = 0;
    for competition_index in competition_indices {
        let due: Vec<usize> = game.competitions[competition_index]
            .fixtures
            .iter()
            .enumerate()
            .filter(|(_, fixture)| {
                fixture.date == today
                    && fixture.status == FixtureStatus::Scheduled
                    && Some(fixture.home_team_id.as_str()) != skip_nation_id
                    && Some(fixture.away_team_id.as_str()) != skip_nation_id
            })
            .map(|(fixture_index, _)| fixture_index)
            .collect();

        for fixture_index in due {
            let (home_id, away_id, fixture_id) = {
                let fixture = &game.competitions[competition_index].fixtures[fixture_index];
                (fixture.home_team_id.clone(), fixture.away_team_id.clone(), fixture.id.clone())
            };
            let is_knockout = game.competitions[competition_index]
                .knockout_rounds
                .iter()
                .any(|round| round.fixture_ids.contains(&fixture_id));
            let (home_goals, away_goals, home_scorers, away_scorers, home_penalties, away_penalties) =
                if is_knockout {
                    crate::national_team::play_national_knockout_match(game, &home_id, &away_id, rng)
                } else {
                    let (home_goals, away_goals, home_scorers, away_scorers) =
                        crate::national_team::play_national_match(game, &home_id, &away_id, rng);
                    (home_goals, away_goals, home_scorers, away_scorers, None, None)
                };

            let competition = &mut game.competitions[competition_index];
            let fixture = &mut competition.fixtures[fixture_index];
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(MatchResult {
                home_goals,
                away_goals,
                home_scorers,
                away_scorers,
                report: None,
                home_penalties,
                away_penalties,
            });
            crate::group_stage::process_completed_fixture(competition, fixture_index);
            crate::schedule::advance_knockout_competition_round(competition);
            game.world_history.apply_national_result(
                &crate::world_cup::nation_code_of_national_team(&home_id),
                &crate::world_cup::nation_code_of_national_team(&away_id),
                home_goals,
                away_goals,
                home_penalties.is_some(),
            );
            let competition_id = game.competitions[competition_index].id.clone();
            crate::national_team::mirror_competition_fixtures_into_national_teams(game, &competition_id);
            simulated += 1;
        }

        maybe_advance_qualifying_to_finals(game, competition_index, config, today);
        announce_continental_champion_if_decided(game, competition_index, config, today, rng);
    }
    simulated
}

fn announce_continental_champion_if_decided(
    game: &mut Game,
    competition_index: usize,
    config: &ContinentalCupConfig,
    today: &str,
    rng: &mut impl Rng,
) {
    let competition = &game.competitions[competition_index];
    if competition.rules.format != CompetitionFormat::GroupAndKnockout {
        return;
    }
    let Some(champion_id) = crate::world_cup::world_cup_champion(competition) else {
        return;
    };
    let year = competition.season;
    let message_id = format!("{}champion_{year}", config.id_prefix);
    if game.messages.iter().any(|message| message.id == message_id) {
        return;
    }

    let (nation_name, nation_code) = game
        .national_teams
        .iter()
        .find(|team| team.id == champion_id)
        .map(|team| (team.name.clone(), team.football_nation.clone()))
        .unwrap_or((champion_id.clone(), String::new()));

    match config.kind {
        ContinentalCupKind::Euro => {
            game.world_history.record_euro_champion(EuroChampionRecord {
                year,
                nation_code: nation_code.clone(),
                nation_name: nation_name.clone(),
            });
        }
        ContinentalCupKind::CopaAmerica => {
            game.world_history.record_copa_america_champion(CopaAmericaChampionRecord {
                year,
                nation_code: nation_code.clone(),
                nation_name: nation_name.clone(),
            });
        }
    }

    if let Some(winner) = crate::national_team::tournament_top_scorer(game, competition) {
        let record = domain::world_history::TournamentTopScorerRecord { year, winner };
        match config.kind {
            ContinentalCupKind::Euro => game.world_history.record_euro_top_scorer(record),
            ContinentalCupKind::CopaAmerica => {
                game.world_history.record_copa_america_top_scorer(record)
            }
        }
    }

    let mut params = std::collections::HashMap::new();
    params.insert("nation".to_string(), nation_name.clone());
    params.insert("year".to_string(), year.to_string());
    let (subject_key, body_key, headline_key, news_body_key) = match config.kind {
        ContinentalCupKind::Euro => (
            "be.msg.euroChampion.subject",
            "be.msg.euroChampion.body",
            "be.news.euroChampion.headline",
            "be.news.euroChampion.body",
        ),
        ContinentalCupKind::CopaAmerica => (
            "be.msg.copaAmericaChampion.subject",
            "be.msg.copaAmericaChampion.body",
            "be.news.copaAmericaChampion.headline",
            "be.news.copaAmericaChampion.body",
        ),
    };

    let message = InboxMessage::new(
        message_id,
        String::new(),
        String::new(),
        String::new(),
        today.to_string(),
    )
    .with_category(MessageCategory::LeagueInfo)
    .with_priority(MessagePriority::High)
    .with_sender_role("")
    .with_i18n(subject_key, body_key, params.clone())
    .with_sender_i18n("be.sender.intlLiaison", "be.role.intlLiaison");
    game.messages.push(message);

    let news_id = format!("{}champion_news_{year}", config.id_prefix);
    if !game.news.iter().any(|article| article.id == news_id) {
        game.news.push(
            NewsArticle::new(
                news_id,
                String::new(),
                String::new(),
                String::new(),
                today.to_string(),
                NewsCategory::Editorial,
            )
            .with_i18n(headline_key, news_body_key, "be.source.footballHerald", params),
        );
    }

    award_next_continental_cup_host(game, config, year, today, rng);
}

/// After this cup's final is decided, award the next edition's host if one
/// isn't already known — mirrors `world_cup::award_next_world_cup_host`, but
/// the shortlist is confederation members only (Euro/Copa América are hosted
/// within their own confederation) and the recent-host exclusion window is
/// shorter (12 years / 3 editions instead of 24 / 6), since the candidate
/// pool is far smaller than the World Cup's worldwide field.
fn award_next_continental_cup_host(
    game: &mut Game,
    config: &ContinentalCupConfig,
    played_year: u32,
    today: &str,
    rng: &mut impl Rng,
) {
    let next_year = played_year + 4;
    if continental_cup_host_for_year(game, config, next_year).is_some() {
        return;
    }
    let mut recent: std::collections::HashSet<String> = std::collections::HashSet::new();
    for year in next_year.saturating_sub(12)..next_year {
        if let Some(code) = continental_cup_host_for_year(game, config, year) {
            recent.insert(code);
        }
    }
    let candidates: Vec<String> = confederation_nation_codes(config.confederation)
        .into_iter()
        .filter(|code| !recent.contains(code))
        .collect();
    let shortlist = crate::world_cup::ranked_field(game, &candidates);
    if shortlist.is_empty() {
        return;
    }
    let shortlist_len = shortlist.len().min(4);
    let chosen = shortlist[rng.random_range(0..shortlist_len)].clone();
    let nation_name = nations::nation_display_name(&chosen);

    match config.kind {
        ContinentalCupKind::Euro => game.world_history.record_euro_host(EuroHostRecord {
            year: next_year,
            nation_code: chosen.clone(),
            nation_name: nation_name.clone(),
        }),
        ContinentalCupKind::CopaAmerica => {
            game.world_history.record_copa_america_host(CopaAmericaHostRecord {
                year: next_year,
                nation_code: chosen.clone(),
                nation_name: nation_name.clone(),
            })
        }
    }

    let host_id = format!("{}host_{next_year}", config.id_prefix);
    if game.news.iter().any(|article| article.id == host_id) {
        return;
    }
    let mut params = std::collections::HashMap::new();
    params.insert("nation".to_string(), nation_name);
    params.insert("year".to_string(), next_year.to_string());
    let (headline_key, body_key) = match config.kind {
        ContinentalCupKind::Euro => (
            "be.news.euroHostChosen.headline",
            "be.news.euroHostChosen.body",
        ),
        ContinentalCupKind::CopaAmerica => (
            "be.news.copaAmericaHostChosen.headline",
            "be.news.copaAmericaHostChosen.body",
        ),
    };
    game.news.push(
        NewsArticle::new(
            host_id,
            String::new(),
            String::new(),
            String::new(),
            today.to_string(),
            NewsCategory::Editorial,
        )
        .with_i18n(headline_key, body_key, "be.source.footballHerald", params),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::TimeZone;
    use domain::manager::Manager;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn empty_game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap());
        let manager = Manager::new(
            "mgr".to_string(),
            "Alex".to_string(),
            "Boss".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        Game::new(clock, manager, vec![], vec![], vec![], vec![])
    }

    fn play_every_due_fixture(game: &mut Game, config: &ContinentalCupConfig, rng: &mut StdRng) {
        for _ in 0..500 {
            let next_date = game
                .competitions
                .iter()
                .filter(|c| is_continental_cup_competition(c, config))
                .flat_map(|c| c.fixtures.iter())
                .filter(|f| f.status == FixtureStatus::Scheduled)
                .map(|f| f.date.clone())
                .min();
            let Some(date) = next_date else {
                break;
            };
            process_continental_cup_fixtures_due(game, &date, rng, config);
        }
    }

    #[test]
    fn continental_cup_summers_land_two_years_after_a_world_cup() {
        assert!(is_continental_cup_summer(2028));
        assert!(!is_continental_cup_summer(2026), "that's a World Cup year");
        assert!(!is_continental_cup_summer(2027));
        assert!(!is_continental_cup_summer(2029));
    }

    #[test]
    fn copa_america_schedules_directly_and_plays_to_a_champion() {
        let mut game = empty_game();
        let config = copa_america_config();
        let kickoff = Utc.with_ymd_and_hms(2028, 6, 10, 0, 0, 0).unwrap();

        assert!(schedule_continental_cup_finals_if_due(&mut game, kickoff, &config));
        // Not due on a non-continental-cup year.
        let off_year = Utc.with_ymd_and_hms(2029, 6, 10, 0, 0, 0).unwrap();
        assert!(!schedule_continental_cup_finals_if_due(&mut game, off_year, &config));
        // Already scheduled: a second call the same year is a no-op.
        assert!(!schedule_continental_cup_finals_if_due(&mut game, kickoff, &config));

        let finals = game
            .competitions
            .iter()
            .find(|c| is_continental_cup_competition(c, &config))
            .unwrap();
        assert_eq!(finals.participant_ids.len(), 16, "10 CONMEBOL + 6 CONCACAF guests");

        let mut rng = StdRng::seed_from_u64(5);
        play_every_due_fixture(&mut game, &config, &mut rng);

        let finals = game
            .competitions
            .iter()
            .find(|c| is_continental_cup_competition(c, &config))
            .unwrap();
        assert!(finals.knockout_rounds.iter().all(|round| round.completed));
        assert_eq!(game.world_history.copa_america_champions.len(), 1);
        assert!(game.messages.iter().any(|m| m.id.starts_with("copa-america-champion_")));
        let top_scorer = game
            .world_history
            .copa_america_top_scorers
            .first()
            .expect("a top scorer is recorded once the tournament produces goals");
        assert!(top_scorer.winner.value > 0.0);
        assert!(top_scorer.winner.is_real);
    }

    #[test]
    fn copa_america_awards_next_host_and_auto_qualifies_it() {
        let mut game = empty_game();
        let config = copa_america_config();
        let mut rng = StdRng::seed_from_u64(21);

        schedule_continental_cup_finals_if_due(
            &mut game,
            Utc.with_ymd_and_hms(2028, 6, 10, 0, 0, 0).unwrap(),
            &config,
        );
        play_every_due_fixture(&mut game, &config, &mut rng);

        // The 2032 edition's host is awarded once 2028's champion is decided.
        let host = game
            .world_history
            .copa_america_hosts
            .iter()
            .find(|record| record.year == 2032)
            .expect("next host awarded after the final");
        let host_code = host.nation_code.clone();

        schedule_continental_cup_finals_if_due(
            &mut game,
            Utc.with_ymd_and_hms(2032, 6, 10, 0, 0, 0).unwrap(),
            &config,
        );
        let finals_2032 = game
            .competitions
            .iter()
            .find(|c| c.id == finals_id(&config, 2032))
            .expect("2032 finals scheduled");
        let host_team_id = national_team_id_of(&host_code);
        assert!(
            finals_2032.participant_ids.contains(&host_team_id),
            "the awarded host auto-qualifies into the field it wouldn't otherwise reach"
        );
    }

    #[test]
    fn retire_finished_competitions_drops_a_played_finals_but_keeps_an_in_progress_qualifying() {
        let mut game = empty_game();
        let config = copa_america_config();
        let mut rng = StdRng::seed_from_u64(3);

        schedule_continental_cup_finals_if_due(
            &mut game,
            Utc.with_ymd_and_hms(2028, 6, 10, 0, 0, 0).unwrap(),
            &config,
        );
        play_every_due_fixture(&mut game, &config, &mut rng);
        assert!(
            game.competitions.iter().any(|c| is_continental_cup_competition(c, &config)),
            "sanity: the played-out 2028 finals is still sitting in game.competitions"
        );

        // Rolling into the 2029 season should retire the finished 2028 finals.
        retire_finished_competitions(&mut game, &config, 2029);
        assert!(
            !game.competitions.iter().any(|c| is_continental_cup_competition(c, &config)),
            "a finished finals competition is retired once its season has passed"
        );

        // An in-progress Euro qualifying campaign (its finals still ahead)
        // must survive the same rollover.
        let euro = euro_config();
        let window_open = Utc.with_ymd_and_hms(2027, 9, 9, 0, 0, 0).unwrap();
        schedule_continental_cup_qualifying_if_due(&mut game, window_open, &euro);
        assert!(game.competitions.iter().any(|c| is_continental_cup_competition(c, &euro)));

        retire_finished_competitions(&mut game, &euro, 2027);
        assert!(
            game.competitions.iter().any(|c| is_continental_cup_competition(c, &euro)),
            "a qualifying campaign whose cup year is still ahead survives the rollover"
        );
    }

    #[test]
    fn euro_qualifying_advances_to_finals_and_crowns_a_champion() {
        let mut game = empty_game();
        let config = euro_config();
        // Sept 9 2027 opens the season that qualifies for the 2028 Euro.
        let window_open = Utc.with_ymd_and_hms(2027, 9, 9, 0, 0, 0).unwrap();

        assert!(schedule_continental_cup_qualifying_if_due(&mut game, window_open, &config));
        assert!(
            game.competitions
                .iter()
                .any(|c| c.id == qualifying_id(&config, 2028))
        );
        // A day that isn't the window opener is a no-op.
        let mut other_game = empty_game();
        assert!(!schedule_continental_cup_qualifying_if_due(
            &mut other_game,
            Utc.with_ymd_and_hms(2027, 9, 10, 0, 0, 0).unwrap(),
            &config,
        ));

        let mut rng = StdRng::seed_from_u64(9);
        play_every_due_fixture(&mut game, &config, &mut rng);

        let finals = game
            .competitions
            .iter()
            .find(|c| c.id == finals_id(&config, 2028))
            .expect("qualifying hands off to the finals once it finishes");
        assert_eq!(finals.participant_ids.len(), 24);
        assert!(finals.knockout_rounds.iter().all(|round| round.completed));
        assert_eq!(game.world_history.euro_champions.len(), 1);
        assert!(game.messages.iter().any(|m| m.id.starts_with("euro-champion_")));
        let top_scorer = game
            .world_history
            .euro_top_scorers
            .first()
            .expect("a top scorer is recorded once the tournament produces goals");
        assert!(top_scorer.winner.value > 0.0);
        assert!(top_scorer.winner.is_real);
    }

    #[test]
    fn user_national_team_fixture_is_skipped_by_auto_sim_until_synced_live() {
        let mut game = empty_game();
        let config = copa_america_config();
        let kickoff = Utc.with_ymd_and_hms(2028, 6, 10, 0, 0, 0).unwrap();
        schedule_continental_cup_finals_if_due(&mut game, kickoff, &config);

        let finals = game
            .competitions
            .iter()
            .find(|c| is_continental_cup_competition(c, &config))
            .unwrap();
        let user_nation_id = finals.participant_ids[0].clone();
        game.manager.national_team_id = Some(user_nation_id.clone());

        let mut rng = StdRng::seed_from_u64(13);
        let mut live_matches_synced = 0;
        for _ in 0..500 {
            let next_date = game
                .competitions
                .iter()
                .filter(|c| is_continental_cup_competition(c, &config))
                .flat_map(|c| c.fixtures.iter())
                .filter(|f| f.status == FixtureStatus::Scheduled)
                .map(|f| f.date.clone())
                .min();
            let Some(date) = next_date else {
                break;
            };
            process_continental_cup_fixtures_due(&mut game, &date, &mut rng, &config);

            let due_user_fixture_id = game
                .competitions
                .iter()
                .filter(|c| is_continental_cup_competition(c, &config))
                .flat_map(|c| c.fixtures.iter())
                .find(|f| {
                    f.date == date
                        && f.status == FixtureStatus::Scheduled
                        && (f.home_team_id == user_nation_id || f.away_team_id == user_nation_id)
                })
                .map(|f| f.id.clone());

            if let Some(fixture_id) = due_user_fixture_id {
                live_matches_synced += 1;
                let team_index = game
                    .national_teams
                    .iter()
                    .position(|n| n.id == user_nation_id)
                    .unwrap();
                let fixture_index = game.national_teams[team_index]
                    .fixtures
                    .iter()
                    .position(|f| f.id == fixture_id)
                    .unwrap();
                game.national_teams[team_index].fixtures[fixture_index].status =
                    FixtureStatus::Completed;
                game.national_teams[team_index].fixtures[fixture_index].result = Some(MatchResult {
                    home_goals: 1,
                    away_goals: 0,
                    home_scorers: vec![],
                    away_scorers: vec![],
                    report: None,
                    home_penalties: None,
                    away_penalties: None,
                });
                crate::national_team::sync_national_fixture_result(&mut game, &fixture_id);
            }
        }

        assert!(
            live_matches_synced >= 3,
            "the user's nation should have played its group-stage fixtures live"
        );
        let finals = game
            .competitions
            .iter()
            .find(|c| is_continental_cup_competition(c, &config))
            .unwrap();
        assert!(
            finals.knockout_rounds.iter().all(|round| round.completed),
            "the tournament still reaches a decided bracket when the user's fixtures are live-resolved"
        );
    }
}
