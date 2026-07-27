import type {
  CareerEntry,
  CompletedTransferData,
  CopaAmericaChampionData,
  EuroChampionData,
  GameStateData,
  HistoricalPlayerAwardWinnerData,
  ManagerData,
  PlayerData,
  TeamData,
  TeamSeasonRecord,
  TournamentTopScorerData,
  WorldCupChampionData,
} from "../../store/gameStore";

export interface HallOfFameLegend {
  player: PlayerData;
  appearances: number;
  goals: number;
  assists: number;
  titles: number;
  lastClubName: string | null;
  finalSeason: number | null;
}

export interface PastChampionEntry {
  season: number;
  team: TeamData;
  record: TeamSeasonRecord;
}

/** Top-flight domestic leagues only (`priority === 9`, the same tier the
 * game already treats as "the leagues that matter" for default active
 * scope) — the Hall of Fame's club records should read like a real
 * football almanac of the ~20 leagues the player actually follows, not an
 * undifferentiated mix with every lower-division and single-country cup
 * competition in a 150+-competition world. */
function mainLeagueNames(gameState: GameStateData): Set<string> {
  return new Set(
    (gameState.competitions ?? [])
      .filter((competition) => competition.priority === 9)
      .map((competition) => competition.name),
  );
}

function championSeasonsByTeam(gameState: GameStateData): Map<string, Set<number>> {
  const champions = new Map<string, Set<number>>();

  for (const team of gameState.teams) {
    const seasons = new Set<number>();

    for (const record of team.history) {
      if (record.league_position === 1 && record.is_real) {
        seasons.add(record.season);
      }
    }

    if (seasons.size > 0) {
      champions.set(team.id, seasons);
    }
  }

  return champions;
}

export function deriveHallOfFameLegends(
  gameState: GameStateData,
): HallOfFameLegend[] {
  const championSeasons = championSeasonsByTeam(gameState);

  return gameState.players
    .filter((player) => player.retired && realCareer(player).length > 0)
    .map((player) => {
      const career = realCareer(player);
      const appearances = career.reduce(
        (total, entry) => total + entry.appearances,
        0,
      );
      const goals = career.reduce((total, entry) => total + entry.goals, 0);
      const assists = career.reduce(
        (total, entry) => total + entry.assists,
        0,
      );
      const lastEntry = [...career].sort(
        (left, right) => right.season - left.season,
      )[0] ?? null;
      const titles = career.reduce((count, entry) => {
        return count + (championSeasons.get(entry.team_id)?.has(entry.season) ? 1 : 0);
      }, 0);

      return {
        player,
        appearances,
        goals,
        assists,
        titles,
        lastClubName: lastEntry?.team_name ?? null,
        finalSeason: lastEntry?.season ?? null,
      };
    })
    .sort((left, right) => {
      return right.titles - left.titles
        || right.appearances - left.appearances
        || right.goals - left.goals
        || left.player.full_name.localeCompare(right.player.full_name);
    });
}

/** The most recent real champion of each main league — one card per league
 * ("who's on top today"), not every title-winning season of every team in
 * every competition in the world. The full history behind each one still
 * exists — see `deriveMostTitledClubs`/`deriveBestCampaigns`/etc. for the
 * "which club has won the most" angle. */
export function derivePastChampions(gameState: GameStateData): PastChampionEntry[] {
  const mainLeagues = mainLeagueNames(gameState);
  const latestByCompetition = new Map<string, PastChampionEntry>();

  for (const team of gameState.teams) {
    for (const record of team.history) {
      if (
        record.league_position !== 1
        || !record.is_real
        || !record.competition_name
        || !mainLeagues.has(record.competition_name)
      ) {
        continue;
      }
      const current = latestByCompetition.get(record.competition_name);
      if (!current || record.season > current.record.season) {
        latestByCompetition.set(record.competition_name, { season: record.season, team, record });
      }
    }
  }

  return [...latestByCompetition.values()].sort((left, right) => {
    return right.season - left.season
      || (left.record.competition_name ?? "").localeCompare(right.record.competition_name ?? "");
  });
}

export interface PastTopScorerEntry {
  season: number;
  winner: HistoricalPlayerAwardWinnerData;
}

/** Real Golden Boot winners only — the award has no real data source for
 * seasons the winner didn't actually play out (rating, clean sheets), so
 * only goal/assist/appearance-backed categories can ever be real here. */
export function deriveHistoricalTopScorers(gameState: GameStateData): PastTopScorerEntry[] {
  return (gameState.world_history?.season_awards ?? [])
    .filter((record) => record.golden_boot?.is_real)
    .map((record) => ({ season: record.season, winner: record.golden_boot! }))
    .sort((left, right) => right.season - left.season || right.winner.value - left.winner.value);
}

// ---------------------------------------------------------------------------
// Clube — recordes reais derivados de team.history (só is_real: true)
// ---------------------------------------------------------------------------

export interface ClubTitleCount {
  team: TeamData;
  competitionName: string;
  titles: number;
  seasons: number[];
}

/** Real title seasons (`is_real`) in a main league, grouped by (team,
 * competition) — the building block every "club record" below reads from. */
function realTitleSeasons(
  gameState: GameStateData,
): { team: TeamData; record: TeamSeasonRecord; competitionName: string }[] {
  const mainLeagues = mainLeagueNames(gameState);
  return gameState.teams.flatMap((team) =>
    team.history
      .filter(
        (record) =>
          record.is_real
          && record.league_position === 1
          && record.competition_name
          && mainLeagues.has(record.competition_name),
      )
      .map((record) => ({ team, record, competitionName: record.competition_name! })),
  );
}

/** Most titles won, grouped by competition — "maior campeão do Brasileirão",
 * "maior campeão da Copa do Brasil", etc., instead of one undifferentiated
 * list mixing every league in the world together. */
export function deriveMostTitledClubs(gameState: GameStateData): ClubTitleCount[] {
  const byKey = new Map<string, ClubTitleCount>();

  for (const { team, record, competitionName } of realTitleSeasons(gameState)) {
    const key = `${team.id}::${competitionName}`;
    const existing = byKey.get(key);
    if (existing) {
      existing.titles += 1;
      existing.seasons.push(record.season);
    } else {
      byKey.set(key, { team, competitionName, titles: 1, seasons: [record.season] });
    }
  }

  return [...byKey.values()].sort((left, right) => {
    return right.titles - left.titles
      || left.competitionName.localeCompare(right.competitionName)
      || left.team.name.localeCompare(right.team.name);
  });
}

export interface BestCampaignEntry {
  team: TeamData;
  record: TeamSeasonRecord;
  competitionName: string;
  points: number;
}

/** Best-ever title-winning campaign, by points — one entry per competition,
 * so "melhor campanha do Brasileirão" and "melhor campanha da Copa do
 * Mundo" don't get crowded out by whichever competition happened to have
 * the highest-scoring table. */
export function deriveBestCampaigns(gameState: GameStateData): BestCampaignEntry[] {
  const byCompetition = new Map<string, BestCampaignEntry>();

  for (const { team, record, competitionName } of realTitleSeasons(gameState)) {
    const points = record.won * 3 + record.drawn;
    const current = byCompetition.get(competitionName);
    if (!current || points > current.points) {
      byCompetition.set(competitionName, { team, record, competitionName, points });
    }
  }

  return [...byCompetition.values()].sort((left, right) => {
    return right.points - left.points || left.competitionName.localeCompare(right.competitionName);
  });
}

export interface TitleStreakEntry {
  team: TeamData;
  competitionName: string;
  streak: number;
  startSeason: number;
  endSeason: number;
}

/** Longest run of consecutive title-winning seasons in the same
 * competition — the "back-to-back-to-back champion" record. */
export function deriveLongestTitleStreaks(gameState: GameStateData): TitleStreakEntry[] {
  const grouped = new Map<string, { team: TeamData; competitionName: string; seasons: number[] }>();

  for (const { team, record, competitionName } of realTitleSeasons(gameState)) {
    const key = `${team.id}::${competitionName}`;
    const existing = grouped.get(key);
    if (existing) {
      existing.seasons.push(record.season);
    } else {
      grouped.set(key, { team, competitionName, seasons: [record.season] });
    }
  }

  const streaks: TitleStreakEntry[] = [];
  for (const { team, competitionName, seasons } of grouped.values()) {
    const sorted = [...seasons].sort((a, b) => a - b);
    let runStart = sorted[0];
    let runLength = 1;
    let bestStart = sorted[0];
    let bestLength = 1;
    for (let i = 1; i < sorted.length; i++) {
      if (sorted[i] === sorted[i - 1] + 1) {
        runLength += 1;
      } else {
        runStart = sorted[i];
        runLength = 1;
      }
      if (runLength > bestLength) {
        bestLength = runLength;
        bestStart = runStart;
      }
    }
    streaks.push({
      team,
      competitionName,
      streak: bestLength,
      startSeason: bestStart,
      endSeason: bestStart + bestLength - 1,
    });
  }

  return streaks
    .filter((entry) => entry.streak > 1)
    .sort((left, right) => right.streak - left.streak || left.competitionName.localeCompare(right.competitionName));
}

export interface UnbeatenChampionEntry {
  team: TeamData;
  record: TeamSeasonRecord;
  competitionName: string;
}

/** The most recent title won without a single loss — a season-level
 * "invicto", since real imported history only carries per-season
 * aggregates (no match-by-match record to chain an unbeaten run across
 * seasons). */
export function deriveMostRecentUnbeatenChampions(gameState: GameStateData): UnbeatenChampionEntry[] {
  const byCompetition = new Map<string, UnbeatenChampionEntry>();

  for (const { team, record, competitionName } of realTitleSeasons(gameState)) {
    if (record.lost > 0) continue;
    const current = byCompetition.get(competitionName);
    if (!current || record.season > current.record.season) {
      byCompetition.set(competitionName, { team, record, competitionName });
    }
  }

  return [...byCompetition.values()].sort((left, right) => {
    return right.record.season - left.record.season || left.competitionName.localeCompare(right.competitionName);
  });
}

export interface BiggestWinEntry {
  fixtureId: string;
  competitionName: string;
  season: number;
  homeTeamName: string;
  awayTeamName: string;
  homeGoals: number;
  awayGoals: number;
  margin: number;
}

/** Biggest goal-difference win across every fixture actually played this
 * save — pre-career history was only imported as season aggregates, so
 * this record only grows once the user starts playing (nothing to show
 * until then, which is correct: no real match-by-match scoreline exists
 * before that point). */
export function deriveBiggestWin(gameState: GameStateData): BiggestWinEntry | null {
  const teamNameById = new Map(gameState.teams.map((team) => [team.id, team.name]));
  let best: BiggestWinEntry | null = null;

  for (const competition of gameState.competitions ?? []) {
    if (competition.priority !== 9) continue;
    for (const fixture of competition.fixtures) {
      if (!fixture.result) continue;
      const margin = Math.abs(fixture.result.home_goals - fixture.result.away_goals);
      if (margin === 0) continue;
      if (best && margin <= best.margin) continue;
      best = {
        fixtureId: fixture.id,
        competitionName: competition.name,
        season: competition.season,
        homeTeamName: teamNameById.get(fixture.home_team_id) ?? fixture.home_team_id,
        awayTeamName: teamNameById.get(fixture.away_team_id) ?? fixture.away_team_id,
        homeGoals: fixture.result.home_goals,
        awayGoals: fixture.result.away_goals,
        margin,
      };
    }
  }

  return best;
}

// ---------------------------------------------------------------------------
// Indivíduo — recordes reais derivados de player.career (todo jogador, não
// só aposentado — a carreira em andamento já conta pro recorde vigente)
// ---------------------------------------------------------------------------

/** Only the real portion of a career — imported real data or seasons
 * actually played out this save. A fabricated backstory (invented to give
 * a generated player some history) must never be ranked alongside real
 * numbers, or a fictional player's invented total ends up "the greatest
 * scorer of all time" ahead of the real legends. */
function realCareer(player: PlayerData): CareerEntry[] {
  return player.career.filter((entry) => entry.is_real);
}

export interface CareerTotalEntry {
  player: PlayerData;
  total: number;
}

export function deriveAllTimeTopScorer(gameState: GameStateData): CareerTotalEntry | null {
  return gameState.players
    .map((player) => ({
      player,
      total: realCareer(player).reduce((sum, entry) => sum + entry.goals, 0),
    }))
    .filter((entry) => entry.total > 0)
    .sort((left, right) => right.total - left.total)[0] ?? null;
}

export function deriveMostAppearances(gameState: GameStateData): CareerTotalEntry | null {
  return gameState.players
    .map((player) => ({
      player,
      total: realCareer(player).reduce((sum, entry) => sum + entry.appearances, 0),
    }))
    .filter((entry) => entry.total > 0)
    .sort((left, right) => right.total - left.total)[0] ?? null;
}

export interface BestSeasonEntry {
  player: PlayerData;
  season: number;
  teamName: string;
  goals: number;
}

export function deriveBestIndividualSeason(gameState: GameStateData): BestSeasonEntry | null {
  let best: BestSeasonEntry | null = null;
  for (const player of gameState.players) {
    for (const entry of realCareer(player)) {
      if (best && entry.goals <= best.goals) continue;
      if (entry.goals === 0) continue;
      best = { player, season: entry.season, teamName: entry.team_name, goals: entry.goals };
    }
  }
  return best;
}

export interface MostAwardsEntry {
  playerId: string;
  playerName: string;
  count: number;
}

/** Player with the most Golden Boot wins across the save's real award
 * history — "who's won it the most times", not just who won it last. */
export function deriveMostGoldenBoots(gameState: GameStateData): MostAwardsEntry | null {
  const counts = new Map<string, MostAwardsEntry>();
  for (const record of gameState.world_history?.season_awards ?? []) {
    const winner = record.golden_boot;
    if (!winner?.is_real) continue;
    const existing = counts.get(winner.player_id);
    if (existing) {
      existing.count += 1;
    } else {
      counts.set(winner.player_id, { playerId: winner.player_id, playerName: winner.player_name, count: 1 });
    }
  }
  return [...counts.values()].sort((left, right) => right.count - left.count)[0] ?? null;
}

export interface OneClubHeroEntry {
  player: PlayerData;
  teamName: string;
  appearances: number;
}

/** Most appearances for a single club across a career — the "one-club
 * legend" record. */
export function deriveOneClubHero(gameState: GameStateData): OneClubHeroEntry | null {
  let best: OneClubHeroEntry | null = null;
  for (const player of gameState.players) {
    const byTeam = new Map<string, { teamName: string; appearances: number }>();
    for (const entry of realCareer(player)) {
      const existing = byTeam.get(entry.team_id);
      if (existing) {
        existing.appearances += entry.appearances;
      } else {
        byTeam.set(entry.team_id, { teamName: entry.team_name, appearances: entry.appearances });
      }
    }
    for (const { teamName, appearances } of byTeam.values()) {
      if (appearances === 0) continue;
      if (best && appearances <= best.appearances) continue;
      best = { player, teamName, appearances };
    }
  }
  return best;
}

export interface RecordTransferEntry {
  transfer: CompletedTransferData;
  playerName: string;
  fromTeamName: string;
  toTeamName: string;
}

export function deriveMostExpensiveTransfer(gameState: GameStateData): RecordTransferEntry | null {
  const teamNameById = new Map(gameState.teams.map((team) => [team.id, team.name]));
  const playerNameById = new Map(gameState.players.map((player) => [player.id, player.full_name]));

  let best: RecordTransferEntry | null = null;
  for (const competition of gameState.competitions ?? []) {
    for (const transfer of competition.transfer_log ?? []) {
      if (best && transfer.fee <= best.transfer.fee) continue;
      best = {
        transfer,
        playerName: playerNameById.get(transfer.player_id) ?? transfer.player_id,
        fromTeamName: teamNameById.get(transfer.from_team_id) ?? transfer.from_team_id,
        toTeamName: teamNameById.get(transfer.to_team_id) ?? transfer.to_team_id,
      };
    }
  }
  return best;
}

export interface YoungDebutantEntry {
  player: PlayerData;
  ageYears: number;
  season: number;
  teamName: string;
}

function ageAtSeason(dateOfBirth: string, season: number): number | null {
  const birthYear = Number.parseInt(dateOfBirth.slice(0, 4), 10);
  if (Number.isNaN(birthYear)) return null;
  return season - birthYear;
}

/** Youngest age at a career entry with at least one appearance — the
 * "youngest debut" record. */
export function deriveYoungestDebutant(gameState: GameStateData): YoungDebutantEntry | null {
  let best: YoungDebutantEntry | null = null;
  for (const player of gameState.players) {
    const firstCap = realCareer(player)
      .filter((entry) => entry.appearances > 0)
      .sort((left, right) => left.season - right.season)[0];
    if (!firstCap) continue;
    const age = ageAtSeason(player.date_of_birth, firstCap.season);
    if (age === null) continue;
    if (best && age >= best.ageYears) continue;
    best = { player, ageYears: age, season: firstCap.season, teamName: firstCap.team_name };
  }
  return best;
}

// ---------------------------------------------------------------------------
// Seleções / Copa do Mundo — recordes derivados de `world_history`. Só
// finais realmente disputadas nesta save (`world_cup_champions` é gravado
// apenas quando a final é de fato jogada, sem backstory fabricada), então
// não precisa de filtro `is_real` como clube/jogador.
// ---------------------------------------------------------------------------

export interface NationTitleCount {
  nationCode: string;
  nationName: string;
  titles: number;
  years: number[];
}

/** Nations ranked by World Cup titles won — "país mais vitorioso da Copa do
 * Mundo". Grouped by `nation_code` (the stable key), not `nation_name`, to
 * avoid splitting a nation's count across any display-name drift. */
export function deriveMostSuccessfulWorldCupNations(
  gameState: GameStateData,
): NationTitleCount[] {
  const byNation = new Map<string, NationTitleCount>();

  for (const champion of gameState.world_history?.world_cup_champions ?? []) {
    const existing = byNation.get(champion.nation_code);
    if (existing) {
      existing.titles += 1;
      existing.years.push(champion.year);
    } else {
      byNation.set(champion.nation_code, {
        nationCode: champion.nation_code,
        nationName: champion.nation_name,
        titles: 1,
        years: [champion.year],
      });
    }
  }

  return [...byNation.values()].sort((left, right) => {
    return right.titles - left.titles || left.nationName.localeCompare(right.nationName);
  });
}

export function latestWorldCupChampion(gameState: GameStateData): WorldCupChampionData | null {
  const champions = gameState.world_history?.world_cup_champions ?? [];
  return [...champions].sort((left, right) => right.year - left.year)[0] ?? null;
}

export function latestEuroChampion(gameState: GameStateData): EuroChampionData | null {
  const champions = gameState.world_history?.euro_champions ?? [];
  return [...champions].sort((left, right) => right.year - left.year)[0] ?? null;
}

export function latestCopaAmericaChampion(gameState: GameStateData): CopaAmericaChampionData | null {
  const champions = gameState.world_history?.copa_america_champions ?? [];
  return [...champions].sort((left, right) => right.year - left.year)[0] ?? null;
}

/** Top scorer of the most recently played edition — goals are tallied per
 * edition from that tournament's own real fixtures the moment its champion
 * is decided, always `is_real: true`. Every past edition's top scorer is
 * recorded (`world_history.*_top_scorers`, one per year), but this card only
 * surfaces the latest — mirrors the "who's on top today" framing already
 * used for `latestWorldCupChampion`/etc. */
export function latestWorldCupTopScorer(gameState: GameStateData): TournamentTopScorerData | null {
  const scorers = gameState.world_history?.world_cup_top_scorers ?? [];
  return [...scorers].sort((left, right) => right.year - left.year)[0] ?? null;
}

export function latestEuroTopScorer(gameState: GameStateData): TournamentTopScorerData | null {
  const scorers = gameState.world_history?.euro_top_scorers ?? [];
  return [...scorers].sort((left, right) => right.year - left.year)[0] ?? null;
}

export function latestCopaAmericaTopScorer(gameState: GameStateData): TournamentTopScorerData | null {
  const scorers = gameState.world_history?.copa_america_top_scorers ?? [];
  return [...scorers].sort((left, right) => right.year - left.year)[0] ?? null;
}

// ---------------------------------------------------------------------------
// Zebra do ano / momentos marcantes — o maior "David contra Golias" já
// disputado nesta save.
// ---------------------------------------------------------------------------

export interface BiggestUpsetEntry {
  fixtureId: string;
  competitionName: string;
  season: number;
  winnerTeamName: string;
  loserTeamName: string;
  winnerGoals: number;
  loserGoals: number;
  reputationGap: number;
}

/** The biggest reputation-gap win across every fixture actually played this
 * save — unlike `deriveBiggestWin`, this isn't scoped to main leagues: a
 * David-beats-Goliath upset is just as real (arguably more dramatic) in a
 * domestic cup as in the top flight, since the record is normalized by
 * reputation gap rather than goal margin. */
export function deriveBiggestUpset(gameState: GameStateData): BiggestUpsetEntry | null {
  const teamById = new Map(gameState.teams.map((team) => [team.id, team]));
  let best: BiggestUpsetEntry | null = null;

  for (const competition of gameState.competitions ?? []) {
    for (const fixture of competition.fixtures) {
      if (!fixture.result) continue;
      const home = teamById.get(fixture.home_team_id);
      const away = teamById.get(fixture.away_team_id);
      if (!home || !away) continue;

      const { home_goals: homeGoals, away_goals: awayGoals } = fixture.result;
      if (homeGoals === awayGoals) continue;

      const homeWon = homeGoals > awayGoals;
      const winner = homeWon ? home : away;
      const loser = homeWon ? away : home;
      if (winner.reputation >= loser.reputation) continue;

      const reputationGap = loser.reputation - winner.reputation;
      if (best && reputationGap <= best.reputationGap) continue;

      best = {
        fixtureId: fixture.id,
        competitionName: competition.name,
        season: competition.season,
        winnerTeamName: winner.name,
        loserTeamName: loser.name,
        winnerGoals: homeWon ? homeGoals : awayGoals,
        loserGoals: homeWon ? awayGoals : homeGoals,
        reputationGap,
      };
    }
  }

  return best;
}

// ---------------------------------------------------------------------------
// Técnico — recordes de carreira de técnicos. Só técnicos ATIVOS
// (`gameState.managers`): ao contrário de jogador/clube, o motor ainda não
// mantém um histórico de técnicos aposentados/demitidos com carreira
// preservada, então não há um pool de "lendas" para ranquear aqui ainda.
// ---------------------------------------------------------------------------

export function managerFullName(manager: ManagerData): string {
  return `${manager.first_name} ${manager.last_name}`;
}

export interface ManagerTitlesEntry {
  manager: ManagerData;
  trophies: number;
}

export function deriveMostTitledManager(gameState: GameStateData): ManagerTitlesEntry | null {
  return (gameState.managers ?? [])
    .map((manager) => ({ manager, trophies: manager.career_stats.trophies }))
    .filter((entry) => entry.trophies > 0)
    .sort((left, right) => right.trophies - left.trophies)[0] ?? null;
}

export interface ManagerWinRateEntry {
  manager: ManagerData;
  winRatePercent: number;
  matches: number;
}

/** Minimum sample size for the win-rate record — a manager 3 games into the
 * job shouldn't outrank a 200-game career on a hot streak. */
const MIN_MATCHES_FOR_WIN_RATE = 20;

export function deriveBestManagerWinRate(gameState: GameStateData): ManagerWinRateEntry | null {
  return (gameState.managers ?? [])
    .filter((manager) => manager.career_stats.matches_managed >= MIN_MATCHES_FOR_WIN_RATE)
    .map((manager) => ({
      manager,
      matches: manager.career_stats.matches_managed,
      winRatePercent: Math.round(
        (manager.career_stats.wins / manager.career_stats.matches_managed) * 1000,
      ) / 10,
    }))
    .sort((left, right) => right.winRatePercent - left.winRatePercent)[0] ?? null;
}

export interface ManagerTenureEntry {
  manager: ManagerData;
  teamName: string;
  years: number;
}

/** Longest single stint at one club — an ongoing job is measured up to the
 * current in-game date, so the reigning long-server shows up too, not just
 * completed tenures. */
export function deriveLongestManagerTenure(gameState: GameStateData): ManagerTenureEntry | null {
  const today = gameState.clock.current_date;
  let best: ManagerTenureEntry | null = null;

  for (const manager of gameState.managers ?? []) {
    for (const entry of manager.career_history) {
      const start = Date.parse(entry.start_date);
      const end = Date.parse(entry.end_date ?? today);
      if (Number.isNaN(start) || Number.isNaN(end) || end <= start) continue;
      const years = Math.round(((end - start) / (1000 * 60 * 60 * 24 * 365.25)) * 10) / 10;
      if (best && years <= best.years) continue;
      best = { manager, teamName: entry.team_name, years };
    }
  }

  return best;
}
