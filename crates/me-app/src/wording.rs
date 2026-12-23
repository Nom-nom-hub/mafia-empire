//! Shared wording for blocked actions on every screen.
//!
//! Rank and cost shortfalls use the same sentences as the Start a Job screen,
//! so Business, Property and Crew actions say plainly what is missing and how
//! to get it.

use me_core::ranks::CriminalRank;

use crate::world::{format_cents, rank_display};

/// Rank requirement label: met shows the threshold, unmet says where XP comes from.
pub fn rank_requirement(required: CriminalRank, current: CriminalRank) -> String {
    if current.at_least(required) {
        format!("Rank: {} or higher", rank_display(required))
    } else {
        format!(
            "Rank: needs {} — earn XP from jobs on the Start a Job screen (you are {})",
            rank_display(required),
            rank_display(current)
        )
    }
}

/// Cost part of a requirement: "`$X` — you have `$Y`. Collect income or do jobs first".
pub fn cost_shortfall(cost_cents: i64, have_cents: i64) -> String {
    format!(
        "{} — you have {}. Collect income or do jobs first",
        format_cents(cost_cents),
        format_cents(have_cents)
    )
}

/// Cost requirement label with a leading name such as "Price" or "Upfront cost".
pub fn cost_requirement(label: &str, cost_cents: i64, have_cents: i64) -> String {
    if have_cents >= cost_cents {
        format!("{label}: {}", format_cents(cost_cents))
    } else {
        format!("{label}: {}", cost_shortfall(cost_cents, have_cents))
    }
}

/// Role hire blocked label: the business is at its max staff cap.
pub fn staff_cap_reached(max_staff: u32) -> String {
    format!("At max staff ({max_staff} of {max_staff}).")
}

/// Role hire error: the business is at its max staff cap.
pub fn staff_cap_error(business: &str, max_staff: u32) -> String {
    format!("{business} is at max staff ({max_staff} of {max_staff}).")
}

/// Role hire blocked label: this role has no open slot.
pub fn role_full(max_staff: u32) -> String {
    format!("This role is full ({max_staff} of {max_staff}).")
}

/// Role hire error: this role has no open slot.
pub fn role_slots_full(business: &str, role: &str, max_staff: u32) -> String {
    format!("{business} has no open {role} slots ({max_staff} of {max_staff}).")
}

/// Property sale blocked while a lease is active.
pub fn property_leased_sell_block() -> String {
    "This property is leased. End the lease before you sell it.".to_owned()
}

/// Property sale error while a lease is active, with the time left.
pub fn property_leased_sell_error(property: &str, remaining: &str) -> String {
    format!("{property} is leased for another {remaining}. End the lease before you sell it.")
}

/// Property lease blocked while a lease is already active.
pub fn property_already_leased_block() -> String {
    "This property is already leased.".to_owned()
}

/// Property lease error while a lease is already active, with the time left.
pub fn property_already_leased_error(property: &str, remaining: &str) -> String {
    format!("{property} is already leased for another {remaining}.")
}
