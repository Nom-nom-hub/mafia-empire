//! Property ownership, maintenance and valuation.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::MoneyCents;
use crate::time::Tick;

/// Lowest accepted district valuation modifier: 50%.
pub const MIN_DISTRICT_MODIFIER_BPS: i32 = 5_000;
/// Highest accepted district valuation modifier: 150%.
pub const MAX_DISTRICT_MODIFIER_BPS: i32 = 15_000;
/// Share of upgrade cost kept in the valuation, in basis points (70%).
const UPGRADE_VALUE_BPS: i64 = 7_000;

/// The nine property classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyClass {
    Apartment,
    House,
    Mansion,
    Safehouse,
    Warehouse,
    Office,
    Commercial,
    Nightclub,
    Industrial,
}

/// Every property class, in a fixed order.
pub const ALL_PROPERTY_CLASSES: [PropertyClass; 9] = [
    PropertyClass::Apartment,
    PropertyClass::House,
    PropertyClass::Mansion,
    PropertyClass::Safehouse,
    PropertyClass::Warehouse,
    PropertyClass::Office,
    PropertyClass::Commercial,
    PropertyClass::Nightclub,
    PropertyClass::Industrial,
];

impl PropertyClass {
    /// Stable id used in content files and saves.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Apartment => "apartment",
            Self::House => "house",
            Self::Mansion => "mansion",
            Self::Safehouse => "safehouse",
            Self::Warehouse => "warehouse",
            Self::Office => "office",
            Self::Commercial => "commercial",
            Self::Nightclub => "nightclub",
            Self::Industrial => "industrial",
        }
    }

    /// Weekly upkeep as a share of value, in basis points (2% to 8%).
    pub const fn upkeep_bps_per_week(self) -> i32 {
        match self {
            Self::Apartment => 200,
            Self::House => 250,
            Self::Safehouse => 350,
            Self::Warehouse => 300,
            Self::Office => 300,
            Self::Commercial => 450,
            Self::Industrial => 500,
            Self::Nightclub => 550,
            Self::Mansion => 700,
        }
    }
}

/// Who owns a property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind {
    Personal,
    Organization,
}

/// Ownership state of one property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ownership {
    /// Owned by a character.
    Personal(String),
    /// Owned by an organization.
    Organization(String),
    /// Leased by a character or organization until a tick.
    Leased {
        kind: OwnerKind,
        owner_id: String,
        until_tick: Tick,
    },
    /// Seized by the city (police). It can only leave this state by auction.
    City,
}

impl Ownership {
    /// Owner id for owned and leased properties, `None` for city-held ones.
    pub fn owner_id(&self) -> Option<&str> {
        match self {
            Self::Personal(id) | Self::Organization(id) => Some(id),
            Self::Leased { owner_id, .. } => Some(owner_id),
            Self::City => None,
        }
    }

    /// True when the property is leased.
    pub fn is_leased(&self) -> bool {
        matches!(self, Self::Leased { .. })
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PropertyError {
    #[error("{0} must not be negative")]
    NegativeAmount(&'static str),
    #[error(
        "district modifier {0} bps is outside {MIN_DISTRICT_MODIFIER_BPS}..={MAX_DISTRICT_MODIFIER_BPS}"
    )]
    DistrictModifierOutOfRange(i32),
    #[error("property is leased until tick {until_tick}")]
    LeaseActive { until_tick: Tick },
    #[error("a city-seized property cannot be sold or given away; it goes to auction")]
    SeizedCannotTransfer,
    #[error("a new lease must end after the current tick")]
    InvalidLeaseTerm,
    #[error("property arithmetic overflow")]
    Overflow,
}

/// Daily upkeep: `value * weekly_bps / 10000 / 7`, rounded half up at each step.
pub fn property_daily_upkeep(
    value_cents: MoneyCents,
    class: PropertyClass,
) -> Result<MoneyCents, PropertyError> {
    if value_cents.cents() < 0 {
        return Err(PropertyError::NegativeAmount("value_cents"));
    }
    let weekly = (i128::from(value_cents.cents()) * i128::from(class.upkeep_bps_per_week())
        + 5_000)
        / 10_000;
    let daily = (weekly + 3) / 7;
    i64::try_from(daily)
        .map(MoneyCents::from_cents)
        .map_err(|_| PropertyError::Overflow)
}

/// Valuation: `(purchase + 70% of upgrades) * district_modifier`, half up.
pub fn property_valuation(
    purchase_cents: MoneyCents,
    upgrade_cents: MoneyCents,
    district_modifier_bps: i32,
) -> Result<MoneyCents, PropertyError> {
    if purchase_cents.cents() < 0 {
        return Err(PropertyError::NegativeAmount("purchase_cents"));
    }
    if upgrade_cents.cents() < 0 {
        return Err(PropertyError::NegativeAmount("upgrade_cents"));
    }
    if !(MIN_DISTRICT_MODIFIER_BPS..=MAX_DISTRICT_MODIFIER_BPS).contains(&district_modifier_bps) {
        return Err(PropertyError::DistrictModifierOutOfRange(
            district_modifier_bps,
        ));
    }
    let kept_upgrades =
        (i128::from(upgrade_cents.cents()) * i128::from(UPGRADE_VALUE_BPS) + 5_000) / 10_000;
    let base = i128::from(purchase_cents.cents()) + kept_upgrades;
    let value = (base * i128::from(district_modifier_bps) + 5_000) / 10_000;
    i64::try_from(value)
        .map(MoneyCents::from_cents)
        .map_err(|_| PropertyError::Overflow)
}

/// True when the ownership can move to a new owner at `at_tick`.
pub fn can_transfer(ownership: &Ownership, at_tick: Tick) -> bool {
    match ownership {
        Ownership::Personal(_) | Ownership::Organization(_) => true,
        Ownership::Leased { until_tick, .. } => at_tick >= *until_tick,
        Ownership::City => false,
    }
}

/// Move a property to a new owner, if the current ownership allows it.
pub fn transfer(
    ownership: &Ownership,
    new_owner: Ownership,
    at_tick: Tick,
) -> Result<Ownership, PropertyError> {
    match ownership {
        Ownership::City => return Err(PropertyError::SeizedCannotTransfer),
        Ownership::Leased { until_tick, .. } if at_tick < *until_tick => {
            return Err(PropertyError::LeaseActive {
                until_tick: *until_tick,
            });
        }
        Ownership::Personal(_) | Ownership::Organization(_) | Ownership::Leased { .. } => {}
    }
    if let Ownership::Leased { until_tick, .. } = &new_owner
        && *until_tick <= at_tick
    {
        return Err(PropertyError::InvalidLeaseTerm);
    }
    Ok(new_owner)
}

/// Police seizure: any ownership becomes city-held.
pub fn seize(_ownership: &Ownership) -> Ownership {
    Ownership::City
}

/// True when available cash does not cover the daily upkeep.
pub fn is_delinquent(available_cash: MoneyCents, daily_upkeep: MoneyCents) -> bool {
    available_cash.cents() < daily_upkeep.cents()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_are_unique_and_upkeep_is_between_two_and_eight_percent() {
        let mut ids: Vec<&str> = ALL_PROPERTY_CLASSES
            .iter()
            .map(|class| class.id())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ALL_PROPERTY_CLASSES.len());
        for class in ALL_PROPERTY_CLASSES {
            let bps = class.upkeep_bps_per_week();
            assert!((200..=800).contains(&bps), "{class:?} = {bps}");
        }
    }

    #[test]
    fn daily_upkeep_uses_the_class_rate() {
        let value = MoneyCents::from_cents(1_000_000); // $10,000.00
        // Apartment: 2% weekly = 20,000 cents; daily = round(20000 / 7) = 2,857
        assert_eq!(
            property_daily_upkeep(value, PropertyClass::Apartment),
            Ok(MoneyCents::from_cents(2_857))
        );
        // Mansion: 7% weekly = 70,000 cents; daily = 10,000
        assert_eq!(
            property_daily_upkeep(value, PropertyClass::Mansion),
            Ok(MoneyCents::from_cents(10_000))
        );
        // Warehouse: 3% weekly = 30,000; daily = round(30000 / 7) = 4,286
        assert_eq!(
            property_daily_upkeep(value, PropertyClass::Warehouse),
            Ok(MoneyCents::from_cents(4_286))
        );
    }

    #[test]
    fn daily_upkeep_rejects_negative_values_and_handles_zero() {
        assert_eq!(
            property_daily_upkeep(MoneyCents::from_cents(-1), PropertyClass::House),
            Err(PropertyError::NegativeAmount("value_cents"))
        );
        assert_eq!(
            property_daily_upkeep(MoneyCents::ZERO, PropertyClass::House),
            Ok(MoneyCents::ZERO)
        );
    }

    #[test]
    fn valuation_keeps_seventy_percent_of_upgrades_and_applies_district_modifier() {
        let purchase = MoneyCents::from_cents(10_000_000);
        let upgrades = MoneyCents::from_cents(2_000_000);
        assert_eq!(
            property_valuation(purchase, upgrades, 10_000),
            Ok(MoneyCents::from_cents(11_400_000))
        );
        assert_eq!(
            property_valuation(purchase, upgrades, 12_000),
            Ok(MoneyCents::from_cents(13_680_000))
        );
        assert_eq!(
            property_valuation(purchase, upgrades, 5_000),
            Ok(MoneyCents::from_cents(5_700_000))
        );
    }

    #[test]
    fn valuation_rejects_bad_inputs() {
        let value = MoneyCents::from_cents(100);
        assert_eq!(
            property_valuation(value, MoneyCents::from_cents(-1), 10_000),
            Err(PropertyError::NegativeAmount("upgrade_cents"))
        );
        assert_eq!(
            property_valuation(MoneyCents::from_cents(-1), value, 10_000),
            Err(PropertyError::NegativeAmount("purchase_cents"))
        );
        assert_eq!(
            property_valuation(value, value, 4_999),
            Err(PropertyError::DistrictModifierOutOfRange(4_999))
        );
        assert_eq!(
            property_valuation(value, value, 15_001),
            Err(PropertyError::DistrictModifierOutOfRange(15_001))
        );
    }

    #[test]
    fn transfer_follows_ownership_rules() {
        let owned = Ownership::Personal("char-1".to_owned());
        let target = Ownership::Organization("org-1".to_owned());
        assert!(can_transfer(&owned, Tick::from_ticks(0)));
        assert_eq!(
            transfer(&owned, target.clone(), Tick::from_ticks(5)),
            Ok(target.clone())
        );

        // City-seized property can only go to auction, not by transfer.
        assert!(!can_transfer(&Ownership::City, Tick::from_ticks(100)));
        assert_eq!(
            transfer(&Ownership::City, owned.clone(), Tick::from_ticks(100)),
            Err(PropertyError::SeizedCannotTransfer)
        );

        // An active lease blocks transfer until it ends.
        let leased = Ownership::Leased {
            kind: OwnerKind::Personal,
            owner_id: "char-2".to_owned(),
            until_tick: Tick::from_ticks(50),
        };
        assert!(!can_transfer(&leased, Tick::from_ticks(49)));
        assert_eq!(
            transfer(&leased, target.clone(), Tick::from_ticks(49)),
            Err(PropertyError::LeaseActive {
                until_tick: Tick::from_ticks(50)
            })
        );
        assert!(can_transfer(&leased, Tick::from_ticks(50)));
        assert_eq!(
            transfer(&leased, target.clone(), Tick::from_ticks(50)),
            Ok(target)
        );
    }

    #[test]
    fn new_lease_must_end_after_now() {
        let owned = Ownership::Personal("char-1".to_owned());
        let expired_lease = Ownership::Leased {
            kind: OwnerKind::Organization,
            owner_id: "org-2".to_owned(),
            until_tick: Tick::from_ticks(10),
        };
        assert_eq!(
            transfer(&owned, expired_lease.clone(), Tick::from_ticks(10)),
            Err(PropertyError::InvalidLeaseTerm)
        );
        let valid_lease = Ownership::Leased {
            kind: OwnerKind::Organization,
            owner_id: "org-2".to_owned(),
            until_tick: Tick::from_ticks(11),
        };
        assert_eq!(
            transfer(&owned, valid_lease.clone(), Tick::from_ticks(10)),
            Ok(valid_lease)
        );
    }

    #[test]
    fn seizure_and_delinquency() {
        let owned = Ownership::Organization("org-9".to_owned());
        let seized = seize(&owned);
        assert_eq!(seized, Ownership::City);
        assert_eq!(seized.owner_id(), None);
        assert_eq!(owned.owner_id(), Some("org-9"));

        let upkeep = MoneyCents::from_cents(2_857);
        assert!(is_delinquent(MoneyCents::from_cents(2_856), upkeep));
        assert!(!is_delinquent(MoneyCents::from_cents(2_857), upkeep));
        assert!(!is_delinquent(MoneyCents::from_cents(100_000), upkeep));
    }
}
