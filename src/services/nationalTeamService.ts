import { invoke } from "@tauri-apps/api/core";

import type { GameStateData, PlayerData } from "../store/gameStore";

export async function getNationalTeamCallUpPool(
  nationId: string,
): Promise<PlayerData[]> {
  return invoke<PlayerData[]>("get_national_team_call_up_pool", { nationId });
}

export async function setNationalTeamCallUps(
  nationId: string,
  playerIds: string[],
): Promise<GameStateData> {
  return invoke<GameStateData>("set_national_team_call_ups", {
    nationId,
    playerIds,
  });
}
