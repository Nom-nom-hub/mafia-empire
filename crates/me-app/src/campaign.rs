//! Campaign Tracks: permanent perks bought with Empire Tokens earned by play.
//!
//! Tokens are never sold. Every track is a one-time purchase that changes real
//! rules: max energy, business and property income, crew slots, guard slots and
//! titles. The catalogue is static content in code so a save only stores the
//! ids of owned perks.

use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::persist_world;
use crate::proof::AppError;
use crate::world::{DashboardView, WorldError, WorldSave, build_dashboard, load_and_advance};

/// Base maximum energy for a new crew.
pub const BASE_MAX_ENERGY: u32 = 20;
/// Energy a new world starts with.
pub const STARTING_ENERGY: u32 = 20;
/// Energy regained every world tick (one minute).
pub const ENERGY_PER_TICK: u32 = 1;
/// Extra max energy per energy track perk.
pub const ENERGY_PER_PERK: u32 = 5;
/// Extra income per income track perk, in basis points (10%).
pub const INCOME_BONUS_BPS_PER_PERK: i32 = 1_000;
/// Base number of crew helpers a crew may keep.
pub const BASE_CREW_SLOTS: u32 = 4;
/// Base guard posts per district.
pub const BASE_GUARD_SLOTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerkBranch {
    Energy,
    Income,
    Crew,
    Guards,
    Titles,
}

impl PerkBranch {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Energy => "Energy",
            Self::Income => "Income",
            Self::Crew => "Crew",
            Self::Guards => "Guards",
            Self::Titles => "Titles",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerkDef {
    pub id: &'static str,
    pub branch: PerkBranch,
    pub name: &'static str,
    pub description: &'static str,
    pub effect_label: &'static str,
    pub cost_tokens: u32,
    pub requires: Option<&'static str>,
    pub title: Option<&'static str>,
}

/// Every permanent perk in the Campaign Tracks.
pub const PERK_DEFS: [PerkDef; 11] = [
    PerkDef {
        id: "energy_reserve_1",
        branch: PerkBranch::Energy,
        name: "Energy Reserve I",
        description: "A wider reserve means more jobs before the night runs dry.",
        effect_label: "+5 max energy",
        cost_tokens: 5,
        requires: None,
        title: None,
    },
    PerkDef {
        id: "energy_reserve_2",
        branch: PerkBranch::Energy,
        name: "Energy Reserve II",
        description: "Second wind for long sessions and busy score days.",
        effect_label: "+5 max energy (25 total)",
        cost_tokens: 10,
        requires: Some("energy_reserve_1"),
        title: None,
    },
    PerkDef {
        id: "income_ledger_1",
        branch: PerkBranch::Income,
        name: "Clean Books I",
        description: "Skim the books so every business and property posts more.",
        effect_label: "+10% business and property income",
        cost_tokens: 8,
        requires: None,
        title: None,
    },
    PerkDef {
        id: "income_ledger_2",
        branch: PerkBranch::Income,
        name: "Clean Books II",
        description: "A second set of books hides another slice from the tax office.",
        effect_label: "+10% income (20% total)",
        cost_tokens: 16,
        requires: Some("income_ledger_1"),
        title: None,
    },
    PerkDef {
        id: "crew_slot_1",
        branch: PerkBranch::Crew,
        name: "Crew Bunk I",
        description: "Room for one more helper on the payroll.",
        effect_label: "+1 crew slot",
        cost_tokens: 6,
        requires: None,
        title: None,
    },
    PerkDef {
        id: "crew_slot_2",
        branch: PerkBranch::Crew,
        name: "Crew Bunk II",
        description: "A second bunk keeps another pair of hands on call.",
        effect_label: "+1 crew slot (6 total)",
        cost_tokens: 12,
        requires: Some("crew_slot_1"),
        title: None,
    },
    PerkDef {
        id: "guard_slot_1",
        branch: PerkBranch::Guards,
        name: "Guard Post I",
        description: "One more guard officer on each district you hold.",
        effect_label: "+1 guard slot per district",
        cost_tokens: 6,
        requires: None,
        title: None,
    },
    PerkDef {
        id: "guard_slot_2",
        branch: PerkBranch::Guards,
        name: "Guard Post II",
        description: "Another guard post to make rival raids cost more.",
        effect_label: "+1 guard slot per district (5 total)",
        cost_tokens: 12,
        requires: Some("guard_slot_1"),
        title: None,
    },
    PerkDef {
        id: "title_street_boss",
        branch: PerkBranch::Titles,
        name: "Title: Street Boss",
        description: "The name people use when they talk about your block.",
        effect_label: "Title: Street Boss",
        cost_tokens: 10,
        requires: None,
        title: Some("Street Boss"),
    },
    PerkDef {
        id: "title_city_king",
        branch: PerkBranch::Titles,
        name: "Title: City King",
        description: "The docks, the banks and the clubs all know who runs things.",
        effect_label: "Title: City King",
        cost_tokens: 20,
        requires: Some("title_street_boss"),
        title: Some("City King"),
    },
    PerkDef {
        id: "title_sovereign",
        branch: PerkBranch::Titles,
        name: "Title: Sovereign of Vesper Bay",
        description: "The highest title a boss can carry in this city.",
        effect_label: "Title: Sovereign of Vesper Bay",
        cost_tokens: 30,
        requires: Some("title_city_king"),
        title: Some("Sovereign of Vesper Bay"),
    },
];

/// Default energy for saves written before the energy pool existed.
pub fn default_energy() -> u32 {
    STARTING_ENERGY
}

/// True when the save owns `perk_id`.
pub fn owns(save: &WorldSave, perk_id: &str) -> bool {
    save.campaign_perks.iter().any(|id| id == perk_id)
}

fn owned_count(save: &WorldSave, branch: PerkBranch) -> u32 {
    PERK_DEFS
        .iter()
        .filter(|def| def.branch == branch && owns(save, def.id))
        .count()
        .try_into()
        .unwrap_or(u32::MAX)
}

/// Maximum energy for this save, including Campaign Track perks.
pub fn energy_max(save: &WorldSave) -> u32 {
    BASE_MAX_ENERGY + owned_count(save, PerkBranch::Energy) * ENERGY_PER_PERK
}

/// Income bonus in basis points from Campaign Track perks.
pub fn income_bonus_bps(save: &WorldSave) -> i32 {
    i32::try_from(owned_count(save, PerkBranch::Income)).unwrap_or(0) * INCOME_BONUS_BPS_PER_PERK
}

/// Maximum crew helpers for this save, including Campaign Track perks.
pub fn crew_slots(save: &WorldSave) -> u32 {
    BASE_CREW_SLOTS + owned_count(save, PerkBranch::Crew)
}

/// Maximum guard posts per district for this save, including Campaign Track perks.
pub fn guard_slots(save: &WorldSave) -> u32 {
    BASE_GUARD_SLOTS + owned_count(save, PerkBranch::Guards)
}

/// The active title from the highest owned title perk, if any.
pub fn active_title(save: &WorldSave) -> Option<String> {
    if let Some(selected) = &save.selected_title {
        return Some(selected.clone());
    }
    PERK_DEFS
        .iter()
        .rev()
        .find(|def| def.branch == PerkBranch::Titles && owns(save, def.id))
        .and_then(|def| def.title)
        .map(str::to_owned)
}

/// One Campaign Track entry for the dashboard and the tracks panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignTrackView {
    pub id: String,
    pub branch: String,
    pub branch_label: String,
    pub name: String,
    pub description: String,
    pub effect_label: String,
    pub cost_tokens: u32,
    pub cost_display: String,
    pub owned: bool,
    pub available: bool,
    pub requires_label: Option<String>,
    pub lock_reason: Option<String>,
}

/// Requests and results for `buy_campaign_perk`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuyCampaignPerkRequest {
    pub perk_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignPerkNotice {
    pub action: String,
    pub perk_id: String,
    pub title: String,
    pub message: String,
    pub cost_tokens: u32,
    pub tokens_left: u32,
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignPerkResult {
    pub notice: CampaignPerkNotice,
    pub dashboard: Box<DashboardView>,
}

/// Build the Campaign Track list for the dashboard.
pub fn track_views(save: &WorldSave) -> Vec<CampaignTrackView> {
    let tokens = save.character.tokens;
    PERK_DEFS
        .iter()
        .map(|def| {
            let owned = owns(save, def.id);
            let requires_label = def.requires.and_then(|id| {
                PERK_DEFS
                    .iter()
                    .find(|candidate| candidate.id == id)
                    .map(|candidate| candidate.name.to_owned())
            });
            let lock_reason = if owned {
                None
            } else if let Some(required) = def.requires
                && !owns(save, required)
            {
                requires_label
                    .as_ref()
                    .map(|name| format!("Needs {name} first."))
            } else if tokens < def.cost_tokens {
                Some(format!(
                    "Needs {} tokens — you have {tokens}. Earn tokens by playing.",
                    def.cost_tokens
                ))
            } else {
                None
            };
            CampaignTrackView {
                id: def.id.to_owned(),
                branch: format!("{:?}", def.branch).to_lowercase(),
                branch_label: def.branch.label().to_owned(),
                name: def.name.to_owned(),
                description: def.description.to_owned(),
                effect_label: def.effect_label.to_owned(),
                cost_tokens: def.cost_tokens,
                cost_display: format!("{} tokens", def.cost_tokens),
                owned,
                available: !owned && lock_reason.is_none(),
                requires_label,
                lock_reason,
            }
        })
        .collect()
}

/// Buy one Campaign Track perk with earned Empire Tokens.
pub fn buy_campaign_perk(
    data_dir: &Path,
    request: &BuyCampaignPerkRequest,
) -> Result<CampaignPerkResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        buy_inner(conn, &mut loaded_ref.save, request.perk_id.trim())?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(CampaignPerkResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

pub(crate) fn buy_inner(
    _conn: &Connection,
    save: &mut WorldSave,
    perk_id: &str,
) -> Result<CampaignPerkNotice, AppError> {
    let def = PERK_DEFS
        .iter()
        .find(|candidate| candidate.id == perk_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown Campaign Track perk: {perk_id}.")))?;
    if owns(save, def.id) {
        return Err(WorldError::Plain(format!("{} is already owned.", def.name)).into());
    }
    if let Some(required) = def.requires
        && !owns(save, required)
    {
        let required_name = PERK_DEFS
            .iter()
            .find(|candidate| candidate.id == required)
            .map(|candidate| candidate.name)
            .unwrap_or(required);
        return Err(WorldError::Plain(format!("{} needs {required_name} first.", def.name)).into());
    }
    if save.character.tokens < def.cost_tokens {
        return Err(WorldError::Plain(format!(
            "{} costs {} Empire Tokens. You have {}. Tokens are earned by playing (milestones, first district, Boss of the City, raids repelled).",
            def.name, def.cost_tokens, save.character.tokens
        ))
        .into());
    }
    save.character.tokens = save.character.tokens.saturating_sub(def.cost_tokens);
    save.campaign_perks.push(def.id.to_owned());
    if let Some(title) = def.title {
        save.selected_title = Some(title.to_owned());
    }
    if def.id.starts_with("energy_reserve") {
        save.energy = save.energy.max(energy_max(save));
    }
    let message = format!(
        "{} is yours. {} Tokens left. {}",
        def.name, save.character.tokens, def.effect_label
    );
    Ok(CampaignPerkNotice {
        action: "campaign_perk".to_owned(),
        perk_id: def.id.to_owned(),
        title: format!("Unlocked {}", def.name),
        message,
        cost_tokens: def.cost_tokens,
        tokens_left: save.character.tokens,
        state_hash: String::new(),
    })
}
