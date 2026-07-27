import { Award, Clock, Flame, Globe, Medal, Percent, Repeat, Shield, ShieldCheck, Swords, Target, Trophy, UserRound, Zap } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ReactNode } from "react";

import type { GameStateData } from "../../store/gameStore";
import { countryName } from "../../lib/countries";
import { Badge, Card, CardBody, CardHeader, CountryFlag, TeamLogo } from "../ui";
import {
  deriveAllTimeTopScorer,
  deriveBestCampaigns,
  deriveBestIndividualSeason,
  deriveBestManagerWinRate,
  deriveBiggestUpset,
  deriveBiggestWin,
  deriveHallOfFameLegends,
  deriveHistoricalTopScorers,
  deriveLongestManagerTenure,
  deriveLongestTitleStreaks,
  deriveMostAppearances,
  deriveMostExpensiveTransfer,
  deriveMostGoldenBoots,
  deriveMostRecentUnbeatenChampions,
  deriveMostSuccessfulWorldCupNations,
  deriveMostTitledClubs,
  deriveMostTitledManager,
  deriveOneClubHero,
  derivePastChampions,
  deriveYoungestDebutant,
  latestCopaAmericaChampion,
  latestCopaAmericaTopScorer,
  latestEuroChampion,
  latestEuroTopScorer,
  latestWorldCupChampion,
  latestWorldCupTopScorer,
  managerFullName,
} from "./HallOfFameWorldTab.model";

interface HallOfFameWorldTabProps {
  gameState: GameStateData;
  onSelectPlayer?: (id: string) => void;
  onSelectTeam?: (id: string) => void;
}

export default function HallOfFameWorldTab({
  gameState,
  onSelectPlayer,
  onSelectTeam,
}: HallOfFameWorldTabProps) {
  const { t, i18n } = useTranslation();
  const legends = deriveHallOfFameLegends(gameState);
  const champions = derivePastChampions(gameState);
  const topScorers = deriveHistoricalTopScorers(gameState);
  const worldCupChampions = gameState.world_history?.world_cup_champions ?? [];

  const mostTitled = deriveMostTitledClubs(gameState).slice(0, 6);
  const bestCampaigns = deriveBestCampaigns(gameState).slice(0, 4);
  const titleStreaks = deriveLongestTitleStreaks(gameState).slice(0, 4);
  const unbeatenChampions = deriveMostRecentUnbeatenChampions(gameState).slice(0, 4);
  const biggestWin = deriveBiggestWin(gameState);

  const allTimeTopScorer = deriveAllTimeTopScorer(gameState);
  const mostAppearances = deriveMostAppearances(gameState);
  const bestSeason = deriveBestIndividualSeason(gameState);
  const mostGoldenBoots = deriveMostGoldenBoots(gameState);
  const oneClubHero = deriveOneClubHero(gameState);
  const recordTransfer = deriveMostExpensiveTransfer(gameState);
  const youngestDebutant = deriveYoungestDebutant(gameState);

  const mostTitledManager = deriveMostTitledManager(gameState);
  const bestManagerWinRate = deriveBestManagerWinRate(gameState);
  const longestManagerTenure = deriveLongestManagerTenure(gameState);

  const hasManagerRecords =
    Boolean(mostTitledManager) || Boolean(bestManagerWinRate) || Boolean(longestManagerTenure);

  const mostSuccessfulNations = deriveMostSuccessfulWorldCupNations(gameState).slice(0, 5);
  const latestChampion = latestWorldCupChampion(gameState);
  const latestEuro = latestEuroChampion(gameState);
  const latestCopaAmerica = latestCopaAmericaChampion(gameState);
  const worldCupTopScorer = latestWorldCupTopScorer(gameState);
  const euroTopScorer = latestEuroTopScorer(gameState);
  const copaAmericaTopScorer = latestCopaAmericaTopScorer(gameState);
  const hasWorldCupRecords =
    mostSuccessfulNations.length > 0 || Boolean(latestEuro) || Boolean(latestCopaAmerica)
    || Boolean(worldCupTopScorer) || Boolean(euroTopScorer) || Boolean(copaAmericaTopScorer);

  const biggestUpset = deriveBiggestUpset(gameState);

  const hasClubRecords =
    mostTitled.length > 0 || bestCampaigns.length > 0 || titleStreaks.length > 0
    || unbeatenChampions.length > 0 || Boolean(biggestWin);
  const hasIndividualRecords =
    Boolean(allTimeTopScorer) || Boolean(mostAppearances) || Boolean(bestSeason)
    || Boolean(mostGoldenBoots) || Boolean(oneClubHero) || Boolean(recordTransfer)
    || Boolean(youngestDebutant);

  return (
    <div className="space-y-5">
      <Card accent="primary">
        <CardBody className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
          <div>
            <p className="text-xs font-heading font-bold uppercase tracking-[0.25em] text-primary-500">
              {t("hallOfFameWorld.title")}
            </p>
            <h2 className="text-2xl font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
              {t("hallOfFameWorld.subtitle")}
            </h2>
          </div>
          <div className="grid grid-cols-2 gap-3 text-sm md:min-w-[20rem]">
            <SummaryTile
              icon={<UserRound className="h-4 w-4" />}
              label={t("hallOfFameWorld.legendsCount", { count: legends.length })}
              value={legends.length.toString()}
            />
            <SummaryTile
              icon={<Trophy className="h-4 w-4" />}
              label={t("hallOfFameWorld.championsCount", { count: champions.length })}
              value={champions.length.toString()}
            />
          </div>
        </CardBody>
      </Card>

      {worldCupChampions.length > 0 && (
        <section className="space-y-4">
          <div className="flex items-center justify-between gap-3">
            <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
              {t("hallOfFameWorld.worldCupChampions")}
            </h3>
            <Badge variant="accent" size="md">{worldCupChampions.length}</Badge>
          </div>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {worldCupChampions.map((champion) => (
              <Card key={champion.year} accent="accent">
                <CardBody className="flex items-center justify-between gap-4">
                  <div data-testid={`world-cup-champion-${champion.year}`}>
                    <p className="text-xs font-heading font-bold uppercase tracking-[0.2em] text-gray-400 dark:text-gray-500">
                      {t("hallOfFameWorld.worldCupEdition", { year: champion.year })}
                    </p>
                    <p className="mt-1 text-xl font-heading font-bold uppercase tracking-wide text-accent-500">
                      {champion.nation_name}
                    </p>
                    {champion.nation_code ? (
                      <div className="mt-2 flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
                        <CountryFlag
                          code={champion.nation_code}
                          locale={i18n.language}
                          className="text-sm leading-none"
                        />
                        <span>{countryName(champion.nation_code, i18n.language)}</span>
                      </div>
                    ) : null}
                  </div>
                  <div className="rounded-xl bg-accent-100 p-3 text-accent-600 dark:bg-accent-900/40 dark:text-accent-300">
                    <Globe className="h-6 w-6" />
                  </div>
                </CardBody>
              </Card>
            ))}
          </div>
        </section>
      )}

      {hasWorldCupRecords && (
        <section className="space-y-4">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.worldCupRecords")}
          </h3>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {mostSuccessfulNations.map((entry, index) => (
              <RecordCard
                key={`nation-${entry.nationCode}`}
                icon={<Globe className="h-5 w-5" />}
                title={
                  index === 0
                    ? t("hallOfFameWorld.mostSuccessfulNation")
                    : t("hallOfFameWorld.worldCupRank", { rank: index + 1 })
                }
                value={t("hallOfFameWorld.titlesCount", { count: entry.titles })}
                detail={entry.nationName}
              />
            ))}
            {latestChampion && (
              <RecordCard
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.latestWorldCupChampion")}
                subtitle={t("hallOfFameWorld.worldCupEdition", { year: latestChampion.year })}
                value={latestChampion.nation_name}
                detail={countryName(latestChampion.nation_code, i18n.language)}
              />
            )}
            {latestEuro && (
              <RecordCard
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.latestEuroChampion")}
                subtitle={t("hallOfFameWorld.euroEdition", { year: latestEuro.year })}
                value={latestEuro.nation_name}
                detail={countryName(latestEuro.nation_code, i18n.language)}
              />
            )}
            {latestCopaAmerica && (
              <RecordCard
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.latestCopaAmericaChampion")}
                subtitle={t("hallOfFameWorld.copaAmericaEdition", { year: latestCopaAmerica.year })}
                value={latestCopaAmerica.nation_name}
                detail={countryName(latestCopaAmerica.nation_code, i18n.language)}
              />
            )}
            {worldCupTopScorer && (
              <RecordCard
                icon={<Target className="h-5 w-5" />}
                title={t("hallOfFameWorld.worldCupTopScorer")}
                subtitle={t("hallOfFameWorld.worldCupEdition", { year: worldCupTopScorer.year })}
                value={t("hallOfFameWorld.goalsValue", { goals: worldCupTopScorer.winner.value })}
                detail={worldCupTopScorer.winner.player_name}
              />
            )}
            {euroTopScorer && (
              <RecordCard
                icon={<Target className="h-5 w-5" />}
                title={t("hallOfFameWorld.euroTopScorer")}
                subtitle={t("hallOfFameWorld.euroEdition", { year: euroTopScorer.year })}
                value={t("hallOfFameWorld.goalsValue", { goals: euroTopScorer.winner.value })}
                detail={euroTopScorer.winner.player_name}
              />
            )}
            {copaAmericaTopScorer && (
              <RecordCard
                icon={<Target className="h-5 w-5" />}
                title={t("hallOfFameWorld.copaAmericaTopScorer")}
                subtitle={t("hallOfFameWorld.copaAmericaEdition", { year: copaAmericaTopScorer.year })}
                value={t("hallOfFameWorld.goalsValue", { goals: copaAmericaTopScorer.winner.value })}
                detail={copaAmericaTopScorer.winner.player_name}
              />
            )}
          </div>
        </section>
      )}

      {biggestUpset && (
        <section className="space-y-4">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.notableMoments")}
          </h3>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            <RecordCard
              icon={<Swords className="h-5 w-5" />}
              title={t("hallOfFameWorld.zebraOfTheYear")}
              subtitle={biggestUpset.competitionName}
              value={t("hallOfFameWorld.reputationGapValue", { gap: biggestUpset.reputationGap })}
              detail={`${biggestUpset.winnerTeamName} ${biggestUpset.winnerGoals}-${biggestUpset.loserGoals} ${biggestUpset.loserTeamName}`}
            />
          </div>
        </section>
      )}

      {hasClubRecords && (
        <section className="space-y-4">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.clubRecords")}
          </h3>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {mostTitled.map((entry) => (
              <RecordCard
                key={`titled-${entry.team.id}-${entry.competitionName}`}
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.mostTitled")}
                subtitle={entry.competitionName}
                value={t("hallOfFameWorld.titlesCount", { count: entry.titles })}
                detail={entry.team.name}
                onClick={() => onSelectTeam?.(entry.team.id)}
              />
            ))}
            {bestCampaigns.map((entry) => (
              <RecordCard
                key={`campaign-${entry.team.id}-${entry.competitionName}`}
                icon={<Zap className="h-5 w-5" />}
                title={t("hallOfFameWorld.bestCampaign")}
                subtitle={entry.competitionName}
                value={t("hallOfFameWorld.pointsValue", { points: entry.points })}
                detail={`${entry.team.name} · ${t("hallOfFameWorld.seasonLabel", { season: entry.record.season })}`}
                onClick={() => onSelectTeam?.(entry.team.id)}
              />
            ))}
            {titleStreaks.map((entry) => (
              <RecordCard
                key={`streak-${entry.team.id}-${entry.competitionName}`}
                icon={<Repeat className="h-5 w-5" />}
                title={t("hallOfFameWorld.longestStreak")}
                subtitle={entry.competitionName}
                value={t("hallOfFameWorld.streakCount", { count: entry.streak })}
                detail={`${entry.team.name} · ${entry.startSeason}-${entry.endSeason}`}
                onClick={() => onSelectTeam?.(entry.team.id)}
              />
            ))}
            {unbeatenChampions.map((entry) => (
              <RecordCard
                key={`unbeaten-${entry.team.id}-${entry.competitionName}`}
                icon={<ShieldCheck className="h-5 w-5" />}
                title={t("hallOfFameWorld.lastUnbeaten")}
                subtitle={entry.competitionName}
                value={t("hallOfFameWorld.seasonLabel", { season: entry.record.season })}
                detail={entry.team.name}
                onClick={() => onSelectTeam?.(entry.team.id)}
              />
            ))}
            {biggestWin && (
              <RecordCard
                icon={<Flame className="h-5 w-5" />}
                title={t("hallOfFameWorld.biggestWin")}
                subtitle={biggestWin.competitionName}
                value={`${biggestWin.homeGoals}-${biggestWin.awayGoals}`}
                detail={`${biggestWin.homeTeamName} × ${biggestWin.awayTeamName}`}
              />
            )}
          </div>
        </section>
      )}

      {hasIndividualRecords && (
        <section className="space-y-4">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.individualRecords")}
          </h3>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {allTimeTopScorer && (
              <RecordCard
                icon={<Target className="h-5 w-5" />}
                title={t("hallOfFameWorld.allTimeTopScorer")}
                value={t("hallOfFameWorld.goalsValue", { goals: allTimeTopScorer.total })}
                detail={allTimeTopScorer.player.full_name}
                onClick={() => onSelectPlayer?.(allTimeTopScorer.player.id)}
              />
            )}
            {mostAppearances && (
              <RecordCard
                icon={<Shield className="h-5 w-5" />}
                title={t("hallOfFameWorld.mostAppearances")}
                value={mostAppearances.total.toString()}
                detail={mostAppearances.player.full_name}
                onClick={() => onSelectPlayer?.(mostAppearances.player.id)}
              />
            )}
            {bestSeason && (
              <RecordCard
                icon={<Zap className="h-5 w-5" />}
                title={t("hallOfFameWorld.bestSeason")}
                subtitle={t("hallOfFameWorld.seasonLabel", { season: bestSeason.season })}
                value={t("hallOfFameWorld.goalsValue", { goals: bestSeason.goals })}
                detail={`${bestSeason.player.full_name} · ${bestSeason.teamName}`}
                onClick={() => onSelectPlayer?.(bestSeason.player.id)}
              />
            )}
            {mostGoldenBoots && (
              <RecordCard
                icon={<Award className="h-5 w-5" />}
                title={t("hallOfFameWorld.mostGoldenBoots")}
                value={t("hallOfFameWorld.timesCount", { count: mostGoldenBoots.count })}
                detail={mostGoldenBoots.playerName}
                onClick={() => onSelectPlayer?.(mostGoldenBoots.playerId)}
              />
            )}
            {oneClubHero && (
              <RecordCard
                icon={<Medal className="h-5 w-5" />}
                title={t("hallOfFameWorld.oneClubHero")}
                subtitle={oneClubHero.teamName}
                value={t("hallOfFameWorld.appearancesValue", { appearances: oneClubHero.appearances })}
                detail={oneClubHero.player.full_name}
                onClick={() => onSelectPlayer?.(oneClubHero.player.id)}
              />
            )}
            {recordTransfer && (
              <RecordCard
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.recordTransfer")}
                value={recordTransfer.transfer.fee.toLocaleString(i18n.language)}
                detail={`${recordTransfer.playerName} · ${recordTransfer.fromTeamName} → ${recordTransfer.toTeamName}`}
              />
            )}
            {youngestDebutant && (
              <RecordCard
                icon={<UserRound className="h-5 w-5" />}
                title={t("hallOfFameWorld.youngestDebutant")}
                value={t("hallOfFameWorld.ageValue", { age: youngestDebutant.ageYears })}
                detail={`${youngestDebutant.player.full_name} · ${youngestDebutant.teamName}`}
                onClick={() => onSelectPlayer?.(youngestDebutant.player.id)}
              />
            )}
          </div>
        </section>
      )}

      {hasManagerRecords && (
        <section className="space-y-4">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.managerRecords")}
          </h3>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {mostTitledManager && (
              <RecordCard
                icon={<Trophy className="h-5 w-5" />}
                title={t("hallOfFameWorld.mostTitledManager")}
                value={t("hallOfFameWorld.titlesCount", { count: mostTitledManager.trophies })}
                detail={managerFullName(mostTitledManager.manager)}
              />
            )}
            {bestManagerWinRate && (
              <RecordCard
                icon={<Percent className="h-5 w-5" />}
                title={t("hallOfFameWorld.bestWinRate")}
                value={t("hallOfFameWorld.winRateValue", { percent: bestManagerWinRate.winRatePercent })}
                detail={`${managerFullName(bestManagerWinRate.manager)} · ${t("hallOfFameWorld.matchesManaged", { count: bestManagerWinRate.matches })}`}
              />
            )}
            {longestManagerTenure && (
              <RecordCard
                icon={<Clock className="h-5 w-5" />}
                title={t("hallOfFameWorld.longestTenure")}
                subtitle={longestManagerTenure.teamName}
                value={t("hallOfFameWorld.yearsValue", { years: longestManagerTenure.years })}
                detail={managerFullName(longestManagerTenure.manager)}
              />
            )}
          </div>
        </section>
      )}

      <section className="space-y-4">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.legends")}
          </h3>
          <Badge variant="primary" size="md">{legends.length}</Badge>
        </div>

        {legends.length === 0 ? (
          <Card>
            <CardBody className="py-10 text-center text-sm text-gray-500 dark:text-gray-400">
              {t("hallOfFameWorld.noLegends")}
            </CardBody>
          </Card>
        ) : (
          <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
            {legends.map((legend) => {
              const footballNation = legend.player.football_nation ?? legend.player.nationality;

              return (
                <Card key={legend.player.id} accent="primary">
                  <CardHeader
                    action={<Badge variant="accent">{`${t("hallOfFameWorld.titles")}: ${legend.titles}`}</Badge>}
                  >
                    <button
                      type="button"
                      onClick={() => onSelectPlayer?.(legend.player.id)}
                      className="text-left transition-colors hover:text-primary-500"
                      data-testid={`legend-select-${legend.player.id}`}
                    >
                      {legend.player.full_name}
                    </button>
                  </CardHeader>
                  <CardBody className="space-y-4">
                    <div className="flex items-start justify-between gap-4">
                      <div>
                        <div className="flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
                          <CountryFlag
                            code={footballNation}
                            locale={i18n.language}
                            className="text-sm leading-none"
                          />
                          <span>{countryName(footballNation, i18n.language)}</span>
                        </div>
                        <p className="mt-2 text-xl font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
                          {legend.player.position}
                        </p>
                        {legend.lastClubName ? (
                          <p className="mt-1 text-sm text-primary-500">
                            {`${t("hallOfFameWorld.lastClub")}: ${legend.lastClubName}`}
                          </p>
                        ) : null}
                      </div>
                      <div className="rounded-xl bg-primary-100 p-3 text-primary-700 dark:bg-primary-900/40 dark:text-primary-300">
                        <Medal className="h-6 w-6" />
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3 text-sm">
                      <StatTile
                        label={t("hallOfFameWorld.appearances")}
                        value={legend.appearances.toString()}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.goals")}
                        value={legend.goals.toString()}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.assists")}
                        value={legend.assists.toString()}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.finalSeason")}
                        value={legend.finalSeason?.toString() ?? "-"}
                      />
                    </div>
                  </CardBody>
                </Card>
              );
            })}
          </div>
        )}
      </section>

      <section className="space-y-4">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.pastChampions")}
          </h3>
          <Badge variant="accent" size="md">{champions.length}</Badge>
        </div>

        {champions.length === 0 ? (
          <Card>
            <CardBody className="py-10 text-center text-sm text-gray-500 dark:text-gray-400">
              {t("hallOfFameWorld.noChampions")}
            </CardBody>
          </Card>
        ) : (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
            {champions.map((champion) => (
              <Card key={`${champion.team.id}-${champion.season}`} accent="accent">
                <CardBody className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
                  <div>
                    <p className="text-xs font-heading font-bold uppercase tracking-[0.2em] text-gray-400 dark:text-gray-500">
                      {t("hallOfFameWorld.seasonLabel", { season: champion.season })}
                    </p>
                    <button
                      type="button"
                      onClick={() => onSelectTeam?.(champion.team.id)}
                      className="mt-1 text-left text-xl font-heading font-bold uppercase tracking-wide text-accent-500 transition-colors hover:text-accent-400"
                      data-testid={`champion-select-${champion.team.id}-${champion.season}`}
                    >
                      {champion.team.name}
                    </button>
                    <div className="mt-2 flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
                      <CountryFlag
                        code={champion.team.country}
                        locale={i18n.language}
                        className="text-sm leading-none"
                      />
                      <span>{countryName(champion.team.country, i18n.language)}</span>
                    </div>
                  </div>

                  <div className="flex items-center gap-4">
                    <TeamLogo
                      team={champion.team}
                      className="h-14 w-14 shrink-0 overflow-hidden rounded-xl bg-accent-100 dark:bg-accent-900/40 flex items-center justify-center text-sm font-heading font-bold text-accent-700 dark:text-accent-300"
                      imageClassName="h-11 w-11 object-contain drop-shadow"
                      fallback={<span>{champion.team.short_name.charAt(0)}</span>}
                    />
                    <div className="grid grid-cols-2 gap-3 text-sm md:min-w-[16rem]">
                      <StatTile
                        label={t("hallOfFameWorld.played")}
                        value={champion.record.played.toString()}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.goals")}
                        value={champion.record.goals_for.toString()}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.record")}
                        value={`${champion.record.won}-${champion.record.drawn}-${champion.record.lost}`}
                      />
                      <StatTile
                        label={t("hallOfFameWorld.goalDifference")}
                        value={(champion.record.goals_for - champion.record.goals_against).toString()}
                      />
                    </div>
                  </div>
                </CardBody>
              </Card>
            ))}
          </div>
        )}
      </section>

      <section className="space-y-4">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-lg font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-gray-100">
            {t("hallOfFameWorld.pastTopScorers")}
          </h3>
          <Badge variant="primary" size="md">{topScorers.length}</Badge>
        </div>

        {topScorers.length === 0 ? (
          <Card>
            <CardBody className="py-10 text-center text-sm text-gray-500 dark:text-gray-400">
              {t("hallOfFameWorld.noTopScorers")}
            </CardBody>
          </Card>
        ) : (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
            {topScorers.map((entry) => (
              <Card key={`${entry.winner.player_id}-${entry.season}`} accent="primary">
                <CardBody className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-xs font-heading font-bold uppercase tracking-[0.2em] text-gray-400 dark:text-gray-500">
                      {t("hallOfFameWorld.seasonLabel", { season: entry.season })}
                    </p>
                    <button
                      type="button"
                      onClick={() => onSelectPlayer?.(entry.winner.player_id)}
                      className="mt-1 text-left text-xl font-heading font-bold uppercase tracking-wide text-primary-500 transition-colors hover:text-primary-400"
                    >
                      {entry.winner.player_name}
                    </button>
                    <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
                      {entry.winner.team_name}
                    </p>
                  </div>
                  <div className="flex items-center gap-3">
                    <StatTile
                      label={t("hallOfFameWorld.goals")}
                      value={entry.winner.value.toString()}
                    />
                    <div className="rounded-xl bg-primary-100 p-3 text-primary-700 dark:bg-primary-900/40 dark:text-primary-300">
                      <Target className="h-6 w-6" />
                    </div>
                  </div>
                </CardBody>
              </Card>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

interface SummaryTileProps {
  icon: ReactNode;
  label: string;
  value: string;
}

function SummaryTile({ icon, label, value }: SummaryTileProps) {
  return (
    <div className="rounded-xl bg-gray-50 p-3 dark:bg-navy-800/70">
      <div className="mb-2 flex items-center gap-2 text-gray-400 dark:text-gray-500">
        {icon}
        <span className="text-[11px] font-heading font-bold uppercase tracking-[0.18em]">
          {label}
        </span>
      </div>
      <p className="text-lg font-heading font-bold text-gray-800 dark:text-gray-100">
        {value}
      </p>
    </div>
  );
}

interface RecordCardProps {
  icon: ReactNode;
  title: string;
  subtitle?: string;
  value: string;
  detail: string;
  onClick?: () => void;
}

function RecordCard({ icon, title, subtitle, value, detail, onClick }: RecordCardProps) {
  return (
    <Card accent="accent">
      <CardBody className="flex items-center justify-between gap-4">
        <div>
          <p className="text-xs font-heading font-bold uppercase tracking-[0.2em] text-gray-400 dark:text-gray-500">
            {title}
            {subtitle ? ` · ${subtitle}` : ""}
          </p>
          <p className="mt-1 text-xl font-heading font-bold uppercase tracking-wide text-accent-500">
            {value}
          </p>
          {onClick ? (
            <button
              type="button"
              onClick={onClick}
              className="mt-1 text-left text-sm text-gray-500 transition-colors hover:text-accent-500 dark:text-gray-400"
            >
              {detail}
            </button>
          ) : (
            <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">{detail}</p>
          )}
        </div>
        <div className="rounded-xl bg-accent-100 p-3 text-accent-600 dark:bg-accent-900/40 dark:text-accent-300">
          {icon}
        </div>
      </CardBody>
    </Card>
  );
}

interface StatTileProps {
  label: string;
  value: string;
}

function StatTile({ label, value }: StatTileProps) {
  return (
    <div className="rounded-lg bg-gray-50 p-3 dark:bg-navy-800/70">
      <p className="text-[11px] font-heading font-bold uppercase tracking-[0.18em] text-gray-400 dark:text-gray-500">
        {label}
      </p>
      <p className="mt-2 text-lg font-heading font-bold text-gray-800 dark:text-gray-100">
        {value}
      </p>
    </div>
  );
}
