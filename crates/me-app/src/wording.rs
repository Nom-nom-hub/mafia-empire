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
