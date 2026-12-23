//! Businesses, properties, districts, items, vehicles and market listings.

use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBusiness {
    pub id: String,
    pub business_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
    pub city_id: String,
    pub district_id: String,
    pub name: String,
    pub purchase_cents: i64,
    pub created_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessRow {
    pub id: String,
    pub business_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
    pub district_id: String,
    pub name: String,
    pub tier: i64,
    pub status: String,
    pub purchase_cents: i64,
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProperty {
    pub id: String,
    pub property_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
    pub city_id: String,
    pub district_id: String,
    pub name: String,
    pub purchase_cents: i64,
    pub created_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyRow {
    pub id: String,
    pub property_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
    pub district_id: String,
    pub tier: i64,
    pub status: String,
    pub purchase_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistrictRow {
    pub district_id: String,
    pub city_id: String,
    pub owner_org_id: Option<String>,
    pub controller_type: String,
    pub control_bps: i64,
    pub unrest_bps: i64,
    pub security_bps: i64,
    pub tax_bps: i64,
    pub last_updated_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewItem {
    pub instance_id: String,
    pub item_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
    pub quantity: i64,
    pub equipped_slot: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVehicle {
    pub instance_id: String,
    pub vehicle_def_id: String,
    pub owner_type: String,
    pub owner_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewListing {
    pub id: String,
    pub seller_type: String,
    pub seller_id: String,
    pub asset_type: String,
    pub asset_instance_id: Option<String>,
    pub asset_def_id: String,
    pub quantity: i64,
    pub price_cents: i64,
    pub created_tick: i64,
    pub expires_tick: i64,
}

pub fn insert_business(conn: &Connection, business: &NewBusiness) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO businesses (
            id, business_def_id, owner_type, owner_id, city_id, district_id,
            name, status, purchase_cents, created_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'operating', ?8, ?9)",
        params![
            business.id,
            business.business_def_id,
            business.owner_type,
            business.owner_id,
            business.city_id,
            business.district_id,
            business.name,
            business.purchase_cents,
            business.created_tick
        ],
    )?;
    Ok(())
}

pub fn list_businesses(
    conn: &Connection,
    owner_type: &str,
    owner_id: &str,
) -> Result<Vec<BusinessRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, business_def_id, owner_type, owner_id, district_id, name,
                tier, status, purchase_cents, version
         FROM businesses WHERE owner_type = ?1 AND owner_id = ?2 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![owner_type, owner_id], |row| {
        Ok(BusinessRow {
            id: row.get(0)?,
            business_def_id: row.get(1)?,
            owner_type: row.get(2)?,
            owner_id: row.get(3)?,
            district_id: row.get(4)?,
            name: row.get(5)?,
            tier: row.get(6)?,
            status: row.get(7)?,
            purchase_cents: row.get(8)?,
            version: row.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Remove a business row when the owner sells or closes it.
pub fn delete_business(conn: &Connection, id: &str) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM businesses WHERE id = ?1",
        rusqlite::params![id],
    )?;
    Ok(())
}

pub fn set_business_tier(conn: &Connection, id: &str, tier: i64) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE businesses SET tier = ?1, version = version + 1 WHERE id = ?2",
        params![tier, id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "businesses",
            id: id.to_owned(),
        });
    }
    Ok(())
}

pub fn insert_property(conn: &Connection, property: &NewProperty) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO properties (
            id, property_def_id, owner_type, owner_id, city_id, district_id,
            name, status, purchase_cents, created_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'owned', ?8, ?9)",
        params![
            property.id,
            property.property_def_id,
            property.owner_type,
            property.owner_id,
            property.city_id,
            property.district_id,
            property.name,
            property.purchase_cents,
            property.created_tick
        ],
    )?;
    Ok(())
}

/// Remove a property row when the owner sells it.
pub fn delete_property(conn: &Connection, id: &str) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM properties WHERE id = ?1",
        rusqlite::params![id],
    )?;
    Ok(())
}

pub fn list_properties(
    conn: &Connection,
    owner_type: &str,
    owner_id: &str,
) -> Result<Vec<PropertyRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, property_def_id, owner_type, owner_id, district_id, tier, status, purchase_cents
         FROM properties WHERE owner_type = ?1 AND owner_id = ?2 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![owner_type, owner_id], |row| {
        Ok(PropertyRow {
            id: row.get(0)?,
            property_def_id: row.get(1)?,
            owner_type: row.get(2)?,
            owner_id: row.get(3)?,
            district_id: row.get(4)?,
            tier: row.get(5)?,
            status: row.get(6)?,
            purchase_cents: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn upsert_district(conn: &Connection, district: &DistrictRow) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO districts (
            district_id, city_id, owner_org_id, controller_type, control_bps,
            unrest_bps, security_bps, tax_bps, last_updated_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(district_id) DO UPDATE SET
            city_id = excluded.city_id,
            owner_org_id = excluded.owner_org_id,
            controller_type = excluded.controller_type,
            control_bps = excluded.control_bps,
            unrest_bps = excluded.unrest_bps,
            security_bps = excluded.security_bps,
            tax_bps = excluded.tax_bps,
            last_updated_tick = excluded.last_updated_tick",
        params![
            district.district_id,
            district.city_id,
            district.owner_org_id,
            district.controller_type,
            district.control_bps,
            district.unrest_bps,
            district.security_bps,
            district.tax_bps,
            district.last_updated_tick
        ],
    )?;
    Ok(())
}

pub fn get_district(conn: &Connection, district_id: &str) -> Result<DistrictRow, StoreError> {
    conn.query_row(
        "SELECT district_id, city_id, owner_org_id, controller_type, control_bps,
                unrest_bps, security_bps, tax_bps, last_updated_tick
         FROM districts WHERE district_id = ?1",
        params![district_id],
        |row| {
            Ok(DistrictRow {
                district_id: row.get(0)?,
                city_id: row.get(1)?,
                owner_org_id: row.get(2)?,
                controller_type: row.get(3)?,
                control_bps: row.get(4)?,
                unrest_bps: row.get(5)?,
                security_bps: row.get(6)?,
                tax_bps: row.get(7)?,
                last_updated_tick: row.get(8)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "districts",
        id: district_id.to_owned(),
    })
}

pub fn insert_item(conn: &Connection, item: &NewItem) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO items (instance_id, item_def_id, owner_type, owner_id, quantity, equipped_slot)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            item.instance_id,
            item.item_def_id,
            item.owner_type,
            item.owner_id,
            item.quantity,
            item.equipped_slot
        ],
    )?;
    Ok(())
}

pub fn list_items(
    conn: &Connection,
    owner_type: &str,
    owner_id: &str,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT instance_id, item_def_id, quantity FROM items
         WHERE owner_type = ?1 AND owner_id = ?2 ORDER BY instance_id",
    )?;
    let rows = stmt.query_map(params![owner_type, owner_id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn insert_vehicle(conn: &Connection, vehicle: &NewVehicle) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO vehicles (instance_id, vehicle_def_id, owner_type, owner_id)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            vehicle.instance_id,
            vehicle.vehicle_def_id,
            vehicle.owner_type,
            vehicle.owner_id
        ],
    )?;
    Ok(())
}

pub fn list_vehicles(
    conn: &Connection,
    owner_type: &str,
    owner_id: &str,
) -> Result<Vec<(String, String)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT instance_id, vehicle_def_id FROM vehicles
         WHERE owner_type = ?1 AND owner_id = ?2 ORDER BY instance_id",
    )?;
    let rows = stmt.query_map(params![owner_type, owner_id], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn insert_listing(conn: &Connection, listing: &NewListing) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO market_listings (
            id, seller_type, seller_id, asset_type, asset_instance_id, asset_def_id,
            quantity, price_cents, status, created_tick, expires_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'active', ?9, ?10)",
        params![
            listing.id,
            listing.seller_type,
            listing.seller_id,
            listing.asset_type,
            listing.asset_instance_id,
            listing.asset_def_id,
            listing.quantity,
            listing.price_cents,
            listing.created_tick,
            listing.expires_tick
        ],
    )?;
    Ok(())
}

pub fn list_active_listings(
    conn: &Connection,
    asset_type: &str,
    asset_def_id: &str,
) -> Result<Vec<(String, i64)>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, price_cents FROM market_listings
         WHERE status = 'active' AND asset_type = ?1 AND asset_def_id = ?2
         ORDER BY price_cents, id",
    )?;
    let rows = stmt.query_map(params![asset_type, asset_def_id], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Mark a listing sold and record the buyer and tick.
pub fn mark_listing_sold(
    conn: &Connection,
    id: &str,
    buyer: &str,
    tick: i64,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE market_listings
         SET status = 'sold', sold_to = ?1, sold_tick = ?2, version = version + 1
         WHERE id = ?3 AND status = 'active'",
        params![buyer, tick, id],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound {
            table: "market_listings (active)",
            id: id.to_owned(),
        });
    }
    Ok(())
}
