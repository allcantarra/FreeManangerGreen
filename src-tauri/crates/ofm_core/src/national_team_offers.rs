//! Federation invitations for the human manager to coach a national team
//! alongside their club job. Mirrors `job_offers.rs`'s inbox-offer flow
//! (send → accept/decline in the inbox, reputation-gap eligibility widening
//! when too few candidates), but the manager's club job is never touched —
//! accepting only sets `Manager.national_team_id`.
//!
//! Any vacant national team can invite, not just the manager's home nation —
//! a big enough reputation gets you approached by a big federation, exactly
//! like a big enough reputation gets you approached by a big club.
//!
//! Only the human manager can be invited (no AI manager ever coaches a
//! national team in this milestone) — every national team without a
//! `manager_id` stays fully auto-simulated exactly as before, whether or not
//! it ever sends the human player an invite.

use crate::game::Game;
use domain::message::*;
use domain::national_team::NationalTeam;
use log::info;
use rand::RngExt;
use std::collections::HashMap;

const MESSAGE_PREFIX: &str = "nt_offer_";

fn params(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Vacant national teams within a reputation gap of the manager (same
/// widen-if-too-few shape as `job_offers::find_eligible_clubs`), sorted
/// strongest-first so a bigger federation is favoured when several qualify.
fn find_eligible_nations(game: &Game) -> Vec<String> {
    let mgr_rep = game.manager.reputation;

    let eligible = |nation: &&NationalTeam, gap: u32| -> bool {
        nation.manager_id.is_none()
            && (nation.reputation as i32 - mgr_rep as i32).unsigned_abs() <= gap
    };

    let mut nations: Vec<&NationalTeam> = game
        .national_teams
        .iter()
        .filter(|n| eligible(n, 150))
        .collect();

    if nations.len() < 2 {
        nations = game
            .national_teams
            .iter()
            .filter(|n| eligible(n, 300))
            .collect();
    }

    nations.sort_by(|a, b| b.reputation.cmp(&a.reputation));
    nations.into_iter().map(|n| n.id.clone()).collect()
}

fn find_candidate(game: &Game) -> Option<String> {
    find_eligible_nations(game).into_iter().next()
}

/// Called daily. Federations approach the manager far less often than clubs
/// do — this is a career highlight, not a recurring option.
pub fn check_national_team_offers(game: &mut Game) {
    let mut rng = rand::rng();
    let days = game.days_since_last_national_team_offer.unwrap_or(0);

    let threshold = if days == 0 {
        if game.days_since_last_national_team_offer.is_none() {
            game.days_since_last_national_team_offer = Some(0);
        }
        rng.random_range(20..=40)
    } else {
        rng.random_range(60..=120)
    };

    if days < threshold {
        game.days_since_last_national_team_offer = Some(days + 1);
        return;
    }

    if let Some(nation_id) = find_candidate(game) {
        send_national_team_offer(game, &nation_id);
    }

    game.days_since_last_national_team_offer = Some(0);
}

fn send_national_team_offer(game: &mut Game, nation_id: &str) {
    let Some(nation) = game.national_teams.iter().find(|n| n.id == nation_id) else {
        return;
    };
    let nation_name = nation.name.clone();
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let msg_id = format!("{MESSAGE_PREFIX}{nation_id}_{today}");

    if game.messages.iter().any(|m| m.id == msg_id) {
        return;
    }

    let msg = InboxMessage::new(msg_id, String::new(), String::new(), String::new(), today)
        .with_category(MessageCategory::NationalTeamOffer)
        .with_priority(MessagePriority::High)
        .with_sender_role("")
        .with_context(MessageContext {
            team_id: Some(nation_id.to_string()),
            team_name: Some(nation_name.clone()),
            ..Default::default()
        })
        .with_i18n(
            "be.msg.nationalTeamOffer.subject",
            "be.msg.nationalTeamOffer.body",
            params(&[("nation", &nation_name)]),
        )
        .with_sender_i18n(
            "be.sender.footballFederation",
            "be.role.federationPresident",
        )
        .with_action(MessageAction {
            id: format!("respond_nt_{nation_id}"),
            label: String::new(),
            action_type: ActionType::ChooseOption {
                options: vec![
                    ActionOption {
                        id: "accept".to_string(),
                        label: String::new(),
                        description: String::new(),
                        label_key: Some("be.msg.nationalTeamOffer.accept".to_string()),
                        description_key: Some(
                            "be.msg.nationalTeamOffer.acceptDescription".to_string(),
                        ),
                    },
                    ActionOption {
                        id: "decline".to_string(),
                        label: String::new(),
                        description: String::new(),
                        label_key: Some("be.msg.nationalTeamOffer.decline".to_string()),
                        description_key: Some(
                            "be.msg.nationalTeamOffer.declineDescription".to_string(),
                        ),
                    },
                ],
            },
            resolved: false,
            label_key: Some("be.msg.event.respond".to_string()),
        });

    info!(
        "[national_team_offers] Sent invite from {} to {} (rep: {})",
        nation_name,
        game.manager.full_name(),
        game.manager.reputation
    );

    game.messages.push(msg);
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NationalTeamOfferResponseEffect {
    pub message: String,
    pub i18n_key: String,
    pub i18n_params: HashMap<String, String>,
}

fn effect(i18n_key: &str, nation_name: &str) -> NationalTeamOfferResponseEffect {
    NationalTeamOfferResponseEffect {
        message: String::new(),
        i18n_key: i18n_key.to_string(),
        i18n_params: params(&[("nation", nation_name)]),
    }
}

/// Accept a federation's invite: sets `Manager.national_team_id` and the
/// national team's `manager_id`. Does not touch `Manager.team_id` — the club
/// job, if any, is untouched.
pub fn hire_national_team_manager(game: &mut Game, nation_id: &str) -> Result<String, String> {
    let nation = game
        .national_teams
        .iter()
        .find(|n| n.id == nation_id)
        .ok_or_else(|| format!("National team {nation_id} not found"))?;
    if nation.manager_id.is_some() {
        return Err(format!("National team {nation_id} is not vacant"));
    }
    let nation_name = nation.name.clone();
    let manager_id = game.manager.id.clone();

    game.manager.hire_national_team(nation_id.to_string());
    if let Some(nation) = game.national_teams.iter_mut().find(|n| n.id == nation_id) {
        nation.manager_id = Some(manager_id);
    }
    game.sync_user_manager_record();

    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    game.news.push(crate::news::national_team_appointment_article(
        &game.manager.id,
        &game.manager.full_name(),
        nation_id,
        &nation_name,
        &today,
    ));

    info!(
        "[national_team_offers] {} appointed head coach of {}",
        game.manager.full_name(),
        nation_name
    );

    Ok(nation_name)
}

/// Handles accept/decline response to an inbox national-team offer message.
pub fn apply_national_team_offer_response(
    game: &mut Game,
    message_id: &str,
    action_id: &str,
    option_id: &str,
) -> Option<NationalTeamOfferResponseEffect> {
    if !message_id.starts_with(MESSAGE_PREFIX) {
        return None;
    }

    let nation_id = game
        .messages
        .iter()
        .find(|m| m.id == message_id)
        .and_then(|m| m.context.team_id.clone())?;
    let nation_name = game
        .national_teams
        .iter()
        .find(|n| n.id == nation_id)
        .map(|n| n.name.clone())
        .unwrap_or_default();

    if let Some(msg) = game.messages.iter_mut().find(|m| m.id == message_id)
        && let Some(action) = msg.actions.iter_mut().find(|a| a.id == action_id)
    {
        action.resolved = true;
    }

    match option_id {
        "accept" => {
            if game.manager.national_team_id.as_deref() == Some(nation_id.as_str()) {
                return Some(effect(
                    "be.msg.nationalTeamOffer.effects.alreadyEmployed",
                    &nation_name,
                ));
            }
            match hire_national_team_manager(game, &nation_id) {
                Ok(name) => Some(effect("be.msg.nationalTeamOffer.effects.accepted", &name)),
                Err(e) if e.contains("is not vacant") => Some(effect(
                    "be.msg.nationalTeamOffer.effects.unavailable",
                    &nation_name,
                )),
                Err(_) => Some(effect(
                    "be.msg.nationalTeamOffer.effects.failed",
                    &nation_name,
                )),
            }
        }
        "decline" => Some(effect(
            "be.msg.nationalTeamOffer.effects.declined",
            &nation_name,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use domain::team::Team;

    fn make_game(reputation: u32) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 11, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr1".to_string(),
            "Alex".to_string(),
            "Boss".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.reputation = reputation;
        manager.hire("team1".to_string());

        let mut team1 = Team::new(
            "team1".to_string(),
            "Test FC".to_string(),
            "TST".to_string(),
            "England".to_string(),
            "Testville".to_string(),
            "Test Ground".to_string(),
            20_000,
        );
        team1.manager_id = Some("mgr1".to_string());

        let mut game = Game::new(clock, manager, vec![team1], vec![], vec![], vec![]);
        game.national_teams = vec![
            NationalTeam::new(
                "nt-eng".to_string(),
                "England".to_string(),
                "ENG".to_string(),
                None,
            ),
            NationalTeam::new(
                "nt-bra".to_string(),
                "Brazil".to_string(),
                "BR".to_string(),
                None,
            ),
        ];
        game
    }

    #[test]
    fn eligible_when_within_reputation_gap_of_any_nation() {
        // Manager rep 500 matches both nations' default rep (500) exactly.
        let game = make_game(500);
        let eligible = find_eligible_nations(&game);
        assert!(eligible.contains(&"nt-eng".to_string()));
        assert!(eligible.contains(&"nt-bra".to_string()));
    }

    #[test]
    fn not_eligible_when_reputation_gap_too_wide() {
        let mut game = make_game(10);
        // Push both nations far outside even the widened 300 gap.
        game.national_teams[0].reputation = 900;
        game.national_teams[1].reputation = 900;
        assert!(find_eligible_nations(&game).is_empty());
    }

    #[test]
    fn eligible_for_a_foreign_nation_with_no_prior_link_when_reputation_matches() {
        // Manager has never worked in Brazil or holds Brazilian nationality —
        // reputation match alone must still make Brazil eligible.
        let game = make_game(500);
        let eligible = find_eligible_nations(&game);
        assert!(
            eligible.contains(&"nt-bra".to_string()),
            "any nation within the reputation gap should qualify, not just the manager's own"
        );
    }

    #[test]
    fn check_national_team_offers_sends_invite_once_threshold_elapses() {
        let mut game = make_game(600);
        game.days_since_last_national_team_offer = Some(200);

        check_national_team_offers(&mut game);

        let offers: Vec<_> = game
            .messages
            .iter()
            .filter(|m| m.id.starts_with(MESSAGE_PREFIX))
            .collect();
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].context.team_id.as_deref(), Some("nt-eng"));
    }

    #[test]
    fn hire_national_team_manager_sets_both_sides_without_touching_club() {
        let mut game = make_game(600);
        let result = hire_national_team_manager(&mut game, "nt-eng");
        assert!(result.is_ok());
        assert_eq!(
            game.manager.national_team_id.as_deref(),
            Some("nt-eng")
        );
        assert_eq!(game.manager.team_id.as_deref(), Some("team1"), "club job must survive");
        assert_eq!(
            game.national_teams
                .iter()
                .find(|n| n.id == "nt-eng")
                .unwrap()
                .manager_id
                .as_deref(),
            Some("mgr1")
        );
    }

    #[test]
    fn hire_national_team_manager_rejects_occupied_post() {
        let mut game = make_game(600);
        game.national_teams[0].manager_id = Some("mgr-other".to_string());
        let result = hire_national_team_manager(&mut game, "nt-eng");
        assert!(result.is_err());
    }

    #[test]
    fn apply_national_team_offer_response_accept_hires_without_firing_club() {
        let mut game = make_game(600);
        let msg = InboxMessage::new(
            "nt_offer_nt-eng_2026-11-01".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "2026-11-01".to_string(),
        )
        .with_context(MessageContext {
            team_id: Some("nt-eng".to_string()),
            ..Default::default()
        })
        .with_action(MessageAction {
            id: "respond_nt_nt-eng".to_string(),
            label: String::new(),
            action_type: ActionType::ChooseOption { options: vec![] },
            resolved: false,
            label_key: None,
        });
        game.messages.push(msg);

        let effect = apply_national_team_offer_response(
            &mut game,
            "nt_offer_nt-eng_2026-11-01",
            "respond_nt_nt-eng",
            "accept",
        )
        .expect("effect");

        assert_eq!(effect.i18n_key, "be.msg.nationalTeamOffer.effects.accepted");
        assert_eq!(game.manager.national_team_id.as_deref(), Some("nt-eng"));
        assert_eq!(game.manager.team_id.as_deref(), Some("team1"));
    }

    #[test]
    fn apply_national_team_offer_response_decline_no_state_change() {
        let mut game = make_game(600);
        let msg = InboxMessage::new(
            "nt_offer_nt-eng_2026-11-01".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "2026-11-01".to_string(),
        )
        .with_context(MessageContext {
            team_id: Some("nt-eng".to_string()),
            ..Default::default()
        })
        .with_action(MessageAction {
            id: "respond_nt_nt-eng".to_string(),
            label: String::new(),
            action_type: ActionType::ChooseOption { options: vec![] },
            resolved: false,
            label_key: None,
        });
        game.messages.push(msg);

        let effect = apply_national_team_offer_response(
            &mut game,
            "nt_offer_nt-eng_2026-11-01",
            "respond_nt_nt-eng",
            "decline",
        )
        .expect("effect");

        assert_eq!(effect.i18n_key, "be.msg.nationalTeamOffer.effects.declined");
        assert!(game.manager.national_team_id.is_none());
    }

    #[test]
    fn ignores_non_national_team_offer_messages() {
        let mut game = make_game(600);
        let result = apply_national_team_offer_response(&mut game, "job_offer_team2_x", "a", "accept");
        assert!(result.is_none());
    }
}
