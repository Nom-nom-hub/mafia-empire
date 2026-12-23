//! Repository modules over the world database.
//!
//! Each module takes a `&Connection` and owns the SQL for one area. Money
//! changes always go through `ledger::post`, which stores a balanced
//! double-entry pair (or more) and updates cached balances in one transaction.

pub mod assets;
pub mod ledger;
pub mod orgs;
pub mod players;
pub mod sim;

pub use assets::*;
pub use ledger::*;
pub use orgs::*;
pub use players::*;
pub use sim::*;
