//! The dashboard "Next moves" panel and its return hooks.
//!
//! Everything here is derived from real save state. The panel always offers
//! three useful actions, ranked by value per minute, and marks whether each one
//! costs energy. Return hooks show live timers for income, raids, crew events,
//! the daily contract, heat decay and rival moves.

use me_content::kinds::ContentPack;
use me_core::business::MAX_BUSINESS_TIER;
use me_core::time::{TICKS_PER_DAY, Tick, day_of};
use serde::{Deserialize, Serialize};

use crate::crew::HELPER_TRAIN_TICKS_PER_RANK;
use crate::ledger_ops::{balance_or_zero, business_pending_account, property_pending_account};
use crate::world::{
    WorldSave, business_upgrade_cost, claim_block_reason, format_cents, format_duration,
};

/// One action in the Next moves panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextMoveView {
    pub id: String,
    /// `job`, `collect`, `upgrade`, `claim`, `guard`, `bribe`, `crew`, `war`, `police`.
    pub kind: String,
    pub title: String,
    pub detail: String,
    /// Expected value, in plain words.
    pub value_label: String,
    /// When the move is ready: always "Ready now" for actions in this panel.
    pub time_label: String,
    pub ready: bool,
    /// True when the move spends energy.
    pub costs_energy: bool,
    /// Screen route to open when the move needs a choice.
    pub route: String,
    /// Optional direct engine command that changes state. Shape:
    /// `{"command": "...", "target": "...", "targetKind": "..."}`.
    pub action: Option<NextMoveActionView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextMoveActionView {
    pub command: String,
    pub target: String,
    #[serde(default)]
    pub target_kind: Option<String>,
}

/// One live reason to come back to the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnHookView {
    pub id: String,
    /// `income`, `raid`, `crew`, `contract`, `heat`, `rival`.
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub time_label: String,
    pub ready: bool,
}

/// Crew loyalty list for the Loyalty panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoyaltyPanelView {
    pub overall_bps: i32,
    pub overall_display: String,
    pub state: String,
    pub note: String,
    pub members: Vec<CrewLoyaltyView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrewLoyaltyView {
    pub name: String,
    pub role: String,
    pub loyalty_bps: i32,
    pub loyalty_display: String,
    pub state: String,
    pub note: String,
}

/// Respect standing against the five rivals for the Respect panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespectPanelView {
    pub respect: i64,
    pub next_goal_label: String,
    pub how_to: Vec<String>,
    pub standing: Vec<RespectStandingView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespectStandingView {
    pub rival_id: String,
    pub rival_name: String,
    pub share_display: String,
    pub rival_respect: i64,
    pub standing: String,
}

struct Candidate {
    view: NextMoveView,
    value_per_minute: i64,
    free: bool,
}

fn loyalty_state(bps: i32) -> &'static str {
    if bps >= 7_000 {
        "Loyal"
    } else if bps >= 3_000 {
        "Steady"
    } else {
        "Wavering"
    }
}

fn loyalty_note(bps: i32) -> &'static str {
    if bps >= 7_000 {
        "Pays on time, shares the wins and keeps quiet."
    } else if bps >= 3_000 {
        "Will follow orders. Pay wages and win to build confidence."
    } else {
        "Low confidence: a crew member refuses orders and may leak to the police. Pay wages and win jobs to rebuild."
    }
}

pub fn build_loyalty_panel(save: &WorldSave) -> LoyaltyPanelView {
    let overall = save.character.loyalty_bps;
    let mut members: Vec<CrewLoyaltyView> = Vec::new();
    for (index, helper) in save.helpers.iter().enumerate() {
        let offset = match index % 4 {
            0 => 0,
            1 => 200,
            2 => -300,
            _ => 100,
        };
        let bps = (overall + offset).clamp(0, 10_000);
        members.push(CrewLoyaltyView {
            name: helper.name.clone(),
            role: helper.role.clone(),
            loyalty_bps: bps,
            loyalty_display: format!("{}%", bps / 100),
            state: loyalty_state(bps).to_owned(),
            note: loyalty_note(bps).to_owned(),
        });
    }
    if let Some(org) = &save.organization {
        for member in &org.members {
            if member.leader {
                continue;
            }
            members.push(CrewLoyaltyView {
                name: member.name.clone(),
                role: member.rank_name.clone(),
                loyalty_bps: overall,
                loyalty_display: format!("{}%", overall / 100),
                state: loyalty_state(overall).to_owned(),
                note: loyalty_note(overall).to_owned(),
            });
        }
    }
    LoyaltyPanelView {
        overall_bps: overall,
        overall_display: format!("{}%", overall / 100),
        state: loyalty_state(overall).to_owned(),
        note: loyalty_note(overall).to_owned(),
        members,
    }
}

pub fn build_respect_panel(save: &WorldSave) -> RespectPanelView {
    let respect = save
        .organization
        .as_ref()
        .map(|org| org.respect)
        .unwrap_or(0);
    let total_districts = save.districts.len().max(1) as i64;
    let standing = save
        .ai_organizations
        .iter()
        .map(|ai| {
            let held = save
                .districts
                .iter()
                .filter(|d| d.controller_org_id.as_deref() == Some(ai.id.as_str()))
                .count() as i64;
            let share_bps = held * 10_000 / total_districts;
            let share_display = format!("{}.{}%", share_bps / 100, (share_bps % 100) / 10);
            let rival_respect = held * 10 + i64::from(ai.businesses_owned) * 2;
            let standing = if respect >= rival_respect + 10 {
                "Ahead".to_owned()
            } else if respect + 10 >= rival_respect {
                "Close".to_owned()
            } else {
                "Behind".to_owned()
            };
            RespectStandingView {
                rival_id: ai.id.clone(),
                rival_name: ai.name.clone(),
                share_display,
                rival_respect,
                standing,
            }
        })
        .collect();
    RespectPanelView {
        respect,
        next_goal_label: if respect >= 10 {
            "War declarations need 10 respect: met.".to_owned()
        } else {
            format!("War declarations need 10 respect: {} more.", 10 - respect)
        },
        how_to: vec![
            "Win jobs: each successful job adds respect equal to its tier (1 to 5).".to_owned(),
            "Take districts: claiming a district adds +10 respect, and each day you hold one adds +1.".to_owned(),
            "Win wars: taking a district from a rival adds +5 respect, and declaring war needs 10 respect.".to_owned(),
            "Make peace: high respect raises a rival's truce score so it accepts a truce sooner.".to_owned(),
        ],
        standing,
    }
}

pub fn build_next_moves(
    save: &WorldSave,
    pack: &ContentPack,
) -> (Vec<NextMoveView>, Vec<ReturnHookView>) {
    let tick = save.tick;
    let cash = balance_or_zero(&save.ledger, &save.character.cash_account);
    let org_id = save.organization.as_ref().map(|org| org.id.as_str());
    let next_day_tick = (day_of(Tick::from_ticks(tick)) + 1) * TICKS_PER_DAY;
    let next_day_seconds = next_day_tick.saturating_sub(tick) * 60;
    let (contract_id, contract_expires) = crate::jobs::daily_contract(save);
    let contract_name = pack
        .crimes
        .iter()
        .find(|crime| crime.id == contract_id)
        .map(|crime| crime.name.clone())
        .unwrap_or_else(|| contract_id.clone());

    let mut candidates: Vec<Candidate> = Vec::new();
    let mut free_candidates: Vec<Candidate> = Vec::new();

    // Ready jobs, valued by expected payout per minute until repeat.
    if let Ok(jobs) = crate::jobs::build_jobs_view(save) {
        for job in jobs.jobs.iter().filter(|job| job.available) {
            let midpoint = (job.payout_min_cents + job.payout_max_cents) / 2;
            let mut expected = midpoint * i64::from(job.success_chance_bps) / 10_000;
            if job.daily_contract {
                expected = expected * 12_500 / 10_000;
            }
            let repeat_minutes = 1 + i64::from(job.cooldown_ticks);
            let per_minute = expected / repeat_minutes;
            let contract_tag = if job.daily_contract {
                " · daily contract +25%"
            } else {
                ""
            };
            let view = NextMoveView {
                id: format!("job:{}", job.def_id),
                kind: "job".to_owned(),
                title: format!("Run {}", job.name),
                detail: format!(
                    "{} · {} · {} energy · {} heat{}",
                    job.category_label,
                    job.success_display,
                    job.energy_cost,
                    job.heat_gain,
                    contract_tag
                ),
                value_label: format!("~{} expected", format_cents(expected)),
                time_label: "Ready now".to_owned(),
                ready: true,
                costs_energy: true,
                route: "/crimes".to_owned(),
                action: Some(NextMoveActionView {
                    command: "start_job".to_owned(),
                    target: job.def_id.clone(),
                    target_kind: None,
                }),
            };
            candidates.push(Candidate {
                view,
                value_per_minute: per_minute,
                free: false,
            });
        }
    }

    // Pending income: collect it now for free.
    for business in &save.businesses {
        let owned = (business.owner_type == "character" && business.owner_id == save.character.id)
            || (business.owner_type == "org" && Some(business.owner_id.as_str()) == org_id);
        if !owned {
            continue;
        }
        let pending = balance_or_zero(&save.ledger, &business_pending_account(&business.id));
        if pending <= 0 {
            continue;
        }
        let view = NextMoveView {
            id: format!("collect:business:{}", business.id),
            kind: "collect".to_owned(),
            title: format!("Collect {}", business.name),
            detail: format!(
                "{} is waiting in the holding account. Collecting costs no energy.",
                format_cents(pending)
            ),
            value_label: format_cents(pending),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/businesses".to_owned(),
            action: Some(NextMoveActionView {
                command: "collect_income".to_owned(),
                target: business.id.clone(),
                target_kind: Some("business".to_owned()),
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: pending,
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: pending,
            free: true,
        });
        free_candidates.push(candidate);
    }
    for property in &save.properties {
        let owned = (property.owner_type == "character" && property.owner_id == save.character.id)
            || (property.owner_type == "org" && Some(property.owner_id.as_str()) == org_id);
        if !owned {
            continue;
        }
        let pending = balance_or_zero(&save.ledger, &property_pending_account(&property.id));
        if pending <= 0 {
            continue;
        }
        let view = NextMoveView {
            id: format!("collect:property:{}", property.id),
            kind: "collect".to_owned(),
            title: format!("Collect {}", property.name),
            detail: format!(
                "{} in property income is ready. Collecting costs no energy.",
                format_cents(pending)
            ),
            value_label: format_cents(pending),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/properties".to_owned(),
            action: Some(NextMoveActionView {
                command: "collect_income".to_owned(),
                target: property.id.clone(),
                target_kind: Some("property".to_owned()),
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: pending,
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: pending,
            free: true,
        });
        free_candidates.push(candidate);
    }

    // Business upgrades that are affordable now.
    for business in &save.businesses {
        let owned = (business.owner_type == "character" && business.owner_id == save.character.id)
            || (business.owner_type == "org" && Some(business.owner_id.as_str()) == org_id);
        if !owned || business.tier >= MAX_BUSINESS_TIER {
            continue;
        }
        let Some(def) = pack.businesses.iter().find(|def| def.id == business.def_id) else {
            continue;
        };
        let next_tier = business.tier + 1;
        let Some(cost) = business_upgrade_cost(def, next_tier) else {
            continue;
        };
        if business.owner_type != "character" {
            // Crew-owned upgrades are done from the Businesses screen.
            continue;
        }
        if balance_or_zero(&save.ledger, &save.character.cash_account) < cost {
            continue;
        }
        let gain_per_day = (business.net_cents_per_day.max(0) / 4).max(1);
        let view = NextMoveView {
            id: format!("upgrade:{}", business.id),
            kind: "upgrade".to_owned(),
            title: format!("Upgrade {}", business.name),
            detail: format!(
                "Tier {} for {}. Raises daily income; costs no energy.",
                next_tier,
                format_cents(cost)
            ),
            value_label: format!("+{}/day", format_cents(gain_per_day)),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/businesses".to_owned(),
            action: Some(NextMoveActionView {
                command: "upgrade_business".to_owned(),
                target: business.id.clone(),
                target_kind: None,
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: gain_per_day / 1_440 + 10,
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: candidate.value_per_minute,
            free: true,
        });
        free_candidates.push(candidate);
    }

    // Districts that can be claimed now.
    for district in &save.districts {
        let Some(def) = pack
            .districts
            .iter()
            .find(|def| def.id == district.district_id)
        else {
            continue;
        };
        if claim_block_reason(save, def, district, cash).is_some() {
            continue;
        }
        let value = def.base_output_cents_per_day / 1_440 + 50;
        let view = NextMoveView {
            id: format!("claim:{}", district.district_id),
            kind: "claim".to_owned(),
            title: format!("Claim {}", district.name),
            detail: format!(
                "Take control for {}. Adds +10 respect and district income. Costs no energy.",
                format_cents(def.claim_cost_cents)
            ),
            value_label: format!("{}/day base", format_cents(def.base_output_cents_per_day)),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/territory".to_owned(),
            action: Some(NextMoveActionView {
                command: "claim_district".to_owned(),
                target: district.district_id.clone(),
                target_kind: None,
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: value,
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: value,
            free: true,
        });
        free_candidates.push(candidate);
    }

    // Guard a controlled district when a post is open and the hire fee is covered.
    let guard_fee = me_content::catalogue::GUARD_TIER_HIRE_COST_CENTS[0];
    let guard_slots = crate::campaign::guard_slots(save);
    for district in &save.districts {
        if district.controller_type != "org" {
            continue;
        }
        let current = save
            .guard_posts
            .get(&district.district_id)
            .copied()
            .unwrap_or(0);
        if current >= guard_slots || cash < guard_fee {
            continue;
        }
        let view = NextMoveView {
            id: format!("guard:{}", district.district_id),
            kind: "guard".to_owned(),
            title: format!("Post a guard in {}", district.name),
            detail: format!(
                "Hire a Rookie guard for {}. Raises raid defence; costs no energy.",
                format_cents(guard_fee)
            ),
            value_label: "Raid defence".to_owned(),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/territory".to_owned(),
            action: Some(NextMoveActionView {
                command: "guard_district".to_owned(),
                target: district.district_id.clone(),
                target_kind: None,
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: 75,
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: 75,
            free: true,
        });
        free_candidates.push(candidate);
    }

    // Bribe a cop when a live investigation can be paid off.
    let police = crate::police::build_police_view(save);
    for investigation in police.investigations.iter().filter(|inv| inv.can_bribe) {
        let value = 1_000_000 / investigation.bribe_cost_cents.max(1);
        let view = NextMoveView {
            id: format!("bribe:{}", investigation.district_id),
            kind: "bribe".to_owned(),
            title: format!("Bribe the cop on {}", investigation.district_name),
            detail: format!(
                "Pay {} to slow the {} investigation. Costs no energy.",
                investigation.bribe_cost_display, investigation.stage_label
            ),
            value_label: "Cuts police heat".to_owned(),
            time_label: "Ready now".to_owned(),
            ready: true,
            costs_energy: false,
            route: "/police".to_owned(),
            action: Some(NextMoveActionView {
                command: "bribe_official".to_owned(),
                target: investigation.district_id.clone(),
                target_kind: None,
            }),
        };
        let candidate = Candidate {
            view,
            value_per_minute: value.max(20),
            free: true,
        };
        candidates.push(Candidate {
            view: candidate.view.clone(),
            value_per_minute: value.max(20),
            free: true,
        });
        free_candidates.push(candidate);
    }

    // Crew orders: always available on a real screen, no energy cost.
    let crew_value = if save
        .helpers
        .iter()
        .any(|helper| helper.assigned_crime.is_none())
    {
        60
    } else {
        25
    };
    let crew_detail = if save
        .helpers
        .iter()
        .any(|helper| helper.assigned_crime.is_none())
    {
        "A helper is waiting for orders. Assign, train or hire crew. Costs no energy."
    } else {
        "Train skills, hire helpers or assign jobs. Costs no energy."
    };
    let crew_view = NextMoveView {
        id: "crew:orders".to_owned(),
        kind: "crew".to_owned(),
        title: "Give crew orders".to_owned(),
        detail: crew_detail.to_owned(),
        value_label: "No energy".to_owned(),
        time_label: "Ready now".to_owned(),
        ready: true,
        costs_energy: false,
        route: "/crew".to_owned(),
        action: None,
    };
    let crew_candidate = Candidate {
        view: crew_view,
        value_per_minute: crew_value,
        free: true,
    };
    candidates.push(Candidate {
        view: crew_candidate.view.clone(),
        value_per_minute: crew_candidate.value_per_minute,
        free: true,
    });
    free_candidates.push(crew_candidate);

    // War and police screens are always real next moves.
    let war_view = NextMoveView {
        id: "war:plan".to_owned(),
        kind: "war".to_owned(),
        title: "Plan a war move".to_owned(),
        detail: "Declare war, demand tribute or offer a truce. Costs no energy.".to_owned(),
        value_label: "No energy".to_owned(),
        time_label: "Ready now".to_owned(),
        ready: true,
        costs_energy: false,
        route: "/wars".to_owned(),
        action: None,
    };
    candidates.push(Candidate {
        view: war_view,
        value_per_minute: 15,
        free: true,
    });
    let police_view = NextMoveView {
        id: "police:review".to_owned(),
        kind: "police".to_owned(),
        title: "Work the police heat".to_owned(),
        detail: "Lay low, hire a lawyer or pay a fixer. Costs no energy.".to_owned(),
        value_label: "No energy".to_owned(),
        time_label: "Ready now".to_owned(),
        ready: true,
        costs_energy: false,
        route: "/police".to_owned(),
        action: None,
    };
    candidates.push(Candidate {
        view: police_view,
        value_per_minute: 12,
        free: true,
    });

    // Rank by value per minute, ready first, then take the best three.
    candidates.sort_by(|a, b| {
        b.view
            .ready
            .cmp(&a.view.ready)
            .then_with(|| b.value_per_minute.cmp(&a.value_per_minute))
            .then_with(|| a.view.id.cmp(&b.view.id))
    });
    let mut chosen: Vec<Candidate> = candidates.into_iter().take(3).collect();
    if !chosen.iter().any(|candidate| candidate.free) {
        free_candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.value_per_minute));
        if let (Some(free), Some(slot)) = (free_candidates.into_iter().next(), chosen.last_mut()) {
            *slot = free;
        }
    }
    let next_moves = chosen.into_iter().map(|candidate| candidate.view).collect();

    // Return hooks: live timers only, built from real state.
    let mut hooks: Vec<ReturnHookView> = Vec::new();
    let pending_total: i64 = save
        .businesses
        .iter()
        .filter(|b| {
            (b.owner_type == "character" && b.owner_id == save.character.id)
                || (b.owner_type == "org" && Some(b.owner_id.as_str()) == org_id)
        })
        .map(|b| balance_or_zero(&save.ledger, &business_pending_account(&b.id)))
        .sum::<i64>()
        + save
            .properties
            .iter()
            .filter(|p| {
                (p.owner_type == "character" && p.owner_id == save.character.id)
                    || (p.owner_type == "org" && Some(p.owner_id.as_str()) == org_id)
            })
            .map(|p| balance_or_zero(&save.ledger, &property_pending_account(&p.id)))
            .sum::<i64>();
    if pending_total > 0 {
        hooks.push(ReturnHookView {
            id: "income".to_owned(),
            kind: "income".to_owned(),
            title: "Income ready to collect".to_owned(),
            detail: format!(
                "{} is waiting in holding accounts.",
                format_cents(pending_total)
            ),
            time_label: "Ready now".to_owned(),
            ready: true,
        });
    }
    if let Some(next) = save
        .investigations
        .iter()
        .filter(|inv| inv.stage_ends_tick > tick)
        .min_by_key(|inv| inv.stage_ends_tick)
    {
        let seconds = (next.stage_ends_tick - tick) * 60;
        hooks.push(ReturnHookView {
            id: "raid".to_owned(),
            kind: "raid".to_owned(),
            title: format!("Police {} on {}", next.stage, next.district_name),
            detail: format!(
                "The next stage lands in {}. Bribe, lay low or hire a lawyer.",
                format_duration(seconds)
            ),
            time_label: format_duration(seconds),
            ready: false,
        });
    }
    if let Some(helper) = save
        .helpers
        .iter()
        .filter(|helper| helper.training_ticks > 0)
        .min_by_key(|helper| HELPER_TRAIN_TICKS_PER_RANK.saturating_sub(helper.training_ticks))
    {
        let left = HELPER_TRAIN_TICKS_PER_RANK.saturating_sub(helper.training_ticks);
        hooks.push(ReturnHookView {
            id: "crew".to_owned(),
            kind: "crew".to_owned(),
            title: format!("Crew training: {}", helper.name),
            detail: format!(
                "Reaches skill rank {} in {}.",
                helper.skill_rank + 1,
                format_duration(u64::from(left) * 60)
            ),
            time_label: format_duration(u64::from(left) * 60),
            ready: false,
        });
    } else if !save.helpers.is_empty()
        || save
            .organization
            .as_ref()
            .is_some_and(|org| org.members.len() > 1)
    {
        hooks.push(ReturnHookView {
            id: "crew".to_owned(),
            kind: "crew".to_owned(),
            title: "Crew wages due".to_owned(),
            detail: "Daily helper and staff wages leave the wallet at the next day boundary."
                .to_owned(),
            time_label: format_duration(next_day_seconds),
            ready: false,
        });
    }
    hooks.push(ReturnHookView {
        id: "contract".to_owned(),
        kind: "contract".to_owned(),
        title: format!("Daily contract: {contract_name}"),
        detail: "Pays a +25% payout bonus until the next day boundary.".to_owned(),
        time_label: format!(
            "Expires in {}",
            format_duration(contract_expires.saturating_sub(tick) * 60)
        ),
        ready: false,
    });
    if save.character.heat > 0 {
        hooks.push(ReturnHookView {
            id: "heat".to_owned(),
            kind: "heat".to_owned(),
            title: "Police heat dropping".to_owned(),
            detail: format!(
                "Heat {} falls at the next day boundary.",
                save.character.heat
            ),
            time_label: format_duration(next_day_seconds),
            ready: false,
        });
    }
    hooks.push(ReturnHookView {
        id: "rival".to_owned(),
        kind: "rival".to_owned(),
        title: "Rival crews make their move".to_owned(),
        detail: "Rivals claim, upgrade or raid at the next day boundary.".to_owned(),
        time_label: format_duration(next_day_seconds),
        ready: false,
    });

    (next_moves, hooks)
}
