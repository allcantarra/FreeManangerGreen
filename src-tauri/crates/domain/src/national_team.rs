use crate::league::Fixture;
use crate::team::{MatchRoles, PlayStyle, PlayerRole, TacticsPhaseSettings, TeamColors};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Minimal tactical setup a national team needs to run in the live-match
/// engine — deliberately not a full `Team`: no finances, stadium,
/// sponsorship, or kit. Only ever populated for the human manager's own
/// national team; every AI-run national team stays on the scoreline-only
/// auto-sim and never reads this.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NationalTeamTactics {
    pub formation: String,
    pub play_style: PlayStyle,
    /// Per-player tactical role assignments. Keyed by player ID.
    pub player_roles: HashMap<String, PlayerRole>,
    pub tactics_phase: TacticsPhaseSettings,
    /// Persistent starting XI (player IDs). If empty, auto-select by OVR.
    pub starting_xi_ids: Vec<String>,
    pub match_roles: MatchRoles,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NationalTeam {
    pub id: String,
    pub name: String,
    pub football_nation: String,
    pub region_id: Option<String>,
    pub squad_player_ids: Vec<String>,
    /// The `Manager.id` currently coaching this national team, if any. A
    /// manager can hold this alongside a club job — the two aren't
    /// exclusive. Only the human player's own national team (when this
    /// matches their manager id) is played interactively; every other
    /// national team stays fully auto-simulated regardless of this field.
    pub manager_id: Option<String>,
    pub reputation: u32,
    pub fixtures: Vec<Fixture>,
    /// i18n key for the nation name (e.g. `"nations.fr"`). When set, the
    /// frontend assembles the display name via the `nations.nationalTeamTemplate`
    /// translation key rather than rendering `name` raw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Only meaningful once `manager_id` is set — see `NationalTeamTactics`.
    pub tactics: NationalTeamTactics,
    /// Kit colors, driving the UI's team-accent theme exactly like a club's
    /// `Team.colors` — empty strings mean "no override, use the default theme".
    pub colors: TeamColors,
}

impl NationalTeam {
    pub fn new(
        id: String,
        name: String,
        football_nation: String,
        region_id: Option<String>,
    ) -> Self {
        Self {
            id,
            name,
            football_nation,
            region_id,
            squad_player_ids: Vec::new(),
            manager_id: None,
            reputation: 500,
            fixtures: Vec::new(),
            name_key: None,
            tactics: NationalTeamTactics::default(),
            colors: TeamColors::default(),
        }
    }
}
