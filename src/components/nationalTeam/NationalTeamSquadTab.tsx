import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { GameStateData, PlayerData } from "../../store/gameStore";
import {
  getNationalTeamCallUpPool,
  setNationalTeamCallUps,
} from "../../services/nationalTeamService";
import { Badge, Card, CountryFlag, PlayerAvatar } from "../ui";
import { getPlayerBadgeVariant } from "../dashboard/dashboardHelpers";

const MIN_SQUAD_SIZE = 18;
const MAX_SQUAD_SIZE = 26;

interface NationalTeamSquadTabProps {
  gameState: GameStateData;
  onGameUpdate?: (game: GameStateData) => void;
}

function PlayerRow({
  player,
  selected,
  onToggle,
}: {
  player: PlayerData;
  selected: boolean;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onToggle}
      className={`flex w-full items-center gap-3 rounded-lg border p-2.5 text-left transition-colors ${
        selected
          ? "border-primary-500 bg-primary-50 dark:border-primary-500 dark:bg-primary-500/10"
          : "border-gray-200 dark:border-navy-700 hover:bg-gray-50 dark:hover:bg-navy-700/50"
      }`}
    >
      <PlayerAvatar player={player} />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-semibold text-gray-900 dark:text-white">
          {player.match_name}
        </p>
        <div className="mt-0.5 flex items-center gap-1.5">
          <CountryFlag code={player.nationality} className="h-3 w-4 leading-none" />
          <Badge variant={getPlayerBadgeVariant(player.position)} className="text-[10px]">
            {player.position}
          </Badge>
        </div>
      </div>
      <span className="shrink-0 font-heading text-lg font-bold text-gray-700 dark:text-gray-300">
        {player.ovr ?? "-"}
      </span>
    </button>
  );
}

export default function NationalTeamSquadTab({
  gameState,
  onGameUpdate,
}: NationalTeamSquadTabProps) {
  const { t } = useTranslation();
  const nationId = gameState.manager.national_team_id ?? null;
  const nation = useMemo(
    () => gameState.national_teams?.find((candidate) => candidate.id === nationId) ?? null,
    [gameState.national_teams, nationId],
  );

  const [pool, setPool] = useState<PlayerData[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [isLoading, setIsLoading] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [saveState, setSaveState] = useState<"idle" | "saved" | "error">("idle");
  const [loadError, setLoadError] = useState(false);

  useEffect(() => {
    if (!nationId) return;
    let cancelled = false;
    setIsLoading(true);
    setLoadError(false);
    getNationalTeamCallUpPool(nationId)
      .then((players) => {
        if (cancelled) return;
        setPool(players);
      })
      .catch((err) => {
        console.error("Failed to load national team call-up pool:", err);
        if (!cancelled) setLoadError(true);
      })
      .finally(() => {
        if (!cancelled) setIsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [nationId]);

  useEffect(() => {
    setSelected(new Set(nation?.squad_player_ids ?? []));
  }, [nation?.squad_player_ids]);

  if (!nationId || !nation) {
    return (
      <p className="text-gray-500 dark:text-gray-400">
        {t("nationalTeamSquad.notManaging")}
      </p>
    );
  }

  function toggle(playerId: string) {
    setSaveState("idle");
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(playerId)) {
        next.delete(playerId);
      } else if (next.size < MAX_SQUAD_SIZE) {
        next.add(playerId);
      }
      return next;
    });
  }

  async function handleSave() {
    if (!nationId) return;
    setIsSaving(true);
    setSaveState("idle");
    try {
      const game = await setNationalTeamCallUps(nationId, Array.from(selected));
      onGameUpdate?.(game);
      setSaveState("saved");
    } catch (err) {
      console.error("Failed to save national team call-ups:", err);
      setSaveState("error");
    } finally {
      setIsSaving(false);
    }
  }

  const canSave =
    selected.size >= MIN_SQUAD_SIZE && selected.size <= MAX_SQUAD_SIZE && !isSaving;

  return (
    <div className="space-y-4">
      <div>
        <h1 className="font-heading text-xl font-bold text-gray-900 dark:text-white">
          {t("nationalTeamSquad.title")}
        </h1>
        <p className="text-sm text-gray-500 dark:text-gray-400">
          {t("nationalTeamSquad.subtitle")}
        </p>
      </div>

      <Card>
        <div className="flex flex-wrap items-center justify-between gap-3 p-4">
          <div>
            <p className="font-heading text-sm font-semibold uppercase tracking-wider text-gray-500 dark:text-gray-400">
              {t("nationalTeamSquad.callUpSquad")}
            </p>
            <p className="text-lg font-bold text-gray-900 dark:text-white">
              {t("nationalTeamSquad.selectedCount", {
                count: selected.size,
                max: MAX_SQUAD_SIZE,
              })}
            </p>
            {selected.size < MIN_SQUAD_SIZE && (
              <p className="text-xs text-amber-600 dark:text-amber-400">
                {t("nationalTeamSquad.minRequirement", { min: MIN_SQUAD_SIZE })}
              </p>
            )}
          </div>
          <button
            type="button"
            onClick={handleSave}
            disabled={!canSave}
            className="rounded-lg bg-primary-500 px-4 py-2 font-heading text-sm font-semibold uppercase tracking-wider text-white transition-colors hover:bg-primary-600 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {isSaving ? t("nationalTeamSquad.saving") : t("nationalTeamSquad.save")}
          </button>
        </div>
        {saveState === "saved" && (
          <p className="px-4 pb-3 text-sm text-green-600 dark:text-green-400">
            {t("nationalTeamSquad.saved")}
          </p>
        )}
        {saveState === "error" && (
          <p className="px-4 pb-3 text-sm text-red-600 dark:text-red-400">
            {t("nationalTeamSquad.saveError")}
          </p>
        )}
      </Card>

      <Card>
        <div className="p-4">
          <p className="mb-3 font-heading text-sm font-semibold uppercase tracking-wider text-gray-500 dark:text-gray-400">
            {t("nationalTeamSquad.eligiblePlayers")}
          </p>
          {isLoading && (
            <p className="text-sm text-gray-500 dark:text-gray-400">
              {t("nationalTeamSquad.loading")}
            </p>
          )}
          {!isLoading && loadError && (
            <p className="text-sm text-red-600 dark:text-red-400">
              {t("nationalTeamSquad.loadError")}
            </p>
          )}
          {!isLoading && !loadError && pool && pool.length === 0 && (
            <p className="text-sm text-gray-500 dark:text-gray-400">
              {t("nationalTeamSquad.noEligiblePlayers")}
            </p>
          )}
          {!isLoading && !loadError && pool && pool.length > 0 && (
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
              {pool.map((player) => (
                <PlayerRow
                  key={player.id}
                  player={player}
                  selected={selected.has(player.id)}
                  onToggle={() => toggle(player.id)}
                />
              ))}
            </div>
          )}
        </div>
      </Card>
    </div>
  );
}
