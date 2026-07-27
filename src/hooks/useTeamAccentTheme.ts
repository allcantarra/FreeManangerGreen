import { useEffect } from "react";
import type { GameStateData } from "../store/gameStore";

/**
 * Tints the sidebar/header/highlight-button accent with the manager's own
 * club or national team kit colors, falling back to the app's default gold
 * accent when neither has a color set. Club takes priority over national
 * team when a manager somehow has colors on both (shouldn't happen given
 * `TeamColors` defaults to empty strings for a nation outside the curated
 * list, but empty-string colors are treated as "no override" either way).
 */
export function useTeamAccentTheme(gameState: GameStateData | null | undefined): void {
  useEffect(() => {
    const root = document.documentElement;

    const team = gameState?.manager.team_id
      ? gameState.teams.find((candidate) => candidate.id === gameState.manager.team_id)
      : undefined;
    const nation = gameState?.manager.national_team_id
      ? gameState.national_teams?.find(
          (candidate) => candidate.id === gameState.manager.national_team_id,
        )
      : undefined;
    const colors = team?.colors?.primary ? team.colors : nation?.colors;

    if (colors?.primary) {
      root.style.setProperty("--team-accent-primary", colors.primary);
    } else {
      root.style.removeProperty("--team-accent-primary");
    }
    if (colors?.secondary) {
      root.style.setProperty("--team-accent-secondary", colors.secondary);
    } else {
      root.style.removeProperty("--team-accent-secondary");
    }
  }, [gameState]);
}
